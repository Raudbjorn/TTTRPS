//! Step 6: Arc Structure — Template, phases, narrative style.

use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph};

use super::WizardView;
use super::forms::{WizardFormState, arc_template_display, narrative_style_display};
use crate::tui::theme;

pub fn render(wizard: &WizardView, frame: &mut Frame, area: Rect) {
    let form = match &wizard.form {
        WizardFormState::ArcStructure(f) => f,
        _ => return,
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // template cycle
            Constraint::Length(3), // narrative style cycle
            Constraint::Fill(1),  // phases list
        ])
        .split(area);

    // Template
    let tmpl = form.template.value().map(arc_template_display).unwrap_or("—");
    render_cycle_field("Arc Template", tmpl, wizard.focused_field == 0, frame, chunks[0]);

    // Narrative style
    let style_str = form.narrative_style.value().map(narrative_style_display).unwrap_or("—");
    render_cycle_field("Narrative Style", style_str, wizard.focused_field == 1, frame, chunks[1]);

    // Phases list
    let block = Block::default()
        .title(" Phases ")
        .title_style(if wizard.focused_field == 2 {
            Style::default().fg(theme::TITLE_COLOR)
        } else {
            theme::muted_style()
        })
        .borders(Borders::ALL)
        .border_style(Style::default().fg(
            if wizard.focused_field == 2 { theme::BORDER_FOCUSED } else { theme::BORDER_NORMAL }
        ));

    let inner = block.inner(chunks[2]);
    frame.render_widget(block, chunks[2]);

    let mut lines = Vec::new();

    if form.phases.is_empty() {
        lines.push(Line::from(Span::styled(
            " No phases. Press [a] to add.",
            theme::muted_style(),
        )));
    } else {
        for (i, phase) in form.phases.iter().enumerate() {
            let marker = if i == form.selected_phase { "▶ " } else { "  " };
            let name = phase.name.lines().join("").trim().to_string();
            let name = if name.is_empty() { "(unnamed)".to_string() } else { name };
            let sessions = phase.estimated_sessions.lines().join("").trim().to_string();
            let sessions = if sessions.is_empty() { "?".to_string() } else { sessions };

            let display = format!("{}{} ({} sessions)", marker, name, sessions);
            let style = if i == form.selected_phase {
                Style::default().fg(theme::TITLE_COLOR).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };

            lines.push(Line::from(Span::styled(display, style)));
        }
    }

    lines.push(Line::default());
    lines.push(Line::from(vec![
        Span::styled(" [a]", Style::default().fg(theme::TITLE_COLOR)),
        Span::raw(" add  "),
        Span::styled("[d]", Style::default().fg(theme::ERROR_COLOR)),
        Span::raw(" delete  "),
        Span::styled("[j/k]", Style::default().fg(theme::TITLE_COLOR)),
        Span::raw(" navigate"),
    ]));

    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, inner);
}

fn render_cycle_field(
    label: &str,
    value: &str,
    focused: bool,
    frame: &mut Frame,
    area: Rect,
) {
    let border_color = if focused { theme::BORDER_FOCUSED } else { theme::BORDER_NORMAL };
    let block = Block::default()
        .title(format!(" {} ", label))
        .title_style(if focused {
            Style::default().fg(theme::TITLE_COLOR)
        } else {
            theme::muted_style()
        })
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    let display = format!(" ◀ {} ▶", value);
    let style = if focused {
        Style::default().fg(theme::TITLE_COLOR)
    } else {
        Style::default().fg(Color::White)
    };

    let content = Paragraph::new(display).block(block).style(style);
    frame.render_widget(content, area);
}
