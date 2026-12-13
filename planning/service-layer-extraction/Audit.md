# Audit: Command Layer Business Logic

## Overview

Full inventory of business logic trapped at the Tauri command boundary. Each item describes behavior that a non-Tauri consumer (TUI, CLI, test harness) would miss by calling `core/` directly.

**Discovery trigger**: TTTTRPS TUI ported OAuth from shared core libraries. Claude OAuth always failed at the final step — `code#state` fragment parsing existed only in `commands/oauth/claude.rs:569-584`, not in the shared OAuth library.

**Audit scope**: All 100+ files in `src-tauri/src/commands/`

**Findings**: 43 critical behaviors across 8 domains

---

## Classification

| Severity | Count | Definition |
|----------|-------|------------|
| BLOCKER | 13 | Silent data loss, security bypass, deadlock, or crash |
| MAJOR | 17 | Incorrect behavior, race conditions, missing features |
| MODERATE | 13 | Missing UX features, performance issues, diagnostic gaps |

### Pattern Categories

| Pattern | Count | Examples |
|---------|-------|---------|
| Input Parsing/Normalization | 6 | code#state splitting, enum conversion, duration parsing |
| Multi-Store Orchestration | 8 | Personality+DB lookup, context assembly, rollback choreography |
| Concurrency Guards | 4 | Queue RAII guard, per-NPC locks, spawn_blocking |
| Security/Credential Management | 4 | CSRF validation, token refresh, credential masking |
| Graceful Degradation | 5 | Embedding validation, search type routing, AI fallback |
| Event/Stream Transformation | 2 | Chunk counting, [DONE] detection, source citation |
| Validation/Normalization | 6 | Weight normalization, dimension checks, semantic ratio clamping |
| Result Post-Processing | 8 | Field extraction, deduplication, diagnostic hints, metadata |

---

## Findings by Domain

### OAuth (6 items)

| # | Severity | File:Lines | What's Trapped |
|---|----------|-----------|----------------|
| 1 | BLOCKER | `commands/oauth/claude.rs:569-584`, `gemini.rs:536-551` | **code#state fragment parsing**: Both Claude and Gemini commands split `code#state` format. Core `complete_oauth_flow()` expects pre-parsed code. TUI passing raw callback string fails silently. |
| 2 | BLOCKER | `commands/oauth/claude.rs:384-394`, `gemini.rs:348-384` | **CSRF state validation**: Gemini uses TOCTOU-safe `write().await` + `take()`. Claude uses read-only check and never clears state (replay attack possible). Neither pattern exists in core OAuth library. |
| 3 | BLOCKER | `commands/oauth/copilot.rs:114-134` | **Copilot token refresh workaround**: Calls `models()` to trigger side-effect token refresh. Documented as fragile with TODO. No explicit `refresh_token()` in core. |
| 4 | BLOCKER | `commands/oauth/copilot.rs:639-660` | **Copilot error classification via string matching**: `"Device code expired"` → "expired", `"Authorization denied"` → "denied". Core returns unstructured `String` errors. |
| 14 | MAJOR | `commands/oauth/claude.rs:196-343` | **Backend switching with state clearing**: Switching storage backend (file vs keyring) coordinates clearing pending OAuth state. No core API for coordinated backend switch. |
| 15 | MAJOR | `commands/oauth/gemini.rs:650-739` | **Callback server orchestration**: End-to-end flow: start OAuth → launch server → open browser → wait with timeout → validate state → complete flow. ~90 lines of orchestration. |

### LLM & Chat (5 items)

| # | Severity | File:Lines | What's Trapped |
|---|----------|-----------|----------------|
| 8 | BLOCKER | `commands/llm/chat.rs:29-41` | **System prompt assembly**: Personality store lookup → `profile.to_system_prompt()` → fallback to hardcoded TTRPG default. Core `LLMManager::chat()` has no personality awareness. |
| 9 | BLOCKER | `commands/llm/chat.rs:56-86`, `streaming.rs:52-58` | **Message ordering**: System message first, context items as User messages, user message last. Duplicated in chat.rs and streaming.rs. Core expects pre-ordered messages. |
| 16 | MAJOR | `commands/llm/streaming.rs:93-162` | **Streaming event transformation**: `tokio::spawn` with chunk counting, `[DONE]` detection, error wrapping as final chunk, byte accumulation. Entirely Tauri event-based. |
| 17 | MAJOR | `commands/llm/config.rs:172-184` | **Provider cleanup on switch**: Removes old provider before registering new one. Without this, stale providers accumulate. |
| 31 | MODERATE | `commands/llm/config.rs:151-155` | **Hard-coded max_tokens defaults**: 8192 for Claude/Gemini/Copilot. Not configurable from core. |

### NPC Conversations (5 items)

