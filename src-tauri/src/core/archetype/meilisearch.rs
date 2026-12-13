//! Meilisearch Index Configuration for Archetype Registry
//!
//! This module defines the Meilisearch index configurations for archetypes and
//! vocabulary banks, using embedded meilisearch-lib for direct Rust integration.
//!
//! # Indexes
//!
//! - `ttrpg_archetypes`: Character archetype definitions with personality affinities,
//!   NPC role mappings, vocabulary references, and naming culture weights.
//! - `ttrpg_npc_vocabulary_banks`: Phrase collections organized by culture, role,
//!   and race for NPC dialogue generation.
//!
//! # Usage
//!
//! ```rust,ignore
//! use crate::core::archetype::meilisearch::ArchetypeIndexManager;
//! use crate::core::search::EmbeddedSearch;
//!
//! let search = EmbeddedSearch::new(db_path)?;
//! let index_manager = ArchetypeIndexManager::new(search.clone_inner());
//!
//! // Ensure all indexes exist with proper configuration
//! index_manager.ensure_indexes()?;
//! ```

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::core::engine::{Meilisearch, Settings};

use super::error::{ArchetypeError, Result};

/// Convert a meilisearch-lib error into an `ArchetypeError::Meilisearch` with context.
fn meili_err(context: &str, uid: &str, e: crate::core::engine::Error) -> ArchetypeError {
    ArchetypeError::Meilisearch(format!("{} '{}': {}", context, uid, e))
}

// ============================================================================
// Index Constants
// ============================================================================

/// Index name for character archetypes.
///
/// Primary key: `id`
///
/// This index stores archetype definitions including:
/// - Personality trait affinities
/// - NPC role mappings
/// - Vocabulary bank references
/// - Naming culture weights
/// - Stat tendencies
pub const INDEX_ARCHETYPES: &str = "ttrpg_archetypes";

/// Index name for NPC vocabulary banks.
///
/// Primary key: `id`
///
/// This index stores phrase collections organized by:
/// - Culture (e.g., "dwarvish", "elvish")
/// - Role (e.g., "merchant", "guard")
/// - Race (e.g., "dwarf", "elf")
/// - Formality levels
pub const INDEX_VOCABULARY_BANKS: &str = "ttrpg_npc_vocabulary_banks";

// ============================================================================
// Index Settings Builders
// ============================================================================

/// Build the settings for the archetypes index.
///
/// # Searchable Attributes
///
/// - `display_name`: Human-readable archetype name
/// - `description`: Full archetype description
/// - `tags`: User-defined categorization tags
///
/// # Filterable Attributes
///
/// - `id`: Unique archetype identifier
/// - `category`: Archetype type (role, race, class, setting, custom)
/// - `parent_id`: Reference to parent archetype for inheritance
/// - `setting_pack_id`: Associated setting pack
/// - `game_system`: Game system this archetype is designed for
/// - `tags`: User-defined tags for filtering
///
/// # Sortable Attributes
///
/// - `display_name`: Alphabetical sorting
/// - `category`: Group by type
/// - `created_at`: Chronological sorting
fn build_archetype_settings() -> Settings {
    Settings::new()
        .with_searchable_attributes(vec![
            "display_name".into(),
            "description".into(),
            "tags".into(),
        ])
        .with_filterable_attributes(vec![
            "id".into(),
            "category".into(),
            "parent_id".into(),
            "setting_pack_id".into(),
            "game_system".into(),
            "tags".into(),
        ])
        .with_sortable_attributes(BTreeSet::from([
            "display_name".to_string(),
            "category".to_string(),
            "created_at".to_string(),
        ]))
}

