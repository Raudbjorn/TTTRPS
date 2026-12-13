//! Legacy Search Client
//!
//! This module previously used `meilisearch_sdk` for HTTP-based Meilisearch operations.
//! The SDK dependency has been removed — all search operations should now use the
//! embedded engine via `EmbeddedSearch` (see `core::search::embedded`).
//!
//! The `SearchClient` struct is preserved for downstream type compatibility.
//! Instance methods that relied on the SDK now return `SearchError::InitError`.
//! Static helper methods (`select_index_for_source_type`, `all_indexes`) still work.

use serde::Deserialize;
use std::collections::HashMap;

use super::config::{
    all_indexes, build_embedder_json, ollama_embedding_dimensions, EmbedderConfig, INDEX_CHAT,
    INDEX_DOCUMENTS, INDEX_FICTION, INDEX_LIBRARY_METADATA, INDEX_RULES, TASK_TIMEOUT_LONG_SECS,
    TASK_TIMEOUT_SHORT_SECS,
};
use super::error::{Result, SearchError};
use super::models::{FederatedResults, LibraryDocumentMetadata, SearchDocument, SearchResult};
use super::ttrpg::{
    TTRPGSearchDocument, TTRPGSearchResult, TTRPG_FILTERABLE_ATTRIBUTES,
    TTRPG_SEARCHABLE_ATTRIBUTES, TTRPG_SORTABLE_ATTRIBUTES,
};

// ============================================================================
// Search Client (legacy — use EmbeddedSearch instead)
// ============================================================================

/// Legacy HTTP search client.
///
/// **Deprecated**: Use `EmbeddedSearch` for new code. This struct exists only
/// for downstream type compatibility during the migration period.
pub struct SearchClient {
    host: String,
    api_key: Option<String>,
}

fn sdk_removed(method: &str) -> SearchError {
    SearchError::InitError(format!(
        "SearchClient::{method}() — meilisearch_sdk removed. Use EmbeddedSearch instead."
    ))
}

impl SearchClient {
    pub fn new(host: &str, api_key: Option<&str>) -> Self {
        log::warn!(
            "SearchClient::new() called — this is the legacy HTTP client. \
             Use EmbeddedSearch for embedded Meilisearch access."
        );
        Self {
            host: host.to_string(),
            api_key: api_key.map(|s| s.to_string()),
        }
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    // ========================================================================
    // Health & Connection (raw HTTP — no SDK dependency)
    // ========================================================================

    /// Check if Meilisearch is healthy (raw HTTP, no SDK)
    pub async fn health_check(&self) -> bool {
        let url = format!("{}/health", self.host);
        let client = reqwest::Client::new();
        match client.get(&url).send().await {
            Ok(resp) => resp.status().is_success(),
            Err(_) => false,
        }
    }

    /// Wait for Meilisearch to become healthy
    pub async fn wait_for_health(&self, timeout_secs: u64) -> bool {
        let start = std::time::Instant::now();
        let duration = std::time::Duration::from_secs(timeout_secs);
        while start.elapsed() < duration {
            if self.health_check().await {
                return true;
            }
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }
        false
    }

    // ========================================================================
    // Index Selection Helpers (static — no SDK dependency)
    // ========================================================================

    /// Select appropriate index based on source type
    pub fn select_index_for_source_type(source_type: &str) -> &'static str {
        super::config::select_index_for_source_type(source_type)
    }

