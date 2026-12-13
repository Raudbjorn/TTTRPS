# Design: Service Layer Extraction

## Overview

This document describes the technical architecture for extracting business logic from `commands/` into a shared `services/` module. The goal is a thin, Tauri-independent orchestration layer that both Tauri commands and the ratatui TUI can call.

---

## Design Principles

1. **Services are orchestrators, not logic owners** — They compose core functions, not duplicate them
2. **Explicit dependencies** — No global state; all stores/managers passed as parameters
3. **Typed errors** — `thiserror` enums, not `String`
4. **Event-agnostic I/O** — Channels for streaming, not `app_handle.emit()`
5. **One service per domain** — Each file <300 lines; split if it grows

---

## Module Structure

```
src-tauri/src/
├── services/
│   ├── mod.rs              # Re-exports all services
│   ├── context.rs          # ServiceContext struct + common types
│   ├── error.rs            # ServiceError enum (top-level)
│   ├── oauth.rs            # OAuth flows, CSRF, callbacks
│   ├── chat.rs             # System prompt assembly, message building, streaming
│   ├── npc.rs              # NPC conversations, modes, prompt builders, chat locks
│   ├── search.rs           # Search routing, filter building, result formatting
│   ├── rag.rs              # RAG context + LLM orchestration
│   ├── voice.rs            # Synthesis queue, playback, credential lifecycle
│   ├── combat.rs           # Condition parsing, template resolution, state validation
│   ├── campaign.rs         # Versioning orchestration, rollback, auto-snapshots
│   ├── personality.rs      # Blending, context detection, template inheritance
│   └── generation.rs       # Character/location generation with AI fallback
├── commands/               # Tauri IPC handlers (thin wrappers after extraction)
│   └── ...
├── core/                   # Domain logic (unchanged)
│   └── ...
└── tui/                    # ratatui TUI (calls services/ directly)
    └── ...
```

---

## Core Types

### ServiceContext

Bundles commonly-needed references so services don't take 8+ parameters:

```rust
// services/context.rs

/// Shared references for service calls. Not owned — borrow from AppState/TuiApp.
pub struct ServiceContext<'a> {
    pub database: &'a Database,
    pub llm_router: &'a AsyncRwLock<LLMRouter>,
    pub credentials: &'a CredentialManager,
    pub session_manager: &'a SessionManager,
    pub campaign_manager: &'a CampaignManager,
    pub personality_store: &'a PersonalityStore,
    pub template_store: &'a TemplateStore,
    pub voice_manager: &'a AsyncRwLock<VoiceManager>,
    pub query_pipeline: &'a AsyncRwLock<Option<QueryPipeline>>,
    pub surreal_storage: Option<&'a SurrealStorage>,
}

/// Smaller context for services that only need a few deps.
/// Avoids forcing callers to construct the full ServiceContext.
pub struct SearchContext<'a> {
    pub surreal_storage: &'a SurrealStorage,
    pub query_pipeline: Option<&'a QueryPipeline>,
    pub llm_router: &'a AsyncRwLock<LLMRouter>,
}
```

Both `AppState` (Tauri) and `TuiApp` (ratatui) implement `Into<ServiceContext>`:

```rust
impl AppState {
    pub fn service_context(&self) -> ServiceContext<'_> {
        ServiceContext {
            database: &self.database,
            llm_router: &self.llm_router,
            // ...
        }
    }
}
```

### ServiceError

Top-level error type that domain-specific errors convert into:

```rust
// services/error.rs

#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    #[error("OAuth error: {0}")]
    OAuth(#[from] OAuthServiceError),

    #[error("Chat error: {0}")]
    Chat(#[from] ChatServiceError),

    #[error("Search error: {0}")]
    Search(#[from] SearchServiceError),

    #[error("Voice error: {0}")]
    Voice(#[from] VoiceServiceError),

    #[error("Combat error: {0}")]
    Combat(#[from] CombatServiceError),

    #[error("Campaign error: {0}")]
    Campaign(#[from] CampaignServiceError),

    #[error("NPC error: {0}")]
    Npc(#[from] NpcServiceError),

    #[error("Personality error: {0}")]
    Personality(#[from] PersonalityServiceError),

    #[error("Generation error: {0}")]
    Generation(#[from] GenerationServiceError),

    #[error("Internal error: {0}")]
    Internal(String),
}

// Tauri command boundary conversion
impl From<ServiceError> for String {
    fn from(e: ServiceError) -> String {
        e.to_string()
    }
}
```

