//! Campaign Dashboard view: list, select, and manage campaigns.

use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::tui::app::TuiApp;
use crate::tui::theme;

/// Campaign dashboard state, stored in TuiApp.
#[derive(Debug, Clone)]
pub struct CampaignState {
    pub selected_index: usize,
    pub campaigns: Vec<CampaignSummary>,
}

#[derive(Debug, Clone)]
pub struct CampaignSummary {
    pub id: String,
    pub name: String,
    pub system: String,
    pub session_count: usize,
}

impl Default for CampaignState {
    fn default() -> Self {
        Self {
            selected_index: 0,
            campaigns: Vec::new(),
        }
    }
}

pub fn render(app: &TuiApp, frame: &mut Frame, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Fill(1),  // campaign list
            Constraint::Length(1), // hints
        ])
        .split(area);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::BORDER_NORMAL))
        .title(" Campaigns ")
        .title_style(theme::title_style());

    let campaigns = app
        .campaign_state
        .as_ref()
        .map(|s| &s.campaigns[..])
        .unwrap_or(&[]);
    let selected = app
        .campaign_state
        .as_ref()
        .map(|s| s.selected_index)
        .unwrap_or(0);

    let mut lines = Vec::new();
    if campaigns.is_empty() {
        lines.push(Line::from(Span::styled(
            " No campaigns yet. Press [w] to create one with the wizard.",
            theme::muted_style(),
        )));
    } else {
        for (i, campaign) in campaigns.iter().enumerate() {
            let marker = if i == selected { ">" } else { " " };
            let style = if i == selected {
                Style::default()
                    .fg(theme::TITLE_COLOR)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            lines.push(Line::from(Span::styled(
                format!(
                    "{} {}  ({}, {} sessions)",
                    marker, campaign.name, campaign.system, campaign.session_count
                ),
                style,
            )));
        }
    }

    frame.render_widget(Paragraph::new(lines).block(block), chunks[0]);

    // Hints
    let hints = Line::from(vec![
        Span::styled(" [j/k]", Style::default().fg(theme::TITLE_COLOR)),
        Span::raw(" navigate  "),
        Span::styled("[Enter]", Style::default().fg(theme::TITLE_COLOR)),
        Span::raw(" select  "),
        Span::styled("[w]", Style::default().fg(theme::TITLE_COLOR)),
        Span::raw(" new wizard  "),
        Span::styled("[Esc]", Style::default().fg(theme::TITLE_COLOR)),
        Span::raw(" back"),
    ]);
    let hint_bar = Paragraph::new(hints).style(Style::default().bg(theme::STATUS_BAR_BG));
    frame.render_widget(hint_bar, chunks[1]);
}
