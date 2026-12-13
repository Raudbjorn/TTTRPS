//! Placeholder view for not-yet-implemented views.
//!
//! Renders a centered title and "Coming soon" message. Replaced
//! one-by-one as each view is implemented.

use ratatui::prelude::*;
use ratatui::widgets::Paragraph;

use crate::tui::app::View;
use crate::tui::theme;

pub fn render(view: View, frame: &mut Frame, area: Rect) {
    let name = view.display_name();
    let text = vec![
        Line::from(Span::styled(
            format!(" {} ", name),
            theme::title_style(),
        )),
        Line::default(),
        Line::from(Span::styled(
            " Not yet implemented. Press Esc or 1 to return to Chat.",
            theme::muted_style(),
        )),
    ];
    let paragraph = Paragraph::new(text);
    frame.render_widget(paragraph, area);
}
