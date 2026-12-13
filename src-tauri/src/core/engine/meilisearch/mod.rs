mod federation;
mod maintenance;

use milli::progress::EmbedderStats;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{Arc, RwLock};
use tracing::{debug, instrument};

use crate::core::engine::error::{Error, Result};
use crate::core::engine::index::Index;
use crate::core::engine::options::MeilisearchOptions;
use crate::core::engine::vector::VectorStore;

/// Statistics for a single index.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexStats {
    /// Number of documents in the index.
    pub number_of_documents: u64,
    /// Whether the index is currently loaded in memory.
    pub is_indexing: bool,
    /// Distribution of fields across documents (field name -> count).
    pub field_distribution: BTreeMap<String, u64>,
    /// The primary key field, if set.
    pub primary_key: Option<String>,
}

/// Health status of the embedded Meilisearch instance.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthStatus {
    /// Status string, typically `"available"`.
    pub status: String,
}

/// Version information for the embedded Meilisearch engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionInfo {
    /// Git commit SHA (or `"embedded"` for the library build).
    pub commit_sha: String,
    /// Git commit date (or `"embedded"` for the library build).
    pub commit_date: String,
    /// Crate version from `Cargo.toml`.
    pub pkg_version: String,
}

/// Aggregate statistics across all indexes.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalStats {
    /// Total size of the database directory in bytes.
    pub database_size: u64,
    /// ISO-8601 timestamp of the last document or settings update.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_update: Option<String>,
    /// Per-index statistics keyed by index UID.
    pub indexes: HashMap<String, IndexStats>,
}

/// Information about a dump operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DumpInfo {
    /// Unique identifier for this dump.
    pub uid: String,
    /// Filesystem path where the dump was written.
    pub path: String,
}

/// Runtime-togglable experimental feature flags.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExperimentalFeatures {
    /// Enable Prometheus metrics endpoint.
    #[serde(default)]
    pub metrics: bool,
    /// Enable the logs route for real-time log streaming.
    #[serde(default)]
    pub logs_route: bool,
    /// Enable editing documents by function (JavaScript runtime).
    #[serde(default)]
    pub edit_documents_by_function: bool,
    /// Enable the `CONTAINS` filter operator.
    #[serde(default)]
    pub contains_filter: bool,
    /// Enable composite (multi-source) embedders.
    #[serde(default)]
    pub composite_embedders: bool,
    /// Enable multimodal embeddings.
    #[serde(default)]
    pub multimodal: bool,
    /// Enable the vector store settings in index configuration.
    #[serde(default)]
    pub vector_store_setting: bool,
}

/// Enhanced index information with metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexInfo {
    /// The unique identifier for this index.
    pub uid: String,
    /// The primary key field, if set.
    pub primary_key: Option<String>,
    /// ISO-8601 timestamp when the index was created.
    pub created_at: Option<String>,
    /// ISO-8601 timestamp when the index was last updated.
    pub updated_at: Option<String>,
}

/// Per-index creation and update timestamps, persisted as `metadata.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexMetadata {
    pub created_at: String,
    pub updated_at: String,
}

const METADATA_FILE: &str = "metadata.json";

use crate::core::engine::now_iso8601;

fn load_index_metadata(index_dir: &Path) -> Option<IndexMetadata> {
    let path = index_dir.join(METADATA_FILE);
    let data = std::fs::read_to_string(&path).ok()?;
    serde_json::from_str(&data).ok()
}

fn save_index_metadata(index_dir: &Path, meta: &IndexMetadata) -> Result<()> {
    let path = index_dir.join(METADATA_FILE);
    let data = serde_json::to_string(meta)?;
    std::fs::write(&path, data)?;
    Ok(())
}