| # | Severity | File:Lines | What's Trapped |
|---|----------|-----------|----------------|
| 10 | BLOCKER | `commands/npc/conversations.rs:528-727` | **Two complete prompt builders**: `build_about_mode_prompt()` (DM assistant, ~70 lines) and `build_voice_mode_prompt()` (roleplay, ~80 lines). Includes `### NPC DATA BEGIN/END ###` delimiters. No equivalent in `core/npc_gen/`. |
| 11 | BLOCKER | `commands/npc/conversations.rs:18-34` | **Per-NPC chat lock**: `Lazy<Mutex<HashMap<String, Arc<Mutex<()>>>>>` prevents concurrent chats with same NPC. Core has no re-entrancy protection. |
| 18 | MAJOR | `commands/npc/conversations.rs:508-525` | **NpcChatMode enum and parser**: `"about"` → About, `"voice"/"as"` → Voice, default → Voice. Type exists only in command handler. |
| 19 | MAJOR | `commands/npc/conversations.rs:298-340` | **NpcExtendedData deserialization**: Background, personality_traits, motivations, secrets, speaking_style extracted from `npc.data_json`. Struct defined only in commands. |
| 20 | MAJOR | `commands/npc/conversations.rs:695-727` | **Personality profile loading and integration**: Fetches personality from DB, deserializes to `PersonalityProfile`, calls `to_system_prompt()`, integrates into NPC prompt. Orchestration is command-only. |

### Search & RAG (10 items)

| # | Severity | File:Lines | What's Trapped |
|---|----------|-----------|----------------|
| 21 | MAJOR | `commands/search/surrealdb.rs:236-259` | **Search type routing**: If embedding present and non-empty → hybrid search. Otherwise → keyword fallback. Returns `search_type` field for diagnostics. |
| 22 | MAJOR | `commands/search/surrealdb.rs:322-328` | **Embedding dimension validation**: Checks `embedding.len() != 768` before calling core. Without this, SurrealDB returns cryptic errors. |
| 23 | MAJOR | `commands/search/surrealdb.rs:146-171` | **Filter expression assembly**: `SearchFilterBuilder` converts options to SurrealQL `WHERE` clauses. Core functions accept raw filter strings. |
| 24 | MAJOR | `commands/search/query.rs:49-97` | **Multi-index federated search**: Loops over indexes, executes separate searches, merges results, continues on per-index errors. |
| 25 | MAJOR | `commands/search/query.rs:314-365` | **Result field extraction with fallbacks**: `content`/`text`/`body`, `source`/`file_name`/`book_title`, `source_type`/`content_category`/`chunk_type`. |
| 26 | MAJOR | `commands/search/rag_surrealdb.rs:248-317` | **RAG context → LLM orchestration**: Retrieves context → builds `ChatRequest` → calls `llm_router.chat()`. Bridges search and LLM subsystems. |
| 32 | MODERATE | `commands/search/query.rs:146-157` | **Semantic ratio clamping**: Handles NaN, negative, and >1.0 values. SurrealDB path delegates to `HybridSearchConfig::from_semantic_ratio()`. |
| 33 | MODERATE | `commands/search/surrealdb.rs:499-520` | **Suggestion deduplication and ranking**: `sort() + dedup() + sort_by_key(len) + truncate()`. Core returns raw results. |
| 34 | MODERATE | Multiple search commands | **Diagnostic hints**: "No embedding provided", "Search took Xms (target: <300ms)", "Found N semantic matches". |
| 36 | MODERATE | `commands/rag/commands.rs:278-386` | **Streaming RAG with source citations**: Spawns task, streams chunks, emits completion event with sources. |

### Voice (3 items)

| # | Severity | File:Lines | What's Trapped |
|---|----------|-----------|----------------|
| 5 | BLOCKER | `commands/voice/queue.rs:14-27` | **Queue processing guard**: `AtomicBool` + RAII `ProcessingGuard` prevents concurrent queue workers. Without this, duplicate synthesis jobs run simultaneously. |
| 6 | BLOCKER | `commands/voice/config.rs:28-68` | **Three-step credential dance**: (1) Unmask from keyring, (2) Use for runtime, (3) Mask for disk persistence. Without this, secrets are written to disk or lost on restart. |
| 7 | BLOCKER | `commands/voice/synthesis.rs:17-58` | **spawn_blocking choreography**: Lock release before file I/O, `spawn_blocking` for file read, `spawn_blocking` for audio playback. Without this, async runtime deadlocks. |

### Combat (2 items)

| # | Severity | File:Lines | What's Trapped |
|---|----------|-----------|----------------|
| 28 | MAJOR | `commands/combat/conditions.rs:34-59, 98-142` | **Condition duration parsing (duplicated)**: String→enum conversion for turns/rounds/minutes/hours/end_of_next_turn/start_of_next_turn/until_save. Implemented twice in two separate command handlers. |
| 29 | MAJOR | `commands/combat/conditions.rs:109-117` | **Condition template fallback**: `ConditionTemplates::by_name()` with custom condition creation if no template found. Strategy not exposed in core. |

