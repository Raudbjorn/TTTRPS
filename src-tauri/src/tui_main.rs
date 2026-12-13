//! TUI entry point for the TTRPG Assistant.
//!
//! Shares 100% of backend code with the Tauri binary but renders
//! in the terminal via ratatui instead of a webview.

use std::path::PathBuf;
use std::sync::Arc;

use clap::Parser;
use tokio::sync::RwLock;

use ttrpg_assistant::core::engine::{
    QueryPipeline, QueryPipelineBuilder, build_default_ttrpg_synonyms,
};
use ttrpg_assistant::core::llm::{LLMRouter, RouterLlmBackend};
use ttrpg_assistant::core::search::EmbeddedSearch;
use ttrpg_assistant::database::{ChatOps, Database};
use ttrpg_assistant::tui::{app::TuiApp, config, terminal};

/// TTRPG Assistant — Terminal UI
#[derive(Parser, Debug)]
#[command(name = "ttrpg-tui", version, about)]
struct Cli {
    /// Override the data directory (default: ~/.local/share/ttrpg-assistant)
    #[arg(long, value_name = "DIR")]
    data_dir: Option<PathBuf>,
}

#[tokio::main]
async fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;

    let cli = Cli::parse();

    // File-only logging (stdout is reserved for TUI rendering)
    let _log_guard = ttrpg_assistant::core::logging::init_file_only();

    let data_dir = cli.data_dir.unwrap_or_else(config::data_dir);
    std::fs::create_dir_all(&data_dir).ok();

    // Initialize database (same path as Tauri app)
    let database = match Database::new(&data_dir).await {
        Ok(db) => db,
        Err(e) => {
            eprintln!("Failed to initialize database: {}", e);
            eprintln!("Another instance may be running, or the data directory is locked.");
            eprintln!("Data dir: {}", data_dir.display());
            std::process::exit(1);
        }
    };
    tracing::info!("Database initialized at {:?}", database.path());

    // Initialize embedded Meilisearch engine
    let meili_db_path = data_dir.join("meilisearch");
    let embedded_search = match EmbeddedSearch::new(meili_db_path) {
        Ok(es) => Arc::new(es),
        Err(e) => {
            eprintln!("Failed to initialize search engine: {}", e);
            eprintln!("The database may be locked by another instance.");
            std::process::exit(1);
        }
    };
    tracing::info!("Embedded Meilisearch initialized");

    // Create LLM router and load persisted config
    let llm_router = Arc::new(RwLock::new(LLMRouter::with_defaults()));

    if let Some(config) = config::load_llm_config() {
        tracing::info!("Applying persisted LLM configuration");
        let provider = config.create_provider();
        llm_router.write().await.add_provider(provider).await;
    } else {
        // Auto-discover Ollama
        tracing::info!("No persisted config — probing Ollama at localhost:11434");
        let client = reqwest::Client::new();
        if let Ok(resp) = client.get("http://localhost:11434/api/tags").send().await {
            if let Ok(json) = resp.json::<serde_json::Value>().await {
                let model = json
                    .get("models")
                    .and_then(|m| m.as_array())
                    .and_then(|a| a.first())
                    .and_then(|m| m.get("name"))
                    .and_then(|n| n.as_str())
                    .unwrap_or("llama3:latest")
                    .to_string();

                tracing::info!("Auto-configuring Ollama with model: {}", model);
                let provider = Arc::new(
                    ttrpg_assistant::core::llm::providers::OllamaProvider::localhost(model),
                );
                llm_router.write().await.add_provider(provider).await;
            }
        }
    }

    // Wire LLM backend into the Meilisearch engine (for chat/RAG)
    {
        let backend = Arc::new(RouterLlmBackend::new(llm_router.clone()));
        embedded_search.inner().set_llm_backend(backend);
        tracing::info!("LLM backend wired into embedded Meilisearch engine");
    }

    // Initialize QueryPipeline from corpus dictionaries (optional — degrades gracefully)
    let query_pipeline = init_query_pipeline(&data_dir);

    // Load TUI-specific configuration
    let tui_config = config::load_tui_config();

    // Get or create active chat session
    let session = database
        .get_or_create_active_chat_session()
        .await
        .expect("Failed to get/create chat session");
    tracing::info!("Chat session: {}", session.id);

    // Load existing messages
    let messages = database
        .get_chat_messages(&session.id, 200)
        .await
        .unwrap_or_default();
    tracing::info!("Loaded {} messages from history", messages.len());

    // Set up terminal
    let mut tui = terminal::setup()?;

    // Run app
    let mut app = TuiApp::new(
        database,
        llm_router,
        embedded_search,
        query_pipeline,
        tui_config,
        data_dir,
        session.id,
        messages,
    );
    let result = app.run(&mut tui).await;

    // Teardown terminal (always, even on error)
    terminal::teardown(&mut tui)?;

    result
}

/// Attempt to build a QueryPipeline from corpus dictionaries on disk.
///
/// Returns `None` if dictionary files don't exist or pipeline construction
/// fails — the TUI will operate with raw query passthrough.
fn init_query_pipeline(data_dir: &std::path::Path) -> Option<QueryPipeline> {
    let corpus_path = data_dir.join("ttrpg_corpus.txt");
    if !corpus_path.exists() {
        tracing::info!(
            "Corpus dictionary not found at {} — search preprocessing disabled",
            corpus_path.display()
        );
        return None;
    }

    tracing::info!("Building QueryPipeline from {}", corpus_path.display());

    // Parse corpus dictionary: each line is "word frequency"
    let entries: Vec<(String, i64)> = match std::fs::read_to_string(&corpus_path) {
        Ok(content) => content
            .lines()
            .filter_map(|line| {
                let mut parts = line.split_whitespace();
                let word = parts.next()?.to_string();
                let freq = parts.next().and_then(|f| f.parse::<i64>().ok()).unwrap_or(1);
                Some((word, freq))
            })
            .collect(),
        Err(e) => {
            tracing::warn!("Failed to read corpus dictionary: {} — preprocessing disabled", e);
            return None;
        }
    };

    // Build TTRPG synonym map
    let synonym_map = build_default_ttrpg_synonyms();

    match QueryPipelineBuilder::new()
        .dictionary_entries(entries)
        .synonym_map(synonym_map)
        .build()
    {
        Ok(pipeline) => {
            tracing::info!("QueryPipeline initialized successfully");
            Some(pipeline)
        }
        Err(e) => {
            tracing::warn!("QueryPipeline construction failed: {} — preprocessing disabled", e);
            None
        }
    }
}