---

## Service Designs

### 1. OAuth Service (`services/oauth.rs`)

**Extracted from**: `commands/oauth/claude.rs`, `commands/oauth/gemini.rs`, `commands/oauth/copilot.rs`

```rust
// services/oauth.rs

#[derive(Debug, thiserror::Error)]
pub enum OAuthServiceError {
    #[error("State mismatch: expected {expected}, got {received}")]
    StateMismatch { expected: String, received: String },

    #[error("No pending OAuth flow — callback rejected")]
    NoPendingFlow,

    #[error("Missing state parameter for CSRF verification")]
    MissingState,

    #[error("Device code expired")]
    DeviceCodeExpired,

    #[error("Authorization denied by user")]
    AuthorizationDenied,

    #[error("OAuth provider error: {0}")]
    Provider(String),

    #[error("Callback server error: {0}")]
    CallbackServer(String),
}

/// Parse code#state format from OAuth callbacks.
/// Returns (code, optional_embedded_state).
pub fn parse_callback_code(raw: &str) -> (String, Option<String>) {
    if let Some(hash_pos) = raw.find('#') {
        let (code, rest) = raw.split_at(hash_pos);
        let state = if rest.len() > 1 {
            Some(rest[1..].to_string())
        } else {
            None
        };
        (code.to_string(), state)
    } else {
        (raw.to_string(), None)
    }
}

/// CSRF state validator with atomic check-and-clear (TOCTOU-safe).
pub async fn validate_csrf_state(
    pending_state: &AsyncRwLock<Option<String>>,
    received_state: Option<&str>,
) -> Result<(), OAuthServiceError> {
    let mut pending = pending_state.write().await;
    match pending.take() {
        Some(expected) => match received_state {
            Some(received) if received == expected => Ok(()),
            Some(received) => Err(OAuthServiceError::StateMismatch {
                expected,
                received: received.to_string(),
            }),
            None => Err(OAuthServiceError::MissingState),
        },
        None => Err(OAuthServiceError::NoPendingFlow),
    }
}

/// Credential lifecycle: separate runtime config (unmasked) from disk config (masked).
pub fn split_config_secrets<C: HasSecrets>(
    config: C,
    credentials: &CredentialManager,
) -> Result<(C, C), OAuthServiceError> {
    let mut runtime = config.clone();
    runtime.unmask_from_keyring(credentials)?;
    let mut disk = config;
    disk.mask_secrets();
    Ok((runtime, disk))
}
```

**Command after extraction** becomes:

```rust
// commands/oauth/claude.rs (thin wrapper)

#[tauri::command]
pub async fn complete_claude_oauth(
    code: String,
    oauth_state: Option<String>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let (actual_code, embedded_state) = services::oauth::parse_callback_code(&code);
    let final_state = embedded_state.or(oauth_state);

    services::oauth::validate_csrf_state(
        &state.claude.pending_oauth_state,
        final_state.as_deref(),
    ).await.map_err(|e| e.to_string())?;

    state.claude.client.read().await
        .as_ref()
        .ok_or("Claude client not initialized")?
        .complete_oauth_flow(&actual_code, final_state.as_deref())
        .await
        .map_err(|e| e.to_string())
}
```

---

### 2. Chat Service (`services/chat.rs`)

**Extracted from**: `commands/llm/chat.rs`, `commands/llm/streaming.rs`

