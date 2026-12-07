//! Bounded stream reading and process timeout management helpers.

use std::io::Read;
use std::process::Child;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::errors::ExecutionError;

/// Output captured from a single stream (`stdout` or `stderr`).
#[derive(Debug, Clone, Default)]
pub struct CapturedStream {
    pub text: String,
    pub truncated: bool,
}

/// Spawns a background thread to drain `reader` up to `max_bytes`, discarding
/// any excess bytes so the child process never blocks on a full pipe.
pub fn spawn_bounded_reader<R: Read + Send + 'static>(
    mut reader: R,
    max_bytes: usize,
) -> JoinHandle<CapturedStream> {
    std::thread::spawn(move || {
        let mut collected = Vec::with_capacity(max_bytes.min(8192));
        let mut buf = [0u8; 4096];
        let mut truncated = false;

        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if collected.len() < max_bytes {
                        let remaining = max_bytes - collected.len();
                        let to_copy = remaining.min(n);
                        collected.extend_from_slice(&buf[..to_copy]);
                        if to_copy < n {
                            truncated = true;
                        }
                    } else {
                        truncated = true;
                    }
                }
                Err(_) => break,
            }
        }

        let text = String::from_utf8_lossy(&collected).into_owned();
        CapturedStream { text, truncated }
    })
}

/// Outcome of waiting for a child process with a deadline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaitOutcome {
    pub exit_code: Option<i32>,
    pub timed_out: bool,
}

/// Polls `child` until it exits or `timeout` elapses, killing it if it times out.
pub fn wait_with_timeout(
    child: &mut Child,
    executable: &str,
    timeout: Duration,
) -> Result<WaitOutcome, ExecutionError> {
    let deadline = Instant::now() + timeout;

    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return Ok(WaitOutcome {
                    exit_code: status.code(),
                    timed_out: false,
                });
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    if let Err(err) = child.kill() {
                        // If the process exited right before kill, try waiting once more.
                        if err.kind() != std::io::ErrorKind::InvalidInput {
                            return Err(ExecutionError::KillFailed {
                                executable: executable.to_string(),
                                source: err,
                            });
                        }
                    }
                    let _ = child.wait();
                    return Ok(WaitOutcome {
                        exit_code: None,
                        timed_out: true,
                    });
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            Err(source) => {
                return Err(ExecutionError::WaitFailed {
                    executable: executable.to_string(),
                    source,
                });
            }
        }
    }
}