/// Top-level handle for an embedded Meilisearch instance.
///
/// `Meilisearch` manages an in-memory cache of loaded indexes, each with its
/// own LMDB environment. Indexes are created, opened, and deleted through this
/// struct.
///
/// Thread safety: `Meilisearch` is `Send + Sync` and can be shared via `Arc`.
///
/// # Drop behavior
///
/// When dropped, `Meilisearch` releases all `Arc<Index>` handles.
/// The underlying `milli::Index` and `heed::Env` handle their own cleanup
/// (flushing writes, closing environments) safely.
pub struct Meilisearch {
    // Fields are `pub(crate)` so that `impl Meilisearch` blocks in sibling
    // sub-modules (federation.rs, maintenance.rs) can access them. They are
    // NOT part of the public API -- external crates cannot reach these fields.
    pub(crate) options: MeilisearchOptions,
    /// In-memory cache of opened index handles, keyed by index UID.
    ///
    /// Uses an `RwLock<Arc<HashMap>>` (COW pattern) to optimize for read-heavy workloads.
    /// Readers acquire a read lock, clone the Arc (cheap), and release the lock immediately.
    /// Writers acquire a write lock and clone the HashMap (expensive) to update it.
    ///
    /// # Lock Poisoning Strategy
    ///
    /// All `RwLock` fields recover from poisoned locks via `unwrap_or_else`
    /// with a `tracing::warn!` log. This is a deliberate choice: if a thread
    /// panics while holding a lock, we prefer degraded service (potentially
    /// stale cache) over cascading panics across all threads. Every recovery
    /// is logged so operators can investigate the original panic. The underlying
    /// LMDB data remains consistent regardless of in-memory cache state because
    /// LMDB uses its own transactional isolation.
    ///
    /// In-memory cache of opened index handles, keyed by index UID.
    ///
    /// # Lock ordering
    ///
    /// This lock must be acquired **before** `index_metadata`. See the
    /// module-level lock ordering comment for rationale.
    pub(crate) indexes: RwLock<Arc<HashMap<String, Arc<Index>>>>,
    /// Persisted metadata (created_at, updated_at) for each index.
    ///
    /// # Lock ordering
    ///
    /// This lock must be acquired **after** `indexes`. Never hold this
    /// lock while trying to acquire `indexes` -- doing so risks deadlock.
    pub(crate) index_metadata: RwLock<HashMap<String, IndexMetadata>>,
    pub(crate) vector_store: Option<Arc<dyn VectorStore>>,
    pub(crate) experimental_features: RwLock<ExperimentalFeatures>,
    /// Application-level chat/RAG configuration (LLM provider, API key, model, prompts).
    ///
    /// Stored in-memory only — persisted by the application layer if needed.
    pub(crate) chat_config: RwLock<Option<crate::core::engine::chat::ChatConfig>>,
    /// Optional LLM backend for chat completions.
    ///
    /// When set, `chat_completion()` and `chat_completion_stream()` use this
    /// backend to call an LLM after retrieving RAG context from the index.
    /// Uses `RwLock` for interior mutability since `Meilisearch` is typically
    /// wrapped in `Arc` before the LLM router is available.
    pub(crate) llm_backend: RwLock<Option<Arc<dyn crate::core::engine::llm_backend::LlmBackend>>>,
}

// Lock ordering: always acquire `indexes` before `index_metadata`.
// Violating this order risks deadlock. For example, `swap_indexes` acquires
// `indexes` (write) then `index_metadata` (write). Any code that needs both
// locks must follow this same order.

impl Meilisearch {
    /// Create a new embedded Meilisearch instance with the given options.
    ///
    /// Creates the database directory at `options.db_path` if it does not exist
    /// and loads persisted index metadata.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use crate::core::engine::{Meilisearch, MeilisearchOptions};
    ///
    /// let meili = Meilisearch::new(MeilisearchOptions {
    ///     db_path: "/tmp/my-search-db".into(),
    ///     ..Default::default()
    /// })?;
    /// # Ok::<(), crate::core::engine::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an error if the database directory cannot be created.
    pub fn new(options: MeilisearchOptions) -> Result<Self> {
        std::fs::create_dir_all(&options.db_path)?;

        // Load persisted metadata for all existing indexes, backfilling any that lack it
        let mut metadata_cache = HashMap::new();
        let indexes_dir = options.db_path.join("indexes");
        if indexes_dir.exists() {
            if let Ok(entries) = std::fs::read_dir(&indexes_dir) {
                for entry in entries.flatten() {
                    if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                        if let Some(uid) = entry.file_name().to_str() {
                            let uid = uid.to_string();
                            let meta = load_index_metadata(&entry.path()).unwrap_or_else(|| {
                                let now = now_iso8601();
                                let backfill = IndexMetadata {
                                    created_at: now.clone(),
                                    updated_at: now,
                                };
                                if let Err(e) = save_index_metadata(&entry.path(), &backfill) {
                                    tracing::warn!(uid = uid, error = %e, "failed to persist backfilled metadata");
                                }
                                backfill
                            });
                            metadata_cache.insert(uid, meta);
                        }
                    }
                }
            }
        }

