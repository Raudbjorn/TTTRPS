//! Campaign Wizard view: 8-step linear form for campaign creation.

pub mod forms;
pub mod step_arcs;
pub mod step_basics;
pub mod step_content;
pub mod step_intent;
pub mod step_party;
pub mod step_players;
pub mod step_review;
pub mod step_scope;

use std::sync::Arc;

use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Gauge, Paragraph};

use crate::core::campaign::wizard::{WizardError, WizardManager, WizardState, WizardSummary};
use crate::database::WizardStep;
use crate::tui::app::TuiApp;
use crate::tui::theme;

use forms::WizardFormState;

// ============================================================================
// WizardView
// ============================================================================

/// Campaign wizard state and interaction handler.
pub struct WizardView {
    pub wizard_manager: WizardManager,
    pub state: Option<WizardState>,
    pub form: WizardFormState,
    pub focused_field: usize,
    pub scroll_offset: usize,
    pub error_message: Option<String>,
    pub success_message: Option<String>,
    /// Incomplete wizards found on entry (for resume prompt)
    pub drafts: Vec<WizardSummary>,
    /// Whether we're showing the resume prompt
    pub showing_resume_prompt: bool,
    pub resume_selected: usize,
}

impl WizardView {
    /// Create a new WizardView from a database pool.
    pub fn new(pool: Arc<sqlx::sqlite::SqlitePool>) -> Self {
        Self {
            wizard_manager: WizardManager::new(pool),
            state: None,
            form: WizardFormState::Empty,
            focused_field: 0,
            scroll_offset: 0,
            error_message: None,
            success_message: None,
            drafts: Vec::new(),
            showing_resume_prompt: false,
            resume_selected: 0,
        }
    }

    /// Start a new wizard session (non-AI-assisted).
    pub async fn start(&mut self) -> Result<(), WizardError> {
        let state = self.wizard_manager.start_wizard(false).await?;
        self.form = WizardFormState::from_step(&state.current_step, &state.campaign_draft);
        self.state = Some(state);
        self.focused_field = 0;
        self.error_message = None;
        self.success_message = None;
        Ok(())
    }

    /// Resume an existing wizard by ID.
    pub async fn resume(&mut self, wizard_id: &str) -> Result<(), WizardError> {
        let state = self.wizard_manager.get_wizard(wizard_id).await?;
        if let Some(state) = state {
            self.form = WizardFormState::from_step(&state.current_step, &state.campaign_draft);
            self.state = Some(state);
            self.focused_field = 0;
            self.error_message = None;
            self.success_message = None;
        }
        Ok(())
    }

    /// Check for incomplete wizards (call on view entry).
    pub async fn check_drafts(&mut self) -> Result<(), WizardError> {
        self.drafts = self.wizard_manager.list_incomplete_wizards().await?;
        if !self.drafts.is_empty() {
            self.showing_resume_prompt = true;
            self.resume_selected = 0;
        }
        Ok(())
    }

    /// Collect current form data into StepData and advance.
    pub async fn advance(&mut self) -> Result<(), String> {
        let state = self.state.as_ref().ok_or("No active wizard")?;
        let wizard_id = state.id.clone();
        let step_data = self.form.collect_step_data()
            .map_err(|e| e.to_string())?;

        match self.wizard_manager.advance_step(&wizard_id, step_data).await {
            Ok(new_state) => {
                // Auto-save
                let _ = self.wizard_manager.auto_save(&wizard_id, None).await;
                self.form = WizardFormState::from_step(
                    &new_state.current_step,
                    &new_state.campaign_draft,
                );
                self.state = Some(new_state);
                self.focused_field = 0;
                self.error_message = None;
                Ok(())
            }
            Err(e) => {
                self.error_message = Some(e.to_string());
                Err(e.to_string())
            }
        }
    }

    /// Go back one step.
    pub async fn go_back(&mut self) -> Result<(), String> {
        let state = self.state.as_ref().ok_or("No active wizard")?;
        let wizard_id = state.id.clone();

        match self.wizard_manager.go_back(&wizard_id).await {
            Ok(new_state) => {
                self.form = WizardFormState::from_step(
                    &new_state.current_step,
                    &new_state.campaign_draft,
                );
                self.state = Some(new_state);
                self.focused_field = 0;
                self.error_message = None;
                Ok(())
            }
            Err(e) => {
                self.error_message = Some(e.to_string());
                Err(e.to_string())
            }
        }
    }

    /// Skip the current step.
    pub async fn skip(&mut self) -> Result<(), String> {
        let state = self.state.as_ref().ok_or("No active wizard")?;
        let wizard_id = state.id.clone();

        match self.wizard_manager.skip_step(&wizard_id).await {
            Ok(new_state) => {
                self.form = WizardFormState::from_step(
                    &new_state.current_step,
                    &new_state.campaign_draft,
                );
                self.state = Some(new_state);
                self.focused_field = 0;
                self.error_message = None;
                Ok(())
            }
            Err(e) => {
                self.error_message = Some(e.to_string());
                Err(e.to_string())
            }
        }
    }

