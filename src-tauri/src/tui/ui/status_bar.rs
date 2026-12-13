//! Status bar: mode badge + view-specific info + tokens + cost + provider.
//! Also renders the most recent notification if present.

use ratatui::prelude::*;
use ratatui::widgets::Paragraph;

use crate::tui::app::{ConnectionStatus, Mode, NotifyLevel, TuiApp, View};
use crate::tui::theme;
use crate::tui::views::wizard::step_display_name;

pub fn render(app: &TuiApp, frame: &mut Frame, area: Rect) {
    // If there's an active notification, render it instead of the normal bar
    if let Some(notification) = app.notifications.last() {
        let fg = match notification.level {
            NotifyLevel::Info => theme::CONNECTED_COLOR,
            NotifyLevel::Warn => theme::SYSTEM_COLOR,
            NotifyLevel::Error => theme::ERROR_COLOR,
        };
        let bar = Paragraph::new(Line::from(Span::styled(
            format!(" {} ", notification.message),
            Style::default().fg(fg).bg(theme::STATUS_BAR_BG),
        )));
        frame.render_widget(bar, area);
        return;
    }

    let (badge, badge_style) = match app.mode {
        Mode::Normal => (
            " Normal ",
            Style::default()
                .fg(theme::NORMAL_BADGE_FG)
                .bg(theme::NORMAL_BADGE_BG),
        ),
        Mode::Insert => (
            " Insert ",
            Style::default()
                .fg(theme::INSERT_BADGE_FG)
                .bg(theme::INSERT_BADGE_BG),
        ),
    };

    let (tok_in, tok_out) = app.token_usage;
    let token_str = format!("{}/{} tokens", tok_in, tok_out);

    let cost_str = format!("${:.4}", app.estimated_cost);

    let provider_str = match &app.llm_status {
        ConnectionStatus::Connected(name) => name.clone(),
        ConnectionStatus::Disconnected => "No LLM".to_string(),
    };

    let mut spans = vec![Span::styled(badge, badge_style), Span::raw("  ")];

    // View-specific status info
    match app.active_view {
        View::Chat => {
            spans.extend([
                Span::styled(token_str, theme::muted_style()),
                Span::raw("  "),
                Span::styled(cost_str, theme::muted_style()),
                Span::raw("  "),
                Span::styled(provider_str, theme::muted_style()),
            ]);
        }
        View::Wizard => {
            if let Some(wizard) = &app.wizard {
                if let Some(state) = &wizard.state {
                    let step_name = step_display_name(state.current_step);
                    spans.push(Span::styled(
                        format!("Step: {}", step_name),
                        Style::default().fg(Color::White),
                    ));
                    if state.can_skip_current() {
                        spans.push(Span::raw("  "));
                        spans.push(Span::styled(
                            "< Skippable >",
                            Style::default().fg(theme::SYSTEM_COLOR),
                        ));
                    }
                } else {
                    spans.push(Span::styled("No active wizard", theme::muted_style()));
                }
            }
        }
        view => {
            spans.push(Span::styled(
                view.display_name(),
                Style::default().fg(Color::White),
            ));
            spans.push(Span::raw("  "));
            spans.push(Span::styled(provider_str, theme::muted_style()));
        }
    }

    let line = Line::from(spans);

    let bar = Paragraph::new(line)
        .style(Style::default().bg(theme::STATUS_BAR_BG).fg(theme::STATUS_BAR_FG));

    frame.render_widget(bar, area);
}
