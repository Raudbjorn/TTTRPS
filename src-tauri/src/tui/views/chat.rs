//! Chat view: message list + input area (extracted from ui/chat.rs + ui/input.rs).
//!
//! This is the content-area renderer for the Chat view. It combines the
//! chat message list and the input widget into a single vertical layout.

use ratatui::prelude::*;

use crate::tui::app::TuiApp;
use crate::tui::ui;

/// Render the chat view: messages + input area.
pub fn render(app: &TuiApp, frame: &mut Frame, area: Rect) {
    // Split: [Messages(Fill) | Input(3)]
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Fill(1), Constraint::Length(3)])
        .split(area);

    ui::chat::render(app, frame, chunks[0]);
    ui::input::render(app, frame, chunks[1]);
}
