//! Shared filter utilities for Meilisearch queries.
//!
//! Provides helpers for safely constructing Meilisearch filter expressions.

/// Escape a value for safe use in Meilisearch filter expressions.
///
/// Meilisearch filter syntax uses double-quoted strings, so we must escape:
/// - Backslashes: `\` → `\\`
/// - Double quotes: `"` → `\"`
///
/// # Example
///
/// ```rust,ignore
/// use crate::core::search::escape_filter_value;
///
/// let filter = format!("campaign_id = \"{}\"", escape_filter_value(user_input));
/// ```
pub fn escape_filter_value(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_escape_filter_value_simple() {
        assert_eq!(escape_filter_value("simple"), "simple");
    }

    #[test]
    fn test_escape_filter_value_quotes() {
        assert_eq!(escape_filter_value("has\"quotes"), "has\\\"quotes");
    }

    #[test]
    fn test_escape_filter_value_backslash() {
        assert_eq!(escape_filter_value("has\\backslash"), "has\\\\backslash");
    }

    #[test]
    fn test_escape_filter_value_both() {
        assert_eq!(
            escape_filter_value("both\"and\\here"),
            "both\\\"and\\\\here"
        );
    }

    #[test]
    fn test_escape_filter_value_empty() {
        assert_eq!(escape_filter_value(""), "");
    }
}
