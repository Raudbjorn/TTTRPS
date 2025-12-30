use serde::{Deserialize, Serialize};
use futures::Stream;
use std::pin::Pin;
use tokio::sync::mpsc;
use crate::core::llm::types::LLMError;

/// Event emitted during an LLM stream
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum StreamEvent {
    /// A text chunk from the model
    #[serde(rename = "chunk")]
    Chunk(String),

    /// An error occurred during generation
    #[serde(rename = "error")]
    Error(String),

    /// Usage statistics (final event)
    #[serde(rename = "usage")]
    Usage(StreamUsage),

    /// Generation completed
    #[serde(rename = "done")]
    Done,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamUsage {
    pub input_tokens: u32,
    pub output_tokens: u32,
}

/// A pinned box stream of StreamEvents
pub type LLMStream = Pin<Box<dyn Stream<Item = Result<StreamEvent, LLMError>> + Send>>;

/// Trait for handling stream chunks from different providers
pub trait StreamHandler: Send + Sync {
    fn handle_chunk(&self, chunk: &[u8]) -> Option<StreamEvent>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stream_event_serialization() {
        let chunk = StreamEvent::Chunk("Hello".to_string());
        let json = serde_json::to_string(&chunk).unwrap();
        assert_eq!(json, r#"{"type":"chunk","data":"Hello"}"#);

        let error = StreamEvent::Error("Something went wrong".to_string());
        let json = serde_json::to_string(&error).unwrap();
        assert_eq!(json, r#"{"type":"error","data":"Something went wrong"}"#);
        
        let done = StreamEvent::Done;
        let json_done = serde_json::to_string(&done).unwrap();
        // Option/Unit structs serialization varies, check expected output
        assert!(json_done.contains(r#""type":"done"#));
    }
}
