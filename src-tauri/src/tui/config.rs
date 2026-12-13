//! Configuration loading for the TUI binary.
//!
//! Reads the same `llm_config.json` that the Tauri app writes,
//! without requiring a Tauri `AppHandle`. Also loads TUI-specific
//! settings from `tui_config.toml`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::core::llm::LLMConfig;

// ============================================================================
// Data directory
// ============================================================================

/// Resolve the application data directory (same path Tauri uses).
pub fn data_dir() -> PathBuf {
    dirs::data_dir()
        .map(|d| d.join("ttrpg-assistant"))
        .unwrap_or_else(|| PathBuf::from("."))
}

// ============================================================================
// LLM config (shared with Tauri)
// ============================================================================

/// Load persisted LLM configuration from disk.
pub fn load_llm_config() -> Option<LLMConfig> {
    let path = data_dir().join("llm_config.json");
    if path.exists() {
        let content = std::fs::read_to_string(path).ok()?;
        serde_json::from_str(&content).ok()
    } else {
        None
    }
}

/// Save LLM configuration to disk (symmetric with `load_llm_config`).
pub fn save_llm_config(config: &LLMConfig) -> std::io::Result<()> {
    let path = data_dir().join("llm_config.json");
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let content = serde_json::to_string_pretty(config)
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    std::fs::write(path, content)
}

// ============================================================================
// TUI-specific config (tui_config.toml)
// ============================================================================

/// TUI-specific configuration, loaded from `tui_config.toml` in the data dir.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TuiConfig {
    /// Theme settings.
    pub theme: ThemeConfig,
    /// Search/library defaults.
    pub search: SearchConfig,
}

/// Theme configuration subset.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeConfig {
    /// Whether to use 256-color mode instead of truecolor.
    pub color_256: bool,
}

/// Search defaults for the TUI.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchConfig {
    /// Default semantic ratio (0.0 = pure keyword, 1.0 = pure semantic).
    pub semantic_ratio: f32,
    /// Enable typo correction in search queries.
    pub typo_correction: bool,
    /// Enable synonym expansion in search queries.
    pub synonym_expansion: bool,
}

impl Default for TuiConfig {
    fn default() -> Self {
        Self {
            theme: ThemeConfig::default(),
            search: SearchConfig::default(),
        }
    }
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self { color_256: false }
    }
}

impl Default for SearchConfig {
    fn default() -> Self {
        Self {
            semantic_ratio: 0.7,
            typo_correction: true,
            synonym_expansion: true,
        }
    }
}

/// Load TUI configuration from disk, falling back to defaults.
pub fn load_tui_config() -> TuiConfig {
    let path = data_dir().join("tui_config.toml");
    if path.exists() {
        match std::fs::read_to_string(&path) {
            Ok(content) => match toml::from_str(&content) {
                Ok(config) => return config,
                Err(e) => {
                    tracing::warn!("Failed to parse tui_config.toml: {}", e);
                }
            },
            Err(e) => {
                tracing::warn!("Failed to read tui_config.toml: {}", e);
            }
        }
    }
    TuiConfig::default()
}

/// Save TUI configuration to disk.
pub fn save_tui_config(config: &TuiConfig) -> std::io::Result<()> {
    let path = data_dir().join("tui_config.toml");
    let content =
        toml::to_string_pretty(config).map_err(|e| std::io::Error::other(e.to_string()))?;
    std::fs::write(path, content)
}
