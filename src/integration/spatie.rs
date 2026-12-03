//! The API of `spatie/laravel-sluggable`, for Laravel Rust models.
//!
//! The PHP package boots model events from a `HasSlug` trait and reads a `SlugOptions` object from
//! `getSlugOptions()`. This module has the same shape: implement [`HasSlug`] for a model, return [`SlugOptions`] from
//! [`HasSlug::slug_options`], and forward the model's two hooks (or use the [`slug_hooks!`](crate::slug_hooks)
//! macro). Option names are the PHP names in snake case.
//!
//! It is separate from the older [`crate::HasSlug`] trait, which stays available. Implement one of the two for a
//! model, not both.
//!
//! ```ignore
//! use laravel::db::Builder;
//! use laravel::model::{Column, model};
//! use laravel_slug::spatie::{HasSlug, SlugOptions};
//!
//! #[model(hooks)]
//! pub struct Post {
//!     pub id: i64,
//!     pub title: String,
//!     #[default]
//!     pub slug: String,
//! }
//!
//! laravel_slug::slug_hooks!(Post);
//!
//! impl HasSlug for Post {
//!     fn slug_options() -> SlugOptions<Self> {
//!         SlugOptions::create()
//!             .generate_slugs_from(Post::title)
//!             .save_slugs_to(Post::slug)
//!     }
//!
//!     fn set_slug(&mut self, slug: String) {
//!         self.slug = slug;
//!     }
//!
//!     fn slug_query() -> Builder<Self> {
//!         Post::query()
//!     }
//! }
//! ```

use std::fmt;
use std::future::Future;
use std::sync::Arc;

use ::laravel::db::Builder;
use ::laravel::model::{Changes, Column, Draft, Model, ModelKey};
use serde::de::IntoDeserializer;
use serde::de::value::Error as DeError;

use crate::error::Error;
use crate::generate::{build_route_key, extract_route_key, next_free_slug, slugify_source, source_string};
use crate::integration::source::SourceText;
use crate::transliterate::Locale;

/// The most suffixes a [`SlugOptions::using_suffix_generator`] closure may try before the slug is given up on. A
/// generator that keeps returning taken suffixes would otherwise loop forever.
const SUFFIX_ATTEMPTS: usize = 10_000;

/// The row a slug is being generated for: a create's draft, or a model that already exists.
///
/// The closures of [`SlugOptions`] receive it, so they work for both writes. Read a column with
/// [`get`](Self::get) or [`text`](Self::text).
#[derive(Debug)]
pub enum SlugInput<'a, M> {
    /// The columns a create is about to insert (the creating hook).
    Draft(&'a Draft<M>),
    /// A model that exists (the updating hook, and [`HasSlug::generate_slug`]).
    Model(&'a M),
}

impl<M> Clone for SlugInput<'_, M> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<M> Copy for SlugInput<'_, M> {}

impl<'a, M> SlugInput<'a, M> {
    /// The value of a column. On a create this is `None` when the create does not set the column.
    #[must_use]
    pub fn get<T: 'static>(&self, column: Column<M, T>) -> Option<&'a T> {
        match *self {
            Self::Draft(draft) => draft.get(column),
            Self::Model(model) => Some(column.get(model)),
        }
    }

    /// The text of a column, for strings, numbers and booleans (and `Option`s of them).
    #[must_use]
    pub fn text<T: SourceText + 'static>(&self, column: Column<M, T>) -> Option<String> {
        self.get(column).and_then(SourceText::source_text)
    }

    /// Whether this is a create (no row exists yet).
    #[must_use]
    pub fn is_create(&self) -> bool {
        matches!(self, Self::Draft(_))
    }
}

