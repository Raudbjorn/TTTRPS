//! Step 1: Basics — Name, System, Description.

use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders};

use super::WizardView;
use super::forms::WizardFormState;
use crate::tui::theme;

pub fn render(wizard: &WizardView, frame: &mut Frame, area: Rect) {
    let form = match &wizard.form {
        WizardFormState::Basics(f) => f,
        _ => return,
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // name
            Constraint::Length(3), // system
            Constraint::Fill(1),  // description (multiline)
        ])
        .split(area);

    // Name field
    render_field("Name *", &form.name, wizard.focused_field == 0, frame, chunks[0]);

    // System field
    render_field("System *", &form.system, wizard.focused_field == 1, frame, chunks[1]);

    // Description field
    render_field("Description", &form.description, wizard.focused_field == 2, frame, chunks[2]);
}

fn render_field(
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
