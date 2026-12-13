# Requirements: Service Layer Extraction

## Overview

Extract business logic from the Tauri command layer into a shared service layer, enabling the ratatui TUI (and future consumers) to access identical behavior without reimplementing orchestration, validation, or state management currently trapped behind `#[tauri::command]`.

---

## Motivation

### The Problem

An audit of `src-tauri/src/commands/` revealed 43 critical behaviors that exist only at the Tauri IPC boundary. These fall into 6 recurring patterns:

1. **Input Parsing/Normalization** — Commands parse composite strings (`code#state`), convert string→enum, apply defaults
2. **Multi-Store Orchestration** — Commands read from 2-3 separate state stores and assemble composite objects
3. **Concurrency Guards** — Commands implement locking, RAII guards, `spawn_blocking` choreography
4. **Security/Credential Management** — CSRF validation, token refresh, credential masking at command boundary
5. **Graceful Degradation** — Commands detect missing embeddings, validate dimensions, fall back to alternatives
6. **Event/Stream Transformation** — Commands reshape results into frontend-specific streams

### Real-World Impact

The sister project (TTTTRPS TUI) ported the OAuth implementation from shared core libraries. The Claude OAuth flow always failed at the final step — the TUI was passing raw `code#state` strings to `complete_oauth_flow()`, but the `#` fragment parsing that splits the code from the state only existed in `commands/oauth/claude.rs:569-584`. The TUI had no way to discover this requirement without reading the Tauri command source.

This same class of problem exists in 42 other locations across OAuth, LLM, NPC, Search, Voice, Combat, Campaign, and Personality domains.

---

## User Stories

### US-1: TUI Feature Parity
**As a** developer building the ratatui TUI,
**I want** to call the same business logic that Tauri commands use,
**So that** the TUI behaves identically without duplicating orchestration code.

### US-2: Testable Business Logic
**As a** developer writing integration tests,
**I want** to test prompt assembly, search routing, and credential management without a Tauri runtime,
**So that** I can validate behavior in CI without an `AppHandle`.

### US-3: Discoverable Orchestration
**As a** developer adding a new frontend (CLI, API server),
**I want** orchestration logic in clearly-named service modules,
**So that** I don't miss critical behaviors buried in command handlers.

### US-4: Consistent Security Behavior
**As a** user authenticating via OAuth,
**I want** CSRF state validation, credential masking, and token refresh to work identically regardless of frontend,
**So that** security guarantees don't depend on which UI I'm using.

### US-5: Streaming Without Tauri Events
**As a** TUI developer implementing streaming LLM responses,
**I want** an event-agnostic streaming abstraction,
**So that** I can receive chunks via `tokio::mpsc` instead of `app_handle.emit()`.

---

## Functional Requirements

### FR-1: Service Module Structure

#### FR-1.1: Module Organization
- WHEN creating service modules THEN system SHALL place them at `src-tauri/src/services/`
- EACH service module SHALL be domain-scoped (one per: oauth, chat, npc, search, voice, combat, campaign, personality, generation)
- Service functions SHALL NOT depend on `tauri::AppHandle`, `tauri::State`, `tauri::Window`, or any Tauri type
- Service functions SHALL accept dependencies as explicit parameters (database, llm_router, credential_manager, etc.)

#### FR-1.2: Dependency Injection
- Service functions SHALL accept state via struct references, not Tauri `State<'_>`
- WHEN a service needs multiple stores THEN it SHALL accept a `ServiceContext` struct containing references to required stores
- Service functions SHALL return `Result<T, ServiceError>` with typed errors, not `Result<T, String>`

### FR-2: OAuth Services

#### FR-2.1: Callback Code Parsing
- WHEN receiving an OAuth callback code THEN system SHALL parse `code#state` format
- IF code contains `#` THEN system SHALL split into `(code, Some(state))`
- IF code does not contain `#` THEN system SHALL return `(code, None)`
- This parsing SHALL be available as `oauth::parse_callback_code(raw: &str) -> (String, Option<String>)`
- _Addresses: Audit items 1_

#### FR-2.2: CSRF State Validation
- WHEN completing an OAuth flow THEN system SHALL validate CSRF state using atomic check-and-clear (TOCTOU-safe)
- IF state does not match THEN system SHALL return `OAuthError::StateMismatch`
- IF no pending state exists THEN system SHALL return `OAuthError::NoPendingFlow`
- AFTER successful validation THEN system SHALL clear pending state
- _Addresses: Audit items 2_

