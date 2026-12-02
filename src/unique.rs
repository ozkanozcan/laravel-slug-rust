//! Unique slugs: `post`, `post-2`, `post-3` ...
//!
//! A [`SlugLookup`] answers one question: which existing slugs are the base slug or start with the base slug and the
//! separator? That is a single query for a database. The rest of the algorithm runs in memory, like the PHP package.

use std::collections::{BTreeSet, HashSet};
use std::convert::Infallible;
use std::error::Error as StdError;
use std::hash::BuildHasher;

use crate::error::{Error, Result};
use crate::options::SuffixContext;
use crate::slugifier::Slugifier;

/// Finds the slugs that already exist.
///
/// Implement it over a database table (the `laravel` feature does this for models), a cache, an HTTP API or any
/// collection. The method is `async`, so a lookup can await a query.
///
/// Slices, `Vec`s, `HashSet`s and `BTreeSet`s of strings implement it out of the box, which is handy in tests.
///
/// ```
/// use laravel_slug::{SlugOptions, Slugifier};
///
/// # tokio_test_block(async {
/// let existing = vec!["my-post".to_owned(), "my-post-2".to_owned()];
/// let slug = Slugifier::new(SlugOptions::new()).unique("My Post", &existing).await?;
///
/// assert_eq!(slug, "my-post-3");
/// # Ok::<_, laravel_slug::Error>(())
/// # }).unwrap();
/// # fn tokio_test_block<F: std::future::Future>(future: F) -> F::Output {
/// #     tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(future)
/// # }
/// ```
pub trait SlugLookup: Send + Sync {
    /// The error a failed lookup returns.
    type Error: Into<Box<dyn StdError + Send + Sync>> + Send + Sync + 'static;

    /// Every existing slug equal to `base` or starting with `base` followed by `separator`.
    ///
    /// Returning more slugs than that is harmless; returning fewer can produce duplicates.
    fn similar(&self, base: &str, separator: &str) -> impl Future<Output = Result<Vec<String>, Self::Error>> + Send;
}

impl<T: SlugLookup + ?Sized> SlugLookup for &T {
    type Error = T::Error;

    fn similar(&self, base: &str, separator: &str) -> impl Future<Output = Result<Vec<String>, Self::Error>> + Send {
        (**self).similar(base, separator)
    }
}

fn matching<'a>(existing: impl Iterator<Item = &'a str>, base: &str, separator: &str) -> Vec<String> {
    let prefix = format!("{base}{separator}");

    existing
        .filter(|slug| *slug == base || slug.starts_with(&prefix))
        .map(str::to_owned)
        .collect()
}

impl<S: AsRef<str> + Send + Sync> SlugLookup for [S] {
    type Error = Infallible;

    async fn similar(&self, base: &str, separator: &str) -> Result<Vec<String>, Infallible> {
        Ok(matching(self.iter().map(AsRef::as_ref), base, separator))
    }
}

impl<S: AsRef<str> + Send + Sync> SlugLookup for Vec<S> {
    type Error = Infallible;

    async fn similar(&self, base: &str, separator: &str) -> Result<Vec<String>, Infallible> {
        Ok(matching(self.iter().map(AsRef::as_ref), base, separator))
    }
}

impl<S: AsRef<str> + Send + Sync, H: BuildHasher + Send + Sync> SlugLookup for HashSet<S, H> {
    type Error = Infallible;

    async fn similar(&self, base: &str, separator: &str) -> Result<Vec<String>, Infallible> {
        Ok(matching(self.iter().map(AsRef::as_ref), base, separator))
    }
}

impl<S: AsRef<str> + Send + Sync> SlugLookup for BTreeSet<S> {
    type Error = Infallible;

    async fn similar(&self, base: &str, separator: &str) -> Result<Vec<String>, Infallible> {
        Ok(matching(self.iter().map(AsRef::as_ref), base, separator))
    }
}

impl Slugifier {
    /// Slugify `text`, then make the result unique against `lookup`.
    ///
    /// # Errors
    ///
    /// [`Error::EmptySlug`] when `text` has nothing to build a slug from, and [`Error::Lookup`] when the lookup
    /// fails.
    pub async fn unique<L: SlugLookup + ?Sized>(&self, text: &str, lookup: &L) -> Result<String> {
        let base = self.slugify(text);

        self.make_unique(&base, lookup).await
    }

