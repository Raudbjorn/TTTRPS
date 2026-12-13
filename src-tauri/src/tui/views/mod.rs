//! View dispatch: routes rendering to the active view.

pub mod campaign;
pub mod chat;
pub mod command_palette;
pub mod library;
pub mod npc_browser;
pub mod placeholder;
pub mod session;
pub mod settings;
pub mod wizard;

use ratatui::prelude::*;

use crate::tui::app::TuiApp;

/// Render the content area based on the active view.
///
/// Called from `ui::render` for the main content region
/// (everything except header, input, and status bar rows).
pub fn render_content(app: &TuiApp, frame: &mut Frame, area: Rect) {
    match app.active_view {
        super::app::View::Chat => chat::render(app, frame, area),
        super::app::View::Wizard => wizard::render(app, frame, area),
        super::app::View::Settings => settings::render(app, frame, area),
        super::app::View::Library => library::render(app, frame, area),
        super::app::View::CampaignDashboard => campaign::render(app, frame, area),
        super::app::View::SessionManager => session::render(app, frame, area),
        super::app::View::NpcBrowser => npc_browser::render(app, frame, area),
        view => placeholder::render(view, frame, area),
    }
}