    /// Get all index names
    pub fn all_indexes() -> Vec<&'static str> {
        all_indexes()
    }

    // ========================================================================
    // Embedder Configuration (raw HTTP — no SDK dependency)
    // ========================================================================

    /// Configure an embedder for semantic search on an index (raw HTTP)
    pub async fn configure_embedder(
        &self,
        index_name: &str,
        embedder_name: &str,
        config: &EmbedderConfig,
    ) -> Result<()> {
        let embedder_json = build_embedder_json(config);
        let url = format!("{}/indexes/{}/settings/embedders", self.host, index_name);
        let client = reqwest::Client::new();

        let mut request = client
            .patch(&url)
            .json(&serde_json::json!({ embedder_name: embedder_json }));

        if let Some(key) = &self.api_key {
            request = request.header("Authorization", format!("Bearer {}", key));
        }

        let response = request
            .send()
            .await
            .map_err(|e| SearchError::ConfigError(e.to_string()))?;

        if !response.status().is_success() {
            let error_text = response.text().await.unwrap_or_default();
            return Err(SearchError::ConfigError(format!(
                "Failed to configure embedder: {}",
                error_text
            )));
        }

        log::info!(
            "Configured embedder '{}' for index '{}'",
            embedder_name,
            index_name
        );
        Ok(())
    }

    /// Configure Ollama REST embedder on all content indexes (raw HTTP)
    pub async fn setup_ollama_embeddings(&self, host: &str, model: &str) -> Result<Vec<String>> {
        let dimensions = ollama_embedding_dimensions(model);
        let config = EmbedderConfig::OllamaRest {
            host: host.to_string(),
            model: model.to_string(),
            dimensions,
        };

        let mut configured = Vec::new();
        let content_indexes = all_indexes();

        for index_name in content_indexes {
            match self
                .configure_embedder(index_name, "ollama", &config)
                .await
            {
                Ok(_) => configured.push(index_name.to_string()),
                Err(e) => {
                    log::warn!("Failed to configure embedder on '{}': {}", index_name, e);
                }
            }
        }

        if configured.is_empty() {
            return Err(SearchError::ConfigError(
                "Failed to configure any indexes".to_string(),
            ));
        }

        Ok(configured)
    }

    /// Configure Copilot embeddings on all content indexes (raw HTTP)
    pub async fn setup_copilot_embeddings(
        &self,
        model: &str,
        dimensions: u32,
        api_key: &str,
    ) -> Result<Vec<String>> {
        let config = EmbedderConfig::Copilot {
            api_key: api_key.to_string(),
            model: model.to_string(),
            dimensions,
        };

        let mut configured = Vec::new();
        let content_indexes = all_indexes();

        for index_name in content_indexes {
            match self
                .configure_embedder(index_name, "copilot", &config)
                .await
            {
                Ok(_) => configured.push(index_name.to_string()),
                Err(e) => {
                    log::warn!("Failed to configure embedder on '{}': {}", index_name, e);
                }
            }
        }

        if configured.is_empty() {
            return Err(SearchError::ConfigError(
                "Failed to configure any indexes".to_string(),
            ));
        }

        Ok(configured)
    }

    /// Get current embedder configuration for an index (raw HTTP)
    pub async fn get_embedder_settings(
        &self,
        index_name: &str,
    ) -> Result<Option<serde_json::Value>> {
        let url = format!("{}/indexes/{}/settings/embedders", self.host, index_name);
        let client = reqwest::Client::new();

        let mut request = client.get(&url);
        if let Some(key) = &self.api_key {
            request = request.header("Authorization", format!("Bearer {}", key));
        }

        let response = request
            .send()
            .await
            .map_err(|e| SearchError::ConfigError(e.to_string()))?;

        if !response.status().is_success() {
            return Ok(None);
        }

        let settings: serde_json::Value = response
            .json()
            .await
            .map_err(|e| SearchError::ConfigError(e.to_string()))?;

        Ok(Some(settings))
    }

    // ========================================================================
    // Search (raw HTTP — hybrid search doesn't need SDK)
    // ========================================================================

    /// Hybrid search (keyword + semantic) on a single index (raw HTTP)
    pub async fn hybrid_search(
        &self,
        index_name: &str,
        query: &str,
        limit: usize,
        semantic_ratio: f32,
        embedder: Option<&str>,
    ) -> Result<Vec<SearchResult>> {
        let url = format!("{}/indexes/{}/search", self.host, index_name);
        let client = reqwest::Client::new();

        let body = serde_json::json!({
            "q": query,
            "limit": limit,
            "hybrid": {
                "semanticRatio": semantic_ratio,
                "embedder": embedder.unwrap_or("default")
            }
        });

        let mut request = client.post(&url).json(&body);

        if let Some(key) = &self.api_key {
            request = request.header("Authorization", format!("Bearer {}", key));
        }

        let response = request
            .send()
            .await
            .map_err(|e| SearchError::MeilisearchError(e.to_string()))?;

        if !response.status().is_success() {
            return self.search(index_name, query, limit, None).await;
        }

        #[derive(Deserialize)]
        struct HybridResponse {
            hits: Vec<SearchDocument>,
            #[serde(rename = "processingTimeMs")]
            _processing_time_ms: Option<u64>,
        }

        let result: HybridResponse = response
            .json()
            .await
            .map_err(|e| SearchError::MeilisearchError(e.to_string()))?;

        let search_results: Vec<SearchResult> = result
            .hits
            .into_iter()
            .enumerate()
            .map(|(i, doc)| SearchResult {
                document: doc,
                score: 1.0 - (i as f32 * 0.1).min(0.9),
                index: index_name.to_string(),
            })
            .collect();

        Ok(search_results)
    }

    /// Search a single index (raw HTTP)
    pub async fn search(
        &self,
        index_name: &str,
        query: &str,
        limit: usize,
        filter: Option<&str>,
    ) -> Result<Vec<SearchResult>> {
        let url = format!("{}/indexes/{}/search", self.host, index_name);
        let client = reqwest::Client::new();

        let mut body = serde_json::json!({
            "q": query,
            "limit": limit,
        });

        if let Some(f) = filter {
            body["filter"] = serde_json::Value::String(f.to_string());
        }

        let mut request = client.post(&url).json(&body);

        if let Some(key) = &self.api_key {
            request = request.header("Authorization", format!("Bearer {}", key));
        }

        let response = request
            .send()
            .await
            .map_err(|e| SearchError::MeilisearchError(e.to_string()))?;

        if !response.status().is_success() {
            let err = response.text().await.unwrap_or_default();
            return Err(SearchError::MeilisearchError(err));
        }

        #[derive(Deserialize)]
        struct SearchResponse {
            hits: Vec<SearchDocument>,
        }

        let result: SearchResponse = response
            .json()
            .await
            .map_err(|e| SearchError::MeilisearchError(e.to_string()))?;

        let search_results: Vec<SearchResult> = result
            .hits
            .into_iter()
            .enumerate()
            .map(|(i, doc)| SearchResult {
                document: doc,
                score: 1.0 - (i as f32 * 0.1).min(0.9),
                index: index_name.to_string(),
            })
            .collect();

        Ok(search_results)
    }

    /// Federated search across multiple indexes
    pub async fn federated_search(
        &self,
        query: &str,
        indexes: &[&str],
        limit_per_index: usize,
    ) -> Result<FederatedResults> {
        let start = std::time::Instant::now();
        let mut all_results = Vec::new();

        for index_name in indexes {
            match self.search(index_name, query, limit_per_index, None).await {
                Ok(results) => all_results.extend(results),
                Err(e) => {
                    log::warn!("Search in index '{}' failed: {}", index_name, e);
                }
            }
        }

        all_results
            .sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));

        let total_hits = all_results.len();
        let processing_time = start.elapsed().as_millis() as u64;

        Ok(FederatedResults {
            results: all_results,
            total_hits,
            processing_time_ms: processing_time,
        })
    }

    /// Search all content indexes (rules, fiction, documents)
    pub async fn search_all(&self, query: &str, limit: usize) -> Result<FederatedResults> {
        let indices = [INDEX_RULES, INDEX_FICTION, INDEX_DOCUMENTS];
        let per_index_limit = (limit + indices.len() - 1) / indices.len();
        self.federated_search(query, &indices, per_index_limit)
            .await
    }

    // ========================================================================
    // Stubbed methods (SDK removed — use EmbeddedSearch instead)
    // ========================================================================

    pub async fn ensure_index(&self, _name: &str, _primary_key: Option<&str>) -> Result<()> {
        Err(sdk_removed("ensure_index"))
    }

    pub async fn delete_index(&self, _name: &str) -> Result<()> {
        Err(sdk_removed("delete_index"))
    }

    pub async fn initialize_indexes(&self) -> Result<()> {
        Err(sdk_removed("initialize_indexes"))
    }

    pub async fn add_documents(
        &self,
        _index_name: &str,
        _documents: Vec<SearchDocument>,
    ) -> Result<()> {
        Err(sdk_removed("add_documents"))
    }

    pub async fn delete_by_filter(&self, _index_name: &str, _filter: &str) -> Result<()> {
        Err(sdk_removed("delete_by_filter"))
    }

    pub async fn delete_document(&self, _index_name: &str, _doc_id: &str) -> Result<()> {
        Err(sdk_removed("delete_document"))
    }

    pub async fn document_count(&self, _index_name: &str) -> Result<u64> {
        Err(sdk_removed("document_count"))
    }

    pub async fn clear_index(&self, _index_name: &str) -> Result<()> {
        Err(sdk_removed("clear_index"))
    }

    pub async fn get_all_stats(&self) -> Result<HashMap<String, u64>> {
        Err(sdk_removed("get_all_stats"))
    }

    pub async fn save_library_document(&self, _doc: &LibraryDocumentMetadata) -> Result<()> {
        Err(sdk_removed("save_library_document"))
    }

    pub async fn list_library_documents(&self) -> Result<Vec<LibraryDocumentMetadata>> {
        Err(sdk_removed("list_library_documents"))
    }

    pub async fn get_library_document(
        &self,
        _doc_id: &str,
    ) -> Result<Option<LibraryDocumentMetadata>> {
        Err(sdk_removed("get_library_document"))
    }

    pub async fn delete_library_document(&self, _doc_id: &str) -> Result<()> {
        Err(sdk_removed("delete_library_document"))
    }

    pub async fn delete_library_document_with_content(&self, _doc_id: &str) -> Result<()> {
        Err(sdk_removed("delete_library_document_with_content"))
    }

    pub async fn library_document_count(&self) -> Result<u64> {
        Err(sdk_removed("library_document_count"))
    }

    pub async fn rebuild_library_metadata(&self) -> Result<Vec<LibraryDocumentMetadata>> {
        Err(sdk_removed("rebuild_library_metadata"))
    }

    pub async fn configure_ttrpg_index(&self, _index_name: &str) -> Result<()> {
        Err(sdk_removed("configure_ttrpg_index"))
    }

    pub async fn add_ttrpg_documents(
        &self,
        _index_name: &str,
        _documents: Vec<TTRPGSearchDocument>,
    ) -> Result<()> {
        Err(sdk_removed("add_ttrpg_documents"))
    }

    pub async fn search_ttrpg(
        &self,
        _index_name: &str,
        _query: &str,
        _limit: usize,
        _filter: Option<&str>,
    ) -> Result<Vec<TTRPGSearchResult>> {
        Err(sdk_removed("search_ttrpg"))
    }
}