    /// Like [`unique`](Self::unique) for several source values, joined with a space.
    ///
    /// # Errors
    ///
    /// The same as [`unique`](Self::unique).
    pub async fn unique_parts<I, S, L>(&self, parts: I, lookup: &L) -> Result<String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
        L: SlugLookup + ?Sized,
    {
        let base = self.slugify_parts(parts);

        self.make_unique(&base, lookup).await
    }

    /// Make an already built base slug unique. The base is not slugified again.
    ///
    /// The base itself is returned when no existing slug equals it and it is not reserved. Otherwise the suffix is
    /// one more than the highest numeric suffix in use, and at least the configured first suffix.
    ///
    /// The suffix is not counted in `max_length`: leave a few characters of room in the column.
    ///
    /// # Errors
    ///
    /// The same as [`unique`](Self::unique).
    pub async fn make_unique<L: SlugLookup + ?Sized>(&self, base: &str, lookup: &L) -> Result<String> {
        if base.is_empty() {
            return Err(Error::EmptySlug);
        }

        let options = self.options();
        let separator = options.suffix_separator_or_default();
        let similar = lookup.similar(base, separator).await.map_err(Error::lookup)?;
        let reserved = self.is_reserved(base);

        if !reserved && !similar.iter().any(|slug| slug == base) {
            return Ok(base.to_owned());
        }

        if let Some(suffix) = &options.suffix {
            let context = SuffixContext {
                base,
                separator,
                similar: &similar,
                first_suffix: options.first_suffix,
            };
            let candidate = format!("{base}{separator}{}", suffix(&context));

            return if similar.contains(&candidate) || self.is_reserved(&candidate) {
                Err(Error::SuffixTaken(candidate))
            } else {
                Ok(candidate)
            };
        }

        let prefix = format!("{base}{separator}");
        let highest = similar
            .iter()
            .filter_map(|slug| slug.strip_prefix(&prefix))
            .filter(|rest| !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit()))
            .filter_map(|rest| rest.parse::<u64>().ok())
            .max();
        let mut number = highest.map_or(options.first_suffix, |highest| {
            options.first_suffix.max(highest.saturating_add(1))
        });

