//! Library Document Repository
//!
//! Repository pattern for library document metadata persistence.
//!
//! The `LibraryRepository` trait defines the interface. The original
//! `LibraryRepositoryImpl` that used `meilisearch_sdk` has been removed.
//! Implementations should now use the embedded engine or SurrealDB.

use super::error::Result;
use super::models::LibraryDocumentMetadata;

/// Repository trait for library document operations
///
/// This trait decouples library document persistence from the core search client,
/// following the repository pattern.
#[async_trait::async_trait]
pub trait LibraryRepository: Send + Sync {
    /// Save library document metadata
    async fn save_library_document(&self, doc: &LibraryDocumentMetadata) -> Result<()>;

    /// List all library documents
    async fn list_library_documents(&self) -> Result<Vec<LibraryDocumentMetadata>>;

    /// Get a single library document by ID
    async fn get_library_document(&self, doc_id: &str)
        -> Result<Option<LibraryDocumentMetadata>>;

    /// Delete a library document (metadata only)
    async fn delete_library_document(&self, doc_id: &str) -> Result<()>;

    /// Delete library document and all its content chunks
    async fn delete_library_document_with_content(&self, doc_id: &str) -> Result<()>;

    /// Get library document count
    async fn library_document_count(&self) -> Result<u64>;

    /// Rebuild library metadata from existing content indices
    async fn rebuild_library_metadata(&self) -> Result<Vec<LibraryDocumentMetadata>>;
}