        Ok(Self {
            options,
            indexes: RwLock::new(Arc::new(HashMap::new())),
            index_metadata: RwLock::new(metadata_cache),
            vector_store: None,
            experimental_features: RwLock::new(ExperimentalFeatures::default()),
            chat_config: RwLock::new(None),
            llm_backend: RwLock::new(None),
        })
    }

    /// Attach an external vector store for hybrid/vector search support.
    pub fn with_vector_store(mut self, vector_store: Arc<dyn VectorStore>) -> Self {
        self.vector_store = Some(vector_store);
        self
    }

    /// Attach an LLM backend for chat completion support.
    ///
    /// When set, `chat_completion()` and `chat_completion_stream()` will
    /// search the requested index for RAG context, then call this backend
    /// to generate responses.
    pub fn with_llm_backend(
        self,
        backend: Arc<dyn crate::core::engine::llm_backend::LlmBackend>,
    ) -> Self {
        *self.llm_backend.write().unwrap_or_else(|e| e.into_inner()) = Some(backend);
        self
    }

    /// Set the LLM backend after construction (e.g. from AppState setup).
    ///
    /// This method uses interior mutability, so it works even when `self`
    /// is behind an `Arc`.
    pub fn set_llm_backend(
        &self,
        backend: Arc<dyn crate::core::engine::llm_backend::LlmBackend>,
    ) {
        *self.llm_backend.write().unwrap_or_else(|e| {
            tracing::warn!("llm_backend RwLock poisoned in set_llm_backend, recovering");
            e.into_inner()
        }) = Some(backend);
    }

    /// Create a new index with the given UID and optional primary key.
    ///
    /// The UID must contain only ASCII alphanumeric characters, hyphens, or
    /// underscores. The index is immediately usable after creation.
    ///
    /// # Example
    ///
    /// ```no_run
    /// # use crate::core::engine::{Meilisearch, MeilisearchOptions};
    /// # let meili = Meilisearch::new(MeilisearchOptions::default())?;
    /// let movies = meili.create_index("movies", Some("id"))?;
    /// let logs = meili.create_index("logs", None)?;
    /// # Ok::<(), crate::core::engine::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// - [`Error::InvalidIndexUid`] if the UID contains invalid characters.
    /// - [`Error::IndexAlreadyExists`] if an index with this UID already exists.
    ///
    /// **Thread parallelism:** milli uses `rayon` internally for indexing
    /// operations. The default `IndexerConfig` inherits the global rayon
    /// thread pool size, which defaults to the number of available CPU cores.
    /// To limit indexing threads, configure the global rayon pool before
    /// creating the engine: `rayon::ThreadPoolBuilder::new().num_threads(4).build_global().unwrap();`
    #[instrument(skip(self))]
    pub fn create_index(&self, uid: &str, primary_key: Option<&str>) -> Result<Arc<Index>> {
        // Validation
        if !is_valid_uid(uid) {
            return Err(Error::InvalidIndexUid(uid.to_string()));
        }

        // Hold the write lock for the entire create sequence to prevent TOCTOU race.
        // Index creation is infrequent, so blocking reads briefly is acceptable.
        let mut lock = self.indexes.write().unwrap_or_else(|e| {
            tracing::warn!(uid, "indexes RwLock poisoned in create_index, recovering");
            e.into_inner()
        });

        if lock.contains_key(uid) {
            return Err(Error::IndexAlreadyExists(uid.to_string()));
        }

        let index_path = self.options.db_path.join("indexes").join(uid);
        std::fs::create_dir_all(&index_path)?;

        let mut options = milli::heed::EnvOpenOptions::new().read_txn_without_tls();
        options.map_size(self.options.max_index_size);

        let milli_index = milli::Index::new(options, &index_path, true).map_err(Error::Milli)?;

        if let Some(pk) = primary_key {
            let mut wtxn = milli_index.write_txn().map_err(Error::Heed)?;

            let embedder_stats = Arc::new(EmbedderStats::default());
            let ip_policy = http_client::policy::IpPolicy::deny_all_local_ips();
            let indexer_config = milli::update::IndexerConfig::default();

            let mut builder = milli::update::Settings::new(
                &mut wtxn,
                &milli_index,
                &indexer_config,
            );
            builder.set_primary_key(pk.to_string());

            builder
                .execute(
                    &|| false,
                    &milli::progress::Progress::default(),
                    &ip_policy,
                    embedder_stats,
                )
                .map_err(Error::Milli)?;

            wtxn.commit().map_err(Error::Heed)?;
        }

        let index = Arc::new(Index::new(milli_index, self.vector_store.clone()));

        // COW update -- we already hold the write lock
        let mut new_map = (**lock).clone();
        new_map.insert(uid.to_string(), index.clone());
        *lock = Arc::new(new_map);

        // Persist creation metadata
        let now = now_iso8601();
        let meta = IndexMetadata {
            created_at: now.clone(),
            updated_at: now,
        };
        if let Err(e) = save_index_metadata(&index_path, &meta) {
            tracing::warn!(uid, error = %e, "failed to persist index creation metadata");
        }
        self.index_metadata
            .write()
            .unwrap_or_else(|e| {
                tracing::warn!(uid, "index_metadata RwLock poisoned in create_index, recovering");
                e.into_inner()
            })
            .insert(uid.to_string(), meta);

        Ok(index)
    }

    /// Get an index by UID, loading it from disk if necessary.
    ///
    /// # Errors
    ///
    /// Returns [`Error::IndexNotFound`] if no index with the given UID exists.
    #[instrument(skip(self))]
    pub fn get_index(&self, uid: &str) -> Result<Arc<Index>> {
        // COW read: clone the Arc, release the lock
        let indexes = self.indexes.read().unwrap_or_else(|e| {
            tracing::warn!(uid, "indexes RwLock poisoned in get_index (read), recovering");
            e.into_inner()
        }).clone();
        if let Some(index) = indexes.get(uid) {
            return Ok(index.clone());
        }

        // Try to load it if it exists on disk
        let index_path = self.options.db_path.join("indexes").join(uid);
        if index_path.exists() {
            // Drop read lock arc
            drop(indexes);

            let mut lock = self.indexes.write().unwrap_or_else(|e| {
                tracing::warn!(uid, "indexes RwLock poisoned in get_index (write), recovering");
                e.into_inner()
            });

            // Check again in case someone else loaded it
            if let Some(index) = lock.get(uid) {
                return Ok(index.clone());
            }

            debug!(uid, "loading index from disk");
            let mut options = milli::heed::EnvOpenOptions::new().read_txn_without_tls();
            options.map_size(self.options.max_index_size);

            // milli::Index::new(options, path, creation_bool)
            let milli_index =
                milli::Index::new(options, &index_path, false).map_err(Error::Milli)?;
            let index = Arc::new(Index::new(milli_index, self.vector_store.clone()));

            // COW write
            let mut new_map = (**lock).clone();
            new_map.insert(uid.to_string(), index.clone());
            *lock = Arc::new(new_map);

            return Ok(index);
        }

        Err(Error::IndexNotFound(uid.to_string()))
    }

    /// Delete an index and all its data from disk.
    ///
    /// This will:
    /// 1. Remove the index from the in-memory cache if loaded
    /// 2. Delete all index files from disk
    ///
    /// Returns an error if:
    /// - The index does not exist
    /// - The index is still in use (has other references)
    #[instrument(skip(self))]
    pub fn delete_index(&self, uid: &str) -> Result<()> {
        let index_path = self.options.db_path.join("indexes").join(uid);

        // Hold write lock for the full delete sequence to prevent TOCTOU race.
        let mut lock = self.indexes.write().unwrap_or_else(|e| {
            tracing::warn!(uid, "indexes RwLock poisoned in delete_index, recovering");
            e.into_inner()
        });
        let mut indexes = (**lock).clone();

        // Check both cache and disk under the write lock.
        if !indexes.contains_key(uid) && !index_path.exists() {
            return Err(Error::IndexNotFound(uid.to_string()));
        }

        if let Some(index) = indexes.remove(uid) {
            // SAFETY: Arc::strong_count is generally unreliable for synchronization
            // because other threads can clone/drop Arcs concurrently. However, this
            // usage is sound because:
            //  1. We hold the WRITE lock on `indexes`, so no thread can enter
            //     `get_index` (which requires at least a READ lock) to obtain a new
            //     clone of this Arc.
            //  2. The only way to obtain an Arc<Index> is through `get_index` or
            //     `create_index`, both of which acquire the `indexes` lock.
            //  3. Therefore the strong count cannot increase while we hold the write
            //     lock. Existing clones may still be live (count > 2), and that is
            //     exactly what we are detecting here.
            //  4. Count == 2: one in the original map (inside `lock`), one in `index`.
            if Arc::strong_count(&index) > 2 {
                return Err(Error::IndexInUse(uid.to_string()));
            }
            // Drop the index to close LMDB environment before deleting files
            drop(index);
        }

        *lock = Arc::new(indexes);
        drop(lock);

        // Delete index directory from disk (metadata.json goes with it)
        if index_path.exists() {
            std::fs::remove_dir_all(&index_path)?;
        }

        // Remove from metadata cache
        self.index_metadata
            .write()
            .unwrap_or_else(|e| {
                tracing::warn!(uid, "index_metadata RwLock poisoned in delete_index, recovering");
                e.into_inner()
            })
            .remove(uid);

        Ok(())
    }

    /// List all index UIDs.
    ///
    /// Returns UIDs for all indexes that exist on disk, regardless of
    /// whether they are currently loaded in memory.
    pub fn list_indexes(&self) -> Result<Vec<String>> {
        let indexes_dir = self.options.db_path.join("indexes");

        if !indexes_dir.exists() {
            return Ok(Vec::new());
        }

        let mut uids = Vec::new();
        for entry in std::fs::read_dir(&indexes_dir)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                if let Some(name) = entry.file_name().to_str() {
                    uids.push(name.to_string());
                }
            }
        }

        uids.sort();
        Ok(uids)
    }

    /// Check if an index exists.
    ///
    /// Returns `true` if the index exists on disk (does not require loading).
    pub fn index_exists(&self, uid: &str) -> bool {
        let index_path = self.options.db_path.join("indexes").join(uid);
        index_path.exists() && index_path.is_dir()
    }

    /// Get statistics for an index.
    ///
    /// This will load the index if it's not already in memory.
    pub fn index_stats(&self, uid: &str) -> Result<IndexStats> {
        debug!(uid, "collecting index stats");
        let index = self.get_index(uid)?;

        let rtxn = index.inner.read_txn().map_err(Error::Heed)?;

        let number_of_documents = index.inner.number_of_documents(&rtxn).map_err(Error::Milli)?;
        let field_distribution = index.inner.field_distribution(&rtxn).map_err(Error::Heed)?;
        let primary_key = index.inner.primary_key(&rtxn).map_err(Error::Heed)?.map(String::from);

        Ok(IndexStats {
            number_of_documents,
            is_indexing: false, // We don't track this currently
            field_distribution,
            primary_key,
        })
    }

    /// Update the `updated_at` timestamp for an index and persist to disk.
    pub fn touch_index_updated(&self, uid: &str) -> Result<()> {
        let now = now_iso8601();
        let index_path = self.options.db_path.join("indexes").join(uid);
        let mut cache = self.index_metadata.write().unwrap_or_else(|e| {
            tracing::warn!(uid, "index_metadata RwLock poisoned in touch_index_updated, recovering");
            e.into_inner()
        });
        if let Some(meta) = cache.get_mut(uid) {
            meta.updated_at = now;
            save_index_metadata(&index_path, meta)?;
        }
        Ok(())
    }

    /// Get a clone of the metadata for an index, if it exists.
    pub fn get_index_metadata(&self, uid: &str) -> Option<IndexMetadata> {
        self.index_metadata
            .read()
            .unwrap_or_else(|e| {
                tracing::warn!(uid, "index_metadata RwLock poisoned in get_index_metadata, recovering");
                e.into_inner()
            })
            .get(uid)
            .cloned()
    }

    // ========================================================================
    // Instance Operations (Tasks 5.1 - 5.4)
    // ========================================================================

    /// Check if the embedded instance is operational.
    pub fn health(&self) -> HealthStatus {
        HealthStatus { status: "available".to_string() }
    }

    /// Get version information for the embedded Meilisearch engine.
    pub fn version(&self) -> VersionInfo {
        VersionInfo {
            commit_sha: "embedded".to_string(),
            commit_date: "embedded".to_string(),
            pkg_version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }

    /// Get aggregate statistics across all indexes.
    #[instrument(skip(self))]
    pub fn stats(&self) -> Result<GlobalStats> {
        let index_uids = self.list_indexes()?;
        let mut indexes = HashMap::new();
        let mut total_size = 0u64;

        for uid in &index_uids {
            match self.index_stats(uid) {
                Ok(stats) => { indexes.insert(uid.clone(), stats); }
                Err(e) => { tracing::warn!(uid, error = %e, "failed to collect index stats"); }
            }
        }

        // Calculate database size from the db_path directory
        let db_path = &self.options.db_path;
        if db_path.exists() {
            total_size = dir_size(db_path).unwrap_or(0);
        }

        let last_update = self
            .index_metadata
            .read()
            .unwrap_or_else(|e| {
                tracing::warn!("index_metadata RwLock poisoned in global_stats, recovering");
                e.into_inner()
            })
            .values()
            .map(|m| m.updated_at.clone())
            .max();

        Ok(GlobalStats {
            database_size: total_size,
            last_update,
            indexes,
        })
    }

    /// Get the current experimental feature flags.
    pub fn get_experimental_features(&self) -> ExperimentalFeatures {
        self.experimental_features.read().unwrap_or_else(|e| {
            tracing::warn!("experimental_features RwLock poisoned in get_experimental_features, recovering");
            e.into_inner()
        }).clone()
    }

    /// Update experimental feature flags.
    pub fn update_experimental_features(&self, features: ExperimentalFeatures) -> ExperimentalFeatures {
        let mut current = self.experimental_features.write().unwrap_or_else(|e| {
            tracing::warn!("experimental_features RwLock poisoned in update_experimental_features, recovering");
            e.into_inner()
        });
        *current = features;
        current.clone()
    }

    /// List indexes with pagination and metadata.
    pub fn list_indexes_with_pagination(&self, offset: usize, limit: usize) -> Result<(Vec<IndexInfo>, usize)> {
        let all_uids = self.list_indexes()?;
        let total = all_uids.len();

        let paginated: Vec<String> = all_uids.into_iter().skip(offset).take(limit).collect();

        // Clone the metadata snapshot under the read lock, then drop the lock
        // before calling `get_index` which may acquire the `indexes` write lock.
        // This preserves the lock ordering invariant: indexes before index_metadata.
        let meta_snapshot: HashMap<String, IndexMetadata> = self
            .index_metadata
            .read()
            .unwrap_or_else(|e| {
                tracing::warn!("index_metadata RwLock poisoned in list_indexes_with_pagination, recovering");
                e.into_inner()
            })
            .clone();

        let mut infos = Vec::with_capacity(paginated.len());
        for uid in paginated {
            let primary_key = if let Ok(index) = self.get_index(&uid) {
                index.primary_key().ok().flatten()
            } else {
                None
            };

            let (created_at, updated_at) = meta_snapshot
                .get(&uid)
                .map(|m| (Some(m.created_at.clone()), Some(m.updated_at.clone())))
                .unwrap_or((None, None));

            infos.push(IndexInfo {
                uid,
                primary_key,
                created_at,
                updated_at,
            });
        }

        Ok((infos, total))
    }

    // ========================================================================
    // Chat / RAG configuration (application-level, not per-index)
    // ========================================================================

    /// Set the application-level chat/RAG configuration.
    ///
    /// Pass `None` to clear the configuration.
    pub fn set_chat_config(&self, config: Option<crate::core::engine::chat::ChatConfig>) {
        let mut guard = self.chat_config.write().unwrap_or_else(|e| {
            tracing::warn!("chat_config RwLock poisoned in set_chat_config, recovering");
            e.into_inner()
        });
        *guard = config;
    }

    /// Get the current chat/RAG configuration, if set.
    pub fn get_chat_config(&self) -> Option<crate::core::engine::chat::ChatConfig> {
        self.chat_config
            .read()
            .unwrap_or_else(|e| {
                tracing::warn!("chat_config RwLock poisoned in get_chat_config, recovering");
                e.into_inner()
            })
            .clone()
    }

    /// Perform a chat completion using the configured RAG pipeline.
    ///
    /// Flow:
    /// 1. Read the chat config (provider, API key, model, prompts)
    /// 2. Extract the user query from the last user message
    /// 3. Search the specified index for relevant context
    /// 4. Build a system prompt with the retrieved context
    /// 5. Call the LLM backend with the augmented messages
    ///
    /// # Errors
    ///
    /// Returns `Error::Internal` if chat is not configured or no LLM backend
    /// is registered.
    pub async fn chat_completion(
        &self,
        request: crate::core::engine::chat::ChatRequest,
    ) -> Result<crate::core::engine::chat::ChatResponse> {
        use crate::core::engine::chat::Role;

        let config = self.get_chat_config().ok_or_else(|| {
            Error::Internal("Chat not configured. Call set_chat_config first.".to_string())
        })?;

        // Extract the Arc<dyn LlmBackend> in a scope block so the RwLockReadGuard
        // is dropped before any .await point (guards are !Send).
        let backend = {
            let guard = self.llm_backend.read().unwrap_or_else(|e| {
                tracing::warn!("llm_backend RwLock poisoned, recovering");
                e.into_inner()
            });
            guard.as_ref().ok_or_else(|| {
                Error::Internal(
                    "No LLM backend configured. Register a provider via with_llm_backend().".to_string(),
                )
            })?.clone()
        };

        // Extract query from the last user message
        let query = request
            .messages
            .iter()
            .rev()
            .find(|m| m.role == Role::User)
            .map(|m| m.content.clone())
            .unwrap_or_default();

        // Search the index for RAG context (blocking — milli is sync)
        let system_prompt = if !request.index_uid.is_empty() && !query.is_empty() {
            let index_uid = request.index_uid.clone();
            let query_clone = query.clone();
            let config_clone = config.clone();

            // Clone the Arc<HashMap> in a scope block (COW-pattern RwLock; guard is !Send)
            let indexes = {
                self.indexes
                    .read()
                    .unwrap_or_else(|e| {
                        tracing::warn!("indexes lock poisoned in chat_completion, recovering");
                        e.into_inner()
                    })
                    .clone()
            };

            let context = tokio::task::spawn_blocking(move || {
                Self::search_for_rag_context_static(
                    &indexes,
                    &index_uid,
                    &query_clone,
                    &config_clone,
                )
            })
            .await
            .map_err(|e| Error::Internal(format!("spawn_blocking join error: {}", e)))?;

            Self::build_rag_system_prompt(&config, &context)
        } else {
            config.prompts.system.clone().unwrap_or_default()
        };

        let system_prompt_opt = if system_prompt.is_empty() {
            None
        } else {
            Some(system_prompt)
        };

        backend
            .chat(request.messages, system_prompt_opt)
            .await
            .map_err(|e| Error::Internal(e))
    }

    /// Perform a streaming chat completion.
    ///
    /// Same RAG flow as `chat_completion` but returns a stream of string deltas.
    pub async fn chat_completion_stream(
        &self,
        request: crate::core::engine::chat::ChatRequest,
    ) -> Result<futures::stream::BoxStream<'static, std::result::Result<String, String>>> {
        use crate::core::engine::chat::Role;

        let config = self.get_chat_config().ok_or_else(|| {
            Error::Internal("Chat not configured. Call set_chat_config first.".to_string())
        })?;

        // Extract the Arc<dyn LlmBackend> in a scope block so the RwLockReadGuard
        // is dropped before any .await point (guards are !Send).
        let backend = {
            let guard = self.llm_backend.read().unwrap_or_else(|e| {
                tracing::warn!("llm_backend RwLock poisoned, recovering");
                e.into_inner()
            });
            guard.as_ref().ok_or_else(|| {
                Error::Internal(
                    "No LLM backend configured. Register a provider via with_llm_backend().".to_string(),
                )
            })?.clone()
        };

        // Extract query from the last user message
        let query = request
            .messages
            .iter()
            .rev()
            .find(|m| m.role == Role::User)
            .map(|m| m.content.clone())
            .unwrap_or_default();

        // Search the index for RAG context
        let system_prompt = if !request.index_uid.is_empty() && !query.is_empty() {
            let index_uid = request.index_uid.clone();
            let query_clone = query.clone();
            let config_clone = config.clone();

            let indexes = self
                .indexes
                .read()
                .unwrap_or_else(|e| {
                    tracing::warn!("indexes lock poisoned in chat_completion_stream, recovering");
                    e.into_inner()
                })
                .clone();

            let context = tokio::task::spawn_blocking(move || {
                Self::search_for_rag_context_static(
                    &indexes,
                    &index_uid,
                    &query_clone,
                    &config_clone,
                )
            })
            .await
            .map_err(|e| Error::Internal(format!("spawn_blocking join error: {}", e)))?;

            Self::build_rag_system_prompt(&config, &context)
        } else {
            config.prompts.system.clone().unwrap_or_default()
        };

        let system_prompt_opt = if system_prompt.is_empty() {
            None
        } else {
            Some(system_prompt)
        };

        backend
            .chat_stream(request.messages, system_prompt_opt)
            .await
            .map_err(|e| Error::Internal(e))
    }

    /// Search an index for RAG context. Static method to work inside spawn_blocking.
    fn search_for_rag_context_static(
        indexes: &HashMap<String, Arc<Index>>,
        index_uid: &str,
        query: &str,
        config: &crate::core::engine::chat::ChatConfig,
    ) -> String {
        use crate::core::engine::search::SearchQuery;

        // Get the index from the in-memory cache
        let index = match indexes.get(index_uid) {
            Some(idx) => idx.clone(),
            None => {
                tracing::debug!("Index '{}' not found in cache for RAG context", index_uid);
                return String::new();
            }
        };

        // Determine search params from per-index config
        let index_config = config.index_configs.get(index_uid);
        let limit = index_config
            .and_then(|c| c.search_params.as_ref())
            .and_then(|p| p.limit)
            .unwrap_or(10);

        let search_query = SearchQuery {
            q: Some(query.to_string()),
            limit,
            ..SearchQuery::default()
        };

        match index.search(&search_query) {
            Ok(result) => {
                // Format hits as context
                let mut context_parts = Vec::with_capacity(result.hits.len());
                for (i, hit) in result.hits.iter().enumerate() {
                    // Try to extract a "content" or "text" field, fall back to full doc
                    let text = hit
                        .document
                        .get("content")
                        .or_else(|| hit.document.get("text"))
                        .or_else(|| hit.document.get("body"))
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| {
                            // Apply template if available
                            if let Some(tmpl) = index_config.and_then(|c| c.template.as_deref()) {
                                apply_simple_template(tmpl, &hit.document)
                            } else {
                                serde_json::to_string(&hit.document).unwrap_or_default()
                            }
                        });

                    if !text.is_empty() {
                        context_parts.push(format!("[Source {}] {}", i + 1, text));
                    }
                }
                context_parts.join("\n\n")
            }
            Err(e) => {
                tracing::warn!("RAG search on '{}' failed: {}", index_uid, e);
                String::new()
            }
        }
    }

    /// Build the system prompt with RAG context injected.
    fn build_rag_system_prompt(
        config: &crate::core::engine::chat::ChatConfig,
        context: &str,
    ) -> String {
        let base_prompt = config
            .prompts
            .system
            .as_deref()
            .unwrap_or("You are a helpful TTRPG assistant. Use the provided context to answer questions accurately.");

        if context.is_empty() {
            return base_prompt.to_string();
        }

        format!(
            "{}\n\n### CONTEXT FROM DOCUMENTS ###\n{}\n### END CONTEXT ###\n\nUse the above context to inform your answer. Cite sources when possible.",
            base_prompt, context
        )
    }
}

