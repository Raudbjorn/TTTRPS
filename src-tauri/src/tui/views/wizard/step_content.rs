//! Step 7: Initial Content — Locations, NPCs, Plot Hooks (3-tab layout).

use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph, Tabs};

use super::WizardView;
use super::forms::{ContentTab, WizardFormState, hook_type_display};
use crate::tui::theme;

pub fn render(wizard: &WizardView, frame: &mut Frame, area: Rect) {
    let form = match &wizard.form {
        WizardFormState::InitialContent(f) => f,
        _ => return,
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2), // tabs
            Constraint::Fill(1),  // content
        ])
        .split(area);

    // Tab bar
    let tab_titles = vec!["Locations", "NPCs", "Plot Hooks"];
    let selected_tab = match form.active_tab {
        ContentTab::Locations => 0,
        ContentTab::Npcs => 1,
        ContentTab::PlotHooks => 2,
    };
    let tabs = Tabs::new(tab_titles)
        .select(selected_tab)
        .style(theme::muted_style())
        .highlight_style(Style::default().fg(theme::TITLE_COLOR).add_modifier(Modifier::BOLD))
        .divider(" │ ");

    frame.render_widget(tabs, chunks[0]);

    // Tab content
    match form.active_tab {
        ContentTab::Locations => render_locations(form, frame, chunks[1]),
        ContentTab::Npcs => render_npcs(form, frame, chunks[1]),
        ContentTab::PlotHooks => render_hooks(form, frame, chunks[1]),
    }
}

fn render_locations(
    form: &super::forms::ContentForm,
    frame: &mut Frame,
    area: Rect,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::BORDER_NORMAL));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines = Vec::new();

    if form.locations.is_empty() {
        lines.push(Line::from(Span::styled(
            " No locations. Press [a] to add.",
            theme::muted_style(),
        )));
    } else {
        for (i, loc) in form.locations.iter().enumerate() {
            let marker = if i == form.selected_item { "▶ " } else { "  " };
            let name = loc.name.lines().join("").trim().to_string();
            let name = if name.is_empty() { "(unnamed)".to_string() } else { name };
            let lt = loc.location_type.lines().join("").trim().to_string();
            let starting = if loc.is_starting { " ★" } else { "" };

            let display = format!(
                "{}{} [{}]{}",
                marker,
                name,
                if lt.is_empty() { "—".to_string() } else { lt },
                starting,
            );

            let style = if i == form.selected_item {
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
        Span::styled("[Space]", Style::default().fg(theme::SYSTEM_COLOR)),
        Span::raw(" toggle start  "),
        Span::styled("[j/k]", Style::default().fg(theme::TITLE_COLOR)),
        Span::raw(" nav"),
    ]));

    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, inner);
}

fn render_npcs(
    form: &super::forms::ContentForm,
    frame: &mut Frame,
    area: Rect,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::BORDER_NORMAL));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines = Vec::new();

    if form.npcs.is_empty() {
        lines.push(Line::from(Span::styled(
            " No NPCs. Press [a] to add.",
            theme::muted_style(),
        )));
    } else {
        for (i, npc) in form.npcs.iter().enumerate() {
            let marker = if i == form.selected_item { "▶ " } else { "  " };
            let name = npc.name.lines().join("").trim().to_string();
            let name = if name.is_empty() { "(unnamed)".to_string() } else { name };
            let role = npc.role.lines().join("").trim().to_string();

            let display = format!(
                "{}{} — {}",
                marker,
                name,
                if role.is_empty() { "—".to_string() } else { role },
            );

            let style = if i == form.selected_item {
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

fn render_hooks(
    form: &super::forms::ContentForm,
    frame: &mut Frame,
    area: Rect,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::BORDER_NORMAL));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines = Vec::new();

    if form.plot_hooks.is_empty() {
        lines.push(Line::from(Span::styled(
            " No plot hooks. Press [a] to add.",
            theme::muted_style(),
        )));
    } else {
        for (i, hook) in form.plot_hooks.iter().enumerate() {
            let marker = if i == form.selected_item { "▶ " } else { "  " };
            let title = hook.title.lines().join("").trim().to_string();
            let title = if title.is_empty() { "(untitled)".to_string() } else { title };
            let ht = hook.hook_type.value().map(hook_type_display).unwrap_or("—");

            let display = format!("{}{} [{}]", marker, title, ht);

            let style = if i == form.selected_item {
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
        Span::styled("[h/l]", Style::default().fg(theme::TITLE_COLOR)),
        Span::raw(" cycle type  "),
        Span::styled("[j/k]", Style::default().fg(theme::TITLE_COLOR)),
        Span::raw(" nav"),
    ]));

    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, inner);
}
