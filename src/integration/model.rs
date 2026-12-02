use std::future::{Future, IntoFuture};
use std::marker::PhantomData;
use std::pin::Pin;

use ::laravel::db::{Builder, Condition};
use ::laravel::model::{Changes, Column, Draft, Model};
use ::laravel::time::Timestamp;

use crate::error::Error;
use crate::integration::config::SlugSettings;
use crate::integration::source::{Scope, Source};
use crate::slugifier::Slugifier;
use crate::unique::SlugLookup;

/// A model with a slug column that this crate fills in.
///
/// Implement it next to the model, then call [`creating`] and [`updating`] from the model's
/// [`Hooks`](::laravel::model::Hooks), which Laravel Rust runs before every create and update of one model:
///
/// ```ignore
/// #[model(hooks)]
/// pub struct Post {
///     pub id: i64,
///     pub tenant_id: i64,
///     pub title: String,
///     pub slug: String,
///     pub deleted_at: Option<Timestamp>,
/// }
///
/// impl HasSlug for Post {
///     fn slug_column() -> Column<Self, String> { Post::slug }
///     fn set_slug(&mut self, slug: String) { self.slug = slug; }
///     fn slug_query() -> Builder<Self> { Post::query() }
///     fn slug_sources() -> Vec<Source<Self>> { vec![Source::column(Post::title)] }
///     // Optional:
///     fn slug_scope() -> Vec<Scope<Self>> { vec![Scope::column(Post::tenant_id)] }
///     fn slug_trashed_column() -> Option<Column<Self, Option<Timestamp>>> { Some(Post::deleted_at) }
/// }
///
/// impl Hooks for Post {
///     async fn creating(draft: &mut Draft<Self>) -> laravel::Result<()> {
///         laravel_slug::creating(draft).await
///     }
///
///     async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
///         laravel_slug::updating(self, changes).await
///     }
/// }
/// ```
///
/// A model has one slug column. Hooks only run for writes of one model (`create!`, `update!`, `save`); query writes
/// such as `Post::query().insert(..)` run no hooks, so use [`generate_for`] there.
pub trait HasSlug: Model {
    /// The slug column.
    fn slug_column() -> Column<Self, String>;

    /// Store a slug on the model. The update hook calls it.
    fn set_slug(&mut self, slug: String);

    /// A query on the model's table, normally `Post::query()`. Used to look up existing slugs and for
    /// [`find_by_slug`](Self::find_by_slug).
    fn slug_query() -> Builder<Self>;

    /// The columns the slug is built from, joined with a space.
    fn slug_sources() -> Vec<Source<Self>>;

    /// Columns that limit uniqueness, such as `tenant_id`. Default none: unique in the whole table.
    #[must_use]
    fn slug_scope() -> Vec<Scope<Self>> {
        Vec::new()
    }

    /// The soft-delete column (`deleted_at`), if the table has one. Laravel Rust has no soft-delete trait, so the
    /// crate needs to know the column to apply [`SlugSettings::include_trashed`]. Default none.
    #[must_use]
    fn slug_trashed_column() -> Option<Column<Self, Option<Timestamp>>> {
        None
    }

    /// The slug settings. Default: the `slug` config section.
    #[must_use]
    fn slug_settings() -> SlugSettings {
        SlugSettings::from_config()
    }

    /// Find the row with this slug, or `None`. Rows with a `deleted_at` value are skipped when
    /// [`slug_trashed_column`](Self::slug_trashed_column) is set.
    ///
    /// ```ignore
    /// let post = Post::find_by_slug("hello-world").await?;
    /// ```
    ///
    /// For route model binding, set `#[model(route_key = "slug")]` on the model.
    fn find_by_slug(slug: &str) -> impl Future<Output = ::laravel::Result<Option<Self>>> + Send {
        let query = by_slug::<Self>(slug);

        async move { query.first().await }
    }

    /// Like [`find_by_slug`](Self::find_by_slug), but a missing row is a `ModelNotFound` error, which answers `404`.
    fn find_by_slug_or_fail(slug: &str) -> impl Future<Output = ::laravel::Result<Self>> + Send {
        let query = by_slug::<Self>(slug);

        async move { query.first_or_fail().await }
    }
}

fn by_slug<M: HasSlug>(slug: &str) -> Builder<M> {
    let query = M::slug_query().filter(M::slug_column().eq(slug.to_owned()));

    match M::slug_trashed_column() {
        Some(trashed) => query.filter(trashed.is_null()),
        None => query,
    }
}

/// Finds similar slugs in a model's table, limited by the scope and the soft-delete setting.
struct TableLookup<M: HasSlug> {
    conditions: Vec<Condition>,
    model: PhantomData<fn() -> M>,
}

impl<M: HasSlug> SlugLookup for TableLookup<M> {
    type Error = ::laravel::Error;

    async fn similar(&self, base: &str, separator: &str) -> Result<Vec<String>, Self::Error> {
        let column = M::slug_column();
        let mut query =
            M::slug_query().filter(column.eq(base.to_owned()) | column.starts_with(format!("{base}{separator}")));

        for condition in &self.conditions {
            query = query.filter(condition.clone());
        }

        query.pluck(column).await
    }
}

fn lookup<M: HasSlug>(conditions: Vec<Condition>, settings: &SlugSettings) -> TableLookup<M> {
    let mut conditions = conditions;

    if !settings.include_trashed
        && let Some(trashed) = M::slug_trashed_column()
    {
        conditions.push(trashed.is_null());
    }

    TableLookup {
        conditions,
        model: PhantomData,
    }
}

