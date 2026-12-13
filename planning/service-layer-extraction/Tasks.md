# Tasks: Service Layer Extraction

## Overview

Implementation tasks for extracting business logic from `commands/` into a shared `services/` module. Tasks are sequenced to enable incremental progress: foundation first, then highest-impact domains, then remaining domains, then command thinning.

**Estimated Total**: ~32 hours (~4 working days)

---

## Phase 1: Foundation (~3 hours)

### 1.1 Module Structure

- [ ] **1.1.1** Create `src-tauri/src/services/mod.rs` with module declarations
  - Declare all service submodules
  - Re-export key types for ergonomic imports
  - _Requirements: FR-1.1_

- [ ] **1.1.2** Create `src-tauri/src/services/error.rs`
  - Define `ServiceError` top-level enum with `#[from]` variants
  - Implement `From<ServiceError> for String` for Tauri boundary
  - _Requirements: FR-1.2, NFR-2_

- [ ] **1.1.3** Create `src-tauri/src/services/context.rs`
  - Define `ServiceContext<'a>` struct with references to all shared state
  - Define domain-specific sub-contexts (`SearchContext`, `ChatContext`, etc.)
  - Implement `AppState::service_context(&self) -> ServiceContext<'_>`
  - Implement `TuiApp::service_context(&self) -> ServiceContext<'_>` (or equivalent)
  - _Requirements: FR-1.1, FR-1.2_

- [ ] **1.1.4** Wire `services` module into `src-tauri/src/lib.rs`
  - Add `pub mod services;`
  - Verify `cargo check` passes with empty service modules
  - _Requirements: NFR-4_

---

## Phase 2: OAuth & Credentials (~5 hours)

**Rationale**: This is the domain where the bug was actually discovered. Highest confidence in ROI.

### 2.1 OAuth Core Services

- [ ] **2.1.1** Implement `services::oauth::parse_callback_code()`
  - Extract from `commands/oauth/claude.rs:569-584`
  - Handle `code#state`, `code#`, and plain `code` formats
  - Unit tests: all three formats + empty string edge case
  - _Requirements: FR-2.1_

- [ ] **2.1.2** Implement `services::oauth::validate_csrf_state()`
  - Extract TOCTOU-safe pattern from `commands/oauth/gemini.rs:348-384`
  - Use `write().await` + `.take()` for atomic check-and-clear
  - Define `OAuthServiceError` variants: `StateMismatch`, `NoPendingFlow`, `MissingState`
  - Unit tests: match, mismatch, missing state, no pending flow
  - _Requirements: FR-2.2_

- [ ] **2.1.3** Implement `services::oauth::classify_copilot_error()`
  - Replace string matching with structured error classification
  - Define `CopilotAuthStatus` enum: `Expired`, `Denied`, `Error(String)`
  - Unit tests: each error message variant
  - _Requirements: FR-2.3_

### 2.2 Credential Lifecycle

- [ ] **2.2.1** Implement `services::oauth::split_config_secrets()`
  - Extract credential masking from `commands/voice/config.rs:28-68`
  - Generic over `HasSecrets` trait (voice config, LLM config both implement)
  - Returns `(runtime_config, disk_config)` tuple
  - Unit tests: unmask from keyring, mask for disk, empty key handling
  - _Requirements: FR-2.5_

### 2.3 Callback Server Orchestration

- [ ] **2.3.1** Implement `services::oauth::OAuthOrchestrator`
  - Extract from `commands/oauth/gemini.rs:650-739`
  - Coordinates: start flow -> launch callback server -> wait -> validate -> complete
  - Timeout handling with configurable duration
  - Returns `Result<TokenInfo>`, not Tauri-specific response types
  - _Requirements: FR-2.4_

### 2.4 Command Migration

- [ ] **2.4.1** Rewrite `commands/oauth/claude.rs::complete_claude_oauth()` to call services
  - Replace inline `code#state` parsing with `services::oauth::parse_callback_code()`
  - Replace inline state check with `services::oauth::validate_csrf_state()`
  - Verify identical IPC contract (same parameters, same return type)
  - _Requirements: NFR-3_

- [ ] **2.4.2** Rewrite `commands/oauth/gemini.rs` OAuth commands to call services
  - Replace inline parsing and validation
  - Replace `gemini_oauth_with_callback()` to use `OAuthOrchestrator`
  - _Requirements: NFR-3_

- [ ] **2.4.3** Rewrite `commands/oauth/copilot.rs` polling to use structured errors
  - Replace string matching with `classify_copilot_error()`
  - _Requirements: NFR-3_

---

## Phase 3: LLM, Chat & NPC (~10 hours)

**Rationale**: Largest volume of trapped logic (~500 lines). Directly impacts TUI chat and NPC features.

### 3.1 Chat Services

- [ ] **3.1.1** Implement `services::chat::build_system_prompt()`
  - Extract from `commands/llm/chat.rs:29-41`
  - Personality store lookup with fallback chain
  - Define `DEFAULT_TTRPG_PROMPT` constant
  - Unit tests: with personality, without personality, empty prompt
  - _Requirements: FR-3.1_

