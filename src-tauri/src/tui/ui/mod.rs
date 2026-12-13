//! UI rendering modules for the TUI layout.

pub mod chat;
pub mod header;
pub mod input;
pub mod rail;
pub mod status_bar;

use ratatui::prelude::*;

use super::app::TuiApp;
use super::views;

/// Minimum terminal width at which the rail is shown.
const RAIL_MIN_WIDTH: u16 = 80;
/// Rail column width in characters.
const RAIL_WIDTH: u16 = 4;

/// Root render function: draws the 5-panel layout.
pub fn render(app: &TuiApp, frame: &mut Frame) {
    let area = frame.area();
    let show_rail = area.width >= RAIL_MIN_WIDTH;

    // Horizontal split: [Rail | Content]
    let main_chunks = if show_rail {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(RAIL_WIDTH), Constraint::Fill(1)])
            .split(area)
    } else {
        // Single column — no rail
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Fill(1)])
            .split(area)
    };

    let content_area = if show_rail {
        rail::render(app, frame, main_chunks[0]);
        main_chunks[1]
    } else {
        main_chunks[0]
    };

    // Vertical split: [Header(2) | Content(Fill) | StatusBar(1)]
    let content_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Fill(1),
            Constraint::Length(1),
        ])
        .split(content_area);

    header::render(app, frame, content_chunks[0]);

    // View-specific content (includes its own input area for chat)
    views::render_content(app, frame, content_chunks[1]);

    status_bar::render(app, frame, content_chunks[2]);

    // Overlays (rendered last, on top of everything)
    views::command_palette::render(&app.command_palette, frame, area);
}
