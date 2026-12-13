//! Settings view: 6-tab configuration panel.
//!
//! Tabs: LLM | Voice | Library | Search | Data | About
//!
//! The LLM tab provides an interactive form for configuring the active
//! LLM provider. Changes are saved to `llm_config.json` via `s` key.

use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph, Tabs};

use crate::tui::app::TuiApp;
use crate::tui::theme;

const TAB_TITLES: &[&str] = &["LLM", "Voice", "Library", "Search", "Data", "About"];

// ============================================================================
// Provider type enum for the LLM form
// ============================================================================

/// Supported LLM provider types for the settings form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderType {
    Ollama,
    OpenAI,
    Anthropic,
    Gemini,
    Claude,
    Copilot,
}

impl ProviderType {
    pub const ALL: &[ProviderType] = &[
        ProviderType::Ollama,
        ProviderType::OpenAI,
        ProviderType::Anthropic,
        ProviderType::Gemini,
        ProviderType::Claude,
        ProviderType::Copilot,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Ollama => "Ollama",
            Self::OpenAI => "OpenAI",
            Self::Anthropic => "Anthropic",
            Self::Gemini => "Gemini",
            Self::Claude => "Claude",
            Self::Copilot => "Copilot",
        }
    }

    pub fn default_endpoint(self) -> &'static str {
        match self {
            Self::Ollama => "http://localhost:11434",
            Self::OpenAI => "https://api.openai.com",
            Self::Anthropic => "https://api.anthropic.com",
            Self::Gemini => "https://generativelanguage.googleapis.com",
            Self::Claude => "(OAuth — no endpoint needed)",
            Self::Copilot => "(OAuth — no endpoint needed)",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Self::Ollama => "llama3:latest",
            Self::OpenAI => "gpt-4o",
            Self::Anthropic => "claude-sonnet-4-20250514",
            Self::Gemini => "gemini-2.0-flash",
            Self::Claude => "claude-sonnet-4-20250514",
            Self::Copilot => "gpt-4o",
        }
    }

    fn next(self) -> Self {
        let all = Self::ALL;
        let idx = all.iter().position(|&p| p == self).unwrap_or(0);
        all[(idx + 1) % all.len()]
    }

    fn prev(self) -> Self {
        let all = Self::ALL;
        let idx = all.iter().position(|&p| p == self).unwrap_or(0);
        all[(idx + all.len() - 1) % all.len()]
    }

    /// Does this provider require an API key?
    pub fn needs_api_key(self) -> bool {
        matches!(self, Self::OpenAI | Self::Anthropic | Self::Gemini)
    }
}

// ============================================================================
// LLM form state
// ============================================================================

/// Interactive form state for the LLM settings tab.
#[derive(Debug, Clone)]
pub struct LlmFormState {
    pub provider_type: ProviderType,
    pub endpoint: String,
    pub model: String,
    pub api_key_hint: String,
    pub active_field: usize,
    pub dirty: bool,
    pub editing: bool,
    /// Buffer for the field being edited in insert mode.
    pub edit_buffer: String,
}

impl LlmFormState {
    /// Number of interactive fields.
    pub const FIELD_COUNT: usize = 3; // provider, endpoint, model

