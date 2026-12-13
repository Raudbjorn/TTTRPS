//! TUI frontend module for the TTRPG Assistant.
//!
//! Provides a terminal-based alternative to the Leptos/Tauri GUI,
//! sharing 100% of backend code (Database, LLMRouter, etc.) via
//! direct Rust calls — no Tauri IPC.

pub mod app;
pub mod config;
pub mod event;
pub mod terminal;
pub mod theme;
pub mod ui;
pub mod views;