- [ ] **3.1.2** Implement `services::chat::build_messages()`
  - Extract from `commands/llm/chat.rs:56-86`
  - System first, context items as User, user message last
  - Unit tests: ordering, empty context, multiple context items
  - _Requirements: FR-3.2_

- [ ] **3.1.3** Implement `services::chat::StreamEvent` and `stream_chat()`
  - Define `StreamEvent` enum: `Chunk`, `Done`, `Error`
  - Spawn task that reads from LLM receiver, writes to `mpsc::Sender<StreamEvent>`
  - Handle chunk counting, byte tracking, `[DONE]` detection
  - Unit test: mock receiver, verify event sequence
  - _Requirements: FR-3.3_

### 3.2 NPC Conversation Services

- [ ] **3.2.1** Implement `services::npc::NpcChatMode` enum and parser
  - Extract from `commands/npc/conversations.rs:508-525`
  - Variants: `About`, `Voice`
  - Parse: `"about"` -> About, `"voice"|"as"` -> Voice, default -> Voice
  - Unit tests: all variants + unknown string
  - _Requirements: FR-4.1_

- [ ] **3.2.2** Implement `services::npc::NpcExtendedData`
  - Extract from `commands/npc/conversations.rs:493-506`
  - `from_json(Option<&str>) -> Self` with `unwrap_or_default`
  - Unit tests: valid JSON, invalid JSON, None
  - _Requirements: FR-4.3_

- [ ] **3.2.3** Implement `services::npc::build_npc_prompt()`
  - Extract `build_about_mode_prompt()` from `conversations.rs:528-597`
  - Extract `build_voice_mode_prompt()` from `conversations.rs:600-677`
  - Unify behind `NpcChatMode` parameter
  - Include `### NPC DATA BEGIN/END ###` delimiters
  - Unit tests: about mode output structure, voice mode output structure
  - _Requirements: FR-4.2_

- [ ] **3.2.4** Implement `services::npc::ChatLockManager`
  - Extract from `commands/npc/conversations.rs:18-34`
  - `HashMap<String, Arc<Mutex<()>>>` with lazy per-NPC locks
  - `acquire(npc_id) -> Arc<Mutex<()>>` (caller locks returned mutex)
  - Unit test: concurrent acquisition for same NPC serializes
  - _Requirements: FR-4.4_

### 3.3 Command Migration

- [ ] **3.3.1** Rewrite `commands/llm/chat.rs` to call chat services
  - Use `build_system_prompt()` and `build_messages()`
  - _Requirements: NFR-3_

- [ ] **3.3.2** Rewrite `commands/llm/streaming.rs` to use `StreamEvent`
  - Call `services::chat::stream_chat()`, bridge result to `app_handle.emit()`
  - _Requirements: NFR-3_

- [ ] **3.3.3** Rewrite `commands/npc/conversations.rs` to call NPC services
  - Use `NpcChatMode::parse()`, `NpcExtendedData::from_json()`, `build_npc_prompt()`
  - Use `ChatLockManager` instead of inline `Lazy` static
  - _Requirements: NFR-3_

---

## Phase 4: Search & RAG (~6 hours)

### 4.1 Search Services

- [ ] **4.1.1** Implement `services::search::SearchFilterBuilder`
  - Extract from `commands/search/surrealdb.rs:146-171`
  - Chainable builder: `.content_type()`, `.library_item()`, `.page_range()`
  - `.build() -> Option<SearchFilter>`
  - Unit tests: single filter, combined filters, empty filter
  - _Requirements: FR-5.3_

- [ ] **4.1.2** Implement `services::search::search()` facade
  - Extract routing logic from `commands/search/surrealdb.rs:236-259`
  - Embedding validation (768 dimensions)
  - Hybrid if embedding present, keyword fallback
  - Returns `SearchResponse` with `search_type` field
  - _Requirements: FR-5.1, FR-5.2_

- [ ] **4.1.3** Implement `services::search::post_process_suggestions()`
  - Extract from `commands/search/surrealdb.rs:499-520`
  - Dedup + length-sort + truncate
  - Unit tests: duplicates removed, length ordering, limit respected
  - _Requirements: FR-5.5_

- [ ] **4.1.4** Implement `services::search::extract_content_field()`
  - Extract from `commands/search/query.rs:314-365`
  - Multi-name field extraction with fallbacks
  - Unit tests: content/text/body fallback chain
  - _Requirements: FR-5.5_

### 4.2 RAG Services

- [ ] **4.2.1** Implement `services::rag::query()`
  - Extract from `commands/search/rag_surrealdb.rs:248-317`
  - Orchestrate: validate embedding -> retrieve context -> build ChatRequest -> call LLM
  - Return `RagResponse` with sources and context_used
  - _Requirements: FR-5.4_

### 4.3 Command Migration

- [ ] **4.3.1** Rewrite SurrealDB search commands to call search services
  - `search_surrealdb`, `vector_search_surrealdb`, `keyword_search_surrealdb`
  - _Requirements: NFR-3_

- [ ] **4.3.2** Rewrite RAG commands to call RAG service
  - `rag_query_surrealdb`, `rag_query_stream_surrealdb`
  - _Requirements: NFR-3_

