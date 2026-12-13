//! Session Manager view: list and manage sessions for a campaign.

use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::tui::app::TuiApp;
use crate::tui::theme;

/// Session manager state, stored in TuiApp.
#[derive(Debug, Clone)]
pub struct SessionState {
    pub campaign_id: Option<String>,
    pub campaign_name: String,
    pub selected_index: usize,
    pub sessions: Vec<SessionSummaryItem>,
}

#[derive(Debug, Clone)]
pub struct SessionSummaryItem {
    pub id: String,
    pub session_number: i32,
    pub title: String,
    pub status: String,
    pub started_at: String,
}

impl Default for SessionState {
    fn default() -> Self {
        Self {
            campaign_id: None,
            campaign_name: String::new(),
            selected_index: 0,
            sessions: Vec::new(),
        }
    }
}

pub fn render(app: &TuiApp, frame: &mut Frame, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // campaign header
            Constraint::Fill(1),  // session list
            Constraint::Length(1), // hints
        ])
        .split(area);

    let state = app.session_state.as_ref();

    // Campaign header
    let campaign_name = state
        .map(|s| s.campaign_name.as_str())
        .unwrap_or("No campaign selected");
    let header_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::BORDER_NORMAL))
        .title(" Sessions ")
        .title_style(theme::title_style());
    let header_text = Paragraph::new(Line::from(vec![
        Span::styled(" Campaign: ", Style::default().fg(theme::SYSTEM_COLOR)),
        Span::raw(campaign_name),
    ]))
    .block(header_block);
    frame.render_widget(header_text, chunks[0]);

    // Session list
    let list_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::BORDER_NORMAL));

    let sessions = state.map(|s| &s.sessions[..]).unwrap_or(&[]);
    let selected = state.map(|s| s.selected_index).unwrap_or(0);

    let mut lines = Vec::new();
    if state.map(|s| s.campaign_id.is_none()).unwrap_or(true) {
        lines.push(Line::from(Span::styled(
            " Select a campaign first (press 4 for Campaign Dashboard).",
            theme::muted_style(),
        )));
    } else if sessions.is_empty() {
        lines.push(Line::from(Span::styled(
            " No sessions yet. Press [n] to start a new session.",
            theme::muted_style(),
        )));
    } else {
        for (i, session) in sessions.iter().enumerate() {
            let marker = if i == selected { ">" } else { " " };
            let style = if i == selected {
                Style::default()
                    .fg(theme::TITLE_COLOR)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };

            let status_color = match session.status.as_str() {
                "active" => theme::CONNECTED_COLOR,
                "planned" => theme::TITLE_COLOR,
                "completed" => Color::Gray,
                _ => Color::DarkGray,
            };

            lines.push(Line::from(vec![
                Span::styled(
                    format!("{} #{:<3}", marker, session.session_number),
                    style,
                ),
                Span::raw(" "),
                Span::styled(&session.title, style),
                Span::raw("  "),
                Span::styled(
                    format!("[{}]", session.status),
                    Style::default().fg(status_color),
                ),
            ]));
        }
    }

    frame.render_widget(Paragraph::new(lines).block(list_block), chunks[1]);

    // Hints
    let hints = Line::from(vec![
        Span::styled(" [j/k]", Style::default().fg(theme::TITLE_COLOR)),
        Span::raw(" navigate  "),
        Span::styled("[n]", Style::default().fg(theme::TITLE_COLOR)),
        Span::raw(" new session  "),
        Span::styled("[Enter]", Style::default().fg(theme::TITLE_COLOR)),
        Span::raw(" select  "),
        Span::styled("[Esc]", Style::default().fg(theme::TITLE_COLOR)),
        Span::raw(" back"),
    ]);
    let hint_bar = Paragraph::new(hints).style(Style::default().bg(theme::STATUS_BAR_BG));
    frame.render_widget(hint_bar, chunks[2]);
}
