//! Command execution history with bounded retention and JSON persistence.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

use crate::errors::ConfigError;
use crate::safety::RiskLevel;

/// Single recorded command execution in Tern's history.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HistoryEntry {
    pub timestamp: DateTime<Utc>,
    pub raw_input: String,
    pub executed_command: String,
    pub risk: RiskLevel,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub duration_ms: u128,
}

/// Bounded, persistent command history.
#[derive(Debug, Clone, Default)]
pub struct CommandHistory {
    entries: Vec<HistoryEntry>,
    max_entries: usize,
}

impl CommandHistory {
    /// Creates an empty [`CommandHistory`] with the given maximum entry limit.
    pub fn new(max_entries: usize) -> Self {
        Self {
            entries: Vec::new(),
            max_entries: max_entries.max(1),
        }
    }

    /// Loads history from a JSON file, returning an empty history if missing.
    pub fn load_or_empty(path: &Path, max_entries: usize) -> Result<Self, ConfigError> {
        if !path.exists() {
            return Ok(Self::new(max_entries));
        }
        let raw = fs::read_to_string(path).map_err(|source| ConfigError::ReadFailed {
            path: path.to_path_buf(),
            source,
        })?;
        let mut entries: Vec<HistoryEntry> =
            serde_json::from_str(&raw).map_err(|source| ConfigError::JsonParse {
                path: path.to_path_buf(),
                source,
            })?;
        let limit = max_entries.max(1);
        if entries.len() > limit {
            let drain_count = entries.len() - limit;
            entries.drain(0..drain_count);
        }
        Ok(Self {
            entries,
            max_entries: limit,
        })
    }

    /// Saves history to `path` as pretty JSON.
    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|source| ConfigError::WriteFailed {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let json = serde_json::to_string_pretty(&self.entries)?;
        fs::write(path, json).map_err(|source| ConfigError::WriteFailed {
            path: path.to_path_buf(),
            source,
        })
    }

    /// Appends a new entry, evicting the oldest if at capacity.
    pub fn push(&mut self, entry: HistoryEntry) {
        if self.entries.len() >= self.max_entries {
            self.entries.remove(0);
        }
        self.entries.push(entry);
    }

    /// Returns all entries in chronological order (oldest first).
    pub fn entries(&self) -> &[HistoryEntry] {
        &self.entries
    }

    /// Returns entries in reverse-chronological order (newest first).
    pub fn recent(&self) -> impl Iterator<Item = &HistoryEntry> {
        self.entries.iter().rev()
    }

    /// Searches history entries matching `query` (case-insensitive).
    pub fn search(&self, query: &str) -> Vec<&HistoryEntry> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return self.recent().collect();
        }
        self.recent()
            .filter(|e| {
                e.raw_input.to_lowercase().contains(&q)
                    || e.executed_command.to_lowercase().contains(&q)
            })
            .collect()
    }
}
