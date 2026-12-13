# Napkin

## Corrections
| Date | Source | What Went Wrong | What To Do Instead |
|------|--------|----------------|-------------------|
| 2026-02-22 | self | Launched 3 background agents to fix files but they all blocked on the same missing Chat types — wasted compute spinning on cargo check | Fix foundational type/module issues FIRST before dispatching agents to fix consumer code |
| 2026-02-22 | self | Assumed milli's `ChatConfig` could replace old meilisearch-lib `ChatConfig` — they're completely different types (per-index search params vs global LLM config) | Always read the actual type definitions before assuming name == compatible. Check fields, not just names |
| 2026-02-22 | self | Tried to remove `meilisearch-types` dep thinking it was only transitive through milli | Check `grep -r crate_name src/` before removing deps. Engine code directly uses `meilisearch_types::locales::Locale` |
| 2026-02-22 | self | Used `frame.render_widget(textarea, area)` for `tui_textarea::TextArea` — Widget impl is on `&TextArea`, not owned | Always render `TextArea` by reference: `frame.render_widget(&textarea, area)` |
| 2026-02-22 | self | Imported `CodeBlockKind` from pulldown-cmark but only used `Tag::CodeBlock(_kind)` pattern | Check actual usage before importing specific enum variants |
| 2026-02-22 | self | Created wizard view files with `use crate::tui::app::Mode` import that was never used | Don't import types speculatively — add imports as code references them |
| 2026-02-22 | self | Used `idx.name()` and `idx.number_of_documents()` on `list_indexes()` result assuming it returned index objects — it returns `Vec<String>` | Always check actual return types. `list_indexes()` → `Vec<String>`, use `index_stats(uid)` for doc counts |
| 2026-02-22 | self | Wizard `render_hints` had `wizard: &WizardView` param but only used `state` | Name unused params with `_` prefix immediately, don't wait for compiler |
| 2026-02-22 | self | Used `processed.corrected_text()` — `ProcessedQuery` has public fields, not getters | `ProcessedQuery` fields: `.original`, `.corrected`, `.expanded`, `.text_for_embedding` — all public, no methods |
| 2026-02-22 | self | Imported `SynonymMap` when only using `build_default_ttrpg_synonyms()` return value | `build_default_ttrpg_synonyms()` returns `SynonymMap` but callers pass it directly to builder — no need to import the type |
| 2026-02-22 | self | Referenced `get_index_count(self)` helper that didn't exist | Inline simple expressions: `self.embedded_search.inner().list_indexes().map(\|v\| v.len()).unwrap_or(0)` |
| 2026-02-22 | self | Removed `QueryPipeline` from import then used it as return type in `init_query_pipeline()` | When moving imports around, check ALL usages in the file — return types count |

## User Preferences
- Answers to "can X be removed?" should be definitive with evidence (grep results, code references)
- User asks pointed technical questions — answer directly before continuing other work

## Patterns That Work
- Creating compatibility type modules (`engine/chat.rs`) to bridge old API expectations with new engine
- Adding `RwLock<Option<T>>` fields to engine structs for app-level config storage
- Running `cargo check --lib 2>&1 | grep -c "^error"` for quick error counts between iterations
- `cargo check --lib 2>&1 | grep "^error" | sort | uniq -c | sort -rn` to categorize errors
- Dispatching parallel agents for independent file fixes AFTER foundational types are in place
- Stub methods with `Err(Error::Internal(...))` for APIs that need runtime wiring later
- `Arc<AsyncRwLock<T>>` for shared state — Deref makes all `.read().await`/`.write().await` call sites work unchanged
- Scope-block pattern to drop `!Send` guards before `.await` points: `let val = { let guard = lock.read()...; guard.clone() };`
- **Second `[[bin]]` in same crate**: Works cleanly for TUI alongside Tauri binary. Imports `ttrpg_assistant::core`/`::database` — no Tauri types leak.
- **File-only logging for TUI**: `init_file_only()` skips stdout layer, keeps terminal clean for ratatui.
- **Direct LLMRouter calls**: `stream_chat()` returns `mpsc::Receiver<Result<ChatChunk>>` — perfect for `tokio::select!` without Tauri event system.
- **Config without AppHandle**: `dirs::data_dir().join("ttrpg-assistant").join("llm_config.json")` reads same config Tauri writes. `ProviderConfig` (aliased as `LLMConfig`) is the serde type.
- **All 7 phases in one pass**: When plan phases share files and each phase is small, implement them all together rather than artificially serializing.
- **Two QueryPipeline types exist**: `core::preprocess::pipeline::QueryPipeline` (old) and `core::engine::preprocessing::QueryPipeline` (new). The engine one is re-exported from `core::engine::mod.rs` and is the one to use.
- **Search API chain**: `EmbeddedSearch.inner()` → `Meilisearch.list_indexes()` → `Vec<String>`, then `Meilisearch.get_index(uid)` → `Arc<Index>` → `.search(&SearchQuery)` → `SearchResult { hits, .. }`. SearchHit has `.document` (serde_json::Map) and `.ranking_score` (Option<f64>).
- **Interactive TUI form pattern**: `LlmFormState` with `active_field: usize`, `editing: bool`, `edit_buffer: String`. `start_edit()` copies field→buffer, `commit_edit()` writes buffer→field+dirty, `cancel_edit()` restores. Render shows `█` cursor when editing.
- **Config round-trip**: `save_llm_config()` writes `ProviderConfig` to JSON, `load_llm_config()` reads it back. Same file at `data_dir()/llm_config.json` shared between TUI and Tauri binaries.
- **View pattern**: New views follow: state struct + Default + render fn → views/mod.rs dispatch → app.rs state field + key handler + optional async load method. Number key switching is global, `:` triggers command palette.
- **Async data loading on view switch**: Add `load_*()` async methods to TuiApp, call them from number key handlers. Keep render functions synchronous — they read cached state.
- **Command palette as overlay**: `Clear` widget + centered popup. Intercept keys before mode-specific handling via `self.command_palette.visible` check in `handle_key`.

