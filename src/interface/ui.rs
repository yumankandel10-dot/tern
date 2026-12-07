//! Ratatui layout and widget rendering for Tern.

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Wrap};
use ratatui::Frame;

use crate::interface::app::{AppState, InputMode};
use crate::safety::RiskLevel;

/// Renders the complete Tern TUI onto `frame`.
pub fn render(frame: &mut Frame, app: &AppState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Header
            Constraint::Length(3), // Input bar
            Constraint::Min(10),   // Main workspace
            Constraint::Length(2), // Status & keybindings footer
        ])
        .split(frame.area());

    render_header(frame, chunks[0], app);
    render_input(frame, chunks[1], app);
    render_workspace(frame, chunks[2], app);
    render_footer(frame, chunks[3], app);

    match app.mode {
        InputMode::ConfirmExecution => render_confirm_modal(frame, app),
        InputMode::Help => render_help_modal(frame),
        InputMode::Normal => {}
    }
}

fn render_header(frame: &mut Frame, area: Rect, app: &AppState) {
    let cwd = app.config.working_dir.display();
    let title = Line::from(vec![
        Span::styled(
            " TERN ",
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" Linux Command Companion  |  "),
        Span::styled(format!("CWD: {cwd}"), Style::default().fg(Color::Gray)),
        Span::raw("  |  "),
        Span::styled(
            format!("Timeout: {}s", app.config.timeout_secs),
            Style::default().fg(Color::Gray),
        ),
    ]);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));
    frame.render_widget(Paragraph::new(title).block(block), area);
}

fn render_input(frame: &mut Frame, area: Rect, app: &AppState) {
    let text = Line::from(vec![
        Span::styled("> ", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
        Span::raw(&app.input),
        Span::styled("_", Style::default().fg(Color::DarkGray)),
    ]);

    let block = Block::default()
        .title(" Request or Linux Command ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::White));
    frame.render_widget(Paragraph::new(text).block(block), area);
}

fn render_workspace(frame: &mut Frame, area: Rect, app: &AppState) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(52), Constraint::Percentage(48)])
        .split(area);

    let left_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(7), Constraint::Min(6)])
        .split(cols[0]);

    let right_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(68), Constraint::Percentage(32)])
        .split(cols[1]);

    render_suggestion(frame, left_rows[0], app);
    render_explanation(frame, left_rows[1], app);
    render_output(frame, right_rows[0], app);
    render_history(frame, right_rows[1], app);
}

fn risk_style(risk: RiskLevel) -> Style {
    match risk {
        RiskLevel::Safe => Style::default().fg(Color::Black).bg(Color::Green).add_modifier(Modifier::BOLD),
        RiskLevel::Caution => Style::default().fg(Color::Black).bg(Color::Yellow).add_modifier(Modifier::BOLD),
        RiskLevel::Dangerous => Style::default().fg(Color::White).bg(Color::Red).add_modifier(Modifier::BOLD),
        RiskLevel::Blocked => Style::default().fg(Color::White).bg(Color::Magenta).add_modifier(Modifier::BOLD),
    }
}

fn render_suggestion(frame: &mut Frame, area: Rect, app: &AppState) {
    let block = Block::default()
        .title(" Suggested Command & Safety ")
        .borders(Borders::ALL);

    let Some(ref analysis) = app.analysis else {
        let placeholder = Paragraph::new("No command analyzed yet. Try: \"find large files over 50MB\" or \"df -h\"")
            .style(Style::default().fg(Color::DarkGray))
            .wrap(Wrap { trim: true })
            .block(block);
        frame.render_widget(placeholder, area);
        return;
    };

    let mut lines = vec![
        Line::from(vec![
            Span::styled(format!(" {} ", analysis.verdict.risk.label()), risk_style(analysis.verdict.risk)),
            Span::raw("  "),
            Span::styled(
                analysis.primary.display_command(),
                Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            &analysis.explanation.overview,
            Style::default().fg(Color::Gray),
        )),
    ];

    if !analysis.alternatives.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("Press Tab to cycle {} alternative(s)", analysis.alternatives.len()),
            Style::default().fg(Color::Cyan),
        )));
    }

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }).block(block), area);
}