---

## Phase 5: Domain Services (~6 hours)

### 5.1 Voice Services

- [ ] **5.1.1** Implement `services::voice::QueueGuard`
  - Extract from `commands/voice/queue.rs:14-27`
  - `AtomicBool` + RAII `Drop` implementation
  - `try_acquire() -> Option<QueueGuard>`
  - Unit test: acquire succeeds, double acquire fails, drop resets
  - _Requirements: FR-6.1_

- [ ] **5.1.2** Implement `services::voice::synthesize_and_play()`
  - Extract from `commands/voice/synthesis.rs:17-58`
  - Lock release before `spawn_blocking`, proper error propagation
  - _Requirements: FR-6.2_

### 5.2 Combat Services

- [ ] **5.2.1** Implement `services::combat::parse_condition_duration()`
  - Extract and deduplicate from `commands/combat/conditions.rs:34-59` and `:98-142`
  - Single implementation for all duration types
  - Unit tests: each duration type, missing values, defaults
  - _Requirements: FR-7.1_

- [ ] **5.2.2** Implement `services::combat::resolve_condition()`
  - Extract from `commands/combat/conditions.rs:109-117`
  - Template lookup with custom fallback
  - Unit tests: known template, unknown name, duration override
  - _Requirements: FR-7.2_

### 5.3 Campaign Services

- [ ] **5.3.1** Implement `services::campaign::rollback()`
  - Extract from `commands/campaign/versioning.rs:85-110`
  - Orchestrate: fetch current -> serialize -> snapshot -> apply target
  - _Requirements: FR-8.1_

### 5.4 Personality Services

- [ ] **5.4.1** Implement `services::personality::normalize_blend_weights()`
  - Extract weight normalization called in `commands/personality/blending.rs`
  - Ensure weights sum to 1.0
  - Unit tests: already normalized, needs normalization, single component
  - _Requirements: FR-9.1_

- [ ] **5.4.2** Implement `services::personality::instantiate_template()`
  - Extract two-stage lookup from `commands/personality/templates.rs:69-101`
  - Load template -> load base profile -> apply overrides -> return profile
  - _Requirements: FR-9.2_

### 5.5 Generation Services

- [ ] **5.5.1** Implement `services::generation::generate_location()`
  - Extract dual-path logic from `commands/generation/location.rs:17-48`
  - AI if LLM configured, procedural fallback
  - _Requirements: FR-10.1_

### 5.6 Command Migration

- [ ] **5.6.1** Rewrite voice commands to call voice services
  - _Requirements: NFR-3_

- [ ] **5.6.2** Rewrite combat commands to call combat services
  - Both `add_condition` and `add_condition_advanced` use same parser
  - _Requirements: NFR-3_

- [ ] **5.6.3** Rewrite campaign versioning commands to call campaign services
  - _Requirements: NFR-3_

- [ ] **5.6.4** Rewrite personality commands to call personality services
  - _Requirements: NFR-3_

- [ ] **5.6.5** Rewrite generation commands to call generation services
  - _Requirements: NFR-3_

---

## Phase 6: Cleanup & Verification (~2 hours)

### 6.1 Verification

- [ ] **6.1.1** Run full test suite (`cargo test`)
  - All existing tests must pass
  - _Requirements: NFR-3, C-3_

- [ ] **6.1.2** Verify Tauri IPC contract unchanged
  - Run Leptos frontend against refactored backend
  - Spot-check: OAuth flow, chat, search, NPC conversation, voice synthesis
  - _Requirements: NFR-3_

- [ ] **6.1.3** Verify TUI can call services directly
  - Add example service call in TUI chat view
  - Confirm `services::chat::build_messages()` works without Tauri runtime
  - _Requirements: US-1, NFR-1_

### 6.2 Cleanup

- [ ] **6.2.1** Remove dead code from command handlers
  - Delete extracted helper functions that are now in services
  - Run `cargo clippy` to catch remaining dead code
  - _Requirements: NFR-3_

- [ ] **6.2.2** Update CLAUDE.md architecture documentation
  - Add services/ to module table
  - Document service layer pattern for future development
  - _Requirements: US-3_

---

## Dependency Graph

```
Phase 1 (Foundation)
  ├── Phase 2 (OAuth)
  ├── Phase 3 (LLM/Chat/NPC)
  ├── Phase 4 (Search/RAG)
  └── Phase 5 (Domain Services)
        └── Phase 6 (Cleanup & Verification)
```

Phases 2-5 can proceed in parallel after Phase 1 completes.
Phase 6 waits for all prior phases.

---

## Sizing Summary

| Phase | Tasks | Estimate |
|-------|-------|----------|
| 1. Foundation | 4 | ~3 hours |
| 2. OAuth & Credentials | 8 | ~5 hours |
| 3. LLM, Chat & NPC | 10 | ~10 hours |
| 4. Search & RAG | 7 | ~6 hours |
| 5. Domain Services | 10 | ~6 hours |
| 6. Cleanup & Verification | 4 | ~2 hours |
| **Total** | **43** | **~32 hours** |
