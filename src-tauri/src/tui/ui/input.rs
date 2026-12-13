//! Input area: tui-textarea wrapper with mode-aware border styling.

use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders};

use crate::tui::app::{Mode, TuiApp};
use crate::tui::theme;

pub fn render(app: &TuiApp, frame: &mut Frame, area: Rect) {
    let (border_color, placeholder) = match app.mode {
        Mode::Normal => (theme::BORDER_NORMAL, " Press 'i' to type..."),
        Mode::Insert => (theme::BORDER_INSERT, " Ask the DM..."),
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color))
        .title_bottom(Line::from(placeholder).style(theme::muted_style()));

    // Render the textarea widget with its block
    let mut textarea = app.input.clone();
    textarea.set_block(block);
    textarea.set_cursor_line_style(Style::default());

    match app.mode {
        Mode::Insert => {
            textarea.set_cursor_style(Style::default().add_modifier(Modifier::REVERSED));
        }
        Mode::Normal => {
            textarea.set_cursor_style(Style::default());
        }
    }

    frame.render_widget(&textarea, area);
}