fn render_explanation(frame: &mut Frame, area: Rect, app: &AppState) {
    let block = Block::default()
        .title(" Command Breakdown & Safety Notes ")
        .borders(Borders::ALL);

    let Some(ref analysis) = app.analysis else {
        frame.render_widget(Paragraph::new("").block(block), area);
        return;
    };

    let mut lines: Vec<Line> = Vec::new();
    for part in &analysis.explanation.parts {
        lines.push(Line::from(vec![
            Span::styled(
                format!("{:<14}", part.token),
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::raw(&part.description),
        ]));
    }

    if !analysis.explanation.safety_notes.is_empty() {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            "Safety Evaluation:",
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        )));
        for note in &analysis.explanation.safety_notes {
            lines.push(Line::from(format!("  • {note}")));
        }
    }

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }).block(block), area);
}

fn render_output(frame: &mut Frame, area: Rect, app: &AppState) {
    let block = Block::default()
        .title(" Execution Output ")
        .borders(Borders::ALL);

    let Some(ref res) = app.last_execution else {
        let empty = Paragraph::new("No command executed yet. Every execution requires confirmation.")
            .style(Style::default().fg(Color::DarkGray))
            .wrap(Wrap { trim: true })
            .block(block);
        frame.render_widget(empty, area);
        return;
    };

    let status_badge = if res.timed_out {
        Span::styled(" TIMED OUT ", Style::default().fg(Color::White).bg(Color::Red))
    } else if res.is_success() {
        Span::styled(" EXIT 0 ", Style::default().fg(Color::Black).bg(Color::Green))
    } else {
        Span::styled(
            format!(" EXIT {:?} ", res.exit_code),
            Style::default().fg(Color::Black).bg(Color::Yellow),
        )
    };

    let mut lines = vec![Line::from(vec![
        status_badge,
        Span::raw(format!("  {}ms  |  {}", res.duration.as_millis(), res.command_display)),
    ])];
    lines.push(Line::from(""));

    if !res.stdout.is_empty() {
        for l in res.stdout.lines() {
            lines.push(Line::from(l.to_string()));
        }
        if res.stdout_truncated {
            lines.push(Line::from(Span::styled(
                "[stdout truncated at max_output_bytes]",
                Style::default().fg(Color::Yellow),
            )));
        }
    }

    if !res.stderr.is_empty() {
        lines.push(Line::from(Span::styled(
            "--- stderr ---",
            Style::default().fg(Color::Red),
        )));
        for l in res.stderr.lines() {
            lines.push(Line::from(Span::styled(
                l.to_string(),
                Style::default().fg(Color::Red),
            )));
        }
    }

    frame.render_widget(
        Paragraph::new(lines)
            .scroll((app.output_scroll, 0))
            .wrap(Wrap { trim: false })
            .block(block),
        area,
    );
}

fn render_history(frame: &mut Frame, area: Rect, app: &AppState) {
    let items: Vec<ListItem> = app
        .history
        .recent()
        .take(15)
        .map(|entry| {
            let status = if entry.timed_out {
                "TIMEOUT".to_string()
            } else {
                format!("rc={}", entry.exit_code.map_or("?".into(), |c| c.to_string()))
            };
            ListItem::new(Line::from(vec![
                Span::styled(format!("[{}] ", entry.risk.label()), Style::default().fg(Color::Cyan)),
                Span::raw(&entry.executed_command),
                Span::styled(format!(" ({status})"), Style::default().fg(Color::DarkGray)),
            ]))
        })
        .collect();

    let list = List::new(items).block(Block::default().title(" History ").borders(Borders::ALL));
    frame.render_widget(list, area);
}

