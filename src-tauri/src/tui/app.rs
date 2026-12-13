//! TUI application state and main event loop.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use color_eyre::Result;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use futures::StreamExt;
use tokio::sync::{mpsc, RwLock as AsyncRwLock};
use tui_textarea::TextArea;

use crate::core::engine::QueryPipeline;
use crate::core::llm::{
    ChatChunk, ChatMessage, ChatRequest, LLMRouter, MessageRole,
};
use crate::core::search::EmbeddedSearch;
use crate::database::{ChatMessageRecord, ChatOps, Database};
use crate::tui::config::TuiConfig;
use crate::tui::terminal::Tui;
use crate::tui::ui;
use crate::database::{CampaignOps, NpcOps, SessionOps};
use crate::tui::views::campaign::CampaignState;
use crate::tui::views::command_palette::{PaletteAction, PaletteState};
use crate::tui::views::library::LibraryState;
use crate::tui::views::npc_browser::NpcBrowserState;
use crate::tui::views::session::SessionState;
use crate::tui::views::settings::SettingsState;
use crate::tui::views::wizard::WizardView;

// ============================================================================
// Types
// ============================================================================

/// Vi-like interaction modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Insert,
}

/// Active view in the TUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    // Phase 0 (existing, working)
    Chat,
    Wizard,
    // Phase 1
    Settings,
    // Phase 3
    Library,
    // Phase 4
    CampaignDashboard,
    SessionManager,
    // Phase 5
    NpcBrowser,
    // Phase 7
    VoiceManager,
}

impl View {
    /// Short label for the navigation rail.
    pub fn rail_label(self) -> &'static str {
        match self {
            Self::Chat => "Ch",
            Self::Wizard => "Wz",
            Self::Library => "Li",
            Self::CampaignDashboard => "Ca",
            Self::SessionManager => "Se",
            Self::NpcBrowser => "Np",
            Self::Settings => "St",
            Self::VoiceManager => "Vo",
        }
    }

    /// Full name for display.
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Chat => "Chat",
            Self::Wizard => "Wizard",
            Self::Library => "Library",
            Self::CampaignDashboard => "Campaigns",
            Self::SessionManager => "Sessions",
            Self::NpcBrowser => "NPCs",
            Self::Settings => "Settings",
            Self::VoiceManager => "Voice",
        }
    }
}

/// Views shown in the navigation rail, in display order.
pub const NAV_VIEWS: &[View] = &[
    View::Chat,
    View::Wizard,
    View::Library,
    View::CampaignDashboard,
    View::SessionManager,
    View::NpcBrowser,
    View::VoiceManager,
    View::Settings,
];

/// LLM connection status for the header.
#[derive(Debug, Clone)]
pub enum ConnectionStatus {
    Connected(String),
    Disconnected,
}

/// Notification severity level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotifyLevel {
    Info,
    Warn,
    Error,
}

/// A timed notification displayed in the status area.
#[derive(Debug, Clone)]
pub struct Notification {
    pub message: String,
    pub level: NotifyLevel,
    /// Tick count remaining before auto-dismiss (4 ticks/sec).
    pub ttl: u16,
}

// ============================================================================
// TuiApp
// ============================================================================

pub struct TuiApp {
    // Backend (direct access, no IPC)
    pub database: Database,
    pub llm_router: Arc<AsyncRwLock<LLMRouter>>,
    pub embedded_search: Arc<EmbeddedSearch>,
    pub query_pipeline: Option<QueryPipeline>,
    pub tui_config: TuiConfig,
    pub data_dir: PathBuf,

    // Chat state
    pub messages: Vec<ChatMessageRecord>,
    pub session_id: String,
    pub input: TextArea<'static>,
    pub is_streaming: bool,
    stream_rx: Option<mpsc::Receiver<crate::core::llm::Result<ChatChunk>>>,
    pub current_stream_content: String,

    // View routing
    pub active_view: View,
    pub wizard: Option<WizardView>,
    pub settings_state: Option<SettingsState>,
    pub library_state: Option<LibraryState>,
    pub campaign_state: Option<CampaignState>,
    pub session_state: Option<SessionState>,
    pub npc_browser_state: Option<NpcBrowserState>,
    pub command_palette: PaletteState,

    // UI state
    pub mode: Mode,
    pub scroll_offset: usize,
    pub auto_scroll: bool,
    pub llm_status: ConnectionStatus,
    pub token_usage: (u32, u32),
    pub estimated_cost: f64,
    pub cursor_visible: bool,
    should_quit: bool,

    // Notification queue (rendered in status bar area)
    pub notifications: Vec<Notification>,

    // For gg (double-g to jump to top)
    pending_g: bool,
}

impl TuiApp {
    /// Create a new TuiApp with pre-initialized backend.
    pub fn new(
        database: Database,
        llm_router: Arc<AsyncRwLock<LLMRouter>>,
        embedded_search: Arc<EmbeddedSearch>,
        query_pipeline: Option<QueryPipeline>,
        tui_config: TuiConfig,
        data_dir: PathBuf,
        session_id: String,
        messages: Vec<ChatMessageRecord>,
    ) -> Self {
        let mut input = TextArea::default();
        input.set_placeholder_text("Ask the DM...");

        // Determine initial LLM status
        let llm_status = ConnectionStatus::Disconnected;

        // Create WizardView with database pool
        let wizard = WizardView::new(Arc::new(database.pool().clone()));

        Self {
            database,
            llm_router,
            embedded_search,
            query_pipeline,
            tui_config,
            data_dir,
            messages,
            session_id,
            input,
            is_streaming: false,
            stream_rx: None,
            current_stream_content: String::new(),
            active_view: View::Chat,
            wizard: Some(wizard),
            settings_state: Some(SettingsState::default()),
            library_state: Some(LibraryState::default()),
            campaign_state: Some(CampaignState::default()),
            session_state: Some(SessionState::default()),
            npc_browser_state: Some(NpcBrowserState::default()),
            command_palette: PaletteState::default(),
            mode: Mode::Normal,
            scroll_offset: 0,
            auto_scroll: true,
            llm_status,
            token_usage: (0, 0),
            estimated_cost: 0.0,
            cursor_visible: true,
            should_quit: false,
            notifications: Vec::new(),
            pending_g: false,
        }
    }