```rust
// services/chat.rs

use crate::core::llm::router::types::{ChatMessage, ChatRequest, ChatChunk};

/// Default system prompt when no personality is configured.
pub const DEFAULT_TTRPG_PROMPT: &str =
    "You are a knowledgeable TTRPG assistant helping Game Masters \
     run tabletop roleplaying game sessions. You provide rules references, \
     creative suggestions, and help manage game state.";

/// Build a system prompt from personality profile or default.
pub async fn build_system_prompt(
    personality_id: Option<&str>,
    personality_store: &PersonalityStore,
    custom_default: Option<&str>,
) -> String {
    if let Some(pid) = personality_id {
        if let Ok(Some(profile)) = personality_store.get(pid) {
            let prompt = profile.to_system_prompt();
            if !prompt.is_empty() {
                return prompt;
            }
        }
    }
    custom_default.unwrap_or(DEFAULT_TTRPG_PROMPT).to_string()
}

/// Assemble messages in the correct order for LLM consumption.
/// System prompt first, then context items as User messages, then user message last.
pub fn build_messages(
    system_prompt: &str,
    context: &[String],
    user_message: &str,
) -> Vec<ChatMessage> {
    let mut messages = Vec::with_capacity(2 + context.len());
    messages.push(ChatMessage::system(system_prompt));
    for ctx in context {
        messages.push(ChatMessage::user(ctx));
    }
    messages.push(ChatMessage::user(user_message));
    messages
}

/// Event-agnostic streaming abstraction.
#[derive(Debug, Clone, Serialize)]
pub enum StreamEvent {
    Chunk { index: u32, content: String },
    Done { total_chunks: u32, total_bytes: usize },
    Error { message: String },
}

/// Start a streaming chat, returning a channel receiver.
/// Caller decides how to consume: Tauri emits events, TUI reads channel.
pub async fn stream_chat(
    llm_router: &LLMRouter,
    request: ChatRequest,
) -> Result<mpsc::Receiver<StreamEvent>, ChatServiceError> {
    let (tx, rx) = mpsc::channel(64);
    let mut llm_rx = llm_router.stream_chat(request).await
        .map_err(|e| ChatServiceError::StreamStart(e.to_string()))?;

    tokio::spawn(async move {
        let mut chunk_index: u32 = 0;
        let mut total_bytes: usize = 0;

        while let Some(chunk_result) = llm_rx.recv().await {
            match chunk_result {
                Ok(chunk) => {
                    chunk_index += 1;
                    total_bytes += chunk.content.len();
                    let _ = tx.send(StreamEvent::Chunk {
                        index: chunk_index,
                        content: chunk.content,
                    }).await;
                }
                Err(e) => {
                    let _ = tx.send(StreamEvent::Error {
                        message: e.to_string(),
                    }).await;
                    return;
                }
            }
        }

        let _ = tx.send(StreamEvent::Done {
            total_chunks: chunk_index,
            total_bytes,
        }).await;
    });

    Ok(rx)
}
```

---

### 3. NPC Conversation Service (`services/npc.rs`)

**Extracted from**: `commands/npc/conversations.rs` (lines 508-727)

```rust
// services/npc.rs

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

/// NPC conversation mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NpcChatMode {
    About,  // DM assistant: develop NPC backstory/personality
    Voice,  // Roleplay: AI speaks as NPC in first person
}

impl NpcChatMode {
    pub fn parse(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "about" => Self::About,
            "voice" | "as" => Self::Voice,
            _ => Self::Voice,
        }
    }
}

/// Extended NPC data deserialized from npc.data_json.
#[derive(Debug, Default, Deserialize)]
pub struct NpcExtendedData {
    pub background: Option<String>,
    pub personality_traits: Option<String>,
    pub motivations: Option<String>,
    pub secrets: Option<String>,
    pub appearance: Option<String>,
    pub speaking_style: Option<String>,
}

impl NpcExtendedData {
    pub fn from_json(json: Option<&str>) -> Self {
        json.and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default()
    }
}

/// Build NPC system prompt for the given mode.
pub fn build_npc_prompt(
    npc_name: &str,
    npc_role: Option<&str>,
    extended: &NpcExtendedData,
    personality_prompt: Option<&str>,
    gm_notes: Option<&str>,
    mode: NpcChatMode,
) -> String {
    // Implementation extracted from commands/npc/conversations.rs:528-677
    // Both build_about_mode_prompt() and build_voice_mode_prompt()
    // unified behind the mode parameter
    todo!("Extract from commands/npc/conversations.rs")
}

/// Per-NPC chat lock manager. Prevents concurrent chats with the same NPC.
pub struct ChatLockManager {
    locks: Mutex<HashMap<String, Arc<Mutex<()>>>>,
}

impl ChatLockManager {
    pub fn new() -> Self {
        Self { locks: Mutex::new(HashMap::new()) }
    }

    pub async fn acquire(&self, npc_id: &str) -> Arc<Mutex<()>> {
        let mut map = self.locks.lock().await;
        map.entry(npc_id.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
    }
}
```

