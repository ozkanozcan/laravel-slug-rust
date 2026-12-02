//! URL slugs for [Laravel Rust](https://laravel.com/rust), inspired by the popular PHP Eloquent slug package.
//!
//! The crate has two layers:
//!
//! - The **core** ([`Slugifier`], [`SlugOptions`], [`SlugLookup`], [`transliterate`]) does not depend on any
//!   framework and compiles with `--no-default-features`. It turns text into slugs with real transliteration
//!   (Turkish `ç ğ ı İ ö ş ü`, German `ä ö ü ß`, Danish, Cyrillic and general Latin), a maximum length that can cut on
//!   a word boundary, reserved words, replacements and a custom engine hook, and makes them unique through an async
//!   [`SlugLookup`] (`post`, `post-2`, `post-3`).
//! - The **`laravel` feature** (on by default) adds the integration in [`integration`]: the `slug` config section,
//!   [`SlugServiceProvider`] and the [`HasSlug`] trait that fills a model's slug column from its model hooks.
//!
//! ```
//! use laravel_slug::{Locale, SlugOptions, Slugifier};
//!
//! let slugifier = Slugifier::new(SlugOptions::new().locale(Locale::Turkish));
//!
//! assert_eq!(slugifier.slugify("Çocuklar İçin Şeker"), "cocuklar-icin-seker");
//! ```

mod error;
mod options;
mod slugifier;
mod transliterate;
mod unique;

#[cfg(feature = "laravel")]
pub mod integration;

pub use error::{Error, Result, UnknownLocale};
pub use options::{SlugMethod, SlugOptions, SuffixContext, SuffixMethod};
pub use slugifier::{Slugifier, slugify, slugify_with};
pub use transliterate::{Locale, transliterate};
pub use unique::SlugLookup;

#[cfg(feature = "laravel")]
pub use integration::{
    GenerateFor, HasSlug, Scope, SlugConfig, SlugServiceProvider, SlugSettings, Source, SourceText, creating,
    generate_for, updating,
};
