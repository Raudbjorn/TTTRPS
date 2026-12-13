//! Left navigation rail widget.

use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::tui::app::{TuiApp, NAV_VIEWS};
use crate::tui::theme;

pub fn render(app: &TuiApp, frame: &mut Frame, area: Rect) {
    let block = Block::default()
        .borders(Borders::RIGHT)
        .border_style(Style::default().fg(theme::BORDER_NORMAL))
        .style(Style::default().bg(theme::RAIL_BG));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let active_index = NAV_VIEWS
        .iter()
        .position(|v| *v == app.active_view)
        .unwrap_or(0);

    // Render nav items vertically
    for (i, view) in NAV_VIEWS.iter().enumerate() {
        let y = inner.y + i as u16;
        if y >= inner.y + inner.height {
            break;
        }
        let style = if i == active_index {
            Style::default()
                .fg(theme::RAIL_ACTIVE_FG)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme::RAIL_FG)
        };
        let label = Paragraph::new(view.rail_label()).style(style);
        let item_area = Rect::new(inner.x, y, inner.width, 1);
        frame.render_widget(label, item_area);
    }
}
