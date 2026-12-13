//! Step 8: Review — Summary + map + timeline.

use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph};

use super::WizardView;
use super::forms::{arc_template_display, experience_display, narrative_style_display, pacing_display};
use crate::tui::theme;

pub fn render(wizard: &WizardView, frame: &mut Frame, area: Rect) {
    let state = match &wizard.state {
        Some(s) => s,
        None => return,
    };

    let draft = &state.campaign_draft;

    // Split into left (summary) and right (map + timeline)
    let h_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(area);

    // Left: Summary
    render_summary(draft, frame, h_chunks[0]);

    // Right: Map + Timeline
    let v_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
        .split(h_chunks[1]);

    render_map(draft, frame, v_chunks[0]);
    render_timeline(draft, frame, v_chunks[1]);
}

fn render_summary(
    draft: &crate::core::campaign::wizard::PartialCampaign,
    frame: &mut Frame,
    area: Rect,
) {
    let block = Block::default()
        .title(" Campaign Summary ")
        .title_style(theme::title_style())
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::BORDER_NORMAL));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines = Vec::new();

    // Name
    let name = draft.name.as_deref().unwrap_or("(unnamed)");
    lines.push(Line::from(vec![
        Span::styled(" Name: ", Style::default().fg(theme::MUTED)),
        Span::styled(name, Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
    ]));

    // System
    let system = draft.system.as_deref().unwrap_or("—");
    lines.push(Line::from(vec![
        Span::styled(" System: ", Style::default().fg(theme::MUTED)),
        Span::raw(system),
    ]));

    // Players
    let players = draft.player_count.map(|n| n.to_string()).unwrap_or("—".to_string());
    let exp = draft.experience_level.as_ref().map(experience_display).unwrap_or("—");
    lines.push(Line::from(vec![
        Span::styled(" Players: ", Style::default().fg(theme::MUTED)),
        Span::raw(format!("{} ({})", players, exp)),
    ]));

    // Scope
    if let Some(scope) = &draft.session_scope {
        let sessions = scope.session_count.map(|n| n.to_string()).unwrap_or("?".to_string());
        let hours = scope.session_duration_hours.map(|n| format!("{:.1}h", n)).unwrap_or("?".to_string());
        let pacing = scope.pacing.as_ref().map(pacing_display).unwrap_or("—");
        lines.push(Line::from(vec![
            Span::styled(" Sessions: ", Style::default().fg(theme::MUTED)),
            Span::raw(format!("{} × {}", sessions, hours)),
        ]));
        lines.push(Line::from(vec![
            Span::styled(" Pacing: ", Style::default().fg(theme::MUTED)),
            Span::raw(pacing.to_string()),
        ]));
    }

    // Arc
    if let Some(arc) = &draft.arc_structure {
        if let Some(tmpl) = &arc.template {
            lines.push(Line::from(vec![
                Span::styled(" Arc: ", Style::default().fg(theme::MUTED)),
                Span::raw(arc_template_display(tmpl).to_string()),
            ]));
        }
        if let Some(ns) = &arc.narrative_style {
            lines.push(Line::from(vec![
                Span::styled(" Style: ", Style::default().fg(theme::MUTED)),
                Span::raw(narrative_style_display(ns).to_string()),
            ]));
        }
    }

    // Content counts
    if let Some(content) = &draft.initial_content {
        lines.push(Line::default());
        lines.push(Line::from(vec![
            Span::styled(" Locations: ", Style::default().fg(theme::MUTED)),
            Span::raw(content.locations.len().to_string()),
        ]));
        lines.push(Line::from(vec![
            Span::styled(" NPCs: ", Style::default().fg(theme::MUTED)),
            Span::raw(content.npcs.len().to_string()),
        ]));
        lines.push(Line::from(vec![
            Span::styled(" Plot Hooks: ", Style::default().fg(theme::MUTED)),
            Span::raw(content.plot_hooks.len().to_string()),
        ]));
    }

    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, inner);
}