    /// Push a notification to the queue.
    pub fn notify(&mut self, message: impl Into<String>, level: NotifyLevel) {
        self.notifications.push(Notification {
            message: message.into(),
            level,
            ttl: 20, // 5 seconds at 4 Hz tick rate
        });
    }

    /// Main event loop using tokio::select!
    pub async fn run(&mut self, terminal: &mut Tui) -> Result<()> {
        // Check LLM status on startup
        self.refresh_llm_status().await;

        let mut event_stream = crossterm::event::EventStream::new();
        let mut tick_interval = tokio::time::interval(Duration::from_millis(250)); // 4 Hz
        let mut render_interval = tokio::time::interval(Duration::from_millis(33)); // ~30 fps

        loop {
            // Draw
            tokio::select! {
                _ = render_interval.tick() => {
                    terminal.draw(|f| ui::render(self, f))?;
                }
                _ = tick_interval.tick() => {
                    self.on_tick().await;
                }
                Some(Ok(evt)) = event_stream.next() => {
                    match evt {
                        Event::Key(key) => {
                            self.handle_key(key).await?;
                        }
                        Event::Mouse(mouse) => {
                            self.handle_mouse(mouse);
                        }
                        Event::Resize(w, h) => {
                            // ratatui handles resize automatically
                            let _ = (w, h);
                        }
                        _ => {}
                    }
                }
                Some(chunk) = async {
                    if let Some(ref mut rx) = self.stream_rx {
                        rx.recv().await
                    } else {
                        // No active stream — pend forever
                        std::future::pending::<Option<crate::core::llm::Result<ChatChunk>>>().await
                    }
                } => {
                    self.handle_stream_chunk(chunk).await;
                }
            }

            if self.should_quit {
                break;
            }
        }

        Ok(())
    }

    // ========================================================================
    // Key handling
    // ========================================================================

    async fn handle_key(&mut self, key: KeyEvent) -> Result<()> {
        // Ctrl+C always quits
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.should_quit = true;
            return Ok(());
        }

        // Command palette takes priority when open
        if self.command_palette.visible {
            return self.handle_palette_key(key).await;
        }

