//! Integration tests for Tern's assistant, configuration, history, TUI state, and executor.

use std::time::Duration;

use chrono::Utc;
use tempfile::tempdir;

use tern::assistant::{analyze_input, InputKind};
use tern::command_engine::CommandSpec;
use tern::config::{CommandHistory, HistoryEntry, TernConfig};
use tern::executor::runner::execute_confirmed;
use tern::executor::ExecutionOptions;
use tern::interface::app::{AppState, InputMode};
use tern::safety::classifier::classify;
use tern::safety::{ConfirmationToken, RiskLevel, SafetyPolicy};

#[test]
fn natural_language_produces_explained_safe_command() {
    let policy = SafetyPolicy::default();
    let resp = analyze_input("check disk space usage", &policy).expect("analysis should succeed");

    assert_eq!(resp.input_kind, InputKind::NaturalLanguage);
    assert_eq!(resp.primary.executable, "df");
    assert_eq!(resp.verdict.risk, RiskLevel::Safe);
    assert!(!resp.explanation.overview.is_empty());
    assert!(!resp.explanation.parts.is_empty());
}

#[test]
fn config_toml_roundtrip_and_validation() {
    let dir = tempdir().expect("tempdir");
    let cfg_path = dir.path().join("config.toml");

    let mut cfg = TernConfig::default();
    cfg.timeout_secs = 45;
    cfg.max_output_bytes = 65_536;
    cfg.max_history_entries = 100;
    cfg.save(&cfg_path).expect("save config");

    let loaded = TernConfig::load_or_default(&cfg_path).expect("load config");
    assert_eq!(loaded.timeout_secs, 45);
    assert_eq!(loaded.max_output_bytes, 65_536);
    assert_eq!(loaded.max_history_entries, 100);

    let mut invalid = loaded;
    invalid.timeout_secs = 0;
    assert!(invalid.validate().is_err());
}

#[test]
fn history_eviction_persistence_and_search() {
    let dir = tempdir().expect("tempdir");
    let hist_path = dir.path().join("history.json");

    let mut history = CommandHistory::new(2);
    for (raw, cmd) in [
        ("list files", "ls -la"),
        ("check disk", "df -hT"),
        ("check memory", "free -h"),
    ] {
        history.push(HistoryEntry {
            timestamp: Utc::now(),
            raw_input: raw.to_string(),
            executed_command: cmd.to_string(),
            risk: RiskLevel::Safe,
            exit_code: Some(0),
            timed_out: false,
            duration_ms: 12,
        });
    }

    assert_eq!(history.entries().len(), 2);
    assert_eq!(history.entries()[0].executed_command, "df -hT");
    assert_eq!(history.entries()[1].executed_command, "free -h");

    history.save(&hist_path).expect("save history");
    let loaded = CommandHistory::load_or_empty(&hist_path, 2).expect("load history");
    assert_eq!(loaded.entries().len(), 2);

    let matches = loaded.search("disk");
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].executed_command, "df -hT");
}

#[test]
fn app_state_requires_confirmation_before_execution() {
    let dir = tempdir().expect("tempdir");
    let mut cfg = TernConfig::default();
    cfg.working_dir = dir.path().to_path_buf();
    cfg.history_file = dir.path().join("history.json");

    let mut app = AppState::new(cfg);
    app.input = "check memory usage".to_string();
    app.analyze_current_input();
    assert!(app.analysis.is_some());
    assert_eq!(app.mode, InputMode::Normal);

    app.request_execution_prompt();
    assert_eq!(app.mode, InputMode::ConfirmExecution);
}

#[cfg(unix)]
#[test]
fn executor_runs_confirmed_command_and_captures_output() {
    let dir = tempdir().expect("tempdir");
    let policy = SafetyPolicy::default();
    let spec = CommandSpec::new("echo", vec!["hello-tern".to_string()], "print greeting");
    let verdict = classify(&spec, &policy);
    let token = ConfirmationToken::confirm(&spec, &verdict, &policy).expect("confirm");

    let opts = ExecutionOptions {
        working_dir: dir.path().to_path_buf(),
        timeout: Duration::from_secs(5),
        max_output_bytes: 16 * 1024,
    };

    let result = execute_confirmed(&spec, &token, &policy, &opts).expect("execute");
    assert!(result.is_success());
    assert_eq!(result.exit_code, Some(0));
    assert!(result.stdout.contains("hello-tern"));
    assert!(!result.timed_out);
}
