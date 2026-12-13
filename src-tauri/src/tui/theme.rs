//! Style constants for the TUI.

use ratatui::style::{Color, Modifier, Style};

// ============================================================================
// Role colors
// ============================================================================

pub const USER_COLOR: Color = Color::Cyan;
pub const ASSISTANT_COLOR: Color = Color::Green;
pub const SYSTEM_COLOR: Color = Color::Yellow;
pub const ERROR_COLOR: Color = Color::Red;

// ============================================================================
// UI chrome
// ============================================================================

pub const BORDER_NORMAL: Color = Color::DarkGray;
pub const BORDER_FOCUSED: Color = Color::Cyan;
pub const BORDER_INSERT: Color = Color::Green;

pub const HEADER_BG: Color = Color::DarkGray;
pub const HEADER_FG: Color = Color::White;

pub const STATUS_BAR_BG: Color = Color::DarkGray;
pub const STATUS_BAR_FG: Color = Color::White;

pub const RAIL_BG: Color = Color::Rgb(30, 30, 40);
pub const RAIL_FG: Color = Color::Gray;
pub const RAIL_ACTIVE_FG: Color = Color::Cyan;

pub const TITLE_COLOR: Color = Color::Cyan;
pub const MUTED: Color = Color::DarkGray;

// ============================================================================
// Connection indicator
// ============================================================================

pub const CONNECTED_COLOR: Color = Color::Green;
pub const DISCONNECTED_COLOR: Color = Color::Red;

// ============================================================================
// Mode badge
// ============================================================================

pub const NORMAL_BADGE_FG: Color = Color::Black;
pub const NORMAL_BADGE_BG: Color = Color::Blue;
pub const INSERT_BADGE_FG: Color = Color::Black;
pub const INSERT_BADGE_BG: Color = Color::Green;

// ============================================================================
// Markdown
// ============================================================================

pub const CODE_FG: Color = Color::Yellow;
pub const CODE_BG: Color = Color::Rgb(40, 40, 50);
pub const BOLD_MOD: Modifier = Modifier::BOLD;
pub const ITALIC_MOD: Modifier = Modifier::ITALIC;
pub const HEADING_COLOR: Color = Color::Magenta;

// ============================================================================
// Wizard
// ============================================================================

pub const WIZARD_PROGRESS_FG: Color = Color::Cyan;
pub const WIZARD_PROGRESS_BG: Color = Color::Rgb(40, 40, 50);
pub const WIZARD_SKIP_BADGE: Color = Color::Yellow;
pub const WIZARD_MAP_BORDER: Color = Color::DarkGray;
pub const WIZARD_MAP_START: Color = Color::Green;

// ============================================================================
// Composite styles (convenience)
// ============================================================================

pub fn user_style() -> Style {
    Style::default().fg(USER_COLOR).add_modifier(Modifier::BOLD)
}

pub fn assistant_style() -> Style {
    Style::default().fg(ASSISTANT_COLOR)
}

pub fn system_style() -> Style {
    Style::default().fg(SYSTEM_COLOR).add_modifier(Modifier::DIM)
}

pub fn error_style() -> Style {
    Style::default().fg(ERROR_COLOR).add_modifier(Modifier::BOLD)
}

pub fn title_style() -> Style {
    Style::default().fg(TITLE_COLOR).add_modifier(Modifier::BOLD)
}

pub fn muted_style() -> Style {
    Style::default().fg(MUTED)
}
