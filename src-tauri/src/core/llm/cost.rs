//! Cost Calculation Module
//!
//! Handles cost estimation and tracking for LLM providers.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CostRate {
    pub input_per_1k: f64,
    pub output_per_1k: f64,
}

impl CostRate {
    pub fn calculate(&self, input_tokens: u32, output_tokens: u32) -> f64 {
        ((input_tokens as f64 / 1000.0) * self.input_per_1k) +
        ((output_tokens as f64 / 1000.0) * self.output_per_1k)
    }
}

pub fn get_provider_costs(provider: &str, model: &str) -> Option<CostRate> {
    // TODO: Load from configuration or external source
    // Hardcoded estimates for now
    match (provider, model) {
        ("openai", "gpt-4o") => Some(CostRate { input_per_1k: 0.005, output_per_1k: 0.015 }),
        ("openai", "gpt-4o-mini") => Some(CostRate { input_per_1k: 0.00015, output_per_1k: 0.0006 }),
        ("claude", m) if m.contains("sonnet") => Some(CostRate { input_per_1k: 0.003, output_per_1k: 0.015 }),
        ("claude", m) if m.contains("haiku") => Some(CostRate { input_per_1k: 0.00025, output_per_1k: 0.00125 }),
        ("claude", m) if m.contains("opus") => Some(CostRate { input_per_1k: 0.015, output_per_1k: 0.075 }),
        _ => None,
    }
}
