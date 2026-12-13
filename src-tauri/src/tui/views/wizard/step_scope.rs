//! Step 3: Scope — Session count, duration, pacing, campaign length.

use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph};

use super::WizardView;
use super::forms::{WizardFormState, pacing_display};
use crate::tui::theme;

pub fn render(wizard: &WizardView, frame: &mut Frame, area: Rect) {
    let form = match &wizard.form {
        WizardFormState::Scope(f) => f,
        _ => return,
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // session count
            Constraint::Length(3), // duration hours
            Constraint::Length(3), // pacing (cycle)
            Constraint::Length(3), // duration months
            Constraint::Fill(1),  // spacer
        ])
        .split(area);

    // Session count
    render_text_field("Sessions", &form.session_count, wizard.focused_field == 0, frame, chunks[0]);

    // Duration hours
    render_text_field("Duration (hrs)", &form.duration_hours, wizard.focused_field == 1, frame, chunks[1]);

    // Pacing (cycle field)
    let pacing_str = form.pacing.value().map(pacing_display).unwrap_or("—");
    render_cycle_field("Pacing", pacing_str, wizard.focused_field == 2, frame, chunks[2]);

    // Duration months
    render_text_field("Length (months)", &form.duration_months, wizard.focused_field == 3, frame, chunks[3]);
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