/// Build the settings for the vocabulary banks index.
///
/// # Searchable Attributes
///
/// - `display_name`: Human-readable bank name
/// - `description`: Bank description
/// - `phrase_texts`: Flattened array of all phrase text for full-text search
///
/// # Filterable Attributes
///
/// - `id`: Unique bank identifier
/// - `culture`: Cultural context (e.g., "dwarvish", "common")
/// - `role`: NPC role context (e.g., "merchant", "guard")
/// - `race`: Race context (e.g., "dwarf", "elf")
/// - `categories`: Phrase categories included (e.g., "greetings", "threats")
/// - `formality_range`: Min/max formality levels
///
/// # Sortable Attributes
///
/// - `display_name`: Alphabetical sorting
/// - `created_at`: Chronological sorting
fn build_vocabulary_bank_settings() -> Settings {
    Settings::new()
        .with_searchable_attributes(vec![
            "display_name".into(),
            "description".into(),
            "phrase_texts".into(),
        ])
        .with_filterable_attributes(vec![
            "id".into(),
            "culture".into(),
            "role".into(),
            "race".into(),
            "categories".into(),
            "formality_range".into(),
        ])
        .with_sortable_attributes(BTreeSet::from([
            "display_name".to_string(),
            "created_at".to_string(),
        ]))
}

// ============================================================================
// Index Manager
// ============================================================================

/// Manager for archetype-related Meilisearch indexes.
///
/// Provides idempotent index creation and configuration, ensuring that
/// indexes exist with the correct settings on application startup.
///
/// Uses embedded `Meilisearch` directly (no HTTP overhead).
///
/// # Example
///
/// ```rust,ignore
/// let manager = ArchetypeIndexManager::new(meili.clone());
/// manager.ensure_indexes()?;
/// ```
pub struct ArchetypeIndexManager {
    meili: Arc<Meilisearch>,
}

impl ArchetypeIndexManager {
    /// Create a new index manager with a shared reference to Meilisearch.
    ///
    /// # Arguments
    ///
    /// * `meili` - Shared reference to the embedded Meilisearch instance
    pub fn new(meili: Arc<Meilisearch>) -> Self {
        Self { meili }
    }

    /// Ensure all archetype-related indexes exist with proper configuration.
    ///
    /// This method is idempotent - it will create indexes if they don't exist,
    /// or update settings if they already exist.
    ///
    /// # Indexes Created
    ///
    /// - `ttrpg_archetypes`: Character archetype definitions
    /// - `ttrpg_npc_vocabulary_banks`: NPC phrase collections
    ///
    /// # Errors
    ///
    /// Returns `ArchetypeError::Meilisearch` if index creation or configuration fails.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let manager = ArchetypeIndexManager::new(meili.clone());
    /// manager.ensure_indexes()?;
    /// ```
    pub fn ensure_indexes(&self) -> Result<()> {
        log::info!("Ensuring archetype indexes exist with proper configuration");

        // Create or update archetypes index
        self.ensure_index(
            INDEX_ARCHETYPES,
            build_archetype_settings(),
        )?;

        // Create or update vocabulary banks index
        self.ensure_index(
            INDEX_VOCABULARY_BANKS,
            build_vocabulary_bank_settings(),
        )?;

        log::info!(
            "Archetype indexes configured: {}, {}",
            INDEX_ARCHETYPES,
            INDEX_VOCABULARY_BANKS
        );

        Ok(())
    }

    /// Ensure a single index exists with the specified settings.
    ///
    /// Creates the index if it doesn't exist, then applies settings
    /// unconditionally (idempotent — safe to call on every startup).
    ///
    /// # Arguments
    ///
    /// * `uid` - Name of the index to create or update
    /// * `settings` - Index settings to apply
    // NOTE: check-then-create has a theoretical TOCTOU race if two
    // ArchetypeIndexManager instances run concurrently. In practice this
    // is a single-process Tauri app with one manager, so the risk is nil.
    fn ensure_index(
        &self,
        uid: &str,
        settings: Settings,
    ) -> Result<()> {
        let exists = self.meili.index_exists(uid);

        if !exists {
            log::info!("Creating index '{}' with primary key 'id'", uid);
            self.meili.create_index(uid, Some("id"))
                .map_err(|e| meili_err("Create index", uid, e))?;
        } else {
            log::debug!("Index '{}' exists, reapplying settings", uid);
        }

        let index = self.meili.get_index(uid)
            .map_err(|e| meili_err("Get index", uid, e))?;
        index.update_settings(&settings)
            .map_err(|e| meili_err("Settings", uid, e))?;

        Ok(())
    }