async fn resolve<M: HasSlug>(
    base: String,
    conditions: Vec<Condition>,
    settings: &SlugSettings,
) -> ::laravel::Result<Option<String>> {
    if base.is_empty() {
        return Ok(None);
    }

    if !settings.unique {
        return Ok(Some(base));
    }

    let slugifier = Slugifier::new(settings.options.clone());
    let lookup = lookup::<M>(conditions, settings);

    Ok(Some(slugifier.make_unique(&base, &lookup).await?))
}

/// The create hook: build the slug from the draft's source columns and store it in the slug column.
///
/// Call it from [`Hooks::creating`](::laravel::model::Hooks::creating). A slug the caller already set is kept as it
/// is. When the sources are empty, no slug is set (the column then needs a database default or the insert fails, like
/// the PHP package).
///
/// # Errors
///
/// An error from the uniqueness query stops the create.
pub async fn creating<M: HasSlug>(draft: &mut Draft<M>) -> ::laravel::Result<()> {
    if draft.get(M::slug_column()).is_some_and(|slug| !slug.is_empty()) {
        return Ok(());
    }

    let settings = M::slug_settings();
    let texts: Vec<String> = M::slug_sources()
        .iter()
        .filter_map(|source| source.read_draft(draft))
        .collect();
    let base = Slugifier::new(settings.options.clone()).slugify_parts(&texts);
    let conditions = M::slug_scope()
        .iter()
        .filter_map(|scope| scope.read_draft(draft))
        .collect();

    if let Some(slug) = resolve::<M>(base, conditions, &settings).await? {
        draft.set(M::slug_column(), slug);
    }

    Ok(())
}

/// The update hook: regenerate the slug when it is empty, or when [`SlugSettings::on_update`] is on and a source
/// column changed.
///
/// Call it from [`Hooks::updating`](::laravel::model::Hooks::updating). A slug the caller sets explicitly in the same
/// update is kept. To regenerate on demand, update the slug to an empty string together with the other changes. The
/// row itself is ignored when checking uniqueness, so an unchanged title never turns `post` into `post-2`.
///
/// # Errors
///
/// An error from the uniqueness query stops the update.
pub async fn updating<M: HasSlug>(model: &mut M, changes: &Changes<M>) -> ::laravel::Result<()> {
    let column = M::slug_column();
    let current = changes.new(column);

    if changes.has(column) && !current.is_empty() {
        return Ok(());
    }

    let settings = M::slug_settings();
    let sources = M::slug_sources();
    let follows_sources = settings.on_update && sources.iter().any(|source| source.changed(changes));

    if !current.is_empty() && !follows_sources {
        return Ok(());
    }

    let texts: Vec<String> = sources
        .iter()
        .filter_map(|source| source.read_changes(changes))
        .collect();
    let base = Slugifier::new(settings.options.clone()).slugify_parts(&texts);
    let mut conditions: Vec<Condition> = M::slug_scope()
        .iter()
        .filter_map(|scope| scope.read_changes(changes))
        .collect();

    conditions.push(M::META.key.ne(changes.new(M::META.key).clone()));

    if let Some(slug) = resolve::<M>(base, conditions, &settings).await? {
        model.set_slug(slug);
    }

    Ok(())
}

/// Generate the slug a model would get for `text`, without writing anything.
///
/// This is the explicit API for places the hooks do not reach: a "preview the slug" endpoint, query writes such as
/// `insert`, imports, or a slug built from a related model's field.
///
/// ```ignore
/// let slug = laravel_slug::generate_for::<Post>("Hello World").scoped(Post::tenant_id.eq(7)).await?;
/// update!(post { slug }).await?;
/// ```
#[must_use]
pub fn generate_for<M: HasSlug>(text: impl Into<String>) -> GenerateFor<M> {
    GenerateFor {
        text: text.into(),
        conditions: Vec::new(),
        ignore: None,
        settings: None,
    }
}

/// The builder returned by [`generate_for`]. Await it to get the slug.
pub struct GenerateFor<M: HasSlug> {
    text: String,
    conditions: Vec<Condition>,
    ignore: Option<M::Key>,
    settings: Option<SlugSettings>,
}

impl<M: HasSlug> GenerateFor<M> {
    /// Limit uniqueness with a condition, for example `Post::tenant_id.eq(7)`. Can be called several times.
    #[must_use]
    pub fn scoped(mut self, condition: Condition) -> Self {
        self.conditions.push(condition);
        self
    }

    /// Ignore the row with this key, so a row keeps its own slug.
    #[must_use]
    pub fn ignoring(mut self, key: M::Key) -> Self {
        self.ignore = Some(key);
        self
    }

    /// Use these settings instead of [`HasSlug::slug_settings`].
    #[must_use]
    pub fn with_settings(mut self, settings: SlugSettings) -> Self {
        self.settings = Some(settings);
        self
    }
}

impl<M: HasSlug> IntoFuture for GenerateFor<M> {
    type Output = ::laravel::Result<String>;
    type IntoFuture = Pin<Box<dyn Future<Output = Self::Output> + Send>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move {
            let settings = self.settings.unwrap_or_else(M::slug_settings);
            let base = Slugifier::new(settings.options.clone()).slugify(&self.text);
            let mut conditions = self.conditions;

            if let Some(key) = self.ignore {
                conditions.push(M::META.key.ne(key));
            }

            resolve::<M>(base, conditions, &settings)
                .await?
                .ok_or_else(|| Error::EmptySlug.into())
        })
    }
}
