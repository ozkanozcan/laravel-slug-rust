//! Typed errors for the core.

use std::error::Error as StdError;

/// Result type used across the crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Everything that can go wrong while producing a slug.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The text contains nothing a slug can be built from (empty, punctuation only, or only characters that
    /// transliterate to nothing).
    #[error("The text produced an empty slug.")]
    EmptySlug,
    /// The [`SlugLookup`](crate::SlugLookup) failed, for example because the database query failed.
    #[error("Looking up existing slugs failed: {0}")]
    Lookup(#[source] Box<dyn StdError + Send + Sync>),
    /// A custom suffix strategy returned a suffix that is already taken.
    #[error("The suffix strategy produced [{0}], which is already taken.")]
    SuffixTaken(String),
    /// The slug options are incomplete or invalid, for example no source field or no slug column.
    #[error("Invalid slug options: {0}.")]
    InvalidOption(&'static str),
}

impl Error {
    /// Wrap a lookup failure.
    pub fn lookup(error: impl Into<Box<dyn StdError + Send + Sync>>) -> Self {
        Self::Lookup(error.into())
    }
}

/// An unknown locale name, returned when parsing [`Locale`](crate::Locale) from `SLUG_LOCALE`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Unknown slug locale [{0}]. Use default, tr, de, da (also nb, nn, no) or uk.")]
pub struct UnknownLocale(pub String);
