//! The generation rules of the Spatie-compatible API that do not need a database: building the slug from source
//! text, finding the next free suffix among existing slugs, and the self-healing route key.
//!
//! Everything here is plain functions over strings, so it is available without the `laravel` feature.

use crate::options::SlugOptions;
use crate::slugifier::Slugifier;
use crate::transliterate::Locale;

/// Join source values with `separator`, skipping empty ones, and cut the result to `maximum_length` characters.
///
/// The text is cut **before** it is slugified, which is how `spatie/laravel-sluggable` applies
/// `slugsShouldBeNoLongerThan`. The slug can therefore be a little shorter than the limit, and the unique suffix is
/// not counted.
///
/// ```
/// use laravel_slug::source_string;
///
/// assert_eq!(source_string(["Hello", "", "World"], "-", 250), "Hello-World");
/// assert_eq!(source_string(["Hello World Again"], "-", 7), "Hello W");
/// ```
#[must_use]
pub fn source_string<I, S>(parts: I, separator: &str, maximum_length: usize) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let joined = parts
        .into_iter()
        .map(|part| part.as_ref().to_owned())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(separator);

    joined.chars().take(maximum_length).collect()
}

/// Slugify source text the way Laravel's `Str::slug` does for the language: transliteration with the locale's rules,
/// lowercase, words joined by `separator`, and `@` read as `at`.
///
/// ```
/// use laravel_slug::{Locale, slugify_source};
///
/// assert_eq!(slugify_source("Çocuklar İçin", "-", Locale::Turkish), "cocuklar-icin");
/// assert_eq!(slugify_source("me@example", "_", Locale::Default), "me_at_example");
/// ```
#[must_use]
pub fn slugify_source(text: &str, separator: &str, locale: Locale) -> String {
    Slugifier::new(
        SlugOptions::new()
            .separator(separator)
            .locale(locale)
            .replace("@", " at "),
    )
    .slugify(text)
}

/// The first free variant of `slug` among `existing` slugs.
///
/// A free `slug` is returned as it is. Otherwise the result is `slug`, the separator and the first number from
/// `start_from` that no existing slug uses (so gaps in `slug-1`, `slug-3` are filled: `slug-2`). With
/// `suffix_on_first_occurrence` the suffix is added even when `slug` is free. Existing slugs that do not match
/// `slug`, the separator and a plain number (digits, no leading zero) are ignored.
///
/// ```
/// use laravel_slug::next_free_slug;
///
/// let existing = ["post".to_owned(), "post-1".to_owned(), "post-3".to_owned()];
///
/// assert_eq!(next_free_slug(&existing, "post", "-", 1, false), "post-2");
/// assert_eq!(next_free_slug(&existing, "page", "-", 1, true), "page-1");
/// ```
#[must_use]
pub fn next_free_slug(
    existing: &[String],
    slug: &str,
    separator: &str,
    start_from: u64,
    suffix_on_first_occurrence: bool,
) -> String {
    if !suffix_on_first_occurrence && !existing.iter().any(|taken| taken == slug) {
        return slug.to_owned();
    }

    let prefix = format!("{slug}{separator}");
    let used: std::collections::HashSet<u64> = existing
        .iter()
        .filter_map(|taken| taken.strip_prefix(&prefix))
        .filter(|tail| !tail.is_empty() && tail.bytes().all(|byte| byte.is_ascii_digit()))
        .filter(|tail| *tail == "0" || !tail.starts_with('0'))
        .filter_map(|tail| tail.parse::<u64>().ok())
        .collect();
    let mut candidate = start_from.max(1);

    while used.contains(&candidate) {
        candidate += 1;
    }

    format!("{prefix}{candidate}")
}

/// A self-healing route key: `slug`, the separator and the key, or only the key when the slug is empty.
///
/// ```
/// use laravel_slug::build_route_key;
///
/// assert_eq!(build_route_key("hello-world", "42", "-"), "hello-world-42");
/// assert_eq!(build_route_key("", "42", "-"), "42");
/// ```
#[must_use]
pub fn build_route_key(slug: &str, key: &str, separator: &str) -> String {
    if slug.is_empty() {
        key.to_owned()
    } else {
        format!("{slug}{separator}{key}")
    }
}