---

### 4. Search Service (`services/search.rs`)

**Extracted from**: `commands/search/surrealdb.rs`, `commands/search/query.rs`

```rust
// services/search.rs

/// Unified search that routes to hybrid or keyword based on embedding availability.
pub async fn search(
    db: &Surreal<Db>,
    query: &str,
    embedding: Option<Vec<f32>>,
    options: SearchOptions,
) -> Result<SearchResponse, SearchServiceError> {
    // Validate embedding dimensions if present
    if let Some(ref emb) = embedding {
        if !emb.is_empty() && emb.len() != 768 {
            return Err(SearchServiceError::InvalidEmbeddingDimensions {
                expected: 768,
                got: emb.len(),
            });
        }
    }

    // Build filter
    let filter = SearchFilterBuilder::new()
        .content_type(options.content_type.as_deref())
        .library_item(options.library_item.as_deref())
        .page_range(options.page_min, options.page_max)
        .build();
    let filter_str = filter.as_ref().and_then(|f| f.to_surql());

    // Route to appropriate search type
    let has_embedding = embedding.as_ref().map(|e| !e.is_empty()).unwrap_or(false);
    let (results, search_type) = if has_embedding {
        let config = HybridSearchConfig::from_semantic_ratio(
            options.semantic_ratio.unwrap_or(0.5)
        ).with_limit(options.limit);

        let res = hybrid_search(db, query, embedding.unwrap(), &config, filter_str.as_deref())
            .await
            .map_err(|e| SearchServiceError::Engine(e.to_string()))?;
        (res, "hybrid")
    } else {
        let res = fulltext_search(db, query, options.limit, filter_str.as_deref())
            .await
            .map_err(|e| SearchServiceError::Engine(e.to_string()))?;
        (res, "keyword")
    };

    Ok(SearchResponse {
        hits: results.into_iter().map(Into::into).collect(),
        total_hits: results.len(),
        search_type: search_type.to_string(),
        query: query.to_string(),
        // ... hints, timing
    })
}

/// Deduplicate and rank suggestions by length.
pub fn post_process_suggestions(
    raw: Vec<String>,
    prefix: &str,
    limit: usize,
) -> Vec<String> {
    let prefix_lower = prefix.to_lowercase();
    let mut suggestions: Vec<String> = raw.into_iter()
        .flat_map(|content| {
            content.split(|c: char| !c.is_alphanumeric())
                .filter(|w| w.len() >= prefix.len())
                .filter(|w| w.to_lowercase().starts_with(&prefix_lower))
                .map(|w| w.to_lowercase())
                .collect::<Vec<_>>()
        })
        .collect();
    suggestions.sort();
    suggestions.dedup();
    suggestions.sort_by_key(|s| s.len());
    suggestions.truncate(limit);
    suggestions
}

/// Multi-name field extraction with fallbacks (Meilisearch compatibility).
pub fn extract_content_field(doc: &serde_json::Map<String, Value>) -> String {
    doc.get("content")
        .or_else(|| doc.get("text"))
        .or_else(|| doc.get("body"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}
```

---

### 5. Voice Service (`services/voice.rs`)

**Extracted from**: `commands/voice/queue.rs`, `commands/voice/synthesis.rs`, `commands/voice/config.rs`