#### FR-2.3: Copilot Token Refresh
- WHEN a Copilot token is needed THEN system SHALL attempt refresh
- IF upstream crate provides no explicit refresh THEN system SHALL document the workaround
- Token refresh result SHALL include structured error variants (expired, denied, network)
- _Addresses: Audit items 3, 4_

#### FR-2.4: Callback Server Orchestration
- System SHALL provide `oauth::complete_with_callback_server(provider, config, timeout) -> Result<TokenInfo>`
- This SHALL orchestrate: start flow -> launch server -> open browser -> wait -> validate state -> complete flow
- _Addresses: Audit item 15_

#### FR-2.5: Credential Lifecycle
- System SHALL provide `credentials::configure_with_secrets(config, credential_manager) -> (runtime_config, disk_config)`
- Runtime config SHALL contain unmasked secrets from keyring
- Disk config SHALL contain masked/empty secrets
- _Addresses: Audit item 6_

### FR-3: Chat & LLM Services

#### FR-3.1: System Prompt Assembly
- System SHALL provide `chat::build_system_prompt(personality_id, personality_store, default_prompt) -> String`
- IF personality_id is provided AND profile exists THEN use `profile.to_system_prompt()`
- IF personality_id is None or profile not found THEN use provided default
- IF no default provided THEN use hardcoded TTRPG assistant prompt
- _Addresses: Audit item 8_

#### FR-3.2: Message Preprocessing
- System SHALL provide `chat::build_messages(system_prompt, context_items, user_message) -> Vec<ChatMessage>`
- Message ordering SHALL be: system message first, then context items as User messages, then user message last
- _Addresses: Audit item 9_

#### FR-3.3: Streaming Abstraction
- System SHALL provide `chat::stream_response(llm_router, request) -> mpsc::Receiver<StreamEvent>`
- `StreamEvent` SHALL be an enum: `Chunk { index, content }`, `Done { total_chunks, total_bytes }`, `Error { message }`
- The service SHALL handle chunk counting, `[DONE]` detection, and error wrapping
- Tauri commands SHALL bridge `StreamEvent` to `app_handle.emit()`
- TUI SHALL consume `StreamEvent` via `mpsc::Receiver`
- _Addresses: Audit item 16_

### FR-4: NPC Conversation Services

#### FR-4.1: NPC Chat Mode
- System SHALL define `npc::NpcChatMode` enum in service layer with `About` and `Voice` variants
- System SHALL provide `NpcChatMode::parse(s: &str) -> Self` with `"about"` -> About, `"voice"|"as"` -> Voice, default -> Voice
- _Addresses: Audit item 18_

#### FR-4.2: NPC System Prompt Building
- System SHALL provide `npc::build_system_prompt(npc, extended_data, personality, mode) -> String`
- About mode SHALL produce DM-assistant-style prompt with NPC development guidance
- Voice mode SHALL produce roleplay prompt with first-person instructions
- Both modes SHALL include NPC data wrapped in `### NPC DATA BEGIN/END ###` delimiters
- _Addresses: Audit items 10, 19, 20_

#### FR-4.3: NPC Extended Data Assembly
- System SHALL provide `npc::NpcExtendedData` struct in service layer
- System SHALL provide `npc::load_extended_data(npc) -> NpcExtendedData` that deserializes from `npc.data_json`
- _Addresses: Audit item 19_

#### FR-4.4: Per-NPC Chat Locking
- System SHALL provide `npc::ChatLockManager` that prevents concurrent chats with the same NPC
- Implementation SHALL use `HashMap<String, Arc<Mutex<()>>>` with lazy initialization
- _Addresses: Audit item 11_

### FR-5: Search & RAG Services

#### FR-5.1: Search Facade
- System SHALL provide `search::search(db, query, embedding, options) -> SearchResponse`
- IF embedding is present and non-empty THEN use hybrid search
- IF embedding is absent or empty THEN fall back to keyword search
- Response SHALL include `search_type` field indicating which path was taken
- _Addresses: Audit items 21, 24_

#### FR-5.2: Embedding Validation
- WHEN embedding is provided THEN system SHALL validate dimensions (expected: 768)
- IF dimensions are wrong THEN system SHALL return `SearchError::InvalidEmbeddingDimensions { expected, got }`
- _Addresses: Audit item 22_

#### FR-5.3: Filter Construction
- System SHALL provide `search::SearchFilterBuilder` for constructing SurrealQL/Meilisearch filter expressions
- Builder SHALL support `content_type()`, `library_item()`, `page_range()` chainable methods
- _Addresses: Audit item 23_