    /// Complete the wizard (from Review step).
    pub async fn complete(&mut self) -> Result<String, String> {
        let state = self.state.as_ref().ok_or("No active wizard")?;
        let wizard_id = state.id.clone();

        match self.wizard_manager.complete_wizard(&wizard_id).await {
            Ok(campaign) => {
                let name = campaign.name.clone();
                self.state = None;
                self.form = WizardFormState::Empty;
                self.success_message = Some(format!("Campaign '{}' created!", name));
                Ok(name)
            }
            Err(e) => {
                self.error_message = Some(e.to_string());
                Err(e.to_string())
            }
        }
    }

    /// Cancel the wizard with optional draft save.
    pub async fn cancel(&mut self, save_draft: bool) -> Result<(), String> {
        if let Some(state) = &self.state {
            let wizard_id = state.id.clone();
            self.wizard_manager
                .cancel_wizard(&wizard_id, save_draft)
                .await
                .map_err(|e| e.to_string())?;
        }
        self.state = None;
        self.form = WizardFormState::Empty;
        self.error_message = None;
        Ok(())
    }

    /// Get the total number of focusable fields in the current step.
    pub fn field_count(&self) -> usize {
        self.form.field_count()
    }

    /// Move focus to the next field.
    pub fn focus_next(&mut self) {
        let count = self.field_count();
        if count > 0 {
            self.focused_field = (self.focused_field + 1) % count;
        }
    }

    /// Move focus to the previous field.
    pub fn focus_prev(&mut self) {
        let count = self.field_count();
        if count > 0 {
            self.focused_field = (self.focused_field + count - 1) % count;
        }
    }
}

// ============================================================================
// Rendering
// ============================================================================

/// Render the wizard view into the given content area.
pub fn render(app: &TuiApp, frame: &mut Frame, area: Rect) {
    let wizard = match &app.wizard {
        Some(w) => w,
        None => {
            // No wizard initialized — show placeholder
            let placeholder = Paragraph::new(" Press Enter to start a new campaign wizard")
                .style(theme::muted_style());
            frame.render_widget(placeholder, area);
            return;
        }
    };

    // Resume prompt overlay
    if wizard.showing_resume_prompt && !wizard.drafts.is_empty() {
        render_resume_prompt(wizard, frame, area);
        return;
    }

    // Success message after completion
    if let Some(msg) = &wizard.success_message {
        let success = Paragraph::new(format!(" {} — Press any key to continue", msg))
            .style(Style::default().fg(theme::CONNECTED_COLOR));
        frame.render_widget(success, area);
        return;
    }

    // No active wizard state — show start prompt
    let state = match &wizard.state {
        Some(s) => s,
        None => {
            let prompt = Paragraph::new(" No active wizard. Press Enter to start a new campaign.")
                .style(theme::muted_style());
            frame.render_widget(prompt, area);
            return;
        }
    };

    // Layout: [Progress(1) | Form(Fill) | Error?(1) | Hints(1)]
    let error_rows = if wizard.error_message.is_some() { 1 } else { 0 };
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // progress bar
            Constraint::Fill(1),  // form content
            Constraint::Length(error_rows), // error message
            Constraint::Length(1), // help hints
        ])
        .split(area);

    // Progress bar
    render_progress(state, frame, chunks[0]);

    // Step form content
    match state.current_step {
        WizardStep::Basics => step_basics::render(wizard, frame, chunks[1]),
        WizardStep::Intent => step_intent::render(wizard, frame, chunks[1]),
        WizardStep::Scope => step_scope::render(wizard, frame, chunks[1]),
        WizardStep::Players => step_players::render(wizard, frame, chunks[1]),
        WizardStep::PartyComposition => step_party::render(wizard, frame, chunks[1]),
        WizardStep::ArcStructure => step_arcs::render(wizard, frame, chunks[1]),
        WizardStep::InitialContent => step_content::render(wizard, frame, chunks[1]),
        WizardStep::Review => step_review::render(wizard, frame, chunks[1]),
    }

    // Error message
    if let Some(err) = &wizard.error_message {
        let error = Paragraph::new(format!(" Error: {}", err))
            .style(theme::error_style());
        frame.render_widget(error, chunks[2]);
    }

    // Help hints
    render_hints(state, wizard, frame, chunks[3]);
}