```rust
// services/voice.rs

use std::sync::atomic::{AtomicBool, Ordering};

/// Global queue processing guard. Prevents concurrent queue workers.
static QUEUE_PROCESSING: AtomicBool = AtomicBool::new(false);

/// RAII guard that resets QUEUE_PROCESSING on drop (including panic).
pub struct QueueGuard;

impl QueueGuard {
    /// Try to acquire the guard. Returns None if queue is already processing.
    pub fn try_acquire() -> Option<Self> {
        QUEUE_PROCESSING
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .ok()
            .map(|_| Self)
    }
}

impl Drop for QueueGuard {
    fn drop(&mut self) {
        QUEUE_PROCESSING.store(false, Ordering::SeqCst);
    }
}

/// Synthesize speech and play audio without blocking the async runtime.
pub async fn synthesize_and_play(
    voice_manager: &AsyncRwLock<VoiceManager>,
    request: SynthesisRequest,
) -> Result<(), VoiceServiceError> {
    // 1. Synthesize (async, hold lock only during synthesis)
    let audio_path = {
        let manager = voice_manager.read().await;
        manager.synthesize(request).await
            .map_err(|e| VoiceServiceError::Synthesis(e.to_string()))?
            .audio_path
    }; // Lock released before blocking I/O

    // 2. Read file (blocking)
    let audio_data = tokio::task::spawn_blocking(move || std::fs::read(&audio_path))
        .await
        .map_err(|e| VoiceServiceError::Internal(e.to_string()))?
        .map_err(|e| VoiceServiceError::FileRead(e.to_string()))?;

    // 3. Play audio (blocking)
    tokio::task::spawn_blocking(move || {
        play_audio_blocking(&audio_data)
    })
    .await
    .map_err(|e| VoiceServiceError::Internal(e.to_string()))?
    .map_err(|e| VoiceServiceError::Playback(e.to_string()))
}
```

---

### 6. Combat Service (`services/combat.rs`)

**Extracted from**: `commands/combat/conditions.rs` (deduplicated)

```rust
// services/combat.rs

/// Parse condition duration from string type + optional value.
/// Unifies the two duplicated implementations in commands/combat/conditions.rs.
pub fn parse_condition_duration(
    duration_type: Option<&str>,
    duration_value: Option<u32>,
    save_type: Option<&str>,
    save_dc: Option<u32>,
) -> Option<ConditionDuration> {
    match duration_type? {
        "turns" => Some(ConditionDuration::Turns(duration_value.unwrap_or(1))),
        "rounds" => Some(ConditionDuration::Rounds(duration_value.unwrap_or(1))),
        "minutes" => Some(ConditionDuration::Minutes(duration_value.unwrap_or(1))),
        "hours" => Some(ConditionDuration::Hours(duration_value.unwrap_or(1))),
        "end_of_next_turn" => Some(ConditionDuration::EndOfNextTurn),
        "start_of_next_turn" => Some(ConditionDuration::StartOfNextTurn),
        "end_of_source_turn" => Some(ConditionDuration::EndOfSourceTurn),
        "until_save" => Some(ConditionDuration::UntilSave {
            save_type: save_type.unwrap_or("CON").to_string(),
            dc: save_dc.unwrap_or(10),
            timing: SaveTiming::EndOfTurn,
        }),
        "until_removed" | _ => Some(ConditionDuration::UntilRemoved),
    }
}

/// Resolve a condition: use template if available, create custom otherwise.
pub fn resolve_condition(
    name: &str,
    duration: Option<ConditionDuration>,
) -> AdvancedCondition {
    ConditionTemplates::by_name(name).unwrap_or_else(|| {
        AdvancedCondition::new(
            name,
            format!("Custom condition: {}", name),
            duration.clone().unwrap_or(ConditionDuration::UntilRemoved),
        )
    })
}
```

---

## Migration Strategy

### How Commands Change

Before (full orchestration in command):
```rust
#[tauri::command]
pub async fn stream_npc_chat(
    npc_id: String,
    message: String,
    mode: String,
    stream_id: Option<String>,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<String, String> {
    // 50 lines of NPC data assembly
    // 30 lines of system prompt building
    // 20 lines of message ordering
    // 40 lines of streaming with app_handle.emit()
}
```

