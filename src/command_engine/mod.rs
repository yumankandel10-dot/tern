//! Structured command-generation engine and safe shell-free command parser.

pub mod catalog;
pub mod parser;

use serde::{Deserialize, Serialize};

/// A structured, shell-free representation of a Linux command ready for
/// safety validation and controlled execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandSpec {
    /// Executable name or path (never a shell wrapper like `sh -c`).
    pub executable: String,
    /// Discrete argument vector passed directly to `std::process::Command`.
    pub args: Vec<String>,
    /// Optional human-readable summary of what this command accomplishes.
    pub summary: String,
}

impl CommandSpec {
    /// Constructs a new [`CommandSpec`].
    pub fn new(
        executable: impl Into<String>,
        args: Vec<String>,
        summary: impl Into<String>,
    ) -> Self {
        Self {
            executable: executable.into(),
            args,
            summary: summary.into(),
        }
    }

    /// Formats the command as a display string with shell-safe quoting for UI presentation.
    pub fn display_command(&self) -> String {
        if self.args.is_empty() {
            return self.executable.clone();
        }
        let quoted_args: Vec<String> = self
            .args
            .iter()
            .map(|arg| {
                if arg.is_empty()
                    || arg
                        .chars()
                        .any(|c| c.is_whitespace() || matches!(c, '\'' | '"' | '\\' | '$'))
                {
                    format!("'{}'", arg.replace('\'', "'\\''"))
                } else {
                    arg.clone()
                }
            })
            .collect();
        format!("{} {}", self.executable, quoted_args.join(" "))
    }
}
