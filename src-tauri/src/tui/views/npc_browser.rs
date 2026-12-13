//! NPC Browser view: list, search, and inspect NPCs.

use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};

use crate::database::NpcRecord;
use crate::tui::app::TuiApp;
use crate::tui::theme;

/// NPC browser state, stored in TuiApp.
#[derive(Debug, Clone)]
pub struct NpcBrowserState {
    pub campaign_id: Option<String>,
    pub selected_index: usize,
    pub npcs: Vec<NpcListItem>,
    pub show_detail: bool,
    pub detail_scroll: usize,
}

#[derive(Debug, Clone)]
pub struct NpcListItem {
    pub id: String,
    pub name: String,
    pub role: String,
    pub campaign_id: Option<String>,
    /// Full record for detail display.
    pub record: Option<NpcRecord>,
}

impl Default for NpcBrowserState {
    fn default() -> Self {
        Self {
            campaign_id: None,
            selected_index: 0,
            npcs: Vec::new(),
            show_detail: false,
            detail_scroll: 0,
        }
    }
}

pub fn render(app: &TuiApp, frame: &mut Frame, area: Rect) {
    let state = app.npc_browser_state.as_ref();
    let show_detail = state.map(|s| s.show_detail).unwrap_or(false);

    if show_detail {
        render_detail(app, frame, area);
    } else {
        render_list(app, frame, area);
    }
}

fn render_list(app: &TuiApp, frame: &mut Frame, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Fill(1),  // npc list
            Constraint::Length(1), // hints
        ])
        .split(area);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::BORDER_NORMAL))
        .title(" NPCs ")
        .title_style(theme::title_style());

    let state = app.npc_browser_state.as_ref();
    let npcs = state.map(|s| &s.npcs[..]).unwrap_or(&[]);
    let selected = state.map(|s| s.selected_index).unwrap_or(0);

    let mut lines = Vec::new();
    if npcs.is_empty() {
        lines.push(Line::from(Span::styled(
            " No NPCs found. Generate NPCs from the Chat view.",
            theme::muted_style(),
        )));
    } else {
        for (i, npc) in npcs.iter().enumerate() {
            let marker = if i == selected { ">" } else { " " };
            let style = if i == selected {
                Style::default()
                    .fg(theme::TITLE_COLOR)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };

            let role_color = match npc.role.as_str() {
                "Ally" | "Mentor" => theme::CONNECTED_COLOR,
                "Enemy" | "Boss" | "Rival" => Color::Red,
                "Merchant" | "QuestGiver" => theme::TITLE_COLOR,
                _ => Color::Gray,
            };

            lines.push(Line::from(vec![
                Span::styled(format!("{} {:<24}", marker, npc.name), style),
                Span::styled(
                    format!(" [{}]", npc.role),
                    Style::default().fg(role_color),
                ),
            ]));
        }
    }

    frame.render_widget(Paragraph::new(lines).block(block), chunks[0]);

    // Hints
    let hints = Line::from(vec![
        Span::styled(" [j/k]", Style::default().fg(theme::TITLE_COLOR)),
        Span::raw(" navigate  "),
        Span::styled("[Enter]", Style::default().fg(theme::TITLE_COLOR)),
        Span::raw(" detail  "),
        Span::styled("[Esc]", Style::default().fg(theme::TITLE_COLOR)),
        Span::raw(" back"),
    ]);
    let hint_bar = Paragraph::new(hints).style(Style::default().bg(theme::STATUS_BAR_BG));
    frame.render_widget(hint_bar, chunks[1]);
}

fn render_detail(app: &TuiApp, frame: &mut Frame, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Fill(1),  // detail
            Constraint::Length(1), // hints
        ])
        .split(area);

    let state = app.npc_browser_state.as_ref();
    let npc_item = state.and_then(|s| s.npcs.get(s.selected_index));
    let scroll_offset = state.map(|s| s.detail_scroll).unwrap_or(0);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::BORDER_NORMAL))
        .title(" NPC Detail ")
        .title_style(theme::title_style());

    let lines = if let Some(npc_item) = npc_item {
        build_detail_lines(npc_item)
    } else {
        vec![Line::from(Span::styled(
            " No NPC selected.",
            theme::muted_style(),
        ))]
    };

    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .wrap(Wrap { trim: false })
            .scroll((scroll_offset as u16, 0)),
        chunks[0],
    );

    // Hints
    let hints = Line::from(vec![
        Span::styled(" [j/k]", Style::default().fg(theme::TITLE_COLOR)),
        Span::raw(" scroll  "),
        Span::styled("[Esc]", Style::default().fg(theme::TITLE_COLOR)),
        Span::raw(" back to list"),
    ]);
    let hint_bar = Paragraph::new(hints).style(Style::default().bg(theme::STATUS_BAR_BG));
    frame.render_widget(hint_bar, chunks[1]);
}

