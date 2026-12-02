use ::laravel::config::Section;

use crate::options::SlugOptions;
use crate::transliterate::Locale;

/// The `slug` configuration section, read from the environment (the PHP package keeps these in a config file).
///
/// These are the defaults of every model that uses [`HasSlug`](crate::HasSlug). A model overrides them by returning
/// its own [`SlugSettings`](crate::SlugSettings). Change single fields in `src/app.rs` with
/// `config.section_mut::<SlugConfig>().max_length = Some(60)`.
#[derive(Debug, Clone, Section)]
pub struct SlugConfig {
    /// Placed between words and before the unique suffix.
    #[env("SLUG_SEPARATOR", default = "-")]
    pub separator: String,
    /// Longest slug in characters, before the unique suffix. Unset means no limit.
    #[env("SLUG_MAX_LENGTH")]
    pub max_length: Option<usize>,
    /// Cut on a word boundary when `SLUG_MAX_LENGTH` applies.
    #[env("SLUG_MAX_LENGTH_KEEP_WORDS", default = true)]
    pub max_length_keep_words: bool,
    /// Lowercase slugs.
    #[env("SLUG_LOWERCASE", default = true)]
    pub lowercase: bool,
    /// Transliterate to ASCII. When off, letters of any script are kept.
    #[env("SLUG_TRANSLITERATE", default = true)]
    pub transliterate: bool,
    /// Transliteration language: `default`, `tr`, `de`, `da` (also `nb`, `nn`, `no`) or `uk`.
    #[env("SLUG_LOCALE", default = Locale::Default)]
    pub locale: Locale,
    /// Comma-separated slugs that may never be used as they are, for example `create,edit,admin`.
    #[env("SLUG_RESERVED", separator = ",")]
    pub reserved: Vec<String>,
    /// The first suffix tried when a slug is taken (`post-2`).
    #[env("SLUG_FIRST_SUFFIX", default = 2)]
    pub first_suffix: u64,
    /// Make slugs unique.
    #[env("SLUG_UNIQUE", default = true)]
    pub unique: bool,
    /// Regenerate the slug when a source column changes on update.
    #[env("SLUG_ON_UPDATE", default = false)]
    pub on_update: bool,
    /// Count soft-deleted rows when checking uniqueness (needs `HasSlug::slug_trashed_column`).
    #[env("SLUG_INCLUDE_TRASHED", default = false)]
    pub include_trashed: bool,
}

impl SlugConfig {
    /// The framework-independent options for this section.
    #[must_use]
    pub fn options(&self) -> SlugOptions {
        SlugOptions {
            separator: self.separator.clone(),
            max_length: self.max_length,
            max_length_keep_words: self.max_length_keep_words,
            lowercase: self.lowercase,
            transliterate: self.transliterate,
            locale: self.locale,
            reserved: self.reserved.iter().filter(|slug| !slug.is_empty()).cloned().collect(),
            first_suffix: self.first_suffix,
            ..SlugOptions::default()
        }
    }
}

/// The settings of one model: the core [`SlugOptions`] plus what only matters for models.
///
/// Start from [`SlugSettings::from_config`] (the `slug` section) and change what the model needs:
///
/// ```ignore
/// fn slug_settings() -> SlugSettings {
///     SlugSettings::from_config().max_length(80).on_update(true)
/// }
/// ```
#[derive(Debug, Clone)]
pub struct SlugSettings {
    /// How slugs are built.
    pub options: SlugOptions,
    /// Make slugs unique. When `false` the plain slug is used even if it exists.
    pub unique: bool,
    /// Regenerate the slug when a source column changes on update.
    pub on_update: bool,
    /// Count soft-deleted rows when checking uniqueness.
    pub include_trashed: bool,
}

impl Default for SlugSettings {
    fn default() -> Self {
        Self {
            options: SlugOptions::default(),
            unique: true,
            on_update: false,
            include_trashed: false,
        }
    }
}

impl From<&SlugConfig> for SlugSettings {
    fn from(config: &SlugConfig) -> Self {
        Self {
            options: config.options(),
            unique: config.unique,
            on_update: config.on_update,
            include_trashed: config.include_trashed,
        }
    }
}

impl SlugSettings {
    /// The settings from the application's `slug` section, or the defaults when
    /// [`SlugServiceProvider`](crate::SlugServiceProvider) is not registered.
    ///
    /// Call it inside the application (a handler, a job, a test with an `Application`).
    #[must_use]
    pub fn from_config() -> Self {
        ::laravel::config()
            .get::<SlugConfig>()
            .map(Self::from)
            .unwrap_or_default()
    }

    /// Set the core options.
    #[must_use]
    pub fn options(mut self, options: SlugOptions) -> Self {
        self.options = options;
        self
    }

    /// Set the maximum slug length.
    #[must_use]
    pub fn max_length(mut self, max_length: usize) -> Self {
        self.options.max_length = Some(max_length);
        self
    }

    /// Set the transliteration language.
    #[must_use]
    pub fn locale(mut self, locale: Locale) -> Self {
        self.options.locale = locale;
        self
    }

    /// Set the reserved slugs.
    #[must_use]
    pub fn reserved<I, S>(mut self, reserved: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.options.reserved = reserved.into_iter().map(Into::into).collect();
        self
    }

    /// Choose whether slugs are made unique.
    #[must_use]
    pub fn unique(mut self, unique: bool) -> Self {
        self.unique = unique;
        self
    }

    /// Choose whether the slug follows its source columns on update.
    #[must_use]
    pub fn on_update(mut self, on_update: bool) -> Self {
        self.on_update = on_update;
        self
    }

    /// Choose whether soft-deleted rows count for uniqueness.
    #[must_use]
    pub fn include_trashed(mut self, include_trashed: bool) -> Self {
        self.include_trashed = include_trashed;
        self
    }
}
