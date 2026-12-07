//! Direct `std::process::Command` runner enforcing confirmation and safety invariants.

use std::process::{Command, Stdio};
use std::time::Instant;

use crate::command_engine::CommandSpec;
use crate::errors::{ExecutionError, SafetyError, TernError};
use crate::executor::process::{spawn_bounded_reader, wait_with_timeout, CapturedStream};
use crate::executor::{ExecutionOptions, ExecutionResult};
use crate::safety::classifier::classify;
use crate::safety::{ConfirmationToken, SafetyPolicy};

/// Executes a [`CommandSpec`] directly via `std::process::Command` (never via `sh -c`).
///
/// Requires a valid [`ConfirmationToken`] matching `spec`, and re-verifies
/// `spec` against `policy` as defense-in-depth before spawning.
pub fn execute_confirmed(
    spec: &CommandSpec,
    confirmation: &ConfirmationToken,
    policy: &SafetyPolicy,
    options: &ExecutionOptions,
) -> Result<ExecutionResult, TernError> {
    if !confirmation.matches(spec) {
        return Err(TernError::Safety(SafetyError::ConfirmationRequired));
    }

    let verdict = classify(spec, policy);
    if verdict.is_blocked() {
        return Err(TernError::Safety(SafetyError::BlockedCommand {
            executable: spec.executable.clone(),
            reason: verdict
                .reasons
                .first()
                .cloned()
                .unwrap_or_else(|| "Blocked by safety policy".to_string()),
        }));
    }

    if !options.working_dir.is_dir() {
        return Err(TernError::Execution(ExecutionError::InvalidWorkingDir {
            path: options.working_dir.clone(),
            source: std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "Working directory does not exist or is not a directory",
            ),
        }));
    }

    let start = Instant::now();
    let mut cmd = Command::new(&spec.executable);
    cmd.args(&spec.args)
        .current_dir(&options.working_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd.spawn().map_err(|source| {
        if source.kind() == std::io::ErrorKind::NotFound {
            TernError::Execution(ExecutionError::ExecutableNotFound {
                executable: spec.executable.clone(),
            })
        } else {
            TernError::Execution(ExecutionError::SpawnFailed {
                executable: spec.executable.clone(),
                source,
            })
        }
    })?;

    let stdout_handle = child
        .stdout
        .take()
        .map(|out| spawn_bounded_reader(out, options.max_output_bytes));
    let stderr_handle = child
        .stderr
        .take()
        .map(|err| spawn_bounded_reader(err, options.max_output_bytes));

    let wait_outcome = wait_with_timeout(&mut child, &spec.executable, options.timeout)?;
    let duration = start.elapsed();

    let stdout_cap = stdout_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_else(CapturedStream::default);
    let stderr_cap = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_else(CapturedStream::default);

    Ok(ExecutionResult {
        command_display: spec.display_command(),
        stdout: stdout_cap.text,
        stderr: stderr_cap.text,
        stdout_truncated: stdout_cap.truncated,
        stderr_truncated: stderr_cap.truncated,
        exit_code: wait_outcome.exit_code,
        timed_out: wait_outcome.timed_out,
        duration,
    })
}