/// Build the full detail lines for an NPC.
fn build_detail_lines(npc_item: &NpcListItem) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let section_style = Style::default()
        .fg(theme::TITLE_COLOR)
        .add_modifier(Modifier::BOLD);
    let label_style = Style::default().fg(theme::SYSTEM_COLOR);

    // Header
    lines.push(Line::from(vec![
        Span::styled(" Name: ", label_style),
        Span::raw(npc_item.name.clone()),
    ]));
    lines.push(Line::from(vec![
        Span::styled(" Role: ", label_style),
        Span::raw(npc_item.role.clone()),
    ]));
    if let Some(cid) = &npc_item.campaign_id {
        lines.push(Line::from(vec![
            Span::styled(" Campaign: ", label_style),
            Span::raw(cid.clone()),
        ]));
    }

    let record = match &npc_item.record {
        Some(r) => r,
        None => {
            lines.push(Line::default());
            lines.push(Line::from(Span::styled(
                " No detailed record available.",
                theme::muted_style(),
            )));
            return lines;
        }
    };

    // Personality section
    lines.push(Line::default());
    lines.push(Line::from(Span::styled(" Personality", section_style)));
    lines.push(Line::from(Span::styled(
        " ───────────",
        Style::default().fg(theme::BORDER_NORMAL),
    )));
    match serde_json::from_str::<serde_json::Value>(&record.personality_json) {
        Ok(serde_json::Value::Object(map)) => {
            for (key, val) in &map {
                let display_val = match val {
                    serde_json::Value::String(s) => s.clone(),
                    other => other.to_string(),
                };
                lines.push(Line::from(vec![
                    Span::styled(format!("   {}: ", key), label_style),
                    Span::raw(display_val),
                ]));
            }
        }
        Ok(other) => {
            lines.push(Line::from(Span::raw(format!("   {}", other))));
        }
        Err(_) => {
            // Fallback: show raw JSON
            lines.push(Line::from(Span::styled(
                format!("   {}", record.personality_json),
                theme::muted_style(),
            )));
        }
    }

    // Quest Hooks section
    let hooks = record.quest_hooks_vec();
    if !hooks.is_empty() {
        lines.push(Line::default());
        lines.push(Line::from(Span::styled(" Quest Hooks", section_style)));
        lines.push(Line::from(Span::styled(
            " ───────────",
            Style::default().fg(theme::BORDER_NORMAL),
        )));
        for hook in &hooks {
            lines.push(Line::from(Span::raw(format!("   • {}", hook))));
        }
    }

    // Stats section
    if let Some(stats_json) = &record.stats_json {
        lines.push(Line::default());
        lines.push(Line::from(Span::styled(" Stats", section_style)));
        lines.push(Line::from(Span::styled(
            " ──────",
            Style::default().fg(theme::BORDER_NORMAL),
        )));
        match serde_json::from_str::<serde_json::Value>(stats_json) {
            Ok(serde_json::Value::Object(map)) => {
                for (key, val) in &map {
                    let display_val = match val {
                        serde_json::Value::String(s) => s.clone(),
                        other => other.to_string(),
                    };
                    lines.push(Line::from(vec![
                        Span::styled(format!("   {}: ", key), label_style),
                        Span::raw(display_val),
                    ]));
                }
            }
            Ok(other) => {
                lines.push(Line::from(Span::raw(format!("   {}", other))));
            }
            Err(_) => {
                lines.push(Line::from(Span::styled(
                    format!("   {}", stats_json),
                    theme::muted_style(),
                )));
            }
        }
    }

    // Notes section
    if let Some(notes) = &record.notes {
        if !notes.trim().is_empty() {
            lines.push(Line::default());
            lines.push(Line::from(Span::styled(" Notes", section_style)));
            lines.push(Line::from(Span::styled(
                " ──────",
                Style::default().fg(theme::BORDER_NORMAL),
            )));
            for note_line in notes.lines() {
                lines.push(Line::from(Span::raw(format!("   {}", note_line))));
            }
        }
    }

    // Metadata section
    lines.push(Line::default());
    lines.push(Line::from(Span::styled(" Metadata", section_style)));
    lines.push(Line::from(Span::styled(
        " ─────────",
        Style::default().fg(theme::BORDER_NORMAL),
    )));
    lines.push(Line::from(vec![
        Span::styled("   ID: ", label_style),
        Span::styled(record.id.clone(), theme::muted_style()),
    ]));
    if let Some(loc) = &record.location_id {
        lines.push(Line::from(vec![
            Span::styled("   Location: ", label_style),
            Span::raw(loc.clone()),
        ]));
    }
    if let Some(voice) = &record.voice_profile_id {
        lines.push(Line::from(vec![
            Span::styled("   Voice Profile: ", label_style),
            Span::raw(voice.clone()),
        ]));
    }
    if let Some(pid) = &record.personality_id {
        lines.push(Line::from(vec![
            Span::styled("   Personality ID: ", label_style),
            Span::raw(pid.clone()),
        ]));
    }
    lines.push(Line::from(vec![
        Span::styled("   Created: ", label_style),
        Span::raw(record.created_at.clone()),
    ]));

    lines
}
