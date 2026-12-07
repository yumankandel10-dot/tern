//! Application state and action handlers for Tern's TUI.

use std::time::Duration;

use chrono::Utc;

use crate::assistant::{analyze_input, explainer, AssistantResponse};
use crate::command_engine::CommandSpec;
use crate::config::{CommandHistory, HistoryEntry, TernConfig};
use crate::executor::runner::execute_confirmed;
use crate::executor::{ExecutionOptions, ExecutionResult};
use crate::safety::classifier::classify;
use crate::safety::{ConfirmationToken, SafetyPolicy};

/// Active UI interaction mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    ConfirmExecution,
    Help,
}

/// Complete state of the interactive Tern session.
pub struct AppState {
    pub config: TernConfig,
    pub policy: SafetyPolicy,
    pub history: CommandHistory,
    pub mode: InputMode,
    pub input: String,
    pub last_analyzed_input: String,
    pub analysis: Option<AssistantResponse>,
    pub active_alt_index: usize,
    pub last_execution: Option<ExecutionResult>,
    pub status_message: String,
    pub output_scroll: u16,
    pub history_cursor: Option<usize>,
    pub should_quit: bool,
}

impl AppState {
    /// Initializes [`AppState`] from `config`, loading persisted history if present.
    pub fn new(config: TernConfig) -> Self {
        let policy = config.safety_policy();
        let history = CommandHistory::load_or_empty(&config.history_file, config.max_history_entries)
            .unwrap_or_else(|_| CommandHistory::new(config.max_history_entries));

        Self {
            config,
            policy,
            history,
            mode: InputMode::Normal,
            input: String::new(),
            last_analyzed_input: String::new(),
            analysis: None,
            active_alt_index: 0,
            last_execution: None,
            status_message: "Type a Linux request or command, then press Enter to analyze (F1 for Help).".to_string(),
            output_scroll: 0,
            history_cursor: None,
            should_quit: false,
        }
    }

    /// Analyzes the current `input` buffer using the assistant and safety engine.
    pub fn analyze_current_input(&mut self) {
        let trimmed = self.input.trim().to_string();
        if trimmed.is_empty() {
            self.status_message = "Enter a natural-language request or Linux command.".to_string();
            return;
        }

        match analyze_input(&trimmed, &self.policy) {
            Ok(response) => {
                self.status_message = format!(
                    "Classified as {} — press Ctrl+R (or Enter again) to request execution.",
                    response.verdict.risk.label()
                );
                self.last_analyzed_input = trimmed;
                self.active_alt_index = 0;
                self.analysis = Some(response);
            }
            Err(err) => {
                self.analysis = None;
                self.last_analyzed_input.clear();
                self.status_message = format!("Input rejected: {err}");
            }
        }
    }

    /// Opens the explicit confirmation modal if a non-blocked command is ready.
    pub fn request_execution_prompt(&mut self) {
        if self.analysis.is_none() || self.input.trim() != self.last_analyzed_input {
            self.analyze_current_input();
        }

        let Some(ref analysis) = self.analysis else {
            return;
        };

        if analysis.verdict.is_blocked() {
            self.status_message = format!(
                "BLOCKED: {}",
                analysis
                    .verdict
                    .reasons
                    .first()
                    .map(|s| s.as_str())
                    .unwrap_or("Command is blocked by safety policy")
            );
            return;
        }

        if analysis.verdict.risk == crate::safety::RiskLevel::Dangerous
            && !self.policy.allow_dangerous_with_confirmation
        {
            self.status_message =
                "Dangerous commands are disabled in your configuration.".to_string();
            return;
        }

        self.mode = InputMode::ConfirmExecution;
    }

    /// Confirms and executes the currently analyzed command via `std::process::Command`.
    pub fn confirm_and_execute(&mut self) {
        self.mode = InputMode::Normal;
        let Some(ref analysis) = self.analysis else {
            return;
        };

        let spec = analysis.primary.clone();
        let verdict = analysis.verdict.clone();

        let token = match ConfirmationToken::confirm(&spec, &verdict, &self.policy) {
            Ok(tok) => tok,
            Err(err) => {
                self.status_message = format!("Safety gate denied execution: {err}");
                return;
            }
        };

        let options = ExecutionOptions {
            working_dir: self.config.working_dir.clone(),
            timeout: Duration::from_secs(self.config.timeout_secs),
            max_output_bytes: self.config.max_output_bytes,
        };

        match execute_confirmed(&spec, &token, &self.policy, &options) {
            Ok(result) => {
                self.output_scroll = 0;
                let entry = HistoryEntry {
                    timestamp: Utc::now(),
                    raw_input: self.last_analyzed_input.clone(),
                    executed_command: result.command_display.clone(),
                    risk: verdict.risk,
                    exit_code: result.exit_code,
                    timed_out: result.timed_out,
                    duration_ms: result.duration.as_millis(),
                };
                self.history.push(entry);
                let _ = self.history.save(&self.config.history_file);

                self.status_message = if result.timed_out {
                    format!(
                        "Timed out after {}s and terminated `{}`.",
                        self.config.timeout_secs, spec.executable
                    )
                } else {
                    format!(
                        "Finished `{}` (exit {:?}) in {}ms.",
                        spec.executable,
                        result.exit_code,
                        result.duration.as_millis()
                    )
                };
                self.last_execution = Some(result);
            }
            Err(err) => {
                self.status_message = format!("Execution failed: {err}");
            }
        }
    }

    /// Cycles to the next alternative command suggestion when available.
    pub fn cycle_alternative(&mut self) {
        let Some(ref mut analysis) = self.analysis else {
            return;
        };
        if analysis.alternatives.is_empty() {
            return;
        }

        let current_primary = analysis.primary.clone();
        let next: CommandSpec = analysis.alternatives.remove(0);
        analysis.alternatives.push(current_primary);

        let verdict = classify(&next, &self.policy);
        let explanation = explainer::explain(&next, &verdict);
        analysis.primary = next;
        analysis.verdict = verdict;
        analysis.explanation = explanation;
        self.status_message = "Switched to alternative suggestion.".to_string();
    }

    /// Navigates backward (older) or forward (newer) through command history.
    pub fn navigate_history(&mut self, older: bool) {
        let len = self.history.entries().len();
        if len == 0 {
            return;
        }
        let next_idx = match (self.history_cursor, older) {
            (None, true) => Some(len - 1),
            (None, false) => None,
            (Some(0), true) => Some(0),
            (Some(i), true) => Some(i - 1),
            (Some(i), false) if i + 1 < len => Some(i + 1),
            (Some(_), false) => None,
        };
        self.history_cursor = next_idx;
        if let Some(idx) = next_idx {
            if let Some(entry) = self.history.entries().get(idx) {
                self.input = entry.executed_command.clone();
                self.analyze_current_input();
            }
        } else {
            self.input.clear();
        }
    }
}
