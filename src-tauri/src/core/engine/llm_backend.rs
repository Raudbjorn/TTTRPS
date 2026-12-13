//! LLM Backend Trait for Engine Chat Completion
//!
//! Defines a minimal trait that allows the embedded search engine to call
//! LLM providers without depending on the concrete `LLMRouter` types.
//! The engine module stays decoupled; the application wires in a concrete
//! implementation (e.g. one that wraps the LLM router) at startup.

use async_trait::async_trait;
use futures::stream::BoxStream;

use super::chat::{ChatResponse, Message};

/// A backend capable of performing LLM chat completions.
///
/// The engine calls this to generate responses after it has retrieved
/// RAG context from the search index. Implementations convert between
/// engine types and their native provider types internally.
#[async_trait]
pub trait LlmBackend: Send + Sync {
    /// Perform a non-streaming chat completion.
    ///
    /// # Arguments
    ///
    /// * `messages` - Conversation history (user/assistant turns)
    /// * `system_prompt` - Optional system prompt (typically contains RAG context)
    ///
    /// # Returns
    ///
    /// A `ChatResponse` with the generated content and optional usage stats.
    async fn chat(
        &self,
        messages: Vec<Message>,
        system_prompt: Option<String>,
    ) -> std::result::Result<ChatResponse, String>;

    /// Perform a streaming chat completion.
    ///
    /// Returns a stream of string deltas. The final item should be an empty
    /// string or the stream simply ends.
    async fn chat_stream(
        &self,
        messages: Vec<Message>,
        system_prompt: Option<String>,
    ) -> std::result::Result<BoxStream<'static, std::result::Result<String, String>>, String>;
}

/// A no-op backend that always returns an error.
///
/// Used as the default when no LLM backend has been configured.
pub struct NoOpLlmBackend;

#[async_trait]
impl LlmBackend for NoOpLlmBackend {
    async fn chat(
        &self,
        _messages: Vec<Message>,
        _system_prompt: Option<String>,
    ) -> std::result::Result<ChatResponse, String> {
        Err("No LLM backend configured. Register a provider first.".to_string())
    }

    async fn chat_stream(
        &self,
        _messages: Vec<Message>,
        _system_prompt: Option<String>,
    ) -> std::result::Result<BoxStream<'static, std::result::Result<String, String>>, String> {
        Err("No LLM backend configured. Register a provider first.".to_string())
    }
}
