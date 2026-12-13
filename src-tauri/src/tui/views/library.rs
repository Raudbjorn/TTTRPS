//! Library view: document list, search, and ingestion status.
//!
//! Supports two modes:
//! - **Browse**: shows index list with document counts
//! - **Search**: runs real Meilisearch queries (with optional QueryPipeline preprocessing)

use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::tui::app::{Mode, TuiApp};
use crate::tui::theme;

// ============================================================================
// State types
// ============================================================================

/// Library view mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryMode {
    /// Browsing the index list.
    Browse,
    /// Showing search results.
    Search,
}

/// A single search result item for display.
#[derive(Debug, Clone)]
pub struct SearchResultItem {
    pub title: String,
    pub snippet: String,
    pub index_uid: String,
    pub score: Option<f64>,
}

/// Library view state, stored in TuiApp.
#[derive(Debug, Clone)]
pub struct LibraryState {
    pub search_query: String,
    pub selected_index: usize,
    pub mode: LibraryMode,
    pub search_results: Vec<SearchResultItem>,
    /// Preprocessing hint (e.g., "corrected: fireball damage")
    pub preprocessing_hint: Option<String>,
}

impl Default for LibraryState {
    fn default() -> Self {
        Self {
            search_query: String::new(),
            selected_index: 0,
            mode: LibraryMode::Browse,
            search_results: Vec::new(),
            preprocessing_hint: None,
        }
    }
}

// ============================================================================
// Rendering
// ============================================================================

pub fn render(app: &TuiApp, frame: &mut Frame, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // search bar
            Constraint::Fill(1),  // document list / search results
            Constraint::Length(1), // hints
        ])
        .split(area);

    let state = app.library_state.as_ref();
    let mode = state.map(|s| s.mode).unwrap_or(LibraryMode::Browse);

    // Search bar
    let query = state.map(|s| s.search_query.as_str()).unwrap_or("");
    let is_searching = app.mode == Mode::Insert && app.active_view == crate::tui::app::View::Library;

    let border_color = if is_searching {
        theme::TITLE_COLOR
    } else {
        theme::BORDER_NORMAL
    };
    let search_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color))
        .title(" Library Search ")
        .title_style(theme::title_style());

    let search_text = if query.is_empty() && !is_searching {
        Paragraph::new(Span::styled(
            " Type / to search indexed documents...",
            theme::muted_style(),
        ))
    } else {
        let cursor = if is_searching { "█" } else { "" };
        let mut spans = vec![Span::raw(format!(" {}{}", query, cursor))];
        // Show preprocessing hint if available
        if let Some(hint) = state.and_then(|s| s.preprocessing_hint.as_ref()) {
            spans.push(Span::styled(
                format!("  ({})", hint),
                Style::default().fg(Color::DarkGray),
            ));
        }
        Paragraph::new(Line::from(spans))
    };
    frame.render_widget(search_text.block(search_block), chunks[0]);

    // Content area: mode-dependent
    match mode {
        LibraryMode::Browse => render_browse(app, frame, chunks[1]),
        LibraryMode::Search => render_search_results(app, frame, chunks[1]),
    }

    // Hints
    let hints = if is_searching {
        Line::from(vec![
            Span::styled(" [Esc]", Style::default().fg(theme::TITLE_COLOR)),
            Span::raw(" stop  "),
            Span::styled("[Enter]", Style::default().fg(theme::TITLE_COLOR)),
            Span::raw(" search"),
        ])
    } else if mode == LibraryMode::Search {
        Line::from(vec![
            Span::styled(" [j/k]", Style::default().fg(theme::TITLE_COLOR)),
            Span::raw(" navigate  "),
            Span::styled("[/]", Style::default().fg(theme::TITLE_COLOR)),
            Span::raw(" new search  "),
            Span::styled("[Esc]", Style::default().fg(theme::TITLE_COLOR)),
            Span::raw(" browse"),
        ])
    } else {
        Line::from(vec![
            Span::styled(" [j/k]", Style::default().fg(theme::TITLE_COLOR)),
            Span::raw(" navigate  "),
            Span::styled("[/]", Style::default().fg(theme::TITLE_COLOR)),
            Span::raw(" search  "),
            Span::styled("[Esc]", Style::default().fg(theme::TITLE_COLOR)),
            Span::raw(" back"),
        ])
    };
    let hint_bar = Paragraph::new(hints).style(Style::default().bg(theme::STATUS_BAR_BG));
    frame.render_widget(hint_bar, chunks[2]);
}