    pub fn field_label(field: usize) -> &'static str {
        match field {
            0 => "Provider",
            1 => "Endpoint",
            2 => "Model",
            _ => "",
        }
    }

    pub fn field_value(&self, field: usize) -> String {
        match field {
            0 => self.provider_type.label().to_string(),
            1 => self.endpoint.clone(),
            2 => self.model.clone(),
            _ => String::new(),
        }
    }

    /// Start editing the current field.
    pub fn start_edit(&mut self) {
        if self.active_field == 0 {
            return; // Provider cycles with Enter, not typed
        }
        self.editing = true;
        self.edit_buffer = self.field_value(self.active_field);
    }

    /// Commit the current edit buffer to the field.
    pub fn commit_edit(&mut self) {
        match self.active_field {
            1 => self.endpoint = self.edit_buffer.clone(),
            2 => self.model = self.edit_buffer.clone(),
            _ => {}
        }
        self.editing = false;
        self.dirty = true;
    }

    /// Cancel editing without committing.
    pub fn cancel_edit(&mut self) {
        self.editing = false;
        self.edit_buffer.clear();
    }

    /// Cycle provider forward.
    pub fn cycle_provider_next(&mut self) {
        self.provider_type = self.provider_type.next();
        self.endpoint = self.provider_type.default_endpoint().to_string();
        self.model = self.provider_type.default_model().to_string();
        self.dirty = true;
    }

    /// Cycle provider backward.
    pub fn cycle_provider_prev(&mut self) {
        self.provider_type = self.provider_type.prev();
        self.endpoint = self.provider_type.default_endpoint().to_string();
        self.model = self.provider_type.default_model().to_string();
        self.dirty = true;
    }

    /// Build an `LLMConfig` from the current form state.
    pub fn to_llm_config(&self) -> crate::core::llm::LLMConfig {
        use crate::core::llm::LLMConfig;
        match self.provider_type {
            ProviderType::Ollama => LLMConfig::Ollama {
                host: self.endpoint.clone(),
                model: self.model.clone(),
            },
            ProviderType::OpenAI => LLMConfig::OpenAI {
                api_key: String::new(), // TUI doesn't manage keys — keyring only
                model: self.model.clone(),
                max_tokens: 4096,
                organization_id: None,
                base_url: Some(self.endpoint.clone()),
            },
            ProviderType::Anthropic => LLMConfig::OpenAI {
                api_key: String::new(),
                model: self.model.clone(),
                max_tokens: 4096,
                organization_id: None,
                base_url: Some(self.endpoint.clone()),
            },
            ProviderType::Gemini => LLMConfig::Gemini {
                storage_backend: "auto".to_string(),
                model: self.model.clone(),
                max_tokens: 8192,
            },
            ProviderType::Claude => LLMConfig::Claude {
                storage_backend: "auto".to_string(),
                model: self.model.clone(),
                max_tokens: 8192,
            },
            ProviderType::Copilot => LLMConfig::Copilot {
                storage_backend: "auto".to_string(),
                model: self.model.clone(),
                max_tokens: 8192,
            },
        }
    }
}

// ============================================================================
// Settings state
// ============================================================================

/// Settings view state, stored in TuiApp.
#[derive(Debug, Clone)]
pub struct SettingsState {
    pub active_tab: usize,
    pub llm_form: Option<LlmFormState>,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            active_tab: 0,
            llm_form: None,
        }
    }
}

impl SettingsState {
    pub fn next_tab(&mut self) {
        self.active_tab = (self.active_tab + 1) % TAB_TITLES.len();
    }

    pub fn prev_tab(&mut self) {
        self.active_tab = (self.active_tab + TAB_TITLES.len() - 1) % TAB_TITLES.len();
    }

    /// Initialize the LLM form from current router state.
    pub fn init_llm_form(&mut self, provider_name: &str) {
        let provider_type = match provider_name.to_lowercase().as_str() {
            s if s.contains("ollama") => ProviderType::Ollama,
            s if s.contains("openai") => ProviderType::OpenAI,
            s if s.contains("anthropic") => ProviderType::Anthropic,
            s if s.contains("gemini") => ProviderType::Gemini,
            s if s.contains("claude") => ProviderType::Claude,
            s if s.contains("copilot") => ProviderType::Copilot,
            _ => ProviderType::Ollama,
        };

        self.llm_form = Some(LlmFormState {
            provider_type,
            endpoint: provider_type.default_endpoint().to_string(),
            model: provider_type.default_model().to_string(),
            api_key_hint: if provider_type.needs_api_key() {
                "Set via keyring".to_string()
            } else {
                "Not required".to_string()
            },
            active_field: 0,
            dirty: false,
            editing: false,
            edit_buffer: String::new(),
        });
    }
}

// ============================================================================
// Rendering
// ============================================================================