type FieldText<M> = Arc<dyn Fn(&SlugInput<'_, M>) -> Option<String> + Send + Sync>;
type SourceClosure<M> = Arc<dyn Fn(&SlugInput<'_, M>) -> String + Send + Sync>;
type ScopeClosure<M> = Arc<dyn Fn(Builder<M>, &SlugInput<'_, M>) -> Builder<M> + Send + Sync>;
type SkipClosure<M> = Arc<dyn Fn(&SlugInput<'_, M>) -> bool + Send + Sync>;
type SuffixClosure = Arc<dyn Fn(&str, usize) -> String + Send + Sync>;

/// One value a slug is built from.
pub struct Field<M> {
    text: FieldText<M>,
}

impl<M> Clone for Field<M> {
    fn clone(&self) -> Self {
        Self {
            text: Arc::clone(&self.text),
        }
    }
}

impl<M> fmt::Debug for Field<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Field").finish_non_exhaustive()
    }
}

impl<M: 'static> Field<M> {
    /// A model column: `Field::column(Post::title)`.
    #[must_use]
    pub fn column<T: SourceText + 'static>(column: Column<M, T>) -> Self {
        Self {
            text: Arc::new(move |input| input.text(column)),
        }
    }

    /// A computed value. Return `None` for no text.
    #[must_use]
    pub fn new(text: impl Fn(&SlugInput<'_, M>) -> Option<String> + Send + Sync + 'static) -> Self {
        Self { text: Arc::new(text) }
    }
}

/// What [`SlugOptions::generate_slugs_from`] accepts: one column, a tuple of up to six columns, a [`Field`] or a
/// `Vec` of fields. The columns of a tuple may have different types.
pub trait IntoFields<M> {
    /// The fields, in order.
    fn into_fields(self) -> Vec<Field<M>>;
}

impl<M> IntoFields<M> for Field<M> {
    fn into_fields(self) -> Vec<Field<M>> {
        vec![self]
    }
}

impl<M> IntoFields<M> for Vec<Field<M>> {
    fn into_fields(self) -> Vec<Field<M>> {
        self
    }
}

impl<M: 'static, T: SourceText + 'static> IntoFields<M> for Column<M, T> {
    fn into_fields(self) -> Vec<Field<M>> {
        vec![Field::column(self)]
    }
}

macro_rules! tuple_fields {
    ($($name:ident),+) => {
        impl<M: 'static, $($name: SourceText + 'static),+> IntoFields<M> for ($(Column<M, $name>,)+) {
            #[allow(non_snake_case)]
            fn into_fields(self) -> Vec<Field<M>> {
                let ($($name,)+) = self;

                vec![$(Field::column($name)),+]
            }
        }
    };
}

tuple_fields!(A);
tuple_fields!(A, B);
tuple_fields!(A, B, C);
tuple_fields!(A, B, C, D);
tuple_fields!(A, B, C, D, E);
tuple_fields!(A, B, C, D, E, F);

enum Origin<M> {
    Fields(Vec<Field<M>>),
    Closure(SourceClosure<M>),
}

impl<M> Clone for Origin<M> {
    fn clone(&self) -> Self {
        match self {
            Self::Fields(fields) => Self::Fields(fields.clone()),
            Self::Closure(closure) => Self::Closure(Arc::clone(closure)),
        }
    }
}

/// The options of a slug: the counterpart of `Spatie\Sluggable\SlugOptions`.
///
/// Build it with [`SlugOptions::create`] and the methods below, which keep the PHP names in snake case. Defaults are
/// the PHP defaults: unique slugs, at most 250 characters of source text, separator `-`, language `en`, suffixes from
/// `1`, generated on create and on update.
pub struct SlugOptions<M> {
    origin: Option<Origin<M>>,
    column: Option<Column<M, String>>,
    generate_unique: bool,
    maximum_length: usize,
    on_create: bool,
    on_update: bool,
    prevent_overwrite: bool,
    separator: String,
    language: Locale,
    start_suffix_from: u64,
    suffix_on_first: bool,
    extra_scope: Option<ScopeClosure<M>>,
    skip_when: Option<SkipClosure<M>>,
    suffix_generator: Option<SuffixClosure>,
    self_healing: Option<String>,
}

