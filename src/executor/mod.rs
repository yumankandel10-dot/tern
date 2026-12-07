//! Controlled process execution using `std::process::Command` (no shell).

pub mod process;
pub mod runner;

use std::path::PathBuf;
use std::time::Duration;

/// Captured outcome of a controlled process execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionResult {
    pub command_display: String,
    pub stdout: String,
    pub stderr: String,
    pub stdout_truncated: bool,
    pub stderr_truncated: bool,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub duration: Duration,
}

impl ExecutionResult {
    /// Returns `true` if the process exited cleanly with status code `0` and did not time out.
    pub fn is_success(&self) -> bool {
        !self.timed_out && self.exit_code == Some(0)
    }
}

/// Execution parameters derived from [`crate::config::TernConfig`].
#[derive(Debug, Clone)]
pub struct ExecutionOptions {
    pub working_dir: PathBuf,
    pub timeout: Duration,
    pub max_output_bytes: usize,
}
