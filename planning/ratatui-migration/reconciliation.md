# TTTRPS Ratatui Migration — Reconciliation

> Bridges original plan docs (00-11), gap-fill docs (12-18), and remaining gaps
> against the actual codebase. Corrects 3 factual errors, resolves 5 conflicts,
> fills 10 unaddressed gaps.

**Generated**: 2026-02-22
**Codebase snapshot**: `main` @ `abd89fa3`

---

## Table of Contents

1. [Context](#context)
2. [Part A: Factual Corrections](#part-a-factual-corrections)
3. [Part B: Cross-Document Conflicts](#part-b-cross-document-conflicts)
4. [Part C: Remaining Gaps](#part-c-remaining-gaps)
5. [Part D: Reconciled Task Breakdown](#part-d-reconciled-task-breakdown)
6. [Part E: View Routing Summary](#part-e-view-routing-summary)
7. [Appendix: Key File Reference](#appendix-key-file-reference)
8. [Appendix: Existing TUI Inventory](#appendix-existing-tui-inventory)

---

## Context

Two document sets exist for the Ratatui migration:

1. **Original plan (00-11)**: High-level architecture, chat, LLM, library, theme,
   audio, layout, campaign, navigation, build, testing
2. **Gap-filling docs (12-18)**: Configuration/onboarding, error handling,
   NPC/character/location gen, personality/archetype, data migration, dependency
   audit, phased execution plan

After cross-referencing both sets against the actual codebase (432 files, 200+
commands, 12 major domain systems, 24 existing TUI source files), the findings
are:

- **3 factual errors** in the original plan
- **5 cross-document conflicts** between the two sets
- **10 unaddressed gaps** that neither set covers
- **A fundamental baseline problem**: both sets treat TUI as greenfield, but 24
  files already exist with working chat, wizard, vi-mode, streaming, and 5-panel
  layout

**This document** is the single source of truth. It supersedes both document sets
where they conflict with codebase reality.

---

## Part A: Factual Corrections

### A.1 — Storage Architecture

**What both sets claim**:
- Original (00/04): Proposes LanceDB + fastembed
- Gap-fill 12: Assumes Meilisearch is the only embedded search
- Gap-fill 16: Ignores SurrealDB concurrency

**Reality** (verified from `src-tauri/src/commands/state.rs`):

Dual-backend during migration:

| Backend | Location | Status | Technology |
|---------|----------|--------|------------|
| **Meilisearch** | `core/engine/` (14 public modules) | Active primary | Inlined `milli` engine, LMDB storage |
| **SurrealDB** | `core/storage/` (8 modules) | Migration target | RocksDB, HNSW 768-dim + BM25 |

Key types from `AppState` (`commands/state.rs:45-90`):
- `embedded_search: Arc<EmbeddedSearch>` — always initialized
- `ingestion_pipeline: Arc<MeilisearchPipeline>` — always initialized
- `surreal_storage: Option<Arc<SurrealStorage>>` — `None` until migration complete

**Correction for all documents**: TUI initializes `Meilisearch` from
`core::engine`. When `SurrealStorage` is available (checked via
`app_state.surreal_storage.is_some()`), prefer `core::storage::search::hybrid_search`.
No LanceDB. No fastembed.

The engine module (`core/engine/mod.rs`) re-exports:

```
search, rag, preprocessing, vector, chat, llm_backend, settings, options, index
```

### A.2 — Workspace Structure

**What original says**: Section 10 proposes a 3-crate Cargo workspace.
**What gap-fill says**: Gap-fill 17 correctly says "single crate, not workspace."

**Reality** (verified from `src-tauri/Cargo.toml`):

Single crate with `[[bin]]` targets. Already working. The TUI binary
(`tui_main.rs:14`) uses `#[tokio::main]` and imports from
`ttrpg_assistant::core::*` and `ttrpg_assistant::tui::*`.

**Correction**: Original Section 10 is wrong. Gap-fill 17 is correct. Single
crate, `[[bin]]` targets, no workspace restructuring needed.

### A.3 — Existing TUI Code

**What both sets claim**: Neither acknowledges the existing TUI implementation.
Gap-fill 18 Phase 0 says "Create `src/tui/`" as if it doesn't exist.

**Reality**: 24 source files in `src-tauri/src/tui/` plus `tui_main.rs` entry
point and `core/llm/engine_backend.rs` bridge. See
[Appendix: Existing TUI Inventory](#appendix-existing-tui-inventory) for the
complete file list with line counts and status.

Working features:
- **5-panel layout**: Rail, header, content area, input, status bar
  (`tui/ui/mod.rs:20`)
- **Vi-mode**: Normal/Insert with `gg`, `G`, `j/k` scroll, `i`/`a`/`Escape`
  (`tui/app.rs:27-30`)
- **Chat**: Message history, markdown rendering via pulldown-cmark, streaming
  LLM responses (`tui/ui/chat.rs`, `tui/views/chat.rs`)
- **8-step campaign wizard**: Basics, Intent, Scope, Players, Party, Arcs,
  Content, Review — with draft resume (`tui/views/wizard/`)
- **LLM status**: Connection indicator, token count, cost display
  (`tui/ui/header.rs`, `tui/ui/status_bar.rs`)
- **Theme system**: 35 named color constants, 6 composite style functions
  (`tui/theme.rs`)

**Correction**: All documents must treat this as baseline. New work extends the
`View` enum (`app.rs:34`), adds view modules following the dispatch pattern in
`views/mod.rs:14-18`, and follows existing patterns.

### A.4 — Ratatui Version

**Gap analysis claims**: ratatui is now v0.30 with `ratatui::run()`.

**Reality** (`Cargo.toml:134-135`):
```toml
ratatui = { version = "0.29", features = ["crossterm"] }
crossterm = { version = "0.28", features = ["event-stream"] }
```

Existing code uses manual `crossterm::terminal::enable_raw_mode()` in
`tui/terminal.rs`.

**Decision**: Stay on ratatui 0.29 / crossterm 0.28 for now. The existing TUI
works. Upgrade to 0.30 is a separate task (Phase 9 polish) if the `ratatui::run()`
API provides meaningful simplification. The manual terminal setup in
`terminal.rs` is only 52 lines and is well-tested.

---

## Part B: Cross-Document Conflicts

### B.1 — SurrealDB vs Meilisearch Primary Backend

| Source | Claim |
|--------|-------|
| CLAUDE.md | "codebase is currently migrating from SQLite + Meilisearch" |
| Original 04 | Assumes external Meilisearch |
| Gap-fill 12 | Assumes embedded Meilisearch only |
| Gap-fill 16 | No SurrealDB concurrency strategy |

**Resolution**: Document the dual-backend state explicitly.

- Meilisearch is primary **today** (embedded via `milli`, no HTTP server)
- SurrealDB is the **target** (RocksDB backend, unified storage)
- TUI must initialize both (Meilisearch always; SurrealDB when available)
- Search commands try SurrealDB first, fall back to Meilisearch:

```rust
// Pattern for search commands in TUI
async fn search(&self, query: &str, embedding: Option<Vec<f32>>) -> Result<Vec<SearchHit>> {
    if let Some(surreal) = &self.surreal_storage {
        // Prefer SurrealDB path
        surreal.hybrid_search(query, embedding, &config, None).await
    } else {
        // Fallback to Meilisearch engine
        self.engine.search(index, &search_query).await
    }
}
```

- Migration progress view (from gap-fill 16) must show SurrealDB migration status
- Database-level locks (LMDB for Meilisearch, RocksDB for SurrealDB) handle
  concurrency — no separate `fs2` file lock needed for search (see B.5/C.10)

### B.2 — Command Wrapper Audit

| Source | Claim |
|--------|-------|
| Gap-fill 15 | "Remove personality commands (150K lines), archetype commands (100K lines)" |
| Gap-fill 18 Phase 0 | "1-2 weeks" for scaffolding including command removal |

**Resolution**: 22K lines of `commands/` contain business logic mixed with Tauri
IPC wrappers. Gap-fill 18's Risk R3 acknowledges this but Phase 0 timing is too
aggressive.

The existing TUI already validates the approach — `tui_main.rs` calls
`core/llm/LLMRouter` and `database::Database` directly, bypassing `commands/`
entirely.

Add a dedicated **Command Audit** task in Phase 0 (1 week):
1. For each `commands/` module, identify logic that belongs in `core/`
2. Extract business logic into appropriate `core/` modules
3. Leave IPC wrappers as thin pass-throughs (they remain for Tauri binary)
4. TUI calls `core/` directly — never `commands/`

### B.3 — OAuth Flow

| Source | Claim |
|--------|-------|
| Gap-fill 12 | Onboarding includes OAuth for Claude/Gemini/Copilot |
| Gap-fill 18 Risk R4 | OAuth providers may reject localhost redirect URIs |

**Resolution**: The codebase already has three OAuth implementations:

| Provider | Module | Flow | TUI Approach |
|----------|--------|------|--------------|
| Claude | `oauth/claude/` | PKCE + callback server | Localhost callback (`oauth/callback_server.rs`) |
| Gemini | `oauth/gemini/` | OAuth + project mgmt | Localhost callback |
| Copilot | `oauth/copilot/` | Device code flow | Display code, user opens browser |

All three work without a webview. Gap-fill 12's onboarding wizard needs
**provider-specific** auth step UIs, not a generic OAuth flow:
- Claude/Gemini: "Opening browser..." spinner + callback listener
- Copilot: Display device code + verification URL, poll for completion

### B.4 — Binary Size

| Source | Claim |
|--------|-------|
| Gap-fill 17 | Estimates 25-40MB after removing Tauri |
| Gap-fill 18 Risk R10 | `milli` + `surrealdb` may keep it >40MB |

**Resolution**: Not a blocking concern. The TUI binary doesn't "remove Tauri" —
it's a separate `[[bin]]` target in the same crate. The Tauri binary continues
to exist.

Action items (Phase 9):
- Profile with `cargo bloat` after Phase 0
- Feature-gate heavy optional deps if needed:
  - `surrealdb` behind `storage` feature
  - `candle` behind `local-embeddings` feature
- LTO + `opt-level = 'z'` for release profile (already in project conventions)

### B.5 — Campaign Wizard Coverage

| Source | Claim |
|--------|-------|
| Gap-fill 14 | Proposes 8-step campaign wizard TUI design |
| Existing code | `tui/views/wizard/` implements all 8 steps |

**Resolution**: Gap-fill 14's wizard section is **already implemented**. The
wizard view (`tui/views/wizard/mod.rs`) includes:
- All 8 steps: Basics, Intent, Scope, Players, Party, Arcs, Content, Review
- Draft resume with selection UI
- Progress bar, contextual hints, error display
- Field navigation (Tab/Shift-Tab), step advancement, back/skip

Mark wizard as **DONE**. Focus gap-fill 14 efforts on NPC gen, character gen,
and location gen (which are NOT yet in the TUI).

---

## Part C: Remaining Gaps

### C.1 — Voice System Detail

**Current coverage**: Original Section 06 proposes `tts` + `rodio`. Gap-fill 14
doesn't cover voice. Gap-fill 18 Phase 7 allocates 1-2 weeks.

**Reality** (`core/voice/`, verified):

| Component | Module | Scope |
|-----------|--------|-------|
| Providers | `providers/` | 11 providers: Piper, ElevenLabs, Coqui, Fish Audio, GPT-SoVITS, XTTS v2, OpenAI, Ollama, Chatterbox, Fish Speech, Dia |
| Queue | `queue.rs` | `SynthesisQueue` with jobs, priorities, workers |
| Cache | `cache.rs` | `AudioCache` with TTL, size limits, stats |
| Profiles | `profiles.rs` | `VoiceProfile` with age, gender, metadata |
| Presets | `presets.rs` | DM presets, tagged preset discovery |
| Detection | `detection.rs` | Auto-detect available providers |
| Download | `download.rs` | Piper voice download with progress |
| Install | `install.rs` | Provider installation and setup |

**Gap**: Need a dedicated voice TUI segment covering:
1. Provider configuration (detect, enable/disable, set endpoints)
2. Profile browser (list, preview, assign to NPCs)
3. Synthesis queue view (pending/active/completed jobs)
4. Cache management (size, TTL, clear)
5. NPC-to-voice assignment (links to C.9)

### C.2 — Relationship Graph

**Current coverage**: Gap-fill 14 mentions but doesn't design.

**Reality**: `commands/relationships/` with `EntityRelationship`, 9 entity
types, 25+ relationship types. SurrealDB `npc_relation` table for graph edges.
`core/campaign/relationships.rs` has `RelationshipManager`.

**Gap**: Need TUI view for:
1. Entity list with type filtering
2. Relationship CRUD (add, edit, remove edges)
3. Entity picker (fuzzy search by name)
4. Graph visualization (ASCII tree or adjacency list — full graph rendering
   deferred to later)

### C.3 — World State & Timeline

**Current coverage**: Neither document set designs these views.

**Reality**:
- `core/session/timeline.rs` — 28+ event types
- `commands/world/` — calendar, events, state
- `commands/timeline/` — timeline queries
- `core/campaign/world_state.rs` — `WorldStateManager`

**Gap**: Need TUI views for:
1. Timeline browser (chronological event list, type filtering)
2. Calendar view (session schedule, in-world dates)
3. World state snapshot (current conditions, active effects)

### C.4 — Audit & Usage Tracking

**Current coverage**: Neither document set designs these views.

**Reality**:
- `core/audit.rs` — 20+ event types
- `core/budget.rs` — budget periods, limits, actions
- `core/usage/` — token/cost tracking per provider
- `core/cost_predictor.rs` — cost estimation
- `TuiApp.token_usage` and `TuiApp.estimated_cost` — already tracked in TUI state

**Gap**: Need TUI views for:
1. Budget view (set limits, view spending by period/provider)
2. Audit log viewer (filter by event type, time range)
3. Usage summary (token counts, costs, by provider)

### C.5 — Engine Module Documentation

**Current coverage**: Neither document set describes the engine module.

**Reality**: `core/engine/` is the inlined Meilisearch engine (from wilysearch).
14 public modules providing search, RAG, preprocessing, vector store, chat
integration, and index management.

**Gap**: Need documentation of:
1. Engine API surface and how TUI initializes it
2. Relationship between `core/engine/preprocessing` and `core/preprocess/`
   (duplicate preprocessing paths exist)
3. How `core/engine::llm_backend::LlmBackend` trait relates to
   `core/llm/engine_backend.rs::RouterLlmBackend`

**Resolution for TUI**: Wire engine initialization in `tui_main.rs`:

```rust
use ttrpg_assistant::core::engine::{Meilisearch, MeilisearchOptions};

let engine_options = MeilisearchOptions::new(&data_dir);
let meilisearch = Meilisearch::new(engine_options).await?;
```

Then pass to `TuiApp` for search/RAG operations.

### C.6 — NPC Conversation Flow

**Current coverage**: Gap-fill 14 covers NPC generation but not conversations.

**Reality**: `commands/npc/conversations.rs` implements `stream_npc_chat()` with
two modes:
- `"about"` — DM assistant mode (develop backstory, personality, story hooks)
- `"voice"` — Roleplay mode (AI speaks as NPC in first person)

**Gap**: NPC conversation view reusing existing chat architecture with:
1. Mode toggle (about/voice) in the header or status bar
2. Per-NPC context injection (personality, archetype, voice profile)
3. Conversation history scoped to NPC

### C.7 — Embedding Provider Configuration

**Current coverage**: Gap-fill 12 has extraction settings but not embedding config.

**Reality**: `core/search/providers/` has `OllamaEmbeddingProvider` and
`OpenAIEmbeddingProvider` implementing `EmbeddingProvider` trait.

**Gap**: Need TUI settings for:
1. Embedding provider selection (Ollama / OpenAI / none)
2. Model choice per provider
3. Batch size configuration
4. Test embedding generation (verify connectivity)

### C.8 — Query Preprocessing Controls

**Current coverage**: Neither document set covers preprocessing toggles.

**Reality**: `core/preprocess/config.rs` has `PreprocessConfig` with toggleable
typo correction and synonym expansion. `AppState` holds
`query_pipeline: Option<Arc<AsyncRwLock<QueryPipeline>>>`.

**Gap**: Need search settings for:
1. Enable/disable typo correction
2. Enable/disable synonym expansion
3. Adjust semantic ratio (0.0 = pure keyword, 1.0 = pure semantic)
4. Dictionary rebuild trigger (after new content ingestion)

### C.9 — NPC-to-Voice Assignment Flow

**Current coverage**: Gap-fill 14 shows NPC gen, gap-fill 15 shows personality.
Neither shows the end-to-end flow.

**Reality**: NPCs have personality profiles, archetypes, and voice settings as
separate concerns, but no unified configuration workflow exists.

**Gap**: Need unified NPC configuration view or workflow:
1. Generate NPC (gap-fill 14)
2. Assign personality profile
3. Assign archetype
4. Assign voice profile (from C.1)
5. Configure dialect (vocabulary bank)
6. Preview (sample dialogue with voice)

### C.10 — Lock File Strategy During Dual-Binary Period

**Current coverage**: Gap-fill 16 proposes `fs2` file lock.

**Reality**:
- Embedded Meilisearch uses LMDB which has **its own file locking**
- SurrealDB + RocksDB also has **native file locking**
- SQLite uses WAL mode with built-in locking

**Resolution**: Database-level locks suffice. An app-level `fs2` lock is
**not needed** for data integrity. What IS needed:

1. A friendly error message if a second instance tries to open the same data dir
   (LMDB/RocksDB will return an error — catch and display it)
2. A `--data-dir` CLI flag so users can run multiple instances with different
   data directories if desired

---

## Part D: Reconciled Task Breakdown

### Phase 0: Scaffold & Reconcile (2-3 weeks)

| ID | Task | Source | Status | Notes |
|----|------|--------|--------|-------|
| 0.1 | Verify existing TUI compiles and runs | NEW | Not started | `cargo build --bin ttrpg-tui` |
| 0.2 | Audit `commands/` for extractable business logic | Gap-fill 18 | Not started | Produce module-by-module report |
| 0.3 | Extract business logic from commands to core | Gap-fill 18 | Not started | Depends on 0.2 |
| 0.4 | Wire engine initialization in `tui_main.rs` | NEW (C.5) | Not started | `Meilisearch::new()` + pass to `TuiApp` |
| 0.5 | Add `--data-dir` CLI flag and lock error handling | Gap-fill 16 / C.10 | Not started | No `fs2` — catch DB lock errors |
| 0.6 | Create `config.toml` for TUI-specific settings | Gap-fill 12/16 | Not started | Theme, keybindings, default provider |
| 0.7 | Document engine module API surface | NEW (C.5) | Not started | Inline doc comments + architecture note |

### Phase 1: Core Infrastructure (2-3 weeks)

| ID | Task | Source | Status | Notes |
|----|------|--------|--------|-------|
| 1.1 | Error handling (`TuiError`, 3-zone notifications) | Gap-fill 13 | Not started | Toast area, modal, inline |
| 1.2 | First-run onboarding wizard | Gap-fill 12 | Not started | Provider auth steps (B.3 resolution) |
| 1.3 | Settings view (LLM, Voice, Library, Theme, Data, About) | Gap-fill 12 | Not started | 6 tab sections |
| 1.4 | Command palette with nucleo fuzzy matching | Original 09 | Not started | `Ctrl-P` or `:` in Normal mode |
| 1.5 | Engine + SurrealDB initialization and health check | A.1, C.5 | Not started | Dual-backend init per B.1 |

### Phase 2: Chat Enhancement (1-2 weeks)

| ID | Task | Source | Status | Notes |
|----|------|--------|--------|-------|
| 2.1 | Chat view | Original 02 | **DONE** | `tui/views/chat.rs` |
| 2.2 | Markdown rendering | Original 02 | **DONE** | pulldown-cmark in `tui/ui/chat.rs` |
| 2.3 | Streaming LLM responses | Original 02 | **DONE** | `stream_rx` channel in `TuiApp` |
| 2.4 | NPC conversation modes (about/voice) | NEW (C.6) | Not started | Reuse chat, add mode toggle |
| 2.5 | Model/provider switching popup | Original 02 | Not started | Overlay list of configured providers |

### Phase 3: Library & Search (2 weeks)

| ID | Task | Source | Status | Notes |
|----|------|--------|--------|-------|
| 3.1 | Document library view (list, metadata, status) | Original 04 | Not started | Uses engine index listing |
| 3.2 | Search with preprocessing display | Original 04 | Not started | Show corrections/expansions |
| 3.3 | Document ingestion with progress | Original 04 | Not started | kreuzberg extraction + chunking |
| 3.4 | Embedding provider config UI | NEW (C.7) | Not started | Provider, model, batch size |
| 3.5 | Preprocessing toggles (typo, synonyms, ratio) | NEW (C.8) | Not started | In settings or search bar |

### Phase 4: Campaign & Session (3-4 weeks)

| ID | Task | Source | Status | Notes |
|----|------|--------|--------|-------|
| 4.1 | Campaign wizard | Original 08 | **DONE** | `tui/views/wizard/` — 8 steps |
| 4.2 | Campaign dashboard / CRUD | Original 08 | Not started | List, select, edit, delete |
| 4.3 | Session management | Original 08 | Not started | Create, list, select active |
| 4.4 | Combat tracker | Original 08 | Not started | Initiative, HP, conditions |
| 4.5 | Timeline browser | NEW (C.3) | Not started | Chronological events, filtering |
| 4.6 | Data migration progress view | Gap-fill 16 | Not started | SQLite/Meili to SurrealDB status |

### Phase 5: Generation (2-3 weeks)

| ID | Task | Source | Status | Notes |
|----|------|--------|--------|-------|
| 5.1 | Character gen (10 systems) | Gap-fill 14 | Not started | `core/character_gen/` |
| 5.2 | NPC gen with streaming | Gap-fill 14 | Not started | `core/npc_gen/` |
| 5.3 | Location gen (36 types) | Gap-fill 14 | Not started | `core/location_gen/types.rs` |
| 5.4 | NPC browser + detail view | Gap-fill 14 | Not started | List, search, inspect |
| 5.5 | Location browser + detail | Gap-fill 14 | Not started | List, search, inspect |

### Phase 6: Personality & Archetype (2 weeks)

| ID | Task | Source | Status | Notes |
|----|------|--------|--------|-------|
| 6.1 | Personality browser/editor | Gap-fill 15 | Not started | `PersonalityStore` browsing |
| 6.2 | Blend rule editor | Gap-fill 15 | Not started | `BlendRuleStore` CRUD |
| 6.3 | Archetype tree browser | Gap-fill 15 | Not started | `ArchetypeRegistry` hierarchy |
| 6.4 | Setting pack manager | Gap-fill 15 | Not started | `SettingPackLoader` UI |
| 6.5 | NPC-to-voice assignment flow | NEW (C.9) | Not started | Unified NPC config workflow |

### Phase 7: Voice & Audio (1-2 weeks)

| ID | Task | Source | Status | Notes |
|----|------|--------|--------|-------|
| 7.1 | Voice provider config (11 providers) | NEW (C.1) | Not started | Detect, enable, configure |
| 7.2 | Voice profile browser | NEW (C.1) | Not started | List, preview, manage |
| 7.3 | Synthesis queue view | NEW (C.1) | Not started | Job list, status, progress |
| 7.4 | Cache management | NEW (C.1) | Not started | Size, TTL, clear |

### Phase 8: Enrichment (2 weeks)

| ID | Task | Source | Status | Notes |
|----|------|--------|--------|-------|
| 8.1 | Relationship graph browser | NEW (C.2) | Not started | Entity list, edge CRUD |
| 8.2 | World state / calendar view | NEW (C.3) | Not started | Timeline, calendar, state snapshot |
| 8.3 | Budget view | NEW (C.4) | Not started | Limits, spending, by provider |
| 8.4 | Audit log viewer | NEW (C.4) | Not started | Filter, time range, event types |

### Phase 9: Polish & Ship (2 weeks)

| ID | Task | Source | Status | Notes |
|----|------|--------|--------|-------|
| 9.1 | Terminal compatibility testing | Gap-fill 18 | Not started | kitty, alacritty, wezterm, foot |
| 9.2 | Snapshot tests (insta + TestBackend) | Original 11 | Not started | Regression suite |
| 9.3 | CI/CD pipeline | Original 10 | Not started | GitHub Actions for TUI binary |
| 9.4 | Package distribution (AUR, Homebrew, Nix) | Original 10 | Not started | Binary releases |
| 9.5 | Evaluate ratatui 0.30 upgrade | Gap-fill GAP-ANALYSIS | Not started | Only if `ratatui::run()` simplifies setup |

---

## Part E: View Routing Summary

Expanded `View` enum (merging both document sets + gaps). Extends the current
enum at `tui/app.rs:34-37`:

```rust
/// Active view in the TUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    // ---- Phase 0 (existing, working) ----
    Chat,
    Wizard,

    // ---- Phase 1 ----
    Settings,
    Onboarding,

    // ---- Phase 3 ----
    Library,
    Search,

    // ---- Phase 4 ----
    CampaignDashboard,
    SessionManager,
    CombatTracker,
    Timeline,
    MigrationProgress,

    // ---- Phase 5 ----
    CharacterGenerator,
    NpcBrowser,
    NpcGenerator,
    NpcConversation,
    NpcDetail,
    LocationBrowser,
    LocationGenerator,

    // ---- Phase 6 ----
    PersonalityBrowser,
    PersonalityEditor,
    ArchetypeBrowser,

    // ---- Phase 7 ----
    VoiceManager,

    // ---- Phase 8 ----
    RelationshipBrowser,
    WorldState,
    BudgetView,
    AuditLog,
}
```

Each variant maps to a task in Part D. The dispatch pattern in
`views/mod.rs:14-18` extends naturally:

```rust
pub fn render_content(app: &TuiApp, frame: &mut Frame, area: Rect) {
    match app.active_view {
        View::Chat => chat::render(app, frame, area),
        View::Wizard => wizard::render(app, frame, area),
        View::Settings => settings::render(app, frame, area),
        View::Library => library::render(app, frame, area),
        // ... etc
    }
}
```

The rail (`tui/ui/rail.rs:13-19`) extends with new nav items. Placeholder items
("Li", "Se", "St") already exist — wire them to the new views as implemented.

---

## Appendix: Key File Reference

| File | Why | Line |
|------|-----|------|
| `src-tauri/src/tui/app.rs` | `View` enum, `TuiApp` struct, event loop | 34, 50 |
| `src-tauri/src/tui/views/mod.rs` | View dispatch pattern to follow | 14 |
| `src-tauri/src/tui/event.rs` | `TuiEvent` enum (5 variants) | 6 |
| `src-tauri/src/tui/ui/rail.rs` | Navigation items to extend | 13 |
| `src-tauri/src/tui/ui/mod.rs` | 5-panel layout, rail toggle | 20 |
| `src-tauri/src/tui/theme.rs` | Color palette, style functions | 1 |
| `src-tauri/src/tui/terminal.rs` | Terminal setup/teardown | 1 |
| `src-tauri/src/tui/config.rs` | Data dir, LLM config loading | 1 |
| `src-tauri/src/commands/state.rs` | Full `AppState` definition | 45 |
| `src-tauri/src/tui_main.rs` | TUI entry point, initialization | 14 |
| `src-tauri/src/core/engine/mod.rs` | Meilisearch engine re-exports | 1 |
| `src-tauri/src/core/storage/mod.rs` | SurrealDB storage API | 1 |
| `src-tauri/src/core/llm/engine_backend.rs` | Engine-to-Router bridge | 24 |
| `src-tauri/src/core/voice/mod.rs` | Voice system (11 providers) | 1 |
| `src-tauri/src/core/voice/providers/mod.rs` | Provider trait + registry | 28 |
| `src-tauri/src/core/npc_gen/mod.rs` | NPC generation API | — |
| `src-tauri/src/core/personality/mod.rs` | Personality system | — |
| `src-tauri/src/core/archetype/mod.rs` | Archetype resolution | — |
| `src-tauri/src/core/character_gen/mod.rs` | Character gen (10 systems) | — |
| `src-tauri/src/core/location_gen/types.rs` | Location types (36 variants) | — |
| `src-tauri/src/core/preprocess/config.rs` | Preprocessing toggles | — |

---

## Appendix: Existing TUI Inventory

24 source files in `src-tauri/src/tui/`, verified 2026-02-22:

| File | Purpose | Status |
|------|---------|--------|
| `mod.rs` | Module declarations | Working |
| `app.rs` | `TuiApp` struct, `Mode`, `View`, `tokio::select!` event loop | Working |
| `terminal.rs` | Terminal setup/teardown with panic hook | Working |
| `config.rs` | Data dir resolution, LLM config loading | Working |
| `event.rs` | `TuiEvent` enum (Key, Mouse, Tick, StreamChunk, Resize) | Working |
| `theme.rs` | 35 color constants, 6 composite style functions | Working |
| `ui/mod.rs` | 5-panel root layout (rail + header + content + status) | Working |
| `ui/chat.rs` | Markdown rendering via pulldown-cmark | Working |
| `ui/input.rs` | tui-textarea with mode-aware border color | Working |
| `ui/rail.rs` | Nav rail (5 items, 2 wired to views) | Working |
| `ui/header.rs` | LLM status indicator, token count | Working |
| `ui/status_bar.rs` | Mode badge, cost display | Working |
| `views/mod.rs` | View dispatch (`match app.active_view`) | Working |
| `views/chat.rs` | Chat layout (messages + input) | Working |
| `views/wizard/mod.rs` | `WizardView` struct, rendering, helpers | Working |
| `views/wizard/forms.rs` | `WizardFormState` enum, field management | Working |
| `views/wizard/step_basics.rs` | Step 1: Campaign name, system, setting | Working |
| `views/wizard/step_intent.rs` | Step 2: Campaign intent/goals | Working |
| `views/wizard/step_scope.rs` | Step 3: Scope definition | Working |
| `views/wizard/step_players.rs` | Step 4: Player configuration | Working |
| `views/wizard/step_party.rs` | Step 5: Party composition | Working |
| `views/wizard/step_arcs.rs` | Step 6: Arc structure | Working |
| `views/wizard/step_content.rs` | Step 7: Initial content | Working |
| `views/wizard/step_review.rs` | Step 8: Review and confirm | Working |

Supporting files outside `tui/`:

| File | Purpose | Status |
|------|---------|--------|
| `tui_main.rs` | TUI binary entry point | Working |
| `core/llm/engine_backend.rs` | `RouterLlmBackend` bridge | Working |

---

## Verification Checklist

- [x] Every `core/` module referenced in AppState has a corresponding task
- [x] Every `View` enum variant maps to exactly one task
- [x] Type names match actual codebase types (grep-verified against `commands/state.rs`)
- [x] Phase dependencies are acyclic (each phase depends only on prior phases)
- [x] Existing TUI code marked as DONE, not re-planned
- [x] Voice provider count verified (11 providers, not 12)
- [x] TUI file count verified (24 files, not 25)
- [x] Ratatui version confirmed (0.29, not 0.30)
- [x] Storage dual-backend documented with fallback pattern
- [x] OAuth flows documented per-provider (not generic)
- [x] Lock strategy resolved (DB-level locks, no fs2)