fn render_footer(frame: &mut Frame, area: Rect, app: &AppState) {
    let lines = vec![
        Line::from(Span::styled(&app.status_message, Style::default().fg(Color::Yellow))),
        Line::from(Span::styled(
            "Enter: Analyze/Run  |  Ctrl+R / F5: Execute  |  Tab: Alt  |  Up/Down: History  |  PgUp/PgDn: Scroll  |  F1/?: Help  |  Ctrl+Q: Quit",
            Style::default().fg(Color::DarkGray),
        )),
    ];
    frame.render_widget(Paragraph::new(lines), area);
}

fn render_confirm_modal(frame: &mut Frame, app: &AppState) {
    let Some(ref analysis) = app.analysis else {
        return;
    };

    let area = centered_rect(70, 45, frame.area());
    frame.render_widget(Clear, area);

    let border_color = match analysis.verdict.risk {
        RiskLevel::Safe => Color::Green,
        RiskLevel::Caution => Color::Yellow,
        RiskLevel::Dangerous => Color::Red,
        RiskLevel::Blocked => Color::Magenta,
    };

    let lines = vec![
        Line::from(vec![
            Span::raw("Risk Classification: "),
            Span::styled(
                format!(" {} ", analysis.verdict.risk.label()),
                risk_style(analysis.verdict.risk),
            ),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("Executable: ", Style::default().fg(Color::Cyan)),
            Span::raw(&analysis.primary.executable),
        ]),
        Line::from(vec![
            Span::styled("Arguments:  ", Style::default().fg(Color::Cyan)),
            Span::raw(format!("{:?}", analysis.primary.args)),
        ]),
        Line::from(vec![
            Span::styled("Directory:  ", Style::default().fg(Color::Cyan)),
            Span::raw(app.config.working_dir.display().to_string()),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "Direct std::process::Command execution (no shell).",
            Style::default().fg(Color::Gray),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "Press [Y] or [Enter] to confirm execution, or [N] / [Esc] to cancel.",
            Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
        )),
    ];

    let modal = Paragraph::new(lines)
        .wrap(Wrap { trim: true })
        .block(
            Block::default()
                .title(" Confirm Command Execution ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(border_color)),
        );
    frame.render_widget(modal, area);
}

fn render_help_modal(frame: &mut Frame) {
    let area = centered_rect(72, 60, frame.area());
    frame.render_widget(Clear, area);

    let lines = vec![
        Line::from(Span::styled(
            "Tern — Safety-First Linux Command Companion",
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from("• Enter natural-language requests (e.g. \"find large files over 100MB\") or direct commands (e.g. \"df -hT\")."),
        Line::from("• Every command is classified as SAFE, CAUTION, DANGEROUS, or BLOCKED."),
        Line::from("• Shells (sh/bash), privilege escalation (sudo), and injection tokens (; | && $( )) are blocked."),
        Line::from("• Commands run directly via std::process::Command only after explicit confirmation."),
        Line::from(""),
        Line::from(Span::styled("Keybindings:", Style::default().add_modifier(Modifier::BOLD))),
        Line::from("  Enter         Analyze input, or open confirmation for analyzed command"),
        Line::from("  Ctrl+R / F5   Open execution confirmation modal"),
        Line::from("  Tab           Cycle through alternative command suggestions"),
        Line::from("  Up / Down     Navigate command history"),
        Line::from("  PgUp / PgDn   Scroll execution output"),
        Line::from("  Ctrl+L        Clear execution output"),
        Line::from("  F1 / ? / Esc  Toggle/close help or clear input"),
        Line::from("  Ctrl+Q / C    Quit Tern"),
    ];

    let modal = Paragraph::new(lines)
        .wrap(Wrap { trim: true })
        .block(
            Block::default()
                .title(" Tern Help (Press Esc or Enter to close) ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Cyan)),
        );
    frame.render_widget(modal, area);
}

fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1])[1]
}
