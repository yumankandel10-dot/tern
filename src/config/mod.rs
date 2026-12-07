//! Configuration management and command history persistence for Tern.

pub mod history;
pub mod settings;

pub use history::{CommandHistory, HistoryEntry};
pub use settings::TernConfig;
