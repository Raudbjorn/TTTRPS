//! LLM Router Adapter for Engine's LlmBackend Trait
//!
//! Bridges the engine's `LlmBackend` trait with the application's `LLMRouter`.
//! Converts between engine chat types and router chat types.

use std::sync::Arc;

use async_trait::async_trait;
use futures::stream::BoxStream;
use futures::StreamExt;
use tokio::sync::RwLock as AsyncRwLock;

use crate::core::engine::chat::{ChatResponse as EngineChatResponse, Message, Role, Usage};
use crate::core::engine::llm_backend::LlmBackend;
use crate::core::llm::router::{
    ChatMessage, ChatRequest as RouterChatRequest, LLMRouter, MessageRole,
};

/// Wraps `LLMRouter` to implement the engine's `LlmBackend` trait.
///
/// This adapter converts between engine-level types (`engine::chat::Message`)
/// and router-level types (`router::ChatMessage`, `router::ChatRequest`),
/// then delegates to the router for actual LLM calls.
pub struct RouterLlmBackend {
    router: Arc<AsyncRwLock<LLMRouter>>,
}

impl RouterLlmBackend {
    pub fn new(router: Arc<AsyncRwLock<LLMRouter>>) -> Self {
        Self { router }
    }
}

#[async_trait]
impl LlmBackend for RouterLlmBackend {
    async fn chat(
        &self,
        messages: Vec<Message>,
        system_prompt: Option<String>,
    ) -> Result<EngineChatResponse, String> {
        let router_messages = convert_messages(messages);

        let request = RouterChatRequest::new(router_messages)
            .with_system(system_prompt.unwrap_or_default());

        let router = self.router.read().await;
        let response = router
            .chat(request)
            .await
            .map_err(|e| format!("LLM router error: {}", e))?;

        Ok(EngineChatResponse {
            content: response.content,
            sources: Vec::new(), // Sources are populated by the engine layer
            usage: response.usage.map(|u| Usage {
                prompt_tokens: u.input_tokens,
                completion_tokens: u.output_tokens,
                total_tokens: u.input_tokens + u.output_tokens,
            }),
        })
    }

    async fn chat_stream(
        &self,
        messages: Vec<Message>,
        system_prompt: Option<String>,
    ) -> Result<BoxStream<'static, Result<String, String>>, String> {
        let router_messages = convert_messages(messages);

        let request = RouterChatRequest::new(router_messages)
            .with_system(system_prompt.unwrap_or_default());

        let router = self.router.read().await;
        let receiver = router
            .stream_chat(request)
            .await
            .map_err(|e| format!("LLM router stream error: {}", e))?;

        // Convert mpsc::Receiver<Result<ChatChunk>> -> BoxStream<Result<String, String>>
        let stream = tokio_stream::wrappers::ReceiverStream::new(receiver).map(|chunk_result| {
            chunk_result
                .map(|chunk| chunk.content)
                .map_err(|e| format!("Stream chunk error: {}", e))
        });

        Ok(Box::pin(stream))
    }
}

/// Convert engine `Message` list to router `ChatMessage` list.
fn convert_messages(messages: Vec<Message>) -> Vec<ChatMessage> {
    messages
        .into_iter()
        .map(|m| ChatMessage {
            role: match m.role {
                Role::System => MessageRole::System,
                Role::User => MessageRole::User,
                Role::Assistant => MessageRole::Assistant,
                Role::Tool => MessageRole::User, // Router doesn't have Tool role; map to User
            },
            content: m.content,
            images: None,
            name: None,
            tool_calls: None,
            tool_call_id: m.tool_call_id,
        })
        .collect()
}
