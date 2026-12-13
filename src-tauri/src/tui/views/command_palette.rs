//! Command palette: fuzzy-searchable command overlay.
//!
//! Triggered by `:` in Normal mode. Renders a centered popup
//! with a search input and filtered command list.

use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Clear, Paragraph};

use crate::tui::app::View;
use crate::tui::theme;

/// A single command in the palette.
#[derive(Debug, Clone)]
pub struct PaletteCommand {
    /// Display label (e.g. "Chat")
    pub label: &'static str,
    /// Short description
    pub description: &'static str,
    /// Action to take
    pub action: PaletteAction,
}

/// Actions the command palette can trigger.
#[derive(Debug, Clone, Copy)]
pub enum PaletteAction {
    /// Switch to a view
    SwitchView(View),
    /// Quit the application
    Quit,
}

/// Command palette state.
#[derive(Debug, Clone)]
pub struct PaletteState {
    pub query: String,
    pub selected: usize,
    pub visible: bool,
}

impl Default for PaletteState {
    fn default() -> Self {
        Self {
            query: String::new(),
            selected: 0,
            visible: false,
        }
    }
}

impl PaletteState {
    pub fn open(&mut self) {
        self.query.clear();
        self.selected = 0;
        self.visible = true;
    }

    pub fn close(&mut self) {
        self.visible = false;
        self.query.clear();
    }

    pub fn push_char(&mut self, c: char) {
        self.query.push(c);
        self.selected = 0;
    }

    pub fn pop_char(&mut self) {
        self.query.pop();
        self.selected = 0;
    }
}

/// All available commands.
pub fn all_commands() -> Vec<PaletteCommand> {
    vec![
        PaletteCommand {
            label: "Chat",
            description: "Open chat with the DM assistant",
            action: PaletteAction::SwitchView(View::Chat),
        },
        PaletteCommand {
            label: "Wizard",
            description: "Campaign creation wizard",
            action: PaletteAction::SwitchView(View::Wizard),
        },
        PaletteCommand {
            label: "Library",
            description: "Browse indexed documents",
            action: PaletteAction::SwitchView(View::Library),
        },
        PaletteCommand {
            label: "Campaigns",
            description: "Campaign dashboard",
            action: PaletteAction::SwitchView(View::CampaignDashboard),
        },
        PaletteCommand {
            label: "Sessions",
            description: "Session manager",
            action: PaletteAction::SwitchView(View::SessionManager),
        },
        PaletteCommand {
            label: "NPCs",
            description: "NPC browser and manager",
            action: PaletteAction::SwitchView(View::NpcBrowser),
        },
        PaletteCommand {
            label: "Voice",
            description: "Voice provider manager",
            action: PaletteAction::SwitchView(View::VoiceManager),
        },
        PaletteCommand {
            label: "Settings",
            description: "Application settings",
            action: PaletteAction::SwitchView(View::Settings),
        },
        PaletteCommand {
            label: "Quit",
            description: "Exit Sidecar DM",
            action: PaletteAction::Quit,
        },
    ]
}

/// Filter commands by query (case-insensitive substring match).
pub fn filter_commands<'a>(
    commands: &'a [PaletteCommand],
    query: &str,
) -> Vec<&'a PaletteCommand> {
    if query.is_empty() {
        return commands.iter().collect();
    }
    let q = query.to_lowercase();
    commands
        .iter()
        .filter(|c| {
            c.label.to_lowercase().contains(&q)
                || c.description.to_lowercase().contains(&q)
        })
        .collect()
}

/// Render the command palette as a centered overlay.
pub fn render(state: &PaletteState, frame: &mut Frame, area: Rect) {
    if !state.visible {
        return;
    }

    // Calculate centered popup dimensions
    let popup_width = 50u16.min(area.width.saturating_sub(4));
    let popup_height = 14u16.min(area.height.saturating_sub(4));
    let popup_x = (area.width.saturating_sub(popup_width)) / 2 + area.x;
    let popup_y = (area.height.saturating_sub(popup_height)) / 3 + area.y;

    let popup_area = Rect::new(popup_x, popup_y, popup_width, popup_height);

    // Clear the area behind the popup
    frame.render_widget(Clear, popup_area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // search input
            Constraint::Fill(1),  // results
        ])
        .split(popup_area);

    // Search input
    let input_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::TITLE_COLOR))
        .title(" Command Palette ")
        .title_style(theme::title_style());
    let input_text = Paragraph::new(Line::from(vec![
        Span::styled(": ", Style::default().fg(theme::TITLE_COLOR)),
        Span::raw(&state.query),
        Span::styled("_", Style::default().fg(theme::TITLE_COLOR)),
    ]))
    .block(input_block);
    frame.render_widget(input_text, chunks[0]);

    // Results
    let all = all_commands();
    let filtered = filter_commands(&all, &state.query);

    let results_block = Block::default()
        .borders(Borders::LEFT | Borders::RIGHT | Borders::BOTTOM)
        .border_style(Style::default().fg(theme::TITLE_COLOR));

    let mut lines = Vec::new();
    if filtered.is_empty() {
        lines.push(Line::from(Span::styled(
            " No matching commands",
            theme::muted_style(),
        )));
    } else {
        for (i, cmd) in filtered.iter().enumerate() {
            let is_selected = i == state.selected;
            let label_style = if is_selected {
                Style::default()
                    .fg(theme::TITLE_COLOR)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            let desc_style = if is_selected {
                Style::default().fg(theme::TITLE_COLOR)
            } else {
                theme::muted_style()
            };
            let marker = if is_selected { ">" } else { " " };

            lines.push(Line::from(vec![
                Span::styled(format!("{} {:<12}", marker, cmd.label), label_style),
                Span::styled(format!(" {}", cmd.description), desc_style),
            ]));
        }
    }

    frame.render_widget(Paragraph::new(lines).block(results_block), chunks[1]);
}