        match self.mode {
            Mode::Normal => self.handle_normal_key(key).await?,
            Mode::Insert => self.handle_insert_key(key).await?,
        }
        Ok(())
    }

    async fn handle_normal_key(&mut self, key: KeyEvent) -> Result<()> {
        // View switching with number keys (always available in normal mode)
        match key.code {
            KeyCode::Char('1') => {
                self.active_view = View::Chat;
                self.pending_g = false;
                return Ok(());
            }
            KeyCode::Char('2') => {
                self.switch_to_wizard().await;
                self.pending_g = false;
                return Ok(());
            }
            KeyCode::Char('3') => {
                self.active_view = View::Library;
                self.pending_g = false;
                return Ok(());
            }
            KeyCode::Char('4') => {
                self.active_view = View::CampaignDashboard;
                self.load_campaigns().await;
                self.pending_g = false;
                return Ok(());
            }
            KeyCode::Char('5') => {
                self.active_view = View::SessionManager;
                self.pending_g = false;
                return Ok(());
            }
            KeyCode::Char('6') => {
                self.active_view = View::NpcBrowser;
                self.load_npcs().await;
                self.pending_g = false;
                return Ok(());
            }
            KeyCode::Char('7') => {
                self.active_view = View::VoiceManager;
                self.pending_g = false;
                return Ok(());
            }
            KeyCode::Char('8') => {
                self.active_view = View::Settings;
                // Initialize LLM form if not yet done
                if let Some(s) = &mut self.settings_state {
                    if s.llm_form.is_none() {
                        let name = match &self.llm_status {
                            ConnectionStatus::Connected(n) => n.clone(),
                            ConnectionStatus::Disconnected => String::new(),
                        };
                        s.init_llm_form(&name);
                    }
                }
                self.pending_g = false;
                return Ok(());
            }
            KeyCode::Char(':') => {
                self.command_palette.open();
                self.pending_g = false;
                return Ok(());
            }
            _ => {}
        }

        // Delegate to view-specific handler
        match self.active_view {
            View::Chat => self.handle_chat_normal_key(key).await,
            View::Wizard => self.handle_wizard_normal_key(key).await,
            View::Settings => {
                self.pending_g = false;
                self.handle_settings_normal_key(key).await
            }
            View::Library => {
                self.pending_g = false;
                self.handle_library_normal_key(key).await
            }
            View::CampaignDashboard => {
                self.pending_g = false;
                match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => self.active_view = View::Chat,
                    KeyCode::Char('j') => {
                        if let Some(s) = &mut self.campaign_state {
                            let max = s.campaigns.len().saturating_sub(1);
                            s.selected_index = s.selected_index.saturating_add(1).min(max);
                        }
                    }
                    KeyCode::Char('k') => {
                        if let Some(s) = &mut self.campaign_state {
                            s.selected_index = s.selected_index.saturating_sub(1);
                        }
                    }
                    KeyCode::Char('w') => {
                        self.switch_to_wizard().await;
                    }
                    KeyCode::Enter => {
                        // Navigate to sessions for selected campaign
                        let campaign = self
                            .campaign_state
                            .as_ref()
                            .and_then(|s| s.campaigns.get(s.selected_index))
                            .cloned();
                        if let Some(c) = campaign {
                            self.load_sessions(&c.id, &c.name).await;
                            self.active_view = View::SessionManager;
                        }
                    }
                    _ => {}
                }
                Ok(())
            }
            View::SessionManager => {
                self.pending_g = false;
                match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => self.active_view = View::CampaignDashboard,
                    KeyCode::Char('j') => {
                        if let Some(s) = &mut self.session_state {
                            let max = s.sessions.len().saturating_sub(1);
                            s.selected_index = s.selected_index.saturating_add(1).min(max);
                        }
                    }
                    KeyCode::Char('k') => {
                        if let Some(s) = &mut self.session_state {
                            s.selected_index = s.selected_index.saturating_sub(1);
                        }
                    }
                    _ => {}
                }
                Ok(())
            }
            View::NpcBrowser => {
                self.pending_g = false;
                match key.code {
                    KeyCode::Esc => {
                        // If viewing detail, go back to list; otherwise go to Chat
                        if let Some(s) = &mut self.npc_browser_state {
                            if s.show_detail {
                                s.show_detail = false;
                            } else {
                                self.active_view = View::Chat;
                            }
                        } else {
                            self.active_view = View::Chat;
                        }
                    }
                    KeyCode::Char('q') => {
                        if let Some(s) = &self.npc_browser_state {
                            if s.show_detail {
                                if let Some(s) = &mut self.npc_browser_state {
                                    s.show_detail = false;
                                }
                            } else {
                                self.active_view = View::Chat;
                            }
                        } else {
                            self.active_view = View::Chat;
                        }
                    }
                    KeyCode::Char('j') => {
                        if let Some(s) = &mut self.npc_browser_state {
                            if s.show_detail {
                                s.detail_scroll = s.detail_scroll.saturating_add(1);
                            } else {
                                let max = s.npcs.len().saturating_sub(1);
                                s.selected_index = s.selected_index.saturating_add(1).min(max);
                            }
                        }
                    }
                    KeyCode::Char('k') => {
                        if let Some(s) = &mut self.npc_browser_state {
                            if s.show_detail {
                                s.detail_scroll = s.detail_scroll.saturating_sub(1);
                            } else {
                                s.selected_index = s.selected_index.saturating_sub(1);
                            }
                        }
                    }
                    KeyCode::Enter => {
                        if let Some(s) = &mut self.npc_browser_state {
                            if !s.npcs.is_empty() && !s.show_detail {
                                s.show_detail = true;
                                s.detail_scroll = 0;
                            }
                        }
                    }
                    _ => {}
                }
                Ok(())
            }
            // Remaining stub views: q quits, Esc goes to Chat
            _ => {
                self.pending_g = false;
                match key.code {
                    KeyCode::Char('q') => self.should_quit = true,
                    KeyCode::Esc => self.active_view = View::Chat,
                    _ => {}
                }
                Ok(())
            }
        }
    }

    async fn handle_chat_normal_key(&mut self, key: KeyEvent) -> Result<()> {
        match key.code {
            KeyCode::Char('q') => {
                self.should_quit = true;
            }
            KeyCode::Char('i') => {
                self.mode = Mode::Insert;
                self.pending_g = false;
            }
            KeyCode::Char('j') => {
                self.scroll_down(1);
                self.pending_g = false;
            }
            KeyCode::Char('k') => {
                self.scroll_up(1);
                self.pending_g = false;
            }
            KeyCode::Char('G') => {
                self.scroll_to_bottom();
                self.pending_g = false;
            }
            KeyCode::Char('g') => {
                if self.pending_g {
                    self.scroll_to_top();
                    self.pending_g = false;
                } else {
                    self.pending_g = true;
                }
            }
            KeyCode::Char('y') => {
                // Copy last assistant message (placeholder — no clipboard in raw terminal)
                self.pending_g = false;
            }
            KeyCode::Char('?') => {
                // Help overlay — future enhancement
                self.pending_g = false;
            }
            _ => {
                self.pending_g = false;
            }
        }
        Ok(())
    }

    async fn handle_wizard_normal_key(&mut self, key: KeyEvent) -> Result<()> {
        self.pending_g = false;

        let wizard = match &mut self.wizard {
            Some(w) => w,
            None => return Ok(()),
        };

        // Handle resume prompt
        if wizard.showing_resume_prompt {
            match key.code {
                KeyCode::Char('j') | KeyCode::Down => {
                    let max = wizard.drafts.len(); // includes "New" option
                    wizard.resume_selected = (wizard.resume_selected + 1).min(max);
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    wizard.resume_selected = wizard.resume_selected.saturating_sub(1);
                }
                KeyCode::Enter => {
                    let selected = wizard.resume_selected;
                    if selected < wizard.drafts.len() {
                        let id = wizard.drafts[selected].id.clone();
                        if let Err(e) = wizard.resume(&id).await {
                            tracing::error!("Failed to resume wizard: {}", e);
                        }
                    } else {
                        if let Err(e) = wizard.start().await {
                            tracing::error!("Failed to start wizard: {}", e);
                        }
                    }
                    wizard.showing_resume_prompt = false;
                }
                KeyCode::Char('q') | KeyCode::Esc => {
                    wizard.showing_resume_prompt = false;
                    self.active_view = View::Chat;
                }
                _ => {}
            }
            return Ok(());
        }

        // Handle success message dismissal
        if wizard.success_message.is_some() {
            wizard.success_message = None;
            self.active_view = View::Chat;
            return Ok(());
        }

        // No active wizard — Enter starts one
        if wizard.state.is_none() {
            if key.code == KeyCode::Enter {
                if let Err(e) = wizard.start().await {
                    tracing::error!("Failed to start wizard: {}", e);
                }
            } else if key.code == KeyCode::Char('q') || key.code == KeyCode::Esc {
                self.active_view = View::Chat;
            }
            return Ok(());
        }

        // Active wizard — step-level keys
        match key.code {
            KeyCode::Tab => {
                wizard.focus_next();
            }
            KeyCode::BackTab => {
                wizard.focus_prev();
            }
            KeyCode::Char('i') => {
                // Enter insert mode for text fields
                self.mode = Mode::Insert;
            }
            KeyCode::Enter => {
                let is_review = wizard
                    .state
                    .as_ref()
                    .map(|s| s.current_step == crate::database::WizardStep::Review)
                    .unwrap_or(false);

                if is_review {
                    match wizard.complete().await {
                        Ok(name) => {
                            tracing::info!("Campaign created: {}", name);
                            // success_message is set, will show on next render
                        }
                        Err(e) => {
                            tracing::error!("Wizard completion failed: {}", e);
                        }
                    }
                } else {
                    if let Err(e) = wizard.advance().await {
                        tracing::warn!("Step advance failed: {}", e);
                    }
                }
            }
            KeyCode::Char('b') => {
                if let Err(e) = wizard.go_back().await {
                    tracing::warn!("Go back failed: {}", e);
                }
            }
            KeyCode::Char('s') => {
                if let Err(e) = wizard.skip().await {
                    tracing::warn!("Skip failed: {}", e);
                }
            }
            KeyCode::Char('h') => {
                // Cycle left on cycle fields
                self.wizard_cycle_prev();
            }
            KeyCode::Char('l') => {
                // Cycle right on cycle fields
                self.wizard_cycle_next();
            }
            KeyCode::Char('j') | KeyCode::Down => {
                self.wizard_list_down();
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.wizard_list_up();
            }
            KeyCode::Char('a') => {
                self.wizard_add_item();
            }
            KeyCode::Char('d') => {
                self.wizard_delete_item();
            }
            KeyCode::Char(' ') => {
                self.wizard_toggle_flag();
            }
            KeyCode::Char('q') | KeyCode::Esc => {
                // Cancel wizard (save draft)
                let wizard = self.wizard.as_mut().unwrap();
                if let Err(e) = wizard.cancel(true).await {
                    tracing::error!("Cancel failed: {}", e);
                }
                self.active_view = View::Chat;
            }
            _ => {}
        }
        Ok(())
    }

    async fn handle_wizard_insert_key(&mut self, key: KeyEvent) -> Result<()> {
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
            }
            KeyCode::Tab => {
                // Tab advances field in insert mode too
                self.mode = Mode::Normal;
                if let Some(w) = &mut self.wizard {
                    w.focus_next();
                }
                self.mode = Mode::Insert;
            }
            _ => {
                // Forward to the focused textarea
                if let Some(wizard) = &mut self.wizard {
                    use crate::tui::views::wizard::forms::WizardFormState;
                    match &mut wizard.form {
                        WizardFormState::Basics(f) => {
                            let ta = match wizard.focused_field {
                                0 => &mut f.name,
                                1 => &mut f.system,
                                2 => &mut f.description,
                                _ => return Ok(()),
                            };
                            ta.input(event::Event::Key(key));
                        }
                        WizardFormState::Intent(f) => {
                            if wizard.focused_field == 0 {
                                f.fantasy.input(event::Event::Key(key));
                            }
                            // List fields are handled via add/delete in normal mode
                        }
                        WizardFormState::Scope(f) => {
                            let ta = match wizard.focused_field {
                                0 => &mut f.session_count,
                                1 => &mut f.duration_hours,
                                // 2 is cycle field — skip
                                3 => &mut f.duration_months,
                                _ => return Ok(()),
                            };
                            ta.input(event::Event::Key(key));
                        }
                        WizardFormState::Players(f) => {
                            if wizard.focused_field == 0 {
                                f.player_count.input(event::Event::Key(key));
                            }
                            // field 1 is cycle
                        }
                        WizardFormState::PartyComposition(f) => {
                            if f.editing_char {
                                if let Some(ch) = f.characters.get_mut(f.selected_char) {
                                    // Cycle through sub-fields by which one is focused
                                    ch.name.input(event::Event::Key(key));
                                }
                            }
                        }
                        WizardFormState::ArcStructure(f) => {
                            // Phases have text input
                            if wizard.focused_field == 2 {
                                if let Some(phase) = f.phases.get_mut(f.selected_phase) {
                                    phase.name.input(event::Event::Key(key));
                                }
                            }
                        }
                        WizardFormState::InitialContent(f) => {
                            if f.editing_item {
                                use crate::tui::views::wizard::forms::ContentTab;
                                match f.active_tab {
                                    ContentTab::Locations => {
                                        if let Some(loc) = f.locations.get_mut(f.selected_item) {
                                            loc.name.input(event::Event::Key(key));
                                        }
                                    }
                                    ContentTab::Npcs => {
                                        if let Some(npc) = f.npcs.get_mut(f.selected_item) {
                                            npc.name.input(event::Event::Key(key));
                                        }
                                    }
                                    ContentTab::PlotHooks => {
                                        if let Some(hook) = f.plot_hooks.get_mut(f.selected_item) {
                                            hook.title.input(event::Event::Key(key));
                                        }
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        Ok(())
    }

    /// Switch to wizard view, checking for drafts.
    async fn switch_to_wizard(&mut self) {
        self.active_view = View::Wizard;
        if let Some(wizard) = &mut self.wizard {
            if wizard.state.is_none() && wizard.success_message.is_none() {
                if let Err(e) = wizard.check_drafts().await {
                    tracing::error!("Failed to check wizard drafts: {}", e);
                }
                // If no drafts found, auto-start a new wizard
                if wizard.drafts.is_empty() && !wizard.showing_resume_prompt {
                    if let Err(e) = wizard.start().await {
                        tracing::error!("Failed to auto-start wizard: {}", e);
                    }
                }
            }
        }
    }

    // Wizard list/cycle helpers

    fn wizard_cycle_next(&mut self) {
        use crate::tui::views::wizard::forms::WizardFormState;
        if let Some(wizard) = &mut self.wizard {
            match &mut wizard.form {
                WizardFormState::Scope(f) if wizard.focused_field == 2 => f.pacing.next(),
                WizardFormState::Players(f) if wizard.focused_field == 1 => f.experience.next(),
                WizardFormState::ArcStructure(f) if wizard.focused_field == 0 => f.template.next(),
                WizardFormState::ArcStructure(f) if wizard.focused_field == 1 => f.narrative_style.next(),
                WizardFormState::PartyComposition(f) => {
                    if let Some(ch) = f.characters.get_mut(f.selected_char) {
                        ch.role.next();
                    }
                }
                WizardFormState::InitialContent(f) => {
                    use crate::tui::views::wizard::forms::ContentTab;
                    // Cycle tab with l
                    f.active_tab = match f.active_tab {
                        ContentTab::Locations => ContentTab::Npcs,
                        ContentTab::Npcs => ContentTab::PlotHooks,
                        ContentTab::PlotHooks => ContentTab::Locations,
                    };
                    f.selected_item = 0;
                }
                _ => {}
            }
        }
    }

    fn wizard_cycle_prev(&mut self) {
        use crate::tui::views::wizard::forms::WizardFormState;
        if let Some(wizard) = &mut self.wizard {
            match &mut wizard.form {
                WizardFormState::Scope(f) if wizard.focused_field == 2 => f.pacing.prev(),
                WizardFormState::Players(f) if wizard.focused_field == 1 => f.experience.prev(),
                WizardFormState::ArcStructure(f) if wizard.focused_field == 0 => f.template.prev(),
                WizardFormState::ArcStructure(f) if wizard.focused_field == 1 => f.narrative_style.prev(),
                WizardFormState::PartyComposition(f) => {
                    if let Some(ch) = f.characters.get_mut(f.selected_char) {
                        ch.role.prev();
                    }
                }
                WizardFormState::InitialContent(f) => {
                    use crate::tui::views::wizard::forms::ContentTab;
                    f.active_tab = match f.active_tab {
                        ContentTab::Locations => ContentTab::PlotHooks,
                        ContentTab::Npcs => ContentTab::Locations,
                        ContentTab::PlotHooks => ContentTab::Npcs,
                    };
                    f.selected_item = 0;
                }
                _ => {}
            }
        }
    }

    fn wizard_list_down(&mut self) {
        use crate::tui::views::wizard::forms::WizardFormState;
        if let Some(wizard) = &mut self.wizard {
            match &mut wizard.form {
                WizardFormState::PartyComposition(f) => {
                    if !f.characters.is_empty() {
                        f.selected_char = (f.selected_char + 1).min(f.characters.len() - 1);
                    }
                }
                WizardFormState::ArcStructure(f) if wizard.focused_field == 2 => {
                    if !f.phases.is_empty() {
                        f.selected_phase = (f.selected_phase + 1).min(f.phases.len() - 1);
                    }
                }
                WizardFormState::InitialContent(f) => {
                    use crate::tui::views::wizard::forms::ContentTab;
                    let len = match f.active_tab {
                        ContentTab::Locations => f.locations.len(),
                        ContentTab::Npcs => f.npcs.len(),
                        ContentTab::PlotHooks => f.plot_hooks.len(),
                    };
                    if len > 0 {
                        f.selected_item = (f.selected_item + 1).min(len - 1);
                    }
                }
                _ => {}
            }
        }
    }

    fn wizard_list_up(&mut self) {
        use crate::tui::views::wizard::forms::WizardFormState;
        if let Some(wizard) = &mut self.wizard {
            match &mut wizard.form {
                WizardFormState::PartyComposition(f) => {
                    f.selected_char = f.selected_char.saturating_sub(1);
                }
                WizardFormState::ArcStructure(f) if wizard.focused_field == 2 => {
                    f.selected_phase = f.selected_phase.saturating_sub(1);
                }
                WizardFormState::InitialContent(f) => {
                    f.selected_item = f.selected_item.saturating_sub(1);
                }
                _ => {}
            }
        }
    }

    fn wizard_add_item(&mut self) {
        use crate::tui::views::wizard::forms::WizardFormState;
        if let Some(wizard) = &mut self.wizard {
            match &mut wizard.form {
                WizardFormState::PartyComposition(f) => f.add_character(),
                WizardFormState::ArcStructure(f) => f.add_phase(),
                WizardFormState::InitialContent(f) => {
                    use crate::tui::views::wizard::forms::ContentTab;
                    match f.active_tab {
                        ContentTab::Locations => f.add_location(),
                        ContentTab::Npcs => f.add_npc(),
                        ContentTab::PlotHooks => f.add_plot_hook(),
                    }
                }
                WizardFormState::Intent(f) => {
                    // Add to the focused list
                    match wizard.focused_field {
                        1 => f.themes.push("new theme".to_string()),
                        2 => f.tone_keywords.push("new tone".to_string()),
                        3 => f.avoid.push("new item".to_string()),
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }

    fn wizard_delete_item(&mut self) {
        use crate::tui::views::wizard::forms::WizardFormState;
        if let Some(wizard) = &mut self.wizard {
            match &mut wizard.form {
                WizardFormState::PartyComposition(f) => f.delete_selected(),
                WizardFormState::ArcStructure(f) => f.delete_selected_phase(),
                WizardFormState::InitialContent(f) => f.delete_selected(),
                WizardFormState::Intent(f) => {
                    match wizard.focused_field {
                        1 => { f.themes.pop(); },
                        2 => { f.tone_keywords.pop(); },
                        3 => { f.avoid.pop(); },
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }

    fn wizard_toggle_flag(&mut self) {
        use crate::tui::views::wizard::forms::WizardFormState;
        if let Some(wizard) = &mut self.wizard {
            if let WizardFormState::InitialContent(f) = &mut wizard.form {
                use crate::tui::views::wizard::forms::ContentTab;
                if f.active_tab == ContentTab::Locations {
                    if let Some(loc) = f.locations.get_mut(f.selected_item) {
                        loc.is_starting = !loc.is_starting;
                    }
                }
            }
        }
    }

    async fn handle_insert_key(&mut self, key: KeyEvent) -> Result<()> {
        match self.active_view {
            View::Wizard => return self.handle_wizard_insert_key(key).await,
            View::Library => return self.handle_library_insert_key(key),
            View::Settings => return self.handle_settings_insert_key(key),
            View::Chat => {}
            // Non-chat views: Esc returns to normal mode
            _ => {
                if key.code == KeyCode::Esc {
                    self.mode = Mode::Normal;
                }
                return Ok(());
            }
        }

        match key.code {
            KeyCode::Esc => {
                if self.is_streaming {
                    self.cancel_stream().await;
                }
                self.mode = Mode::Normal;
            }
            KeyCode::Enter => {
                let text = self.input.lines().join("\n").trim().to_string();
                if !text.is_empty() {
                    // Clear input
                    self.input = TextArea::default();
                    self.input.set_placeholder_text("Ask the DM...");
                    self.send_message(text).await;
                }
            }
            _ => {
                // Forward to tui-textarea
                self.input.input(event::Event::Key(key));
            }
        }
        Ok(())
    }

    async fn handle_library_normal_key(&mut self, key: KeyEvent) -> Result<()> {
        use crate::tui::views::library::LibraryMode;

        let mode = self
            .library_state
            .as_ref()
            .map(|s| s.mode)
            .unwrap_or(LibraryMode::Browse);

        match key.code {
            KeyCode::Char('q') => self.active_view = View::Chat,
            KeyCode::Esc => {
                // In Search mode, go back to Browse; in Browse, go to Chat
                if mode == LibraryMode::Search {
                    if let Some(s) = &mut self.library_state {
                        s.mode = LibraryMode::Browse;
                        s.selected_index = 0;
                    }
                } else {
                    self.active_view = View::Chat;
                }
            }
            KeyCode::Char('j') => {
                if let Some(s) = &mut self.library_state {
                    let max = match s.mode {
                        LibraryMode::Browse => {
                            self.embedded_search
                                .inner()
                                .list_indexes()
                                .map(|v| v.len())
                                .unwrap_or(0)
                                .saturating_sub(1)
                        }
                        LibraryMode::Search => s.search_results.len().saturating_sub(1),
                    };
                    s.selected_index = s.selected_index.saturating_add(1).min(max);
                }
            }
            KeyCode::Char('k') => {
                if let Some(s) = &mut self.library_state {
                    s.selected_index = s.selected_index.saturating_sub(1);
                }
            }
            KeyCode::Char('/') | KeyCode::Char('i') => {
                self.mode = Mode::Insert;
            }
            _ => {}
        }
        Ok(())
    }

    fn handle_library_insert_key(&mut self, key: KeyEvent) -> Result<()> {
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
            }
            KeyCode::Enter => {
                // Trigger actual search
                self.mode = Mode::Normal;
                self.execute_library_search();
            }
            KeyCode::Backspace => {
                if let Some(s) = &mut self.library_state {
                    s.search_query.pop();
                }
            }
            KeyCode::Char(c) => {
                if let Some(s) = &mut self.library_state {
                    s.search_query.push(c);
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Execute a real search across all indexes using the embedded Meilisearch engine.
    fn execute_library_search(&mut self) {
        use crate::core::engine::SearchQuery;
        use crate::tui::views::library::{LibraryMode, SearchResultItem};

        let query = match &self.library_state {
            Some(s) if !s.search_query.trim().is_empty() => s.search_query.trim().to_string(),
            _ => return,
        };

        // Optional preprocessing
        let (search_text, hint) = if let Some(pipeline) = &self.query_pipeline {
            let processed = pipeline.process(&query);
            let hint = if processed.corrected != query {
                Some(format!("corrected: {}", processed.corrected))
            } else {
                None
            };
            (processed.corrected.clone(), hint)
        } else {
            (query.clone(), None)
        };

        // Search across all indexes
        let meili = self.embedded_search.inner();
        let uids = meili.list_indexes().unwrap_or_default();
        let mut results = Vec::new();

        for uid in &uids {
            let index = match meili.get_index(uid) {
                Ok(idx) => idx,
                Err(_) => continue,
            };

            let sq = SearchQuery::new(&search_text)
                .with_limit(10)
                .with_ranking_score(true);

            match index.search(&sq) {
                Ok(search_result) => {
                    for hit in search_result.hits {
                        let doc = &hit.document;
                        let title = doc
                            .get("title")
                            .or_else(|| doc.get("name"))
                            .or_else(|| doc.get("id"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("Untitled")
                            .to_string();

                        let snippet = doc
                            .get("content")
                            .or_else(|| doc.get("text"))
                            .or_else(|| doc.get("body"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .chars()
                            .take(120)
                            .collect::<String>();

                        results.push(SearchResultItem {
                            title,
                            snippet,
                            index_uid: uid.clone(),
                            score: hit.ranking_score,
                        });
                    }
                }
                Err(e) => {
                    tracing::warn!("Search failed on index {}: {}", uid, e);
                }
            }
        }

        // Sort by score descending
        results.sort_by(|a, b| {
            b.score
                .unwrap_or(0.0)
                .partial_cmp(&a.score.unwrap_or(0.0))
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        // Limit to 20 total results
        results.truncate(20);

        if let Some(state) = &mut self.library_state {
            state.search_results = results;
            state.mode = LibraryMode::Search;
            state.selected_index = 0;
            state.preprocessing_hint = hint;
        }
    }

    // ========================================================================
    // Settings key handling
    // ========================================================================

    async fn handle_settings_normal_key(&mut self, key: KeyEvent) -> Result<()> {
        use crate::tui::views::settings::LlmFormState;

        let is_llm_tab = self
            .settings_state
            .as_ref()
            .map(|s| s.active_tab == 0)
            .unwrap_or(false);

        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => self.active_view = View::Chat,
            KeyCode::Char('l') | KeyCode::Tab => {
                if let Some(s) = &mut self.settings_state {
                    s.next_tab();
                    // Initialize LLM form when switching to LLM tab
                    if s.active_tab == 0 && s.llm_form.is_none() {
                        let name = match &self.llm_status {
                            ConnectionStatus::Connected(n) => n.clone(),
                            ConnectionStatus::Disconnected => String::new(),
                        };
                        s.init_llm_form(&name);
                    }
                }
            }
            KeyCode::Char('h') | KeyCode::BackTab => {
                if let Some(s) = &mut self.settings_state {
                    s.prev_tab();
                    if s.active_tab == 0 && s.llm_form.is_none() {
                        let name = match &self.llm_status {
                            ConnectionStatus::Connected(n) => n.clone(),
                            ConnectionStatus::Disconnected => String::new(),
                        };
                        s.init_llm_form(&name);
                    }
                }
            }
            // LLM tab-specific keys
            KeyCode::Char('j') | KeyCode::Down if is_llm_tab => {
                if let Some(s) = &mut self.settings_state {
                    if let Some(form) = &mut s.llm_form {
                        form.active_field = (form.active_field + 1).min(LlmFormState::FIELD_COUNT - 1);
                    }
                }
            }
            KeyCode::Char('k') | KeyCode::Up if is_llm_tab => {
                if let Some(s) = &mut self.settings_state {
                    if let Some(form) = &mut s.llm_form {
                        form.active_field = form.active_field.saturating_sub(1);
                    }
                }
            }
            KeyCode::Enter if is_llm_tab => {
                if let Some(s) = &mut self.settings_state {
                    if let Some(form) = &mut s.llm_form {
                        if form.active_field == 0 {
                            // Cycle provider
                            form.cycle_provider_next();
                        } else {
                            // Enter edit mode for text fields
                            form.start_edit();
                            self.mode = Mode::Insert;
                        }
                    }
                }
            }
            KeyCode::Char('i') if is_llm_tab => {
                if let Some(s) = &mut self.settings_state {
                    if let Some(form) = &mut s.llm_form {
                        if form.active_field > 0 {
                            form.start_edit();
                            self.mode = Mode::Insert;
                        }
                    }
                }
            }
            KeyCode::Char('s') if is_llm_tab => {
                // Save config
                self.save_llm_settings().await;
            }
            _ => {}
        }
        Ok(())
    }

    fn handle_settings_insert_key(&mut self, key: KeyEvent) -> Result<()> {
        let form = self
            .settings_state
            .as_mut()
            .and_then(|s| s.llm_form.as_mut());
        let form = match form {
            Some(f) if f.editing => f,
            _ => {
                self.mode = Mode::Normal;
                return Ok(());
            }
        };

        match key.code {
            KeyCode::Esc => {
                form.cancel_edit();
                self.mode = Mode::Normal;
            }
            KeyCode::Enter => {
                form.commit_edit();
                self.mode = Mode::Normal;
            }
            KeyCode::Backspace => {
                form.edit_buffer.pop();
            }
            KeyCode::Char(c) => {
                form.edit_buffer.push(c);
            }
            _ => {}
        }
        Ok(())
    }

    /// Save LLM settings from form state to disk and reconfigure the router.
    async fn save_llm_settings(&mut self) {
        if self.is_streaming {
            self.notify("Cannot save while streaming", NotifyLevel::Warn);
            return;
        }

        let config = {
            let form = self
                .settings_state
                .as_ref()
                .and_then(|s| s.llm_form.as_ref());
            match form {
                Some(f) => f.to_llm_config(),
                None => return,
            }
        };

        // Save to disk
        if let Err(e) = crate::tui::config::save_llm_config(&config) {
            self.notify(format!("Save failed: {}", e), NotifyLevel::Error);
            return;
        }

        // Reconfigure router
        let provider = config.create_provider();
        self.llm_router.write().await.add_provider(provider).await;
        self.refresh_llm_status().await;

        // Clear dirty flag
        if let Some(s) = &mut self.settings_state {
            if let Some(form) = &mut s.llm_form {
                form.dirty = false;
            }
        }

        self.notify("LLM config saved", NotifyLevel::Info);
    }

    async fn handle_palette_key(&mut self, key: KeyEvent) -> Result<()> {
        use crate::tui::views::command_palette::{all_commands, filter_commands};

        match key.code {
            KeyCode::Esc => {
                self.command_palette.close();
            }
            KeyCode::Enter => {
                let all = all_commands();
                let filtered = filter_commands(&all, &self.command_palette.query);
                if let Some(cmd) = filtered.get(self.command_palette.selected) {
                    match cmd.action {
                        PaletteAction::SwitchView(view) => {
                            self.command_palette.close();
                            self.active_view = view;
                            // Trigger data loading for views that need it
                            match view {
                                View::CampaignDashboard => self.load_campaigns().await,
                                View::NpcBrowser => self.load_npcs().await,
                                _ => {}
                            }
                        }
                        PaletteAction::Quit => {
                            self.should_quit = true;
                        }
                    }
                }
            }
            KeyCode::Up | KeyCode::BackTab => {
                self.command_palette.selected =
                    self.command_palette.selected.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Tab => {
                let all = all_commands();
                let filtered = filter_commands(&all, &self.command_palette.query);
                let max = filtered.len().saturating_sub(1);
                self.command_palette.selected =
                    self.command_palette.selected.saturating_add(1).min(max);
            }
            KeyCode::Backspace => {
                self.command_palette.pop_char();
            }
            KeyCode::Char(c) => {
                self.command_palette.push_char(c);
            }
            _ => {}
        }
        Ok(())
    }

    fn handle_mouse(&mut self, _mouse: event::MouseEvent) {
        // Future: scroll with mouse wheel
    }

    // ========================================================================
    // Tick handler
    // ========================================================================

    async fn on_tick(&mut self) {
        // Toggle cursor blink
        if self.is_streaming {
            self.cursor_visible = !self.cursor_visible;
        }
        // Drain expired notifications
        self.notifications.retain_mut(|n| {
            n.ttl = n.ttl.saturating_sub(1);
            n.ttl > 0
        });
    }

    // ========================================================================
    // Scrolling
    // ========================================================================

    fn scroll_down(&mut self, n: usize) {
        self.scroll_offset = self.scroll_offset.saturating_add(n);
        self.auto_scroll = false;
    }

    fn scroll_up(&mut self, n: usize) {
        self.scroll_offset = self.scroll_offset.saturating_sub(n);
        self.auto_scroll = false;
    }

    fn scroll_to_bottom(&mut self) {
        self.auto_scroll = true;
    }

    fn scroll_to_top(&mut self) {
        self.scroll_offset = 0;
        self.auto_scroll = false;
    }

    // ========================================================================
    // Data loading (async DB queries for view state)
    // ========================================================================

    /// Load campaigns from SQLite into campaign_state.
    async fn load_campaigns(&mut self) {
        use crate::tui::views::campaign::CampaignSummary;

        match self.database.list_campaigns().await {
            Ok(records) => {
                let mut summaries = Vec::with_capacity(records.len());
                for r in &records {
                    let session_count = self
                        .database
                        .list_sessions(&r.id)
                        .await
                        .map(|s| s.len())
                        .unwrap_or(0);
                    summaries.push(CampaignSummary {
                        id: r.id.clone(),
                        name: r.name.clone(),
                        system: r.system.clone(),
                        session_count,
                    });
                }
                if let Some(state) = &mut self.campaign_state {
                    state.campaigns = summaries;
                    // Clamp selection
                    if state.selected_index >= state.campaigns.len() && !state.campaigns.is_empty() {
                        state.selected_index = state.campaigns.len() - 1;
                    }
                }
            }
            Err(e) => {
                tracing::error!("Failed to load campaigns: {}", e);
                self.notify(format!("Failed to load campaigns: {}", e), NotifyLevel::Error);
            }
        }
    }

    /// Load sessions for a campaign into session_state.
    async fn load_sessions(&mut self, campaign_id: &str, campaign_name: &str) {
        use crate::tui::views::session::SessionSummaryItem;

        match self.database.list_sessions(campaign_id).await {
            Ok(records) => {
                let items: Vec<SessionSummaryItem> = records
                    .into_iter()
                    .map(|r| SessionSummaryItem {
                        id: r.id,
                        session_number: r.session_number,
                        title: r.title.unwrap_or_else(|| format!("Session #{}", r.session_number)),
                        status: r.status,
                        started_at: r.started_at,
                    })
                    .collect();
                if let Some(state) = &mut self.session_state {
                    state.campaign_id = Some(campaign_id.to_string());
                    state.campaign_name = campaign_name.to_string();
                    state.sessions = items;
                    state.selected_index = 0;
                }
            }
            Err(e) => {
                tracing::error!("Failed to load sessions: {}", e);
                self.notify(format!("Failed to load sessions: {}", e), NotifyLevel::Error);
            }
        }
    }

    /// Load NPCs from SQLite into npc_browser_state (keeps full records for detail view).
    async fn load_npcs(&mut self) {
        use crate::tui::views::npc_browser::NpcListItem;

        match self.database.list_npcs(None).await {
            Ok(records) => {
                let items: Vec<NpcListItem> = records
                    .into_iter()
                    .map(|r| NpcListItem {
                        id: r.id.clone(),
                        name: r.name.clone(),
                        role: r.role.clone(),
                        campaign_id: r.campaign_id.clone(),
                        record: Some(r),
                    })
                    .collect();
                if let Some(state) = &mut self.npc_browser_state {
                    state.npcs = items;
                    state.selected_index = 0;
                    state.show_detail = false;
                }
            }
            Err(e) => {
                tracing::error!("Failed to load NPCs: {}", e);
                self.notify(format!("Failed to load NPCs: {}", e), NotifyLevel::Error);
            }
        }
    }

    // ========================================================================
    // LLM interaction
    // ========================================================================

    async fn send_message(&mut self, content: String) {
        // 1. Persist user message to DB
        let user_msg = ChatMessageRecord::with_role(
            self.session_id.clone(),
            crate::database::MessageRole::User,
            content.clone(),
        );
        if let Err(e) = self.database.add_chat_message(&user_msg).await {
            tracing::error!("Failed to persist user message: {}", e);
        }
        self.messages.push(user_msg);
        self.auto_scroll = true;

        // 2. Build ChatRequest from history
        let chat_messages: Vec<ChatMessage> = self
            .messages
            .iter()
            .filter(|m| m.role == "user" || m.role == "assistant")
            .map(|m| {
                let role = match m.role.as_str() {
                    "user" => MessageRole::User,
                    "assistant" => MessageRole::Assistant,
                    _ => MessageRole::User,
                };
                ChatMessage {
                    role,
                    content: m.content.clone(),
                    images: None,
                    name: None,
                    tool_calls: None,
                    tool_call_id: None,
                }
            })
            .collect();

        let request = ChatRequest {
            messages: chat_messages,
            system_prompt: Some(
                "You are Sidecar DM, an AI assistant for tabletop RPG Game Masters. \
                 Help with rules, NPCs, story ideas, and session management."
                    .to_string(),
            ),
            temperature: Some(0.7),
            max_tokens: Some(4096),
            provider: None,
            tools: None,
            tool_choice: None,
        };

        // 3. Start streaming
        let router = self.llm_router.read().await;
        match router.stream_chat(request).await {
            Ok(rx) => {
                self.stream_rx = Some(rx);
                self.is_streaming = true;
                self.current_stream_content.clear();
                self.cursor_visible = true;
            }
            Err(e) => {
                tracing::error!("Stream failed: {}", e);
                let err_msg = ChatMessageRecord::with_role(
                    self.session_id.clone(),
                    crate::database::MessageRole::Error,
                    format!("LLM error: {}", e),
                );
                self.messages.push(err_msg);
            }
        }
    }

    async fn handle_stream_chunk(&mut self, chunk: crate::core::llm::Result<ChatChunk>) {
        match chunk {
            Ok(chunk) => {
                self.current_stream_content.push_str(&chunk.content);

                if chunk.is_final {
                    // Persist completed assistant message
                    let mut assistant_msg = ChatMessageRecord::with_role(
                        self.session_id.clone(),
                        crate::database::MessageRole::Assistant,
                        self.current_stream_content.clone(),
                    );

                    // Record token usage if available
                    if let Some(usage) = &chunk.usage {
                        assistant_msg = assistant_msg.with_tokens(
                            usage.input_tokens as i32,
                            usage.output_tokens as i32,
                        );
                        self.token_usage.0 += usage.input_tokens;
                        self.token_usage.1 += usage.output_tokens;
                    }

                    if let Err(e) = self.database.add_chat_message(&assistant_msg).await {
                        tracing::error!("Failed to persist assistant message: {}", e);
                    }

                    self.messages.push(assistant_msg);
                    self.current_stream_content.clear();
                    self.is_streaming = false;
                    self.stream_rx = None;
                    self.cursor_visible = true;
                }
            }
            Err(e) => {
                tracing::error!("Stream chunk error: {}", e);
                // Finalize partial content as an error
                if !self.current_stream_content.is_empty() {
                    let partial = ChatMessageRecord::with_role(
                        self.session_id.clone(),
                        crate::database::MessageRole::Assistant,
                        self.current_stream_content.clone(),
                    );
                    self.messages.push(partial);
                }
                self.current_stream_content.clear();
                self.is_streaming = false;
                self.stream_rx = None;
            }
        }
    }

    async fn cancel_stream(&mut self) {
        // Drop the receiver — the router will detect the closed channel
        self.stream_rx = None;
        self.is_streaming = false;

        if !self.current_stream_content.is_empty() {
            let partial = ChatMessageRecord::with_role(
                self.session_id.clone(),
                crate::database::MessageRole::Assistant,
                std::mem::take(&mut self.current_stream_content),
            );
            if let Err(e) = self.database.add_chat_message(&partial).await {
                tracing::error!("Failed to persist partial message: {}", e);
            }
            self.messages.push(partial);
        }
    }

    async fn refresh_llm_status(&mut self) {
        let router = self.llm_router.read().await;
        let ids = router.provider_ids();
        if ids.is_empty() {
            self.llm_status = ConnectionStatus::Disconnected;
        } else {
            self.llm_status = ConnectionStatus::Connected(ids[0].clone());
        }
    }
}