        loop {
            let candidate = format!("{prefix}{number}");

            if !similar.contains(&candidate) && !self.is_reserved(&candidate) {
                return Ok(candidate);
            }

            number = number.saturating_add(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::options::SlugOptions;

    async fn unique(options: SlugOptions, text: &str, existing: &[&str]) -> Result<String> {
        let existing: Vec<String> = existing.iter().map(|slug| (*slug).to_owned()).collect();

        Slugifier::new(options).unique(text, &existing).await
    }

    #[tokio::test]
    async fn a_free_slug_is_returned_as_it_is() {
        assert_eq!(unique(SlugOptions::new(), "My Post", &[]).await.unwrap(), "my-post");
        assert_eq!(
            unique(SlugOptions::new(), "My Post", &["other"]).await.unwrap(),
            "my-post"
        );
    }

    #[tokio::test]
    async fn a_taken_slug_gets_the_first_suffix() {
        assert_eq!(
            unique(SlugOptions::new(), "My Post", &["my-post"]).await.unwrap(),
            "my-post-2"
        );
    }

    #[tokio::test]
    async fn suffixes_count_up() {
        let taken = ["my-post", "my-post-2", "my-post-3"];

        assert_eq!(
            unique(SlugOptions::new(), "My Post", &taken).await.unwrap(),
            "my-post-4"
        );
    }

    #[tokio::test]
    async fn the_highest_suffix_wins_over_gaps_like_the_php_package() {
        let taken = ["my-post", "my-post-2", "my-post-7"];

        assert_eq!(
            unique(SlugOptions::new(), "My Post", &taken).await.unwrap(),
            "my-post-8"
        );
    }

    #[tokio::test]
    async fn a_free_base_is_used_even_when_suffixed_slugs_exist() {
        assert_eq!(
            unique(SlugOptions::new(), "My Post", &["my-post-2"]).await.unwrap(),
            "my-post"
        );
    }

    #[tokio::test]
    async fn longer_slugs_that_merely_share_a_prefix_do_not_count() {
        let taken = ["my-post", "my-post-office", "my-postal-9", "my-post-2x"];

        assert_eq!(
            unique(SlugOptions::new(), "My Post", &taken).await.unwrap(),
            "my-post-2"
        );
    }

    #[tokio::test]
    async fn the_first_suffix_and_separator_are_configurable() {
        let options = SlugOptions::new().separator("_").first_suffix(1);

        assert_eq!(
            unique(options.clone(), "My Post", &["my_post"]).await.unwrap(),
            "my_post_1"
        );
        assert_eq!(
            unique(options, "My Post", &["my_post", "my_post_1"]).await.unwrap(),
            "my_post_2"
        );
    }

    #[tokio::test]
    async fn the_suffix_separator_can_differ_from_the_word_separator() {
        let options = SlugOptions::new().suffix_separator("--");

        assert_eq!(unique(options, "My Post", &["my-post"]).await.unwrap(), "my-post--2");
    }

    #[tokio::test]
    async fn reserved_slugs_are_treated_as_taken() {
        let options = SlugOptions::new().reserved(["create", "edit"]);

        assert_eq!(unique(options.clone(), "Create", &[]).await.unwrap(), "create-2");
        assert_eq!(unique(options, "Create", &["create-2"]).await.unwrap(), "create-3");
    }

    #[tokio::test]
    async fn a_reserved_suffixed_slug_is_skipped() {
        let options = SlugOptions::new().reserved(["admin", "admin-2"]);

        assert_eq!(unique(options, "Admin", &[]).await.unwrap(), "admin-3");
    }

    #[tokio::test]
    async fn a_custom_suffix_strategy_is_used() {
        let options = SlugOptions::new()
            .suffix(|context| char::from(b'a' + u8::try_from(context.similar.len()).unwrap_or(0)).to_string());

        assert_eq!(unique(options.clone(), "Post", &["post"]).await.unwrap(), "post-b");
        assert_eq!(unique(options, "Post", &["post", "post-b"]).await.unwrap(), "post-c");
    }

    #[tokio::test]
    async fn a_custom_suffix_that_collides_is_an_error() {
        let options = SlugOptions::new().suffix(|_| "x".to_owned());
        let error = unique(options, "Post", &["post", "post-x"]).await.unwrap_err();

        assert!(matches!(error, Error::SuffixTaken(slug) if slug == "post-x"));
    }

    #[tokio::test]
    async fn an_empty_slug_is_an_error() {
        let error = unique(SlugOptions::new(), "!!!", &[]).await.unwrap_err();

        assert!(matches!(error, Error::EmptySlug));
    }

    #[tokio::test]
    async fn turkish_titles_are_made_unique_after_transliteration() {
        let options = SlugOptions::new().locale(crate::Locale::Turkish);

        assert_eq!(
            unique(options, "Çağrı Merkezi", &["cagri-merkezi"]).await.unwrap(),
            "cagri-merkezi-2"
        );
    }

    #[tokio::test]
    async fn sets_and_slices_are_lookups() {
        let set: HashSet<&str> = HashSet::from(["a", "a-2"]);
        let slice: &[&str] = &["a", "a-2"];
        let slugifier = Slugifier::default();

        assert_eq!(slugifier.unique("A", &set).await.unwrap(), "a-3");
        assert_eq!(slugifier.unique("A", slice).await.unwrap(), "a-3");
    }

    #[tokio::test]
    async fn a_failing_lookup_is_reported() {
        struct Broken;

        #[derive(Debug, thiserror::Error)]
        #[error("database is down")]
        struct Down;

        impl SlugLookup for Broken {
            type Error = Down;

            async fn similar(&self, _base: &str, _separator: &str) -> Result<Vec<String>, Down> {
                Err(Down)
            }
        }

        let error = Slugifier::default().unique("Post", &Broken).await.unwrap_err();

        assert!(matches!(error, Error::Lookup(_)));
        assert!(error.to_string().contains("database is down"));
    }

    #[tokio::test]
    async fn parts_are_joined_before_the_uniqueness_check() {
        let existing = vec!["jane-doe-hello".to_owned()];
        let slug = Slugifier::default()
            .unique_parts(["Jane Doe", "Hello"], &existing)
            .await
            .unwrap();

        assert_eq!(slug, "jane-doe-hello-2");
    }
}
