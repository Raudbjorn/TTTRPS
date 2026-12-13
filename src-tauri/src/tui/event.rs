//! Event types for the TUI event loop.

use crate::core::llm::ChatChunk;

/// Events processed by the TUI application.
pub enum TuiEvent {
    /// Terminal key/mouse event from crossterm.
    Key(crossterm::event::KeyEvent),
    /// Mouse event.
    Mouse(crossterm::event::MouseEvent),
    /// Periodic tick (4 Hz) for health polling, cursor blink, etc.
    Tick,
    /// A streaming chunk arrived from the LLM.
    StreamChunk(Result<ChatChunk, String>),
    /// Terminal resize.
    Resize(u16, u16),
}
