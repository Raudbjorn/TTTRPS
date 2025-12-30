use crate::core::llm::types::*;
use crate::core::llm::streaming::{LLMStream, StreamEvent, StreamUsage};
use reqwest::Client;
use std::time::Duration;
use serde_json::json;
use futures::StreamExt;
use tokio::sync::mpsc;
use bytes::Bytes;

pub struct OpenAIClient {
    client: Client,
    api_key: String,
    base_url: String,
    model: String,
    max_tokens: u32,
    organization_id: Option<String>,
}

impl OpenAIClient {
    pub fn new(
        client: Client,
        api_key: String,
        base_url: String,
        model: String,
        max_tokens: u32,
        organization_id: Option<String>,
    ) -> Self {
        Self {
            client,
            api_key,
            base_url,
            model,
            max_tokens,
            organization_id,
        }
    }

    pub async fn chat(&self, request: ChatRequest) -> Result<ChatResponse> {
        let url = format!("{}/chat/completions", self.base_url);

        let mut messages: Vec<serde_json::Value> = Vec::new();

        // Add explicit system prompt if provided
        if let Some(system) = &request.system_prompt {
             messages.push(json!({
                "role": "system",
                "content": system
            }));
        }

        for msg in &request.messages {
            let mut message_obj = json!({
                "role": match msg.role {
                    MessageRole::System => "system",
                    MessageRole::User => "user",
                    MessageRole::Assistant => "assistant",
                    MessageRole::Tool => "tool",
                },
                "content": msg.content
            });

            if let Some(obj) = message_obj.as_object_mut() {
                if let Some(name) = &msg.name {
                    obj.insert("name".to_string(), json!(name));
                }
                if let Some(calls) = &msg.tool_calls {
                     obj.insert("tool_calls".to_string(), json!(calls));
                }
            }
            messages.push(message_obj);
        }

        let mut body = json!({
            "model": self.model,
            "messages": messages,
            "max_tokens": request.max_tokens.unwrap_or(self.max_tokens),
            "temperature": request.temperature.unwrap_or(0.7),
        });

        if let Some(obj) = body.as_object_mut() {
             if let Some(tools) = &request.tools {
                 obj.insert("tools".to_string(), json!(tools));
             }
             if let Some(tool_choice) = &request.tool_choice {
                 obj.insert("tool_choice".to_string(), tool_choice.clone());
             }
        }

        let mut req = self.client.post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .json(&body);

        if let Some(org) = &self.organization_id {
            req = req.header("OpenAI-Organization", org);
        }

        let resp = req.send().await?;

        // Check for rate limits
        if resp.status() == 429 {
            // Extract retry-after if available
            // Note: OpenAI often sends x-ratelimit-reset requests or tokens
            let retry_after = resp.headers()
                .get("Retry-After")
                .and_then(|h| h.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(60); // Default to 60s

            return Err(LLMError::RateLimited { retry_after_secs: retry_after });
        }

        if !resp.status().is_success() {
             let status = resp.status().as_u16();
             let text = resp.text().await.unwrap_or_default();
             return Err(LLMError::ApiError { status, message: text });
        }

        let json: serde_json::Value = resp.json().await?;

        let choice = json["choices"][0].as_object()
            .ok_or_else(|| LLMError::InvalidResponse("Missing choices".to_string()))?;

        let message = choice["message"].as_object()
            .ok_or_else(|| LLMError::InvalidResponse("Missing message".to_string()))?;

        let content = message.get("content").and_then(|c| c.as_str()).unwrap_or("").to_string();

        let tool_calls = if let Some(calls) = message.get("tool_calls").and_then(|c| c.as_array()) {
            Some(serde_json::from_value(serde_json::Value::Array(calls.clone()))?)
        } else {
            None
        };

        Ok(ChatResponse {
            content,
            model: self.model.clone(),
            usage: Some(TokenUsage {
                input_tokens: json["usage"]["prompt_tokens"].as_u64().unwrap_or(0) as u32,
                output_tokens: json["usage"]["completion_tokens"].as_u64().unwrap_or(0) as u32,
            }),
            finish_reason: choice.get("finish_reason").and_then(|r| r.as_str()).map(|s| s.to_string()),
            tool_calls,
        })
    }

    pub async fn chat_stream(&self, request: ChatRequest) -> Result<LLMStream> {
        let url = format!("{}/chat/completions", self.base_url);

        let mut messages: Vec<serde_json::Value> = Vec::new();

        if let Some(system) = &request.system_prompt {
             messages.push(json!({
                "role": "system",
                "content": system
            }));
        }

        for msg in &request.messages {
            let mut message_obj = json!({
                "role": match msg.role {
                    MessageRole::System => "system",
                    MessageRole::User => "user",
                    MessageRole::Assistant => "assistant",
                    MessageRole::Tool => "tool",
                },
                "content": msg.content
            });
            // Skip tools for now in basic stream impl or copy logic if needed
            messages.push(message_obj);
        }

        let body = json!({
            "model": self.model,
            "messages": messages,
            "max_tokens": request.max_tokens.unwrap_or(self.max_tokens),
            "temperature": request.temperature.unwrap_or(0.7),
            "stream": true,
            "stream_options": { "include_usage": true }
        });

        let mut req = self.client.post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .json(&body);

        if let Some(org) = &self.organization_id {
            req = req.header("OpenAI-Organization", org);
        }

        let resp = req.send().await?;

        if !resp.status().is_success() {
             let status = resp.status().as_u16();
             let text = resp.text().await.unwrap_or_default();
             return Err(LLMError::ApiError { status, message: text });
        }

        // Stream processing
        let (tx, rx) = mpsc::channel(100);

        let mut stream = resp.bytes_stream();

        tokio::spawn(async move {
            let mut buffer = String::new();

            while let Some(item) = stream.next().await {
                match item {
                    Ok(bytes) => {
                        let chunk_str = String::from_utf8_lossy(&bytes);
                        buffer.push_str(&chunk_str);

                        while let Some(pos) = buffer.find('\n') {
                            let line = buffer[..pos].trim().to_string();
                            buffer.drain(..pos + 1);

                            if line.is_empty() { continue; }

                            if let Some(data) = line.strip_prefix("data: ") {
                                if data == "[DONE]" {
                                    let _ = tx.send(Ok(StreamEvent::Done)).await;
                                    return;
                                }

                                if let Ok(json) = serde_json::from_str::<serde_json::Value>(data) {
                                    // Check for usage
                                    if let Some(usage) = json.get("usage") {
                                        let input = usage["prompt_tokens"].as_u64().unwrap_or(0) as u32;
                                        let output = usage["completion_tokens"].as_u64().unwrap_or(0) as u32;
                                        let _ = tx.send(Ok(StreamEvent::Usage(StreamUsage { input_tokens: input, output_tokens: output }))).await;
                                    }

                                    // Check for content delta
                                    if let Some(choices) = json["choices"].as_array() {
                                        if let Some(choice) = choices.first() {
                                            if let Some(delta) = choice["delta"].as_object() {
                                                if let Some(content) = delta.get("content").and_then(|c| c.as_str()) {
                                                    if !content.is_empty() {
                                                        let _ = tx.send(Ok(StreamEvent::Chunk(content.to_string()))).await;
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(Err(LLMError::HttpError(e))).await;
                        return;
                    }
                }
            }
        });

        Ok(Box::pin(tokio_stream::wrappers::ReceiverStream::new(rx)))
    }

    pub async fn embed(&self, text: &str) -> Result<EmbeddingResponse> {
        let url = format!("{}/embeddings", self.base_url);

        let req = self.client.post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .json(&json!({
                "model": "text-embedding-3-small", // Default or move to config
                "input": text
            }));

        let resp = req.send().await?;

        if !resp.status().is_success() {
             let status = resp.status().as_u16();
             let text = resp.text().await.unwrap_or_default();
             return Err(LLMError::ApiError { status, message: text });
        }

        let json: serde_json::Value = resp.json().await?;

        let embedding: Vec<f32> = json["data"][0]["embedding"]
            .as_array()
            .ok_or_else(|| LLMError::InvalidResponse("Missing embedding".to_string()))?
            .iter()
            .map(|v| v.as_f64().unwrap_or(0.0) as f32)
            .collect();

        Ok(EmbeddingResponse {
            embedding,
            model: "text-embedding-3-small".to_string(), // TODO: Make configurable
            dimensions: 1536,
        })
    }
}
