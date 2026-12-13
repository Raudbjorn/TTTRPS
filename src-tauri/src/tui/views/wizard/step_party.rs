//! Step 5: Party Composition — Character list editor.

use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph};

use super::WizardView;
use super::forms::{WizardFormState, party_role_display};
use crate::tui::theme;

pub fn render(wizard: &WizardView, frame: &mut Frame, area: Rect) {
    let form = match &wizard.form {
        WizardFormState::PartyComposition(f) => f,
        _ => return,
    };

    let block = Block::default()
        .title(" Party Composition ")
        .title_style(theme::title_style())
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::BORDER_NORMAL));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines = Vec::new();

    if form.characters.is_empty() {
        lines.push(Line::from(Span::styled(
            " No characters. Press [a] to add.",
            theme::muted_style(),
        )));
    } else {
        for (i, ch) in form.characters.iter().enumerate() {
            let marker = if i == form.selected_char { "▶ " } else { "  " };
            let name = ch.name.lines().join("").trim().to_string();
            let name = if name.is_empty() { "(unnamed)".to_string() } else { name };
            let class = ch.class.lines().join("").trim().to_string();
            let level = ch.level.lines().join("").trim().to_string();
            let role = ch.role.value().map(party_role_display).unwrap_or("—");

            let display = format!(
                "{}{} — {} Lv{} ({})",
                marker,
                name,
                if class.is_empty() { "?".to_string() } else { class },
                if level.is_empty() { "?".to_string() } else { level },
                role,
            );

            let style = if i == form.selected_char {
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
        Span::raw(" navigate  "),
        Span::styled("[h/l]", Style::default().fg(theme::TITLE_COLOR)),
        Span::raw(" cycle role"),
    ]));

    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, inner);
}
