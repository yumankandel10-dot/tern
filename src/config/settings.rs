//! Persistent TOML configuration for Tern.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::errors::ConfigError;
use crate::safety::SafetyPolicy;

/// Runtime and safety configuration for Tern.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TernConfig {
    /// Maximum execution duration in seconds before a running process is terminated.
    pub timeout_secs: u64,
    /// Maximum number of bytes captured from stdout and stderr combined/each.
    pub max_output_bytes: usize,
    /// Maximum number of history entries retained on disk and in memory.
    pub max_history_entries: usize,
    /// Whether `DANGEROUS` commands may run after explicit confirmation.
    pub allow_dangerous_with_confirmation: bool,
    /// Optional user-extended allowlist of executables (cannot override `BLOCKED`).
    pub extra_allowlist: Vec<String>,
    /// Working directory for command execution.
    pub working_dir: PathBuf,
    /// Path where command history JSON is stored.
    pub history_file: PathBuf,
}

impl Default for TernConfig {
    fn default() -> Self {
        let base_dir = dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("tern");
        let working_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));

        Self {
            timeout_secs: 30,
            max_output_bytes: 256 * 1024,
            max_history_entries: 500,
            allow_dangerous_with_confirmation: true,
            extra_allowlist: Vec::new(),
            working_dir,
            history_file: base_dir.join("history.json"),
        }
    }
}

impl TernConfig {
    /// Returns the default configuration file path (`~/.config/tern/config.toml`).
    pub fn default_config_path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("tern")
            .join("config.toml")
    }

    /// Loads configuration from `path`, returning defaults if the file does not exist.
    pub fn load_or_default(path: &Path) -> Result<Self, ConfigError> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = fs::read_to_string(path).map_err(|source| ConfigError::ReadFailed {
            path: path.to_path_buf(),
            source,
        })?;
        let cfg: Self = toml::from_str(&raw).map_err(|source| ConfigError::TomlParse {
            path: path.to_path_buf(),
            source,
        })?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Saves this configuration to `path` as TOML, creating parent directories if needed.
    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        self.validate()?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|source| ConfigError::WriteFailed {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let serialized = toml::to_string_pretty(self)?;
        fs::write(path, serialized).map_err(|source| ConfigError::WriteFailed {
            path: path.to_path_buf(),
            source,
        })
    }

    /// Validates configuration invariants.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.timeout_secs == 0 || self.timeout_secs > 3600 {
            return Err(ConfigError::InvalidValue {
                field: "timeout_secs".to_string(),
                reason: "must be between 1 and 3600 seconds".to_string(),
            });
        }
        if self.max_output_bytes < 1024 {
            return Err(ConfigError::InvalidValue {
                field: "max_output_bytes".to_string(),
                reason: "must be at least 1024 bytes".to_string(),
            });
        }
        if self.max_history_entries == 0 {
            return Err(ConfigError::InvalidValue {
                field: "max_history_entries".to_string(),
                reason: "must be at least 1".to_string(),
            });
        }
        Ok(())
    }

    /// Builds a [`SafetyPolicy`] from the current configuration.
    pub fn safety_policy(&self) -> SafetyPolicy {
        let extra_allowlist: HashSet<String> = self.extra_allowlist.iter().cloned().collect();
        SafetyPolicy {
            allow_dangerous_with_confirmation: self.allow_dangerous_with_confirmation,
            extra_allowlist,
        }
    }
}