    /// Check if the archetypes index exists and is configured.
    ///
    /// # Returns
    ///
    /// `true` if the index exists, `false` otherwise.
    pub fn archetypes_index_exists(&self) -> bool {
        self.meili.index_exists(INDEX_ARCHETYPES)
    }

    /// Check if the vocabulary banks index exists and is configured.
    ///
    /// # Returns
    ///
    /// `true` if the index exists, `false` otherwise.
    pub fn vocabulary_banks_index_exists(&self) -> bool {
        self.meili.index_exists(INDEX_VOCABULARY_BANKS)
    }

    /// Get document count for the archetypes index.
    ///
    /// # Returns
    ///
    /// Number of documents in the index, or 0 if the index doesn't exist.
    pub fn archetype_count(&self) -> Result<u64> {
        self.document_count(INDEX_ARCHETYPES)
    }

    /// Get document count for the vocabulary banks index.
    ///
    /// # Returns
    ///
    /// Number of documents in the index, or 0 if the index doesn't exist.
    pub fn vocabulary_bank_count(&self) -> Result<u64> {
        self.document_count(INDEX_VOCABULARY_BANKS)
    }

    /// Get document count for an index.
    ///
    /// Returns 0 if the index does not exist (graceful handling).
    fn document_count(&self, uid: &str) -> Result<u64> {
        match self.meili.index_stats(uid) {
            Ok(stats) => Ok(stats.number_of_documents),
            Err(crate::core::engine::Error::IndexNotFound(_)) => Ok(0),
            Err(e) => Err(meili_err("Get stats", uid, e)),
        }
    }

    /// Delete both archetype indexes (for testing/cleanup).
    ///
    /// Handles not-found indexes gracefully (already deleted is not an error).
    /// Attempts to delete all indexes even if one fails, collecting errors.
    ///
    /// # Warning
    ///
    /// This permanently deletes all data in both indexes.
    ///
    /// # Errors
    ///
    /// Returns the first non-`IndexNotFound` error encountered. All indexes
    /// are attempted regardless of individual failures.
    pub fn delete_indexes(&self) -> Result<()> {
        log::warn!("Deleting archetype indexes");

        let mut first_error: Option<ArchetypeError> = None;
        let mut set_error = |err: ArchetypeError| {
            if first_error.is_none() {
                first_error = Some(err);
            }
        };

        for uid in [INDEX_ARCHETYPES, INDEX_VOCABULARY_BANKS] {
            match self.meili.delete_index(uid) {
                Ok(()) => {
                    log::info!("Deleted index '{}'", uid);
                }
                Err(crate::core::engine::Error::IndexNotFound(_)) => {
                    log::debug!("Index '{}' already doesn't exist", uid);
                }
                Err(e) => {
                    log::error!("Failed to delete index '{}': {}", uid, e);
                    set_error(meili_err("Delete index", uid, e));
                }
            }
        }

        if let Some(e) = first_error {
            Err(e)
        } else {
            Ok(())
        }
    }
}

// ============================================================================
// Public Convenience Functions
// ============================================================================

/// Get the archetype index name.
///
/// Use this for direct index access when needed:
///
/// ```rust,ignore
/// let stats = meili.index_stats(archetype_index_name())?;
/// ```
#[inline]
pub fn archetype_index_name() -> &'static str {
    INDEX_ARCHETYPES
}

/// Get the vocabulary banks index name.
///
/// Use this for direct index access when needed:
///
/// ```rust,ignore
/// let stats = meili.index_stats(vocabulary_banks_index_name())?;
/// ```
#[inline]
pub fn vocabulary_banks_index_name() -> &'static str {
    INDEX_VOCABULARY_BANKS
}

/// Get the archetype index settings.
///
/// Public wrapper over [`build_archetype_settings`] for tests and
/// external callers that shouldn't depend on the private builder.
pub fn get_archetype_settings() -> Settings {
    build_archetype_settings()
}