/// Render the progress bar.
fn render_progress(state: &WizardState, frame: &mut Frame, area: Rect) {
    let percent = state.progress_percent() as u16;
    let step_num = step_number(state.current_step);
    let step_name = step_display_name(state.current_step);

    let label = format!("Step {}/8: {}  {}%", step_num, step_name, percent);
    let gauge = Gauge::default()
        .gauge_style(Style::default().fg(theme::TITLE_COLOR).bg(Color::Rgb(40, 40, 50)))
        .percent(percent)
        .label(Span::styled(label, Style::default().fg(Color::White)));

    frame.render_widget(gauge, area);
}

/// Render context-sensitive help hints.
fn render_hints(state: &WizardState, _wizard: &WizardView, _frame: &mut Frame, area: Rect) {
    let mut hints = Vec::new();

    hints.push(Span::styled(" [Tab]", Style::default().fg(theme::TITLE_COLOR)));
    hints.push(Span::raw(" next field  "));

    if state.current_step != WizardStep::Review {
        hints.push(Span::styled("[Enter]", Style::default().fg(theme::TITLE_COLOR)));
        hints.push(Span::raw(" advance  "));
    } else {
        hints.push(Span::styled("[Enter]", Style::default().fg(theme::CONNECTED_COLOR)));
        hints.push(Span::raw(" create  "));
    }

    if state.can_go_back() {
        hints.push(Span::styled("[b]", Style::default().fg(theme::TITLE_COLOR)));
        hints.push(Span::raw(" back  "));
    }

    if state.can_skip_current() {
        hints.push(Span::styled("[s]", Style::default().fg(theme::SYSTEM_COLOR)));
        hints.push(Span::raw(" skip  "));
    }

    hints.push(Span::styled("[q]", Style::default().fg(theme::ERROR_COLOR)));
    hints.push(Span::raw(" cancel"));

    let line = Line::from(hints);
    let hint_bar = Paragraph::new(line)
        .style(Style::default().bg(theme::STATUS_BAR_BG));
    _frame.render_widget(hint_bar, area);
}

/// Render the resume prompt for incomplete wizards.
fn render_resume_prompt(wizard: &WizardView, frame: &mut Frame, area: Rect) {
    let block = Block::default()
        .title(" Resume Draft? ")
        .title_style(theme::title_style())
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::BORDER_FOCUSED));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines = vec![
        Line::from(Span::styled(
            " Incomplete campaign wizards found:",
            Style::default().fg(Color::White),
        )),
        Line::default(),
    ];

    for (i, draft) in wizard.drafts.iter().enumerate() {
        let marker = if i == wizard.resume_selected { "▶ " } else { "  " };
        let name = draft.campaign_name.as_deref().unwrap_or("(unnamed)");
        let step = step_display_name(draft.current_step);
        let style = if i == wizard.resume_selected {
            Style::default().fg(theme::TITLE_COLOR).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::White)
        };
        lines.push(Line::from(Span::styled(
            format!("{}{} — Step: {} ({}%)", marker, name, step, draft.progress_percent),
            style,
        )));
    }

    // "New" option
    let new_idx = wizard.drafts.len();
    let marker = if wizard.resume_selected == new_idx { "▶ " } else { "  " };
    let style = if wizard.resume_selected == new_idx {
        Style::default().fg(theme::CONNECTED_COLOR).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme::CONNECTED_COLOR)
    };
    lines.push(Line::default());
    lines.push(Line::from(Span::styled(
        format!("{}Start New Campaign", marker),
        style,
    )));

    lines.push(Line::default());
    lines.push(Line::from(vec![
        Span::styled(" [j/k]", Style::default().fg(theme::TITLE_COLOR)),
        Span::raw(" navigate  "),
        Span::styled("[Enter]", Style::default().fg(theme::TITLE_COLOR)),
        Span::raw(" select  "),
        Span::styled("[q]", Style::default().fg(theme::ERROR_COLOR)),
        Span::raw(" cancel"),
    ]));

    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, inner);
}

// ============================================================================
// Helpers
// ============================================================================

/// Step number (1-indexed).
pub fn step_number(step: WizardStep) -> u8 {
    match step {
        WizardStep::Basics => 1,
        WizardStep::Intent => 2,
        WizardStep::Scope => 3,
        WizardStep::Players => 4,
        WizardStep::PartyComposition => 5,
        WizardStep::ArcStructure => 6,
        WizardStep::InitialContent => 7,
        WizardStep::Review => 8,
    }
}

/// Human-readable step name.
pub fn step_display_name(step: WizardStep) -> &'static str {
    match step {
        WizardStep::Basics => "Basics",
        WizardStep::Intent => "Intent",
        WizardStep::Scope => "Scope",
        WizardStep::Players => "Players",
        WizardStep::PartyComposition => "Party",
        WizardStep::ArcStructure => "Arcs",
        WizardStep::InitialContent => "Content",
        WizardStep::Review => "Review",
    }
}
