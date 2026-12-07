//! Unified error hierarchy for Tern.

use std::path::PathBuf;
use thiserror::Error;

/// Top-level error type returned across Tern subsystems.
#[derive(Debug, Error)]
pub enum TernError {
    #[error("Configuration error: {0}")]
    Config(#[from] ConfigError),

    #[error("Command parse error: {0}")]
    Parse(#[from] ParseError),

    #[error("Safety validation error: {0}")]
    Safety(#[from] SafetyError),

    #[error("Execution error: {0}")]
    Execution(#[from] ExecutionError),

    #[error("User interface error: {0}")]
    Ui(#[from] UiError),
}

/// Errors occurring while loading, validating, or persisting configuration and history.
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("Failed to read file {path}: {source}")]
    ReadFailed {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("Failed to write file {path}: {source}")]
    WriteFailed {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("Failed to parse TOML configuration in {path}: {source}")]
    TomlParse {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },

    #[error("Failed to serialize TOML configuration: {0}")]
    TomlSerialize(#[from] toml::ser::Error),

    #[error("Failed to parse history JSON in {path}: {source}")]
    JsonParse {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },

    #[error("Failed to serialize history JSON: {0}")]
    JsonSerialize(#[from] serde_json::Error),

    #[error("Invalid configuration value for `{field}`: {reason}")]
    InvalidValue { field: String, reason: String },
}

/// Errors occurring while tokenizing or interpreting a command string.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ParseError {
    #[error("Command input is empty")]
    EmptyInput,

    #[error("Unclosed quote in command input")]
    UnclosedQuote,

    #[error("Trailing escape character in command input")]
    TrailingEscape,

    #[error("Disallowed shell metacharacter `{token}` detected; Tern executes commands directly without a shell")]
    ShellMetacharacter { token: String },

    #[error("Input contains NUL or unsupported control characters")]
    ControlCharacter,
}

/// Errors raised by the safety classifier, allowlist, or argument validator.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum SafetyError {
    #[error("Command `{executable}` is blocked: {reason}")]
    BlockedCommand { executable: String, reason: String },

    #[error("Executable `{executable}` is not in the permitted allowlist")]
    NotAllowlisted { executable: String },

    #[error("Argument `{argument}` is rejected: {reason}")]
    InvalidArgument { argument: String, reason: String },

    #[error("Execution denied because explicit user confirmation was not granted")]
    ConfirmationRequired,

    #[error("Dangerous commands are disabled by the active configuration")]
    DangerousDisabled,
}

/// Errors occurring during controlled process spawning, monitoring, or cleanup.
#[derive(Debug, Error)]
pub enum ExecutionError {
    #[error("Failed to spawn `{executable}`: {source}")]
    SpawnFailed {
        executable: String,
        #[source]
        source: std::io::Error,
    },

    #[error("Executable `{executable}` was not found in PATH or at the specified location")]
    ExecutableNotFound { executable: String },

    #[error("Working directory `{path}` is invalid or inaccessible: {source}")]
    InvalidWorkingDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("Command `{executable}` timed out after {timeout_secs}s and was terminated")]
    TimedOut {
        executable: String,
        timeout_secs: u64,
    },

    #[error("Process wait failed for `{executable}`: {source}")]
    WaitFailed {
        executable: String,
        #[source]
        source: std::io::Error,
    },

    #[error("Failed to terminate timed-out process `{executable}`: {source}")]
    KillFailed {
        executable: String,
        #[source]
        source: std::io::Error,
    },
}

/// Errors occurring in the Ratatui/Crossterm terminal interface.
#[derive(Debug, Error)]
pub enum UiError {
    #[error("Terminal I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Convenient result alias for Tern operations.
pub type Result<T> = std::result::Result<T, TernError>;