#### FR-5.4: RAG Orchestration
- System SHALL provide `rag::query(db, llm_router, question, embedding, config) -> RagResponse`
- This SHALL orchestrate: validate embedding -> retrieve context -> build ChatRequest -> call LLM -> return with sources
- _Addresses: Audit item 26_

#### FR-5.5: Search Result Post-Processing
- System SHALL provide field extraction with fallbacks (content/text/body, source/file_name/book_title)
- System SHALL provide suggestion deduplication and length-based ranking
- _Addresses: Audit items 25, 33_

### FR-6: Voice Services

#### FR-6.1: Queue Processing Guard
- System SHALL provide `voice::QueueGuard` RAII type using `AtomicBool`
- WHEN guard is acquired THEN processing starts
- WHEN guard drops (including on panic) THEN flag is reset
- _Addresses: Audit item 5_

#### FR-6.2: Playback Orchestration
- System SHALL provide `voice::synthesize_and_play(manager, request) -> Result<()>`
- File I/O and audio playback SHALL use `spawn_blocking` to avoid blocking async runtime
- Lock on VoiceManager SHALL be released before blocking operations
- _Addresses: Audit item 7_

### FR-7: Combat Services

#### FR-7.1: Condition Duration Parsing
- System SHALL provide `combat::parse_condition_duration(type, value, save_type, save_dc) -> Option<ConditionDuration>`
- This SHALL be a single implementation (currently duplicated in 2 command handlers)
- _Addresses: Audit item 28_

#### FR-7.2: Condition Template Resolution
- System SHALL provide `combat::resolve_condition(name, duration) -> AdvancedCondition`
- IF template exists for name THEN use template with optional duration override
- IF no template exists THEN create custom condition with provided duration
- _Addresses: Audit item 29_

### FR-8: Campaign Services

#### FR-8.1: Rollback Orchestration
- System SHALL provide `campaign::rollback(campaign_manager, version_manager, campaign_id, version_id) -> Result<Campaign>`
- This SHALL orchestrate: fetch current -> serialize -> create pre-rollback snapshot -> apply target version
- _Addresses: Audit item 27_

### FR-9: Personality Services

#### FR-9.1: Blend Weight Normalization
- System SHALL normalize blend rule weights before persistence
- Weights SHALL sum to 1.0 after normalization
- _Addresses: Audit item 13_

#### FR-9.2: Template Inheritance
- System SHALL provide `personality::instantiate_template(template_store, personality_store, template_id) -> PersonalityProfile`
- This SHALL handle the two-stage lookup: load template -> load base profile -> apply overrides
- _Addresses: Audit item 41_

### FR-10: Generation Services

#### FR-10.1: AI/Procedural Fallback
- System SHALL provide `generation::generate_location(options, llm_config) -> Location`
- IF `use_ai` is true AND LLM is configured THEN use AI-enhanced generation
- IF `use_ai` is true AND LLM is NOT configured THEN fall back to procedural generation
- IF `use_ai` is false THEN always use procedural generation
- _Addresses: Audit item 30_

---

## Non-Functional Requirements

### NFR-1: No Tauri Dependencies
- Service layer SHALL NOT import any crate from the `tauri` namespace
- Service functions SHALL be callable from `#[test]`, `#[tokio::test]`, TUI, and CLI contexts

### NFR-2: Error Typing
- Services SHALL define domain-specific error enums using `thiserror`
- Service errors SHALL NOT use `String` as error type
- Tauri commands SHALL convert service errors to `String` at the IPC boundary

### NFR-3: Backward Compatibility
- Existing Tauri commands SHALL continue to work identically after extraction
- IPC contract (parameter names, return types) SHALL NOT change
- Frontend code SHALL NOT require modification

### NFR-4: Incremental Adoption
- Services SHALL be extractable one domain at a time
- Partial extraction (e.g., only OAuth services) SHALL NOT break other domains
- Commands MAY call services and core in parallel during migration

### NFR-5: Performance
- Service layer overhead SHALL be negligible (<1ms per call)
- Streaming services SHALL not add buffering latency
- Lock acquisition patterns SHALL remain identical to current command-layer behavior

---

## Constraints

### C-1: Single Crate
- Services SHALL live in the same crate (`ttrpg-assistant`) — not a separate workspace member
- Module path: `crate::services::*`

### C-2: No Feature Flags
- Service layer SHALL be unconditionally compiled
- No `#[cfg(feature = "service-layer")]` gates

### C-3: Existing Test Coverage
- Extraction SHALL NOT remove existing test coverage
- New service functions SHALL have at minimum one unit test each
