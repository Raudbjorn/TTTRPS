# Service Layer Extraction

## Executive Summary

Extract critical business logic from the Tauri command layer into a shared service layer that any frontend (Leptos WebView, ratatui TUI, CLI, test harness) can consume without reimplementing orchestration, validation, or state management.

### Motivation

An audit of the TTRPG Assistant command layer revealed **43 behaviors** that exist only at the Tauri IPC boundary. When the sister project (TTTTRPS/ratatui TUI) ported the OAuth implementation, it silently lost `code#state` fragment parsing because that logic lived in `commands/oauth/claude.rs`, not in the shared OAuth library. This is a systemic issue across every command domain.

| Current Architecture | Target Architecture |
|---------------------|---------------------|
| Frontend -> Tauri Command (orchestration + validation + core calls) -> Core | Frontend -> Service Layer (orchestration + validation) -> Core |
| TUI must duplicate ~2000 lines of command-layer logic | TUI calls same service functions as Tauri commands |
| Logic trapped behind `#[tauri::command]` boundary | Logic available to any Rust consumer |
| Two diverging implementations | Single source of truth |

### Key Benefits

1. **TUI Parity**: ratatui binary gets identical behavior without code duplication
2. **Testability**: Services testable without Tauri runtime or `AppHandle`
3. **Correctness**: One implementation of CSRF validation, prompt building, queue guards, etc.
4. **Discoverability**: New consumers find orchestration logic in `services/`, not buried in command handlers
5. **Incremental**: Each service can be extracted independently; commands become thin wrappers

---

## Specification Documents

| Document | Purpose | Status |
|----------|---------|--------|
| [Requirements.md](./Requirements.md) | User stories, functional requirements, constraints | Complete |
| [Design.md](./Design.md) | Service layer architecture, module design, migration strategy | Complete |
| [Tasks.md](./Tasks.md) | Implementation tasks with phases and estimates | Complete |
| [Audit.md](./Audit.md) | Full command-layer audit findings (43 items) | Complete |

---

## Architecture Overview

```
                    ┌──────────────────┐     ┌──────────────────┐
                    │  Leptos WebView  │     │   ratatui TUI    │
                    │  (frontend/)     │     │   (tui/)         │
                    └────────┬─────────┘     └────────┬─────────┘
                             │                        │
                    ┌────────▼─────────┐              │
                    │  Tauri Commands  │              │
                    │  (thin wrappers) │              │
                    └────────┬─────────┘              │
                             │                        │
                    ┌────────▼────────────────────────▼─────────┐
                    │              Service Layer                 │
                    │  services/oauth.rs      - OAuth flows      │
                    │  services/chat.rs       - Prompt assembly  │
                    │  services/npc.rs        - NPC conversations│
                    │  services/search.rs     - Search routing   │
                    │  services/voice.rs      - Synthesis queue  │
                    │  services/combat.rs     - State management │
                    │  services/generation.rs - AI fallback      │
                    │  services/personality.rs- Blending/context │
                    └────────────────────┬──────────────────────┘
                                        │
                    ┌───────────────────▼───────────────────────┐
                    │                Core Layer                  │
                    │  core/llm/       - LLM providers          │
                    │  core/npc_gen/   - NPC generation          │
                    │  core/storage/   - SurrealDB search/RAG    │
                    │  core/voice/     - Voice providers         │
                    │  core/campaign/  - Campaign domain logic   │
                    │  core/session/   - Session state           │
                    │  core/preprocess/- Query pipeline          │
                    └───────────────────────────────────────────┘
```

---

## Scope

### In Scope

- Extracting orchestration logic from `commands/` into `services/`
- Making Tauri commands thin wrappers that call services
- Removing `AppHandle`, `State<'_, AppState>`, and `app_handle.emit()` from business logic
- Providing event-agnostic streaming abstractions (channels, not Tauri events)

### Out of Scope

- Refactoring core/ module internals
- Changing frontend/TUI code (they adopt the new services independently)
- Database schema changes
- New features (this is purely structural)

---

## Implementation Phases

### Phase 1: Foundation & OAuth (~6 hours)
- Service module structure
- OAuth services (code#state parsing, CSRF validation, callback orchestration)
- Credential lifecycle service

### Phase 2: LLM & Chat (~8 hours)
- System prompt builder service
- Message preprocessor
- Streaming abstraction (channel-based, not Tauri events)
- NPC conversation service (modes, prompt builders, chat locking)

### Phase 3: Search & RAG (~6 hours)
- Search facade (type routing, filter building, validation)
- RAG orchestrator (context retrieval + LLM bridging)
- Query preprocessing orchestration

### Phase 4: Domain Services (~8 hours)
- Voice synthesis orchestrator (queue guard, credential lifecycle, playback)
- Combat service (condition parsing, template fallback, state validation)
- Campaign versioning service (rollback orchestration)
- Personality service (blending, context detection, template inheritance)
- Generation service (AI/procedural fallback)

### Phase 5: Command Thinning (~4 hours)
- Rewrite command handlers as thin wrappers
- Remove duplicated logic
- Verify TUI can call services directly

**Estimated Total**: ~32 hours (~4 working days)

---

## Risk Assessment

| Risk | Mitigation |
|------|-----------|
| Breaking existing Tauri IPC during extraction | Phase 5 rewrites commands last; services are additive |
| Service layer becomes another God module | One service per domain; each <300 lines |
| Streaming abstraction doesn't fit all cases | Use `tokio::mpsc` channels; Tauri commands bridge to events |
| Core functions change signatures | Services wrap core; commands don't call core directly |