/// Simple mustache-style template substitution for RAG document rendering.
///
/// Replaces `{{ field_name }}` placeholders with values from the document.
/// Unresolved placeholders are left as-is.
fn apply_simple_template(template: &str, doc: &serde_json::Value) -> String {
    let mut result = template.to_string();
    if let Some(obj) = doc.as_object() {
        for (key, value) in obj {
            let placeholder = format!("{{{{ {} }}}}", key);
            let replacement = match value {
                serde_json::Value::String(s) => s.clone(),
                serde_json::Value::Null => String::new(),
                other => other.to_string(),
            };
            result = result.replace(&placeholder, &replacement);
        }
    }
    result
}

/// Write all documents from an index to a JSON array file in batches.
///
/// Streams documents in batches of 1,000 to avoid loading an entire index into
/// memory at once. The output is a single JSON array written with pretty printing.
fn write_documents_to_json(index: &Index, path: &Path) -> Result<()> {
    use std::io::Write;

    let docs_file = std::fs::File::create(path)?;
    let mut writer = std::io::BufWriter::new(docs_file);
    write!(writer, "[")?;

    const BATCH_SIZE: usize = 1000;
    let mut offset = 0;
    let mut first = true;
    loop {
        let batch = index.get_documents(offset, BATCH_SIZE)?;
        for doc in &batch.documents {
            if !first {
                write!(writer, ",")?;
            }
            first = false;
            serde_json::to_writer_pretty(&mut writer, doc)?;
        }
        if batch.documents.len() < BATCH_SIZE {
            break;
        }
        offset += BATCH_SIZE;
    }
    write!(writer, "]")?;
    writer.flush()?;
    Ok(())
}

fn is_valid_uid(uid: &str) -> bool {
    !uid.is_empty() && uid.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn dir_size(path: &std::path::Path) -> std::io::Result<u64> {
    let mut size = 0;
    if path.is_dir() {
        for entry in std::fs::read_dir(path)? {
            let entry = entry?;
            let metadata = entry.metadata()?;
            if metadata.is_dir() {
                size += dir_size(&entry.path())?;
            } else {
                size += metadata.len();
            }
        }
    }
    Ok(size)
}