impl<M> Clone for SlugOptions<M> {
    fn clone(&self) -> Self {
        Self {
            origin: self.origin.clone(),
            column: self.column,
            generate_unique: self.generate_unique,
            maximum_length: self.maximum_length,
            on_create: self.on_create,
            on_update: self.on_update,
            prevent_overwrite: self.prevent_overwrite,
            separator: self.separator.clone(),
            language: self.language,
            start_suffix_from: self.start_suffix_from,
            suffix_on_first: self.suffix_on_first,
            extra_scope: self.extra_scope.clone(),
            skip_when: self.skip_when.clone(),
            suffix_generator: self.suffix_generator.clone(),
            self_healing: self.self_healing.clone(),
        }
    }
}

impl<M> fmt::Debug for SlugOptions<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SlugOptions")
            .field("slug_column", &self.column.map(|column| column.name()))
            .field("generate_unique_slugs", &self.generate_unique)
            .field("maximum_length", &self.maximum_length)
            .field("generate_slugs_on_create", &self.on_create)
            .field("generate_slugs_on_update", &self.on_update)
            .field("prevent_overwrite", &self.prevent_overwrite)
            .field("separator", &self.separator)
            .field("language", &self.language)
            .field("start_slug_suffix_from", &self.start_suffix_from)
            .field("use_suffix_on_first_occurrence", &self.suffix_on_first)
            .field("self_healing", &self.self_healing)
            .finish_non_exhaustive()
    }
}

