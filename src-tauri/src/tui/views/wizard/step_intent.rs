//! Step 2: Intent — Fantasy, themes, tone keywords, avoid.

use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph};

use super::WizardView;
use super::forms::WizardFormState;
use crate::tui::theme;

pub fn render(wizard: &WizardView, frame: &mut Frame, area: Rect) {
    let form = match &wizard.form {
        WizardFormState::Intent(f) => f,
        _ => return,
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // fantasy
            Constraint::Length(3), // themes
            Constraint::Length(3), // tone keywords
            Constraint::Length(3), // avoid
            Constraint::Fill(1),  // spacer
        ])
        .split(area);

    // Fantasy
    render_text_field("Fantasy", &form.fantasy, wizard.focused_field == 0, frame, chunks[0]);

    // Themes (tag list)
    render_list_field("Themes", &form.themes, &form.themes_input, wizard.focused_field == 1, frame, chunks[1]);

    // Tone Keywords (tag list)
    render_list_field("Tone", &form.tone_keywords, &form.tone_input, wizard.focused_field == 2, frame, chunks[2]);

    // Avoid (tag list)
    render_list_field("Avoid", &form.avoid, &form.avoid_input, wizard.focused_field == 3, frame, chunks[3]);
}

fn render_text_field(
    label: &str,
    textarea: &tui_textarea::TextArea<'static>,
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

    let mut ta = textarea.clone();
    ta.set_block(block);
    ta.set_cursor_line_style(Style::default());
    if focused {
        ta.set_cursor_style(Style::default().add_modifier(Modifier::REVERSED));
    } else {
        ta.set_cursor_style(Style::default());
    }

    frame.render_widget(&ta, area);
}

fn render_list_field(
    label: &str,
    items: &[String],
    _input: &tui_textarea::TextArea<'static>,
    focused: bool,
    frame: &mut Frame,
    area: Rect,
) {
    let border_color = if focused { theme::BORDER_FOCUSED } else { theme::BORDER_NORMAL };

    let tags = if items.is_empty() {
        "(none — press [a] to add)".to_string()
    } else {
        items.iter().map(|t| format!("[{}]", t)).collect::<Vec<_>>().join(" ")
    };

    let block = Block::default()
        .title(format!(" {} ", label))
        .title_style(if focused {
            Style::default().fg(theme::TITLE_COLOR)
        } else {
            theme::muted_style()
        })
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    let content = Paragraph::new(format!(" {}", tags))
        .block(block)
        .style(Style::default().fg(if focused { Color::White } else { Color::Gray }));

    frame.render_widget(content, area);
}
