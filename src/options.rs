use std::fmt;
use std::sync::Arc;

use crate::transliterate::Locale;

/// A custom slug engine: receives the text and the separator and returns the slug.
///
/// The counterpart of the PHP package's `method` option. The maximum length, reserved words and uniqueness still
/// apply to its result.
pub type SlugMethod = Arc<dyn Fn(&str, &str) -> String + Send + Sync>;

/// Builds the suffix that makes a slug unique. The counterpart of the PHP package's `uniqueSuffix`.
pub type SuffixMethod = Arc<dyn Fn(&SuffixContext<'_>) -> String + Send + Sync>;

/// What a custom [`SuffixMethod`] gets to work with.
#[derive(Debug, Clone, Copy)]
pub struct SuffixContext<'a> {
    /// The base slug that is already taken.
    pub base: &'a str,
    /// The separator that will sit between the base and the suffix.
    pub separator: &'a str,
    /// Every existing slug equal to the base or starting with the base and the separator.
    pub similar: &'a [String],
    /// The configured first suffix.
    pub first_suffix: u64,
}

/// How text becomes a slug, and how a taken slug becomes unique.
///
/// Defaults: separator `-`, lowercase, ASCII output, no maximum length, no reserved words, first suffix `2`.
#[derive(Clone)]
pub struct SlugOptions {
    /// Placed between words (and between a slug and its unique suffix). Default `-`.
    pub separator: String,
    /// Longest slug in characters, before any unique suffix is added. Default none.
    pub max_length: Option<usize>,
    /// When cutting to `max_length`, drop a partly cut last word instead of keeping the fragment. Default `true`.
    pub max_length_keep_words: bool,
    /// Lowercase the slug. Default `true`.
    pub lowercase: bool,
    /// Transliterate to ASCII. When `false`, letters and digits of any script are kept as they are. Default `true`.
    pub transliterate: bool,
    /// The language rules for transliteration.
    pub locale: Locale,
    /// Slugs that may never be used as they are. A reserved slug gets a unique suffix like a taken one.
    pub reserved: Vec<String>,
    /// Literal replacements applied to the text before transliteration, for example `("&", " and ")`.
    pub replacements: Vec<(String, String)>,
    /// The first suffix tried when a slug is taken. Default `2`, so `post`, `post-2`, `post-3`.
    pub first_suffix: u64,
    /// A different separator for the unique suffix only. Default none (use `separator`).
    pub suffix_separator: Option<String>,
    /// Replaces the built-in engine.
    pub method: Option<SlugMethod>,
    /// Replaces the numeric unique suffix.
    pub suffix: Option<SuffixMethod>,
}

impl Default for SlugOptions {
    fn default() -> Self {
        Self {
            separator: "-".to_owned(),
            max_length: None,
            max_length_keep_words: true,
            lowercase: true,
            transliterate: true,
            locale: Locale::Default,
            reserved: Vec::new(),
            replacements: Vec::new(),
            first_suffix: 2,
            suffix_separator: None,
            method: None,
            suffix: None,
        }
    }
}

impl fmt::Debug for SlugOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SlugOptions")
            .field("separator", &self.separator)
            .field("max_length", &self.max_length)
            .field("max_length_keep_words", &self.max_length_keep_words)
            .field("lowercase", &self.lowercase)
            .field("transliterate", &self.transliterate)
            .field("locale", &self.locale)
            .field("reserved", &self.reserved)
            .field("replacements", &self.replacements)
            .field("first_suffix", &self.first_suffix)
            .field("suffix_separator", &self.suffix_separator)
            .field("method", &self.method.as_ref().map(|_| "<fn>"))
            .field("suffix", &self.suffix.as_ref().map(|_| "<fn>"))
            .finish()
    }
}

impl SlugOptions {
    /// The defaults.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the word separator.
    #[must_use]
    pub fn separator(mut self, separator: impl Into<String>) -> Self {
        self.separator = separator.into();
        self
    }

    /// Set the maximum slug length in characters.
    #[must_use]
    pub fn max_length(mut self, max_length: usize) -> Self {
        self.max_length = Some(max_length);
        self
    }

    /// Choose whether cutting to the maximum length keeps whole words only.
    #[must_use]
    pub fn max_length_keep_words(mut self, keep_words: bool) -> Self {
        self.max_length_keep_words = keep_words;
        self
    }

    /// Choose whether the slug is lowercased.
    #[must_use]
    pub fn lowercase(mut self, lowercase: bool) -> Self {
        self.lowercase = lowercase;
        self
    }

    /// Choose whether text is transliterated to ASCII.
    #[must_use]
    pub fn transliterate(mut self, transliterate: bool) -> Self {
        self.transliterate = transliterate;
        self
    }

    /// Set the transliteration language.
    #[must_use]
    pub fn locale(mut self, locale: Locale) -> Self {
        self.locale = locale;
        self
    }

    /// Set the reserved slugs.
    #[must_use]
    pub fn reserved<I, S>(mut self, reserved: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.reserved = reserved.into_iter().map(Into::into).collect();
        self
    }

    /// Add a literal replacement applied before transliteration.
    #[must_use]
    pub fn replace(mut self, from: impl Into<String>, to: impl Into<String>) -> Self {
        self.replacements.push((from.into(), to.into()));
        self
    }

    /// Set the first unique suffix.
    #[must_use]
    pub fn first_suffix(mut self, first_suffix: u64) -> Self {
        self.first_suffix = first_suffix;
        self
    }

    /// Use a different separator in front of the unique suffix.
    #[must_use]
    pub fn suffix_separator(mut self, separator: impl Into<String>) -> Self {
        self.suffix_separator = Some(separator.into());
        self
    }

    /// Replace the built-in slug engine. The closure gets the text and the separator.
    #[must_use]
    pub fn method(mut self, method: impl Fn(&str, &str) -> String + Send + Sync + 'static) -> Self {
        self.method = Some(Arc::new(method));
        self
    }

    /// Replace the numeric unique suffix. The closure returns the suffix without the separator.
    #[must_use]
    pub fn suffix(mut self, suffix: impl Fn(&SuffixContext<'_>) -> String + Send + Sync + 'static) -> Self {
        self.suffix = Some(Arc::new(suffix));
        self
    }

    pub(crate) fn suffix_separator_or_default(&self) -> &str {
        self.suffix_separator.as_deref().unwrap_or(&self.separator)
    }
}
