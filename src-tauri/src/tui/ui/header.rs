//! Header bar: title + view-specific info + LLM connection status + token count.

use ratatui::prelude::*;
use ratatui::widgets::Paragraph;

use crate::tui::app::{ConnectionStatus, TuiApp, View};
use crate::tui::theme;
use crate::tui::views::wizard::{step_display_name, step_number};

pub fn render(app: &TuiApp, frame: &mut Frame, area: Rect) {
    let (status_symbol, status_color) = match &app.llm_status {
        ConnectionStatus::Connected(name) => {
            (format!("● {}", name), theme::CONNECTED_COLOR)
        }
        ConnectionStatus::Disconnected => {
            ("○ Disconnected".to_string(), theme::DISCONNECTED_COLOR)
        }
    };

    let (tok_in, tok_out) = app.token_usage;
    let token_str = if tok_in > 0 || tok_out > 0 {
        format!("T:{}/{}", tok_in, tok_out)
    } else {
        String::new()
    };

    // View-specific title section
    let view_info = match app.active_view {
        View::Chat => String::new(),
        View::Wizard => {
            if let Some(wizard) = &app.wizard {
                if let Some(state) = &wizard.state {
                    let step = step_number(state.current_step);
                    let name = step_display_name(state.current_step);
                    format!("Campaign Wizard  Step {}/8: {}", step, name)
                } else {
                    "Campaign Wizard".to_string()
                }
            } else {
                "Campaign Wizard".to_string()
            }
        }
        view => view.display_name().to_string(),
    };

    let mut spans = vec![
        Span::styled(" Sidecar DM ", theme::title_style()),
    ];

    if !view_info.is_empty() {
        spans.push(Span::raw("  "));
        spans.push(Span::styled(
            view_info,
            Style::default().fg(theme::SYSTEM_COLOR),
        ));
    }

    spans.extend([
        Span::raw("  "),
        Span::styled(status_symbol, Style::default().fg(status_color)),
        Span::raw("  "),
        Span::styled(token_str, theme::muted_style()),
    ]);

    let line = Line::from(spans);

    let header = Paragraph::new(line)
        .style(Style::default().bg(theme::HEADER_BG).fg(theme::HEADER_FG));

    frame.render_widget(header, area);
}