### Campaign (4 items)

| # | Severity | File:Lines | What's Trapped |
|---|----------|-----------|----------------|
| 12 | BLOCKER | `commands/session/chat.rs:128-148` | **Chat-to-game session linking**: `link_chat_session_to_game()` orchestrates DB call. No core API — only database method. Frontend must know to call this separately. |
| 27 | MAJOR | `commands/campaign/versioning.rs:85-110` | **Rollback orchestration**: Fetch current → serialize → create pre-rollback snapshot → apply target version. 4-step orchestration at command boundary. |
| 37 | MODERATE | `commands/campaign/crud.rs:36-45` | **Auto-snapshot decision**: Frontend passes `auto_snapshot: bool`. Core checks both this parameter AND `campaign.settings.auto_snapshot`. Decision logic split across layers. |
| 38 | MODERATE | `commands/campaign/versioning.rs:33-39` | **Version type enum conversion**: `"auto"/"milestone"/"pre_rollback"/"import"` → VersionType. Hardcoded strings in command layer. |

### Personality (4 items)

| # | Severity | File:Lines | What's Trapped |
|---|----------|-----------|----------------|
| 13 | BLOCKER | `commands/personality/blending.rs:19-45` | **Blend weight normalization**: `rule.normalize_weights()` called before save. Without this, blend rules have weights that don't sum to 1.0. |
| 40 | MODERATE | `commands/personality/contextual.rs:19-107` | **Context detection temporal smoothing**: Manager tracks last 5 detections for confidence smoothing. Direct core call gets single-shot detection without history. |
| 41 | MODERATE | `commands/personality/templates.rs:69-101` | **Template inheritance (two-stage lookup)**: Load template → load base profile from personality store → apply overrides → return generated profile. |
| 42 | MODERATE | `commands/personality/styling.rs:23-39` | **LLM client injection with poisoned-lock recovery**: `unwrap_or_else(|poisoned| poisoned.into_inner())` + LLM config validation before creating client. |

### Generation (2 items)

| # | Severity | File:Lines | What's Trapped |
|---|----------|-----------|----------------|
| 30 | MAJOR | `commands/generation/location.rs:17-48` | **AI/procedural fallback**: If `use_ai` AND LLM configured → `generate_detailed()`. If LLM not configured → `generate_quick()`. Feature detection at command boundary. |
| 39 | MODERATE | `commands/combat/combatants.rs:21-30` | **Combatant type enum conversion**: `"player"/"npc"/"monster"/"ally"` → CombatantType. Error message lists valid types. |

### Miscellaneous (2 items)

| # | Severity | File:Lines | What's Trapped |
|---|----------|-----------|----------------|
| 35 | MODERATE | Multiple search commands | **Response envelope metadata**: Processing time, search_type, hints, corrections_summary, context_used. Commands add this; core returns bare results. |
| 43 | MODERATE | `commands/campaign/notes.rs:59-108` | **Campaign cover SVG generation**: FNV-1a hash → gradient color → SVG template → base64 data URI. Pure UI logic in command layer. |

---

## Cross-Reference: Audit Item → Service → Task

| Audit # | Service Module | Task # |
|---------|---------------|--------|
| 1 | `services::oauth` | 2.1.1 |
| 2 | `services::oauth` | 2.1.2 |
| 3, 4 | `services::oauth` | 2.1.3 |
| 5 | `services::voice` | 5.1.1 |
| 6 | `services::oauth` | 2.2.1 |
| 7 | `services::voice` | 5.1.2 |
| 8 | `services::chat` | 3.1.1 |
| 9 | `services::chat` | 3.1.2 |
| 10 | `services::npc` | 3.2.3 |
| 11 | `services::npc` | 3.2.4 |
| 12 | `services::campaign` | 5.3.1 |
| 13 | `services::personality` | 5.4.1 |
| 14, 15 | `services::oauth` | 2.3.1 |
| 16 | `services::chat` | 3.1.3 |
| 17 | _stays in commands_ | 3.3.1 |
| 18 | `services::npc` | 3.2.1 |
| 19 | `services::npc` | 3.2.2 |
| 20 | `services::npc` | 3.2.3 |
| 21 | `services::search` | 4.1.2 |
| 22 | `services::search` | 4.1.2 |
| 23 | `services::search` | 4.1.1 |
| 24 | `services::search` | 4.1.2 |
| 25 | `services::search` | 4.1.4 |
| 26 | `services::rag` | 4.2.1 |
| 27 | `services::campaign` | 5.3.1 |
| 28 | `services::combat` | 5.2.1 |
| 29 | `services::combat` | 5.2.2 |
| 30 | `services::generation` | 5.5.1 |
| 31-35 | Various | _included in parent tasks_ |
| 36 | `services::rag` | 4.2.1 |
| 37-43 | Various | _included in parent tasks_ |