## Patterns That Don't Work
- Launching agents before the types they depend on exist — they all spin on cargo check hitting the same unresolved imports
- Checking `cargo doc` to discover types — permission errors on shared build dir. Use `grep` on cargo git checkouts instead
- `find` in `~/.cargo/registry/src/` for git deps — they're in `~/.cargo/git/checkouts/` instead

## Architecture Lessons
- **Command layer is NOT thin**: 43 behaviors trapped at `#[tauri::command]` boundary — parsing, orchestration, concurrency guards, credential lifecycle, validation
- **code#state pattern**: OAuth callbacks may embed state in URL fragment after `#`. Parsing must happen before calling `complete_oauth_flow()`. Affects Claude + Gemini providers.
- **CSRF state validation inconsistency**: Gemini uses TOCTOU-safe `write().await` + `take()`. Claude only reads and never clears state — potential replay attack.
- **Service layer needed**: `src-tauri/src/services/` between commands and core. Commands become thin wrappers. TUI calls services directly. Plan: `planning/service-layer-extraction/`

## Domain Notes
- **Engine module** (`core/engine/`): Inlined from wilysearch. Wraps milli directly. All index ops are synchronous. Internal imports use `crate::core::engine::*`.
- **meilisearch-types**: Required direct dep — used by engine for `locales::Locale`. Also transitive through milli.
- **Chat types split**: milli has `ChatConfig` (per-index search config), app needs `ChatConfig` (global LLM provider config). Our `engine/chat.rs` provides the app-level types.
- **Lock ordering in Meilisearch struct**: `indexes` before `index_metadata`. New `chat_config` field has no ordering constraint (independent RwLock).
- **candle pins** (`=0.9.1`): Critical exact pins in Cargo.toml prevent milli build breakage from zip/typed-path conflicts.
- **`LLMConfig`** is `pub type LLMConfig = ProviderConfig` in `core/llm/client.rs`
- **`ProviderConfig`** is an enum (`Ollama`, `OpenAI`, `Google`, `Gemini`, etc.) in `core/llm/providers/mod.rs`
- **MessageRole exists in TWO places**: `core::llm::router::types::MessageRole` (System/User/Assistant) and `database::models::chat::MessageRole` (User/Assistant/Error/System) — different enums, same concept
- **`ChatMessageRecord.is_streaming`** is `i32` (0/1) — SQLite has no bool
- **Not a workspace**: `src-tauri/` is a standalone crate. All modules accessible via `ttrpg_assistant::*`
- **`OllamaProvider::localhost(model)`** is the convenience constructor for local Ollama
- **pulldown-cmark v0.10**: `Tag::Link` uses named fields `{ dest_url, .. }` pattern
- **Database concurrency**: SQLite WAL mode + 30s busy timeout configured in `Database::new()`. TUI and Tauri can share the DB safely.
- **`QueryPipelineBuilder` API**: `.dictionary_entries(Vec<(String, i64)>)` + `.synonym_map(SynonymMap)` + `.build()` → `Result<QueryPipeline>`
- **`ProcessedQuery` fields**: `.original` (raw), `.corrected` (typo-fixed), `.expanded` (synonym-expanded for FTS), `.text_for_embedding` (for vector search)
- **Pre-existing test breakage**: `meilisearch_integration_tests.rs` references removed APIs (`wait_for_task`, `add_documents`, `with_pagination`, `uid` field). Not caused by TUI changes — separate cleanup needed.