/// Render the browse mode: index list with document counts.
fn render_browse(app: &TuiApp, frame: &mut Frame, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::BORDER_NORMAL))
        .title(" Indexed Documents ")
        .title_style(Style::default().fg(theme::SYSTEM_COLOR));

    let index_info = get_index_summary(app);

    let mut lines = Vec::new();
    if index_info.is_empty() {
        lines.push(Line::from(Span::styled(
            " No documents indexed yet.",
            theme::muted_style(),
        )));
        lines.push(Line::default());
        lines.push(Line::from(Span::styled(
            " Use the Tauri app to ingest documents, or add files to:",
            theme::muted_style(),
        )));
        lines.push(Line::from(Span::raw(format!(
            " {}/meilisearch/",
            app.data_dir.display()
        ))));
    } else {
        let selected = app
            .library_state
            .as_ref()
            .map(|s| s.selected_index)
            .unwrap_or(0);
        for (i, (name, count)) in index_info.iter().enumerate() {
            let marker = if i == selected { "▸" } else { " " };
            let style = if i == selected {
                Style::default()
                    .fg(theme::TITLE_COLOR)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            lines.push(Line::from(Span::styled(
                format!("{} {}  ({} docs)", marker, name, count),
                style,
            )));
        }
    }

    frame.render_widget(Paragraph::new(lines).block(block), area);
}

/// Render search results mode.
fn render_search_results(app: &TuiApp, frame: &mut Frame, area: Rect) {
    let state = app.library_state.as_ref();
    let results = state.map(|s| &s.search_results[..]).unwrap_or(&[]);
    let selected = state.map(|s| s.selected_index).unwrap_or(0);

    let result_count = results.len();
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::BORDER_NORMAL))
        .title(format!(" Search Results ({}) ", result_count))
        .title_style(Style::default().fg(theme::SYSTEM_COLOR));

    let mut lines = Vec::new();
    if results.is_empty() {
        lines.push(Line::from(Span::styled(
            " No results found.",
            theme::muted_style(),
        )));
    } else {
        for (i, item) in results.iter().enumerate() {
            let marker = if i == selected { "▸" } else { " " };
            let title_style = if i == selected {
                Style::default()
                    .fg(theme::TITLE_COLOR)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };

            // Title line
            let score_str = item
                .score
                .map(|s| format!(" [{:.2}]", s))
                .unwrap_or_default();
            lines.push(Line::from(vec![
                Span::styled(format!("{} {}", marker, item.title), title_style),
                Span::styled(score_str, Style::default().fg(Color::DarkGray)),
            ]));

            // Snippet line (indented, muted)
            if !item.snippet.is_empty() {
                lines.push(Line::from(Span::styled(
                    format!("    {}", item.snippet),
                    theme::muted_style(),
                )));
            }

            // Index UID (small, muted)
            lines.push(Line::from(Span::styled(
                format!("    index: {}", item.index_uid),
                Style::default().fg(Color::DarkGray),
            )));

            // Separator between results
            if i < results.len() - 1 {
                lines.push(Line::default());
            }
        }
    }

    frame.render_widget(Paragraph::new(lines).block(block), area);
}

// ============================================================================
// Helpers
// ============================================================================

/// Get a summary of indexes from the embedded search engine.
fn get_index_summary(app: &TuiApp) -> Vec<(String, usize)> {
    let meili = app.embedded_search.inner();
    let uids = match meili.list_indexes() {
        Ok(u) => u,
        Err(_) => return Vec::new(),
    };
    uids.into_iter()
        .map(|uid| {
            let count = meili
                .index_stats(&uid)
                .map(|s| s.number_of_documents as usize)
                .unwrap_or(0);
            (uid, count)
        })
        .collect()
}
