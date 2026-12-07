//! Interactive Ratatui + Crossterm terminal user interface for Tern.

pub mod app;
pub mod events;
pub mod ui;

use std::io;
use std::time::Duration;

use crossterm::event::{self, Event};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use crate::config::TernConfig;
use crate::errors::{TernError, UiError};
use crate::interface::app::AppState;
use crate::interface::events::handle_key_event;

/// RAII guard that restores terminal raw mode and alternate screen on drop.
struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let mut stdout = io::stdout();
        let _ = execute!(stdout, LeaveAlternateScreen);
    }
}

/// Launches the interactive Tern terminal interface.
pub fn run_tui(config: TernConfig) -> Result<(), TernError> {
    enable_raw_mode().map_err(UiError::Io)?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen).map_err(UiError::Io)?;
    let _guard = TerminalGuard;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend).map_err(UiError::Io)?;
    terminal.clear().map_err(UiError::Io)?;

    let mut app = AppState::new(config);

    while !app.should_quit {
        terminal
            .draw(|frame| ui::render(frame, &app))
            .map_err(UiError::Io)?;

        if event::poll(Duration::from_millis(100)).map_err(UiError::Io)? {
            if let Event::Key(key) = event::read().map_err(UiError::Io)? {
                handle_key_event(&mut app, key);
            }
        }
    }

    Ok(())
}
