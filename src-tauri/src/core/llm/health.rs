//! LLM Health Check Module

use crate::core::llm::client::LLMClient;

pub async fn check_provider_health(client: &LLMClient) -> bool {
    client.health_check().await.unwrap_or(false)
}
