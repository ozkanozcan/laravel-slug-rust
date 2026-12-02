use std::fmt;
use std::sync::Arc;

use ::laravel::db::{Condition, Decode, IntoExpr};
use ::laravel::model::{Changes, Column, Draft};

/// A column value that can feed a slug.
///
/// Strings are used as they are, numbers and booleans become their text (`true` is `1`, like the PHP package) and
/// `None` or an empty string contribute nothing.
pub trait SourceText {
    /// The text this value contributes, if any.
    fn source_text(&self) -> Option<String>;
}

impl SourceText for String {
    fn source_text(&self) -> Option<String> {
        Some(self.clone())
    }
}

impl SourceText for bool {
    fn source_text(&self) -> Option<String> {
        Some(if *self { "1" } else { "0" }.to_owned())
    }
}

impl<T: SourceText> SourceText for Option<T> {
    fn source_text(&self) -> Option<String> {
        self.as_ref().and_then(SourceText::source_text)
    }
}

macro_rules! numbers {
    ($($number:ty),*) => { $(
        impl SourceText for $number {
            fn source_text(&self) -> Option<String> {
                Some(self.to_string())
            }
        }
    )* };
}

numbers!(i8, i16, i32, i64, u8, u16, u32, u64, usize, f32, f64);

type DraftText<M> = Arc<dyn Fn(&Draft<M>) -> Option<String> + Send + Sync>;
type ChangesText<M> = Arc<dyn Fn(&Changes<M>) -> Option<String> + Send + Sync>;
type ChangesFlag<M> = Arc<dyn Fn(&Changes<M>) -> bool + Send + Sync>;

/// Where a slug is built from: one column of the model.
///
/// A model lists one source per column in [`HasSlug::slug_sources`](crate::HasSlug::slug_sources). Several sources
/// are joined with a space, so `[first_name, last_name]` slugs as `jane-doe`.
///
/// Related models are not loaded by the hooks. To build a slug from a related model's field, call
/// [`generate_for`](crate::generate_for) yourself with the combined text.
pub struct Source<M> {
    draft: DraftText<M>,
    changes: ChangesText<M>,
    changed: ChangesFlag<M>,
}

impl<M> Clone for Source<M> {
    fn clone(&self) -> Self {
        Self {
            draft: Arc::clone(&self.draft),
            changes: Arc::clone(&self.changes),
            changed: Arc::clone(&self.changed),
        }
    }
}

impl<M> fmt::Debug for Source<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Source").finish_non_exhaustive()
    }
}

impl<M: 'static> Source<M> {
    /// Use a typed model column, for example `Source::column(Post::title)`.
    #[must_use]
    pub fn column<T>(column: Column<M, T>) -> Self
    where
        T: SourceText + 'static,
    {
        Self {
            draft: Arc::new(move |draft| draft.get(column).and_then(SourceText::source_text)),
            changes: Arc::new(move |changes| changes.new(column).source_text()),
            changed: Arc::new(move |changes| changes.has(column)),
        }
    }

    /// A computed source. `draft` reads the text while a row is created, `changes` reads it from the model after an
    /// update, and `changed` says whether an update changed something it depends on.
    #[must_use]
    pub fn new(
        draft: impl Fn(&Draft<M>) -> Option<String> + Send + Sync + 'static,
        changes: impl Fn(&Changes<M>) -> Option<String> + Send + Sync + 'static,
        changed: impl Fn(&Changes<M>) -> bool + Send + Sync + 'static,
    ) -> Self {
        Self {
            draft: Arc::new(draft),
            changes: Arc::new(changes),
            changed: Arc::new(changed),
        }
    }

    pub(crate) fn read_draft(&self, draft: &Draft<M>) -> Option<String> {
        (self.draft)(draft)
    }

    pub(crate) fn read_changes(&self, changes: &Changes<M>) -> Option<String> {
        (self.changes)(changes)
    }

    pub(crate) fn changed(&self, changes: &Changes<M>) -> bool {
        (self.changed)(changes)
    }
}

type DraftScope<M> = Arc<dyn Fn(&Draft<M>) -> Option<Condition> + Send + Sync>;
type ChangesScope<M> = Arc<dyn Fn(&Changes<M>) -> Option<Condition> + Send + Sync>;

/// Limits uniqueness to rows that share a column value, for example the same `tenant_id`.
///
/// Two tenants can then both have a post called `hello`, while the second post of one tenant becomes `hello-2`.
pub struct Scope<M> {
    draft: DraftScope<M>,
    changes: ChangesScope<M>,
}

impl<M> Clone for Scope<M> {
    fn clone(&self) -> Self {
        Self {
            draft: Arc::clone(&self.draft),
            changes: Arc::clone(&self.changes),
        }
    }
}

impl<M> fmt::Debug for Scope<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Scope").finish_non_exhaustive()
    }
}

impl<M: 'static> Scope<M> {
    /// Unique among rows with the same value in this column.
    ///
    /// A create that does not set the column (a `#[default]` column left out) adds no constraint, which makes
    /// uniqueness wider, never narrower.
    #[must_use]
    pub fn column<T>(column: Column<M, T>) -> Self
    where
        T: IntoExpr + Decode + Clone + Send + Sync + 'static,
    {
        Self {
            draft: Arc::new(move |draft| draft.get(column).map(|value| column.eq(value.clone()))),
            changes: Arc::new(move |changes| Some(column.eq(changes.new(column).clone()))),
        }
    }

    /// Like [`column`](Self::column) for a nullable column: rows with no value share the scope `NULL`.
    #[must_use]
    pub fn nullable<T>(column: Column<M, Option<T>>) -> Self
    where
        T: IntoExpr + Decode + Clone + Send + Sync + 'static,
    {
        fn condition<M, T>(column: Column<M, Option<T>>, value: Option<&T>) -> Condition
        where
            T: IntoExpr + Decode + Clone + Send + Sync + 'static,
        {
            match value {
                Some(value) => column.eq(value.clone()),
                None => column.is_null(),
            }
        }

        Self {
            draft: Arc::new(move |draft| Some(condition(column, draft.get(column).and_then(Option::as_ref)))),
            changes: Arc::new(move |changes| Some(condition(column, changes.new(column).as_ref()))),
        }
    }

    /// Any condition built from the row being created or updated.
    #[must_use]
    pub fn new(
        draft: impl Fn(&Draft<M>) -> Option<Condition> + Send + Sync + 'static,
        changes: impl Fn(&Changes<M>) -> Option<Condition> + Send + Sync + 'static,
    ) -> Self {
        Self {
            draft: Arc::new(draft),
            changes: Arc::new(changes),
        }
    }

    pub(crate) fn read_draft(&self, draft: &Draft<M>) -> Option<Condition> {
        (self.draft)(draft)
    }

    pub(crate) fn read_changes(&self, changes: &Changes<M>) -> Option<Condition> {
        (self.changes)(changes)
    }
}
