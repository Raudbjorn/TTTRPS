//! Terminal setup and teardown utilities.
//!
//! Manages raw mode, alternate screen, and panic hooks to ensure the
//! terminal is always restored to a sane state on exit.

use std::io::{self, stdout};

use color_eyre::Result;
use crossterm::{
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::prelude::*;

pub type Tui = Terminal<CrosstermBackend<io::Stdout>>;

/// Set up the terminal for TUI rendering.
///
/// Enables raw mode, switches to alternate screen, and installs a panic
/// hook that restores the terminal before printing the backtrace.
pub fn setup() -> Result<Tui> {
    // Install panic hook BEFORE enabling raw mode so a panic during
    // setup still gets a clean terminal.
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        let _ = teardown_raw();
        original_hook(panic_info);
    }));

    enable_raw_mode()?;
    execute!(stdout(), EnterAlternateScreen)?;

    let backend = CrosstermBackend::new(stdout());
    let terminal = Terminal::new(backend)?;
    Ok(terminal)
}

/// Restore the terminal to its original state.
pub fn teardown(terminal: &mut Tui) -> Result<()> {
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    Ok(())
}

/// Minimal teardown for panic hooks (no terminal reference available).
fn teardown_raw() -> Result<()> {
    disable_raw_mode()?;
    execute!(stdout(), LeaveAlternateScreen)?;
    Ok(())
}