pub fn render(app: &TuiApp, frame: &mut Frame, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // tabs
            Constraint::Fill(1),  // content
            Constraint::Length(1), // hints
        ])
        .split(area);

    // Tab bar
    let active_tab = app
        .settings_state
        .as_ref()
        .map(|s| s.active_tab)
        .unwrap_or(0);

    let tabs = Tabs::new(TAB_TITLES.iter().map(|t| Line::from(*t)))
        .block(
            Block::default()
                .borders(Borders::BOTTOM)
                .border_style(Style::default().fg(theme::BORDER_NORMAL))
                .title(" Settings ")
                .title_style(theme::title_style()),
        )
        .select(active_tab)
        .highlight_style(
            Style::default()
                .fg(theme::TITLE_COLOR)
                .add_modifier(Modifier::BOLD),
        )
        .style(Style::default().fg(theme::RAIL_FG));
    frame.render_widget(tabs, chunks[0]);

    // Tab content
    match active_tab {
        0 => render_llm_tab(app, frame, chunks[1]),
        1 => render_voice_tab(frame, chunks[1]),
        2 => render_library_tab(frame, chunks[1]),
        3 => render_search_tab(frame, chunks[1]),
        4 => render_data_tab(app, frame, chunks[1]),
        5 => render_about_tab(frame, chunks[1]),
        _ => {}
    }

    // Hints (context-sensitive)
    let hints = if active_tab == 0 {
        let editing = app
            .settings_state
            .as_ref()
            .and_then(|s| s.llm_form.as_ref())
            .map(|f| f.editing)
            .unwrap_or(false);

        if editing {
            Line::from(vec![
                Span::styled(" [Esc]", Style::default().fg(theme::TITLE_COLOR)),
                Span::raw(" cancel  "),
                Span::styled("[Enter]", Style::default().fg(theme::TITLE_COLOR)),
                Span::raw(" confirm"),
            ])
        } else {
            let dirty = app
                .settings_state
                .as_ref()
                .and_then(|s| s.llm_form.as_ref())
                .map(|f| f.dirty)
                .unwrap_or(false);
            let save_hint = if dirty {
                vec![
                    Span::styled("  [s]", Style::default().fg(Color::Yellow)),
                    Span::styled(" save", Style::default().fg(Color::Yellow)),
                ]
            } else {
                vec![]
            };

            let mut spans = vec![
                Span::styled(" [h/l]", Style::default().fg(theme::TITLE_COLOR)),
                Span::raw(" tab  "),
                Span::styled("[j/k]", Style::default().fg(theme::TITLE_COLOR)),
                Span::raw(" field  "),
                Span::styled("[Enter]", Style::default().fg(theme::TITLE_COLOR)),
                Span::raw(" cycle/edit  "),
                Span::styled("[i]", Style::default().fg(theme::TITLE_COLOR)),
                Span::raw(" edit  "),
                Span::styled("[Esc]", Style::default().fg(theme::TITLE_COLOR)),
                Span::raw(" back"),
            ];
            spans.extend(save_hint);
            Line::from(spans)
        }
    } else {
        Line::from(vec![
            Span::styled(" [h/l]", Style::default().fg(theme::TITLE_COLOR)),
            Span::raw(" switch tab  "),
            Span::styled("[Esc]", Style::default().fg(theme::TITLE_COLOR)),
            Span::raw(" back"),
        ])
    };
    let hint_bar = Paragraph::new(hints).style(Style::default().bg(theme::STATUS_BAR_BG));
    frame.render_widget(hint_bar, chunks[2]);
}

fn render_llm_tab(app: &TuiApp, frame: &mut Frame, area: Rect) {
    let form = app
        .settings_state
        .as_ref()
        .and_then(|s| s.llm_form.as_ref());

    let (tok_in, tok_out) = app.token_usage;

    let mut lines = Vec::new();

    // Dirty indicator
    if form.map(|f| f.dirty).unwrap_or(false) {
        lines.push(Line::from(Span::styled(
            " [modified] — press s to save",
            Style::default().fg(Color::Yellow),
        )));
        lines.push(Line::default());
    }

    if let Some(form) = form {
        for field_idx in 0..LlmFormState::FIELD_COUNT {
            let label = LlmFormState::field_label(field_idx);
            let is_active = field_idx == form.active_field;

            let value = if form.editing && is_active {
                format!("{}█", form.edit_buffer)
            } else if field_idx == 0 {
                // Provider field shows cycle arrows
                format!("◄ {} ►", form.field_value(field_idx))
            } else {
                form.field_value(field_idx)
            };

            let (marker, label_style, value_style) = if is_active {
                (
                    "▸",
                    Style::default()
                        .fg(theme::TITLE_COLOR)
                        .add_modifier(Modifier::BOLD),
                    Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
                )
            } else {
                (
                    " ",
                    Style::default().fg(theme::SYSTEM_COLOR),
                    Style::default().fg(Color::Gray),
                )
            };

            lines.push(Line::from(vec![
                Span::styled(format!(" {} {:>10}: ", marker, label), label_style),
                Span::styled(value, value_style),
            ]));
        }

        // API key status (display only)
        lines.push(Line::default());
        lines.push(Line::from(vec![
            Span::styled("   API Key: ", Style::default().fg(theme::SYSTEM_COLOR)),
            Span::styled(&form.api_key_hint, theme::muted_style()),
        ]));
    } else {
        // Fallback: no form state yet
        let provider = match &app.llm_status {
            crate::tui::app::ConnectionStatus::Connected(name) => name.as_str(),
            crate::tui::app::ConnectionStatus::Disconnected => "None",
        };
        lines.push(Line::from(vec![
            Span::styled(" Provider: ", Style::default().fg(theme::SYSTEM_COLOR)),
            Span::raw(provider),
        ]));
    }

    // Token usage (always shown)
    lines.push(Line::default());
    lines.push(Line::from(vec![
        Span::styled("   Tokens: ", Style::default().fg(theme::SYSTEM_COLOR)),
        Span::raw(format!("{} in / {} out", tok_in, tok_out)),
    ]));
    lines.push(Line::from(vec![
        Span::styled("   Cost: ", Style::default().fg(theme::SYSTEM_COLOR)),
        Span::raw(format!("${:.4}", app.estimated_cost)),
    ]));

    frame.render_widget(Paragraph::new(lines), area);
}