impl<M: 'static> SlugOptions<M> {
    /// The defaults. Call [`generate_slugs_from`](Self::generate_slugs_from) and
    /// [`save_slugs_to`](Self::save_slugs_to) next: both are required.
    #[must_use]
    pub fn create() -> Self {
        Self {
            origin: None,
            column: None,
            generate_unique: true,
            maximum_length: 250,
            on_create: true,
            on_update: true,
            prevent_overwrite: false,
            separator: "-".to_owned(),
            language: Locale::Default,
            start_suffix_from: 1,
            suffix_on_first: false,
            extra_scope: None,
            skip_when: None,
            suffix_generator: None,
            self_healing: None,
        }
    }

    /// Build the slug from these columns, joined with the separator: one column (`Post::title`), a tuple of columns
    /// (`(Post::first_name, Post::last_name)`) or a list of [`Field`]s.
    ///
    /// Related-model fields (`author.name` in PHP) are not loaded by the hooks: use
    /// [`generate_slugs_from_closure`](Self::generate_slugs_from_closure) with a column that holds the text, or call
    /// [`generate_for`](crate::generate_for) yourself.
    #[must_use]
    pub fn generate_slugs_from(mut self, fields: impl IntoFields<M>) -> Self {
        self.origin = Some(Origin::Fields(fields.into_fields()));
        self
    }

    /// Build the slug from a closure. It receives a [`SlugInput`] and returns the source text. The counterpart of
    /// passing a closure to `generateSlugsFrom`.
    #[must_use]
    pub fn generate_slugs_from_closure(
        mut self,
        source: impl Fn(&SlugInput<'_, M>) -> String + Send + Sync + 'static,
    ) -> Self {
        self.origin = Some(Origin::Closure(Arc::new(source)));
        self
    }

    /// The column the slug is saved to.
    #[must_use]
    pub fn save_slugs_to(mut self, column: Column<M, String>) -> Self {
        self.column = Some(column);
        self
    }

    /// Do not make slugs unique.
    #[must_use]
    pub fn allow_duplicate_slugs(mut self) -> Self {
        self.generate_unique = false;
        self
    }

    /// Cut the source text to this many characters before it is slugified. The unique suffix is not counted.
    #[must_use]
    pub fn slugs_should_be_no_longer_than(mut self, maximum_length: usize) -> Self {
        self.maximum_length = maximum_length;
        self
    }

    /// Skip generating a slug (on create and on update) when the closure returns `true`.
    #[must_use]
    pub fn skip_generate_when(mut self, skip: impl Fn(&SlugInput<'_, M>) -> bool + Send + Sync + 'static) -> Self {
        self.skip_when = Some(Arc::new(skip));
        self
    }

    /// Do not generate a slug when a row is created.
    #[must_use]
    pub fn do_not_generate_slugs_on_create(mut self) -> Self {
        self.on_create = false;
        self
    }

    /// Do not generate a slug when a row is updated.
    #[must_use]
    pub fn do_not_generate_slugs_on_update(mut self) -> Self {
        self.on_update = false;
        self
    }

    /// Keep a slug that is already set. A slug column counts as set when it is not empty.
    #[must_use]
    pub fn prevent_overwrite(mut self) -> Self {
        self.prevent_overwrite = true;
        self
    }

    /// The separator between words, and between the slug and its unique suffix. Default `-`.
    #[must_use]
    pub fn using_separator(mut self, separator: impl Into<String>) -> Self {
        self.separator = separator.into();
        self
    }

    /// The transliteration rules, for example `Locale::Turkish`.
    #[must_use]
    pub fn using_language(mut self, language: Locale) -> Self {
        self.language = language;
        self
    }

    /// Like [`using_language`](Self::using_language), from a language code such as `"tr"` or `"de"`. An unknown code
    /// uses the default rules, like Laravel's `Str::slug`.
    #[must_use]
    pub fn using_language_code(mut self, language: &str) -> Self {
        self.language = language.parse().unwrap_or_default();
        self
    }

    /// Limit uniqueness to rows the closure selects, for example the same tenant. It receives the query and the row
    /// being written.
    ///
    /// ```ignore
    /// .extra_scope(|query, input| match input.get(Post::tenant_id) {
    ///     Some(tenant) => query.filter(Post::tenant_id.eq(*tenant)),
    ///     None => query,
    /// })
    /// ```
    #[must_use]
    pub fn extra_scope(
        mut self,
        scope: impl Fn(Builder<M>, &SlugInput<'_, M>) -> Builder<M> + Send + Sync + 'static,
    ) -> Self
    where
        M: Model,
    {
        self.extra_scope = Some(Arc::new(scope));
        self
    }

    /// The first number used for the unique suffix. Default `1`. Values below `1` become `1`.
    #[must_use]
    pub fn start_slug_suffix_from(mut self, start: u64) -> Self {
        self.start_suffix_from = start.max(1);
        self
    }

    /// Add the suffix even when the slug is free: `post-1` for the first post.
    #[must_use]
    pub fn use_suffix_on_first_occurrence(mut self) -> Self {
        self.suffix_on_first = true;
        self
    }

    /// Build the unique suffix with a closure that receives the base slug and the attempt number (from `0`).
    /// Candidates are checked one query at a time. A generator that never finds a free suffix fails after 10,000
    /// attempts.
    #[must_use]
    pub fn using_suffix_generator(mut self, generator: impl Fn(&str, usize) -> String + Send + Sync + 'static) -> Self {
        self.suffix_generator = Some(Arc::new(generator));
        self
    }

    /// Self-healing URLs: [`HasSlug::slug_route_key`] becomes `slug-key` and
    /// [`HasSlug::resolve_slug_route_binding`] finds the row by the key, so an outdated slug still resolves.
    #[must_use]
    pub fn self_healing(mut self, separator: impl Into<String>) -> Self {
        self.self_healing = Some(separator.into());
        self
    }

    /// The configured slug column, if [`save_slugs_to`](Self::save_slugs_to) was called.
    #[must_use]
    pub fn slug_column(&self) -> Option<Column<M, String>> {
        self.column
    }

    /// The configured separator.
    #[must_use]
    pub fn separator(&self) -> &str {
        &self.separator
    }

    /// The configured maximum source length.
    #[must_use]
    pub fn maximum_length(&self) -> usize {
        self.maximum_length
    }

    /// Check the options, like the PHP package before every generation.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidOption`] when no source or slug column is set, the source list is empty, or the maximum
    /// length is zero.
    pub fn validate(&self) -> Result<Column<M, String>, Error> {
        match &self.origin {
            None => {
                return Err(Error::InvalidOption(
                    "call generate_slugs_from to say where the slug comes from",
                ));
            }
            Some(Origin::Fields(fields)) if fields.is_empty() => {
                return Err(Error::InvalidOption("generate_slugs_from needs at least one field"));
            }
            Some(_) => {}
        }

        if self.maximum_length == 0 {
            return Err(Error::InvalidOption(
                "slugs_should_be_no_longer_than needs a length above zero",
            ));
        }

        self.column.ok_or(Error::InvalidOption(
            "call save_slugs_to to say where the slug is saved",
        ))
    }

    fn source_text(&self, input: &SlugInput<'_, M>) -> String {
        let text = match &self.origin {
            Some(Origin::Fields(fields)) => {
                let parts: Vec<String> = fields.iter().filter_map(|field| (field.text)(input)).collect();

                source_string(parts, &self.separator, self.maximum_length)
            }
            Some(Origin::Closure(source)) => source_string([source(input)], &self.separator, self.maximum_length),
            None => String::new(),
        };

        slugify_source(&text, &self.separator, self.language)
    }

    fn skips(&self, input: &SlugInput<'_, M>) -> bool {
        self.skip_when.as_ref().is_some_and(|skip| skip(input))
    }
}

/// Everything the uniqueness check needs, gathered before the first await so no borrow of the row is held across it.
struct Plan<M: Model> {
    base: String,
    unique: bool,
    column: Column<M, String>,
    query: Builder<M>,
    separator: String,
    start: u64,
    suffix_on_first: bool,
    generator: Option<SuffixClosure>,
}

impl<M: HasSlug> Plan<M> {
    fn new(
        options: &SlugOptions<M>,
        column: Column<M, String>,
        input: &SlugInput<'_, M>,
        custom: Option<String>,
        exclude: Option<M::Key>,
    ) -> Option<Self> {
        let base = custom.unwrap_or_else(|| options.source_text(input));

        if base.is_empty() {
            return None;
        }

        let mut query = M::slug_query();

        if let Some(scope) = &options.extra_scope {
            query = scope(query, input);
        }

        if let Some(key) = exclude {
            query = query.filter(M::META.key.ne(key));
        }

        Some(Self {
            base,
            unique: options.generate_unique,
            column,
            query,
            separator: options.separator.clone(),
            start: options.start_suffix_from,
            suffix_on_first: options.suffix_on_first,
            generator: options.suffix_generator.clone(),
        })
    }

    async fn finish(self) -> ::laravel::Result<String> {
        if !self.unique {
            return Ok(self.base);
        }

        let column = self.column;

        let Some(generator) = self.generator else {
            let prefix = format!("{}{}", self.base, self.separator);
            let similar = self
                .query
                .filter(column.eq(self.base.clone()) | column.starts_with(prefix))
                .pluck(column)
                .await?;

            return Ok(next_free_slug(
                &similar,
                &self.base,
                &self.separator,
                self.start,
                self.suffix_on_first,
            ));
        };

        let mut slug = self.base.clone();

        for iteration in 0..SUFFIX_ATTEMPTS {
            let forced = self.suffix_on_first && iteration == 0;

            if !forced {
                let taken = self.query.clone().filter(column.eq(slug.clone())).value(column).await?;

                if taken.is_none() {
                    return Ok(slug);
                }
            }

            slug = format!("{}{}{}", self.base, self.separator, generator(&self.base, iteration));
        }

        Err(Error::SuffixTaken(slug).into())
    }
}

/// A model with a generated slug: the counterpart of `Spatie\Sluggable\HasSlug`.
///
/// Implement it next to the model and forward the model's hooks to [`creating`] and [`updating`], or call
/// [`slug_hooks!`](crate::slug_hooks) when the model needs no other hook. Hooks run for writes of one model
/// (`create!`, `update!`, `save`); query writes such as `Post::query().insert(..)` run no hooks.
pub trait HasSlug: Model {
    /// The slug options: the counterpart of `getSlugOptions()`.
    fn slug_options() -> SlugOptions<Self>;

    /// Store a slug on the model. The update hook calls it.
    fn set_slug(&mut self, slug: String);

    /// A query on the model's table, normally `Post::query()`.
    fn slug_query() -> Builder<Self>;

    /// Find the row with this slug: the counterpart of `findBySlug`.
    ///
    /// ```ignore
    /// let post = Post::find_by_slug("hello-world").await?;
    /// ```
    fn find_by_slug(slug: &str) -> impl Future<Output = ::laravel::Result<Option<Self>>> + Send {
        Self::find_by_slug_with(slug, |query| query)
    }

    /// Like [`find_by_slug`](Self::find_by_slug) with a closure that adds to the query, the counterpart of the
    /// `$additionalQuery` argument.
    ///
    /// ```ignore
    /// let post = Post::find_by_slug_with("hello-world", |query| query.filter(Post::published.eq(true))).await?;
    /// ```
    fn find_by_slug_with(
        slug: &str,
        additional_query: impl FnOnce(Builder<Self>) -> Builder<Self>,
    ) -> impl Future<Output = ::laravel::Result<Option<Self>>> + Send {
        let query = by_slug::<Self>(slug).map(additional_query);

        async move { query?.first().await }
    }

    /// Like [`find_by_slug`](Self::find_by_slug), but a missing row is a `ModelNotFound` error, which answers `404`.
    fn find_by_slug_or_fail(slug: &str) -> impl Future<Output = ::laravel::Result<Self>> + Send {
        let query = by_slug::<Self>(slug);

        async move { query?.first_or_fail().await }
    }

    /// Generate the slug into this model without saving it: the counterpart of `generateSlug()`. It ignores
    /// `prevent_overwrite`, `skip_generate_when` and the create/update switches.
    fn generate_slug(&mut self) -> impl Future<Output = ::laravel::Result<()>> + Send {
        generate(self)
    }

    /// The value for this model in a URL. With [`SlugOptions::self_healing`] it is `slug-key`; otherwise the slug,
    /// the counterpart of a route key name of `slug`.
    fn slug_route_key(&self) -> String {
        let options = Self::slug_options();
        let key = Self::META.key.get(self).to_string();

        match (options.slug_column(), &options.self_healing) {
            (Some(column), Some(separator)) => build_route_key(column.get(self), &key, separator),
            (Some(column), None) => column.get(self).clone(),
            (None, _) => key,
        }
    }

    /// Find the row for a URL value made by [`slug_route_key`](Self::slug_route_key).
    ///
    /// With self-healing the row is found by the key in the value; a value whose slug part is outdated gives
    /// [`Binding::Stale`], so the caller can redirect to the canonical URL. Without it the value is a slug.
    fn resolve_slug_route_binding(value: &str) -> impl Future<Output = ::laravel::Result<Binding<Self>>> + Send {
        let value = value.to_owned();

        async move {
            let options = Self::slug_options();

            let Some(separator) = options.self_healing.clone() else {
                return Ok(Self::find_by_slug(&value)
                    .await?
                    .map_or(Binding::NotFound, Binding::Found));
            };

            let Some(key) = extract_route_key(&value, &separator).1.and_then(parse_key::<Self::Key>) else {
                return Ok(Binding::NotFound);
            };

            let Some(model) = Self::slug_query().filter(Self::META.key.eq(key)).first().await? else {
                return Ok(Binding::NotFound);
            };

            Ok(if model.slug_route_key() == value {
                Binding::Found(model)
            } else {
                Binding::Stale(model)
            })
        }
    }
}

/// The result of [`HasSlug::resolve_slug_route_binding`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Binding<M> {
    /// The URL value is the model's current route key.
    Found(M),
    /// The key matches a row but the slug part is outdated. Redirect to
    /// [`slug_route_key`](HasSlug::slug_route_key) of the model (the PHP package answers `308`).
    Stale(M),
    /// No row matches.
    NotFound,
}

impl<M> Binding<M> {
    /// The model, whether the URL was current or stale.
    #[must_use]
    pub fn into_model(self) -> Option<M> {
        match self {
            Self::Found(model) | Self::Stale(model) => Some(model),
            Self::NotFound => None,
        }
    }
}

fn parse_key<K: ModelKey>(raw: &str) -> Option<K> {
    let from_text = K::deserialize(IntoDeserializer::<DeError>::into_deserializer(raw)).ok();

    from_text
        .or_else(|| {
            raw.parse::<i64>()
                .ok()
                .and_then(|number| K::deserialize(IntoDeserializer::<DeError>::into_deserializer(number)).ok())
        })
        .or_else(|| {
            raw.parse::<u64>()
                .ok()
                .and_then(|number| K::deserialize(IntoDeserializer::<DeError>::into_deserializer(number)).ok())
        })
}

fn by_slug<M: HasSlug>(slug: &str) -> ::laravel::Result<Builder<M>> {
    let column = M::slug_options().slug_column().ok_or(Error::InvalidOption(
        "call save_slugs_to to say where the slug is saved",
    ))?;

    Ok(M::slug_query().filter(column.eq(slug.to_owned())))
}

/// The create hook: generate the slug from the draft's columns. Call it from
/// [`Hooks::creating`](::laravel::model::Hooks::creating).
///
/// A slug the create sets itself is kept as the base, then made unique like any other (the PHP package does the
/// same). When the source has nothing to build a slug from, no slug is set.
///
/// # Errors
///
/// An invalid option set, or a failed uniqueness query, stops the create.
pub async fn creating<M: HasSlug>(draft: &mut Draft<M>) -> ::laravel::Result<()> {
    let options = M::slug_options();
    let column = options.validate()?;

    if !options.on_create {
        return Ok(());
    }

    let plan = {
        let input = SlugInput::Draft(draft);
        let current = draft.get(column).filter(|slug| !slug.is_empty()).cloned();

        if options.skips(&input) || (options.prevent_overwrite && current.is_some()) {
            return Ok(());
        }

        Plan::new(&options, column, &input, current, None)
    };

    if let Some(plan) = plan {
        draft.set(column, plan.finish().await?);
    }

    Ok(())
}

/// The update hook: regenerate the slug. Call it from [`Hooks::updating`](::laravel::model::Hooks::updating).
///
/// Like the PHP package the slug follows the source on every update, unless the update sets a slug itself (that
/// slug is kept as the base and made unique), `prevent_overwrite` is on and the slug is set, or updates are switched
/// off. The row's own slug never counts as taken.
///
/// # Errors
///
/// An invalid option set, or a failed uniqueness query, stops the update.
pub async fn updating<M: HasSlug>(model: &mut M, changes: &Changes<M>) -> ::laravel::Result<()> {
    let options = M::slug_options();
    let column = options.validate()?;

    if !options.on_update {
        return Ok(());
    }

    let plan = {
        let input = SlugInput::Model(&*model);
        let current = column.get(model).clone();

        if options.skips(&input) || (options.prevent_overwrite && !current.is_empty()) {
            return Ok(());
        }

        let custom = (changes.has(column) && !current.is_empty()).then_some(current);

        Plan::new(&options, column, &input, custom, Some(M::META.key.get(model).clone()))
    };

    if let Some(plan) = plan {
        model.set_slug(plan.finish().await?);
    }

    Ok(())
}

/// Generate the slug into an existing model without saving it. [`HasSlug::generate_slug`] calls this.
///
/// # Errors
///
/// An invalid option set, or a failed uniqueness query.
pub async fn generate<M: HasSlug>(model: &mut M) -> ::laravel::Result<()> {
    let options = M::slug_options();
    let column = options.validate()?;

    let plan = {
        let input = SlugInput::Model(&*model);

        Plan::new(&options, column, &input, None, Some(M::META.key.get(model).clone()))
    };

    if let Some(plan) = plan {
        model.set_slug(plan.finish().await?);
    }

    Ok(())
}