/// Render an ASCII map of locations.
fn render_map(
    draft: &crate::core::campaign::wizard::PartialCampaign,
    frame: &mut Frame,
    area: Rect,
) {
    let block = Block::default()
        .title(" Map ")
        .title_style(theme::title_style())
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::BORDER_NORMAL));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let locations = draft
        .initial_content
        .as_ref()
        .map(|c| &c.locations)
        .cloned()
        .unwrap_or_default();

    if locations.is_empty() {
        let empty = Paragraph::new(" No locations defined")
            .style(theme::muted_style());
        frame.render_widget(empty, inner);
        return;
    }

    let mut lines = Vec::new();

    for (i, loc) in locations.iter().enumerate() {
        let name = &loc.name;
        let truncated = if name.len() > 12 {
            format!("{}…", &name[..11])
        } else {
            name.clone()
        };

        if loc.is_starting_location {
            // Double-border box for starting location
            lines.push(Line::from(vec![
                Span::raw("  "),
                Span::styled(
                    format!("╔{}╗", "═".repeat(truncated.len() + 2)),
                    Style::default().fg(theme::CONNECTED_COLOR),
                ),
            ]));
            lines.push(Line::from(vec![
                Span::raw("  "),
                Span::styled(
                    format!("║ {} ║ ← start", truncated),
                    Style::default().fg(theme::CONNECTED_COLOR),
                ),
            ]));
            lines.push(Line::from(vec![
                Span::raw("  "),
                Span::styled(
                    format!("╚{}╝", "═".repeat(truncated.len() + 2)),
                    Style::default().fg(theme::CONNECTED_COLOR),
                ),
            ]));
        } else {
            // Single-border box
            lines.push(Line::from(vec![
                Span::raw("  "),
                Span::styled(
                    format!("┌{}┐", "─".repeat(truncated.len() + 2)),
                    Style::default().fg(theme::MUTED),
                ),
            ]));
            lines.push(Line::from(vec![
                Span::raw("  "),
                Span::styled(
                    format!("│ {} │", truncated),
                    Style::default().fg(Color::White),
                ),
            ]));
            lines.push(Line::from(vec![
                Span::raw("  "),
                Span::styled(
                    format!("└{}┘", "─".repeat(truncated.len() + 2)),
                    Style::default().fg(theme::MUTED),
                ),
            ]));
        }

        // Connection line between consecutive locations
        if i < locations.len() - 1 {
            lines.push(Line::from(Span::styled("    │", Style::default().fg(theme::MUTED))));
        }
    }

    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, inner);
}

/// Render a horizontal timeline of arc phases.
fn render_timeline(
    draft: &crate::core::campaign::wizard::PartialCampaign,
    frame: &mut Frame,
    area: Rect,
) {
    let block = Block::default()
        .title(" Timeline ")
        .title_style(theme::title_style())
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::BORDER_NORMAL));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let phases = draft
        .arc_structure
        .as_ref()
        .map(|a| &a.phases)
        .cloned()
        .unwrap_or_default();

    if phases.is_empty() {
        let empty = Paragraph::new(" No phases defined")
            .style(theme::muted_style());
        frame.render_widget(empty, inner);
        return;
    }

    let total_sessions: u32 = phases
        .iter()
        .map(|p| p.estimated_sessions.unwrap_or(1))
        .sum();

    if total_sessions == 0 || inner.width < 4 {
        return;
    }

    let avail_width = inner.width as u32;
    let colors = [
        Color::Blue,
        Color::Green,
        Color::Yellow,
        Color::Magenta,
        Color::Cyan,
        Color::Red,
    ];

    let mut spans = Vec::new();
    for (i, phase) in phases.iter().enumerate() {
        let sessions = phase.estimated_sessions.unwrap_or(1);
        let width = ((sessions as f64 / total_sessions as f64) * avail_width as f64).max(1.0) as usize;
        let label = format!(" {} ({}) ", phase.name, sessions);
        let truncated = if label.len() > width {
            format!("{:.width$}", label, width = width)
        } else {
            format!("{:^width$}", label, width = width)
        };

        let bg = colors[i % colors.len()];
        spans.push(Span::styled(
            truncated,
            Style::default().fg(Color::Black).bg(bg),
        ));
    }

    let line = Line::from(spans);
    let timeline = Paragraph::new(vec![Line::default(), line]);
    frame.render_widget(timeline, inner);
}
