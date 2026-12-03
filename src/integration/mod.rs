//! The Laravel Rust integration, behind the `laravel` feature.
//!
//! Everything that touches the framework's API lives in this module so beta changes stay local. The core
//! ([`crate::Slugifier`], [`crate::SlugLookup`]) never depends on it.

mod config;
mod model;
mod provider;
mod source;
pub mod spatie;

pub use config::{SlugConfig, SlugSettings};
pub use model::{GenerateFor, HasSlug, creating, generate_for, updating};
pub use provider::SlugServiceProvider;
pub use source::{Scope, Source, SourceText};