/// Get the vocabulary banks index settings.
///
/// Public wrapper over [`build_vocabulary_bank_settings`] for tests and
/// external callers that shouldn't depend on the private builder.
pub fn get_vocabulary_bank_settings() -> Settings {
    build_vocabulary_bank_settings()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_index_constants() {
        assert_eq!(INDEX_ARCHETYPES, "ttrpg_archetypes");
        assert_eq!(INDEX_VOCABULARY_BANKS, "ttrpg_npc_vocabulary_banks");
    }

    #[test]
    fn test_convenience_functions() {
        assert_eq!(archetype_index_name(), INDEX_ARCHETYPES);
        assert_eq!(vocabulary_banks_index_name(), INDEX_VOCABULARY_BANKS);
    }

    #[test]
    fn test_archetype_settings_searchable_attributes() {
        let settings = build_archetype_settings();

        // Verify searchable_attributes has been set (not left at default None)
        assert!(
            settings.searchable_attributes.is_some(),
            "searchable_attributes should be Some, not None"
        );
    }

    #[test]
    fn test_archetype_settings_filterable_attributes() {
        let settings = build_archetype_settings();

        // Verify filterable attributes contain expected fields
        let attrs = settings.filterable_attributes.as_ref()
            .expect("filterable_attributes should be Some");
        assert_eq!(attrs.len(), 6, "Expected 6 filterable attributes");
        assert!(attrs.contains(&"id".to_string()));
        assert!(attrs.contains(&"category".to_string()));
        assert!(attrs.contains(&"game_system".to_string()));
        assert!(attrs.contains(&"tags".to_string()));
    }

    #[test]
    fn test_archetype_settings_sortable_attributes() {
        let settings = build_archetype_settings();

        let attrs = settings.sortable_attributes.as_ref()
            .expect("sortable_attributes should be Some");
        assert_eq!(attrs.len(), 3, "Expected 3 sortable attributes");
        assert!(attrs.contains("display_name"));
        assert!(attrs.contains("category"));
        assert!(attrs.contains("created_at"));
    }

    #[test]
    fn test_vocabulary_bank_settings_filterable_attributes() {
        let settings = build_vocabulary_bank_settings();

        let attrs = settings.filterable_attributes.as_ref()
            .expect("filterable_attributes should be Some");
        assert_eq!(attrs.len(), 6, "Expected 6 filterable attributes");
        assert!(attrs.contains(&"culture".to_string()));
        assert!(attrs.contains(&"role".to_string()));
        assert!(attrs.contains(&"race".to_string()));
        assert!(attrs.contains(&"categories".to_string()));
    }

    #[test]
    fn test_vocabulary_bank_settings_sortable_attributes() {
        let settings = build_vocabulary_bank_settings();

        let attrs = settings.sortable_attributes.as_ref()
            .expect("sortable_attributes should be Some");
        assert_eq!(attrs.len(), 2, "Expected 2 sortable attributes");
        assert!(attrs.contains("display_name"));
        assert!(attrs.contains("created_at"));
    }

    #[test]
    fn test_get_settings_return_same_as_build() {
        // Public getters delegate to internal builders — verify all comparable fields match.
        let arch_public = get_archetype_settings();
        let arch_internal = build_archetype_settings();

        // Sortable
        assert_eq!(
            arch_public.sortable_attributes.as_ref().unwrap(),
            arch_internal.sortable_attributes.as_ref().unwrap(),
            "sortable_attributes should match"
        );
        // Filterable
        assert_eq!(
            arch_public.filterable_attributes.as_ref().unwrap().len(),
            arch_internal.filterable_attributes.as_ref().unwrap().len(),
            "filterable_attributes length should match"
        );

        let vocab_public = get_vocabulary_bank_settings();
        let vocab_internal = build_vocabulary_bank_settings();

        assert_eq!(
            vocab_public.sortable_attributes.as_ref().unwrap(),
            vocab_internal.sortable_attributes.as_ref().unwrap(),
            "sortable_attributes should match"
        );
        assert_eq!(
            vocab_public.filterable_attributes.as_ref().unwrap().len(),
            vocab_internal.filterable_attributes.as_ref().unwrap().len(),
            "filterable_attributes length should match"
        );
    }
}