/// Split a self-healing route key at the last separator into the slug part and the key.
///
/// A value with no separator, or nothing after the last one, has no key: the whole value is returned as the slug.
///
/// ```
/// use laravel_slug::extract_route_key;
///
/// assert_eq!(extract_route_key("hello-world-42", "-"), ("hello-world", Some("42")));
/// assert_eq!(extract_route_key("42", "-"), ("42", None));
/// ```
#[must_use]
pub fn extract_route_key<'a>(value: &'a str, separator: &str) -> (&'a str, Option<&'a str>) {
    if separator.is_empty() {
        return (value, None);
    }

    match value.rfind(separator) {
        Some(position) if position + separator.len() < value.len() => {
            (&value[..position], Some(&value[position + separator.len()..]))
        }
        _ => (value, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn taken(slugs: &[&str]) -> Vec<String> {
        slugs.iter().map(|slug| (*slug).to_owned()).collect()
    }

    #[test]
    fn source_parts_are_joined_and_cut_before_slugifying() {
        assert_eq!(source_string(["a", "b"], "_", 250), "a_b");
        assert_eq!(source_string(["My Source String"], "-", 12), "My Source St");
        assert_eq!(source_string(["çğı"], "-", 2), "çğ");
        assert_eq!(source_string(Vec::<String>::new(), "-", 10), "");
    }

    #[test]
    fn a_free_slug_stays_as_it_is() {
        assert_eq!(next_free_slug(&taken(&["other"]), "post", "-", 1, false), "post");
        assert_eq!(next_free_slug(&taken(&["post-1"]), "post", "-", 1, false), "post");
    }

    #[test]
    fn a_taken_slug_gets_the_first_free_number() {
        assert_eq!(next_free_slug(&taken(&["post"]), "post", "-", 1, false), "post-1");
        assert_eq!(
            next_free_slug(&taken(&["post", "post-1", "post-2"]), "post", "-", 1, false),
            "post-3"
        );
        assert_eq!(
            next_free_slug(&taken(&["post", "post-1", "post-3"]), "post", "-", 1, false),
            "post-2"
        );
    }

    #[test]
    fn the_start_number_and_separator_apply() {
        assert_eq!(next_free_slug(&taken(&["post"]), "post", "-", 5, false), "post-5");
        assert_eq!(next_free_slug(&taken(&["post"]), "post", "-", 0, false), "post-1");
        assert_eq!(
            next_free_slug(&taken(&["post", "post_1"]), "post", "_", 1, false),
            "post_2"
        );
    }

    #[test]
    fn non_numeric_tails_are_ignored() {
        assert_eq!(
            next_free_slug(&taken(&["post", "post-1a", "post-x", "post-01"]), "post", "-", 1, false),
            "post-1"
        );
    }

    #[test]
    fn a_suffix_can_be_forced_on_the_first_occurrence() {
        assert_eq!(next_free_slug(&[], "post", "-", 1, true), "post-1");
        assert_eq!(next_free_slug(&taken(&["post-1"]), "post", "-", 1, true), "post-2");
    }

    #[test]
    fn route_keys_round_trip() {
        assert_eq!(build_route_key("a-b", "7", "-"), "a-b-7");
        assert_eq!(build_route_key("a-b", "7", "~"), "a-b~7");
        assert_eq!(extract_route_key("a-b-7", "-"), ("a-b", Some("7")));
        assert_eq!(extract_route_key("a-b~7", "~"), ("a-b", Some("7")));
        assert_eq!(extract_route_key("nodash", "-"), ("nodash", None));
        assert_eq!(extract_route_key("trailing-", "-"), ("trailing-", None));
        assert_eq!(extract_route_key("x", ""), ("x", None));
    }

    #[test]
    fn at_signs_read_as_at() {
        assert_eq!(slugify_source("a@b", "-", Locale::Default), "a-at-b");
    }
}