After (thin wrapper calling services):
```rust
#[tauri::command]
pub async fn stream_npc_chat(
    npc_id: String,
    message: String,
    mode: String,
    stream_id: Option<String>,
    state: State<'_, AppState>,
    app_handle: AppHandle,
) -> Result<String, String> {
    let ctx = state.service_context();
    let mode = services::npc::NpcChatMode::parse(&mode);
    let stream_id = stream_id.unwrap_or_else(|| Uuid::new_v4().to_string());

    // Lock for this NPC
    let lock = ctx.npc_chat_locks.acquire(&npc_id).await;
    let _guard = lock.lock().await;

    // Build prompt (service)
    let npc = ctx.database.get_npc(&npc_id).await.map_err(|e| e.to_string())?;
    let extended = services::npc::NpcExtendedData::from_json(npc.data_json.as_deref());
    let system_prompt = services::npc::build_npc_prompt(
        &npc.name, npc.role.as_deref(), &extended, None, None, mode,
    );

    // Build messages (service)
    let messages = services::chat::build_messages(&system_prompt, &[], &message);
    let request = ChatRequest::new(messages);

    // Stream (service returns channel, we bridge to Tauri events)
    let llm_router = ctx.llm_router.read().await;
    let mut rx = services::chat::stream_chat(&llm_router, request)
        .await.map_err(|e| e.to_string())?;

    let sid = stream_id.clone();
    tokio::spawn(async move {
        while let Some(event) = rx.recv().await {
            let _ = app_handle.emit(&format!("npc-chat-{}", sid), &event);
        }
    });

    Ok(stream_id)
}
```

### TUI Consumption

```rust
// tui/views/npc_chat.rs

async fn send_npc_message(app: &TuiApp, npc_id: &str, message: &str) {
    let mode = services::npc::NpcChatMode::Voice;
    let npc = app.database.get_npc(npc_id).await.unwrap();
    let extended = services::npc::NpcExtendedData::from_json(npc.data_json.as_deref());
    let system_prompt = services::npc::build_npc_prompt(
        &npc.name, npc.role.as_deref(), &extended, None, None, mode,
    );
    let messages = services::chat::build_messages(&system_prompt, &[], message);
    let request = ChatRequest::new(messages);

    let llm_router = app.llm_router.read().await;
    let mut rx = services::chat::stream_chat(&llm_router, request).await.unwrap();

    // TUI consumes channel directly — no Tauri events needed
    while let Some(event) = rx.recv().await {
        match event {
            StreamEvent::Chunk { content, .. } => app.append_to_chat(&content),
            StreamEvent::Done { .. } => break,
            StreamEvent::Error { message } => app.show_error(&message),
        }
    }
}
```

---

## What Does NOT Move to Services

| Stay in Commands | Reason |
|-----------------|--------|
| `State<'_, AppState>` destructuring | Tauri-specific type |
| `app_handle.emit()` calls | Tauri event system |
| `Result<T, String>` return type coercion | Tauri IPC contract |
| Request/response payload serialization | IPC boundary concern |

| Stay in Core | Reason |
|-------------|--------|
| LLM provider implementations | Domain logic |
| Database queries | Data access |
| SurrealDB search functions | Search engine |
| Voice provider implementations | Domain logic |
| Character/location generators | Domain logic |

---

## Testing Strategy

### Service Unit Tests

Each service gets a `#[cfg(test)]` module:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_callback_code_with_state() {
        let (code, state) = parse_callback_code("abc123#mystate");
        assert_eq!(code, "abc123");
        assert_eq!(state, Some("mystate".to_string()));
    }

    #[test]
    fn parse_callback_code_without_state() {
        let (code, state) = parse_callback_code("abc123");
        assert_eq!(code, "abc123");
        assert_eq!(state, None);
    }

    #[test]
    fn parse_callback_code_empty_fragment() {
        let (code, state) = parse_callback_code("abc123#");
        assert_eq!(code, "abc123");
        assert_eq!(state, None);
    }
}
```

### Integration Tests

Services that need async runtime or database:

```rust
#[tokio::test]
async fn csrf_validation_clears_state() {
    let pending = AsyncRwLock::new(Some("expected_state".to_string()));
    validate_csrf_state(&pending, Some("expected_state")).await.unwrap();
    assert!(pending.read().await.is_none()); // State cleared after validation
}

#[tokio::test]
async fn csrf_validation_rejects_mismatch() {
    let pending = AsyncRwLock::new(Some("expected".to_string()));
    let result = validate_csrf_state(&pending, Some("wrong")).await;
    assert!(matches!(result, Err(OAuthServiceError::StateMismatch { .. })));
}
```