fn render_voice_tab(frame: &mut Frame, area: Rect) {
    let text = vec![
        Line::from(Span::styled(
            " Voice Providers",
            Style::default().fg(theme::SYSTEM_COLOR),
        )),
        Line::default(),
        Line::from(Span::styled(
            " Voice configuration coming in Phase 7.",
            theme::muted_style(),
        )),
    ];
    frame.render_widget(Paragraph::new(text), area);
}

fn render_library_tab(frame: &mut Frame, area: Rect) {
    let text = vec![
        Line::from(Span::styled(
            " Library Settings",
            Style::default().fg(theme::SYSTEM_COLOR),
        )),
        Line::default(),
        Line::from(Span::styled(
            " Document extraction and indexing settings.",
            theme::muted_style(),
        )),
    ];
    frame.render_widget(Paragraph::new(text), area);
}

fn render_search_tab(frame: &mut Frame, area: Rect) {
    let text = vec![
        Line::from(Span::styled(
            " Search Settings",
            Style::default().fg(theme::SYSTEM_COLOR),
        )),
        Line::default(),
        Line::from(vec![
            Span::styled(" Semantic Ratio: ", Style::default().fg(theme::SYSTEM_COLOR)),
            Span::raw("0.7 (default)"),
        ]),
        Line::from(vec![
            Span::styled(" Typo Correction: ", Style::default().fg(theme::SYSTEM_COLOR)),
            Span::styled("Enabled", Style::default().fg(theme::CONNECTED_COLOR)),
        ]),
        Line::from(vec![
            Span::styled(" Synonym Expansion: ", Style::default().fg(theme::SYSTEM_COLOR)),
            Span::styled("Enabled", Style::default().fg(theme::CONNECTED_COLOR)),
        ]),
    ];
    frame.render_widget(Paragraph::new(text), area);
}

fn render_data_tab(app: &TuiApp, frame: &mut Frame, area: Rect) {
    let index_count = app
        .embedded_search
        .inner()
        .list_indexes()
        .map(|v| v.len())
        .unwrap_or(0);

    let pipeline_status = if app.query_pipeline.is_some() {
        ("Active", theme::CONNECTED_COLOR)
    } else {
        ("Not loaded", Color::Gray)
    };

    let text = vec![
        Line::from(Span::styled(
            " Data Directory",
            Style::default().fg(theme::SYSTEM_COLOR),
        )),
        Line::from(Span::raw(format!(" {}", app.data_dir.display()))),
        Line::default(),
        Line::from(Span::styled(
            " Storage Backends",
            Style::default().fg(theme::SYSTEM_COLOR),
        )),
        Line::from(vec![
            Span::raw(" Meilisearch: "),
            Span::styled("Active", Style::default().fg(theme::CONNECTED_COLOR)),
            Span::styled(
                format!("  ({} indexes)", index_count),
                theme::muted_style(),
            ),
        ]),
        Line::from(vec![
            Span::raw(" SurrealDB: "),
            Span::styled("Not initialized", theme::muted_style()),
        ]),
        Line::from(vec![
            Span::raw(" SQLite: "),
            Span::styled("Active", Style::default().fg(theme::CONNECTED_COLOR)),
        ]),
        Line::from(vec![
            Span::raw(" Query Pipeline: "),
            Span::styled(pipeline_status.0, Style::default().fg(pipeline_status.1)),
        ]),
    ];
    frame.render_widget(Paragraph::new(text), area);
}

fn render_about_tab(frame: &mut Frame, area: Rect) {
    let text = vec![
        Line::from(Span::styled(
            " Sidecar DM — TTRPG Assistant",
            theme::title_style(),
        )),
        Line::default(),
        Line::from(Span::raw(format!(
            " Version: {}",
            env!("CARGO_PKG_VERSION")
        ))),
        Line::from(Span::raw(" Interface: Terminal (ratatui)")),
        Line::default(),
        Line::from(Span::styled(
            " AI-powered assistant for tabletop RPG Game Masters.",
            theme::muted_style(),
        )),
    ];
    frame.render_widget(Paragraph::new(text), area);
}
