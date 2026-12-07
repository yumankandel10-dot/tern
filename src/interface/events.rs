//! Keyboard event dispatcher for Tern's TUI.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::interface::app::{AppState, InputMode};

/// Processes a single Crossterm [`KeyEvent`] against [`AppState`].
pub fn handle_key_event(app: &mut AppState, key: KeyEvent) {
    if key.kind != KeyEventKind::Press {
        return;
    }

    // Global quit shortcut
    if key.modifiers.contains(KeyModifiers::CONTROL) && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('q')) {
        app.should_quit = true;
        return;
    }

    match app.mode {
        InputMode::Help => match key.code {
            KeyCode::Esc | KeyCode::F(1) | KeyCode::Char('?') | KeyCode::Enter => {
                app.mode = InputMode::Normal;
            }
            _ => {}
        },
        InputMode::ConfirmExecution => match key.code {
            KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                app.confirm_and_execute();
            }
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                app.mode = InputMode::Normal;
                app.status_message = "Execution cancelled by user.".to_string();
            }
            _ => {}
        },
        InputMode::Normal => match key.code {
            KeyCode::F(1) => {
                app.mode = InputMode::Help;
            }
            KeyCode::Char('?') if app.input.is_empty() => {
                app.mode = InputMode::Help;
            }
            KeyCode::F(5) => {
                app.request_execution_prompt();
            }
            KeyCode::Char('r') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                app.request_execution_prompt();
            }
            KeyCode::Char('l') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                app.last_execution = None;
                app.output_scroll = 0;
                app.status_message = "Cleared output pane.".to_string();
            }
            KeyCode::Enter => {
                if app.analysis.is_some() && app.input.trim() == app.last_analyzed_input {
                    app.request_execution_prompt();
                } else {
                    app.analyze_current_input();
                }
            }
            KeyCode::Tab => {
                app.cycle_alternative();
            }
            KeyCode::Up => {
                app.navigate_history(true);
            }
            KeyCode::Down => {
                app.navigate_history(false);
            }
            KeyCode::PageUp => {
                app.output_scroll = app.output_scroll.saturating_sub(5);
            }
            KeyCode::PageDown => {
                app.output_scroll = app.output_scroll.saturating_add(5);
            }
            KeyCode::Backspace => {
                app.input.pop();
                app.history_cursor = None;
            }
            KeyCode::Esc => {
                if app.input.is_empty() {
                    app.should_quit = true;
                } else {
                    app.input.clear();
                    app.analysis = None;
                    app.last_analyzed_input.clear();
                    app.status_message = "Input cleared.".to_string();
                }
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                app.input.push(c);
                app.history_cursor = None;
            }
            _ => {}
        },
    }
}
