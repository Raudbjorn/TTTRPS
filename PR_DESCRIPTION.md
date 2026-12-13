# Refactor LLM Client and Implement Streaming

## Summary
Refactored the LLM client architecture to support modular providers and implemented streaming responses for OpenAI and compatible providers.

## Key Changes
- **Modular Architecture**: Extracted OpenAI implementation into `src-tauri/src/core/llm/providers/openai.rs`.
- **Streaming Support**: Added `chat_stream` to `LLMClient`, `LLMRouter`, and `OpenAIClient`.
- **Backend Command**: Added `chat_stream` Tauri command emitting `llm-stream` events to the frontend.
- **Type Safety**: Centralized LLM types in `src-tauri/src/core/llm/types.rs` and fixed missing struct fields.
- **Testing**: Added unit tests for SSE parsing and streaming events.

## Modules Affected
- `src-tauri/src/core/llm/client.rs`: Refactored to delegate to `OpenAIClient` and added streaming interface.
- `src-tauri/src/core/llm/router.rs`: Added streaming with fallback support.
- `src-tauri/src/core/llm/providers/openai.rs`: New module with chat, embed, and chat_stream support.
- `src-tauri/src/commands.rs`: Updated to support `chat_stream` and strict type checking.
- `src-tauri/src/core/npc_gen.rs`: Updated to match new `ChatRequest` fields.

## Status
- All tests passing.
- Backward compatibility maintained for `chat` command.
- Streaming enabled for OpenAI, OpenRouter, Mistral, Groq, Together, DeepSeek.
