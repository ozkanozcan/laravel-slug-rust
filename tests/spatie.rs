//! The Spatie-compatible API against the framework's in-memory SQLite: every option has a test.
#![cfg(feature = "laravel")]

use laravel::config::database::ConnectionConfig;
use laravel::db::{self, Builder};
use laravel::foundation::ApplicationBuilder;
use laravel::model::{Model, create, model, update};
use laravel::testing::prelude::*;
use laravel_slug::spatie::{Binding, Field, HasSlug, SlugOptions};
use laravel_slug::{Error, Locale};

/// Implements `HasSlug` and the hooks for a model with a `slug` field; `$options` builds the options.
macro_rules! slug_model {
    ($model:ident, $options:expr) => {
        laravel_slug::slug_hooks!($model);

        impl HasSlug for $model {
            fn slug_options() -> SlugOptions<Self> {
                $options
            }

            fn set_slug(&mut self, slug: String) {
                self.slug = slug;
            }

            fn slug_query() -> Builder<Self> {
                $model::query()
            }
        }
    };
}

#[model(hooks)]
pub struct Basic {
    pub id: i64,
    pub title: String,
    #[default]
    pub slug: String,
}
slug_model!(
    Basic,
    SlugOptions::create()
        .generate_slugs_from(Basic::title)
        .save_slugs_to(Basic::slug)
);

#[model(hooks)]
pub struct Person {
    pub id: i64,
    pub first_name: String,
    pub last_name: Option<String>,
    #[default]
    pub slug: String,
}
slug_model!(
    Person,
    SlugOptions::create()
        .generate_slugs_from((Person::first_name, Person::last_name))
        .save_slugs_to(Person::slug)
        .using_separator("_")
        .using_language(Locale::Turkish)
);

#[model(hooks)]
pub struct Code {
    pub id: i64,
    pub title: String,
    pub year: i64,
    #[default]
    pub slug: String,
}
slug_model!(
    Code,
    SlugOptions::create()
        .generate_slugs_from_closure(|input| {
            let title = input.text(Code::title).unwrap_or_default();
            let year = input.text(Code::year).unwrap_or_default();

            format!("{title} {year}")
        })
        .save_slugs_to(Code::slug)
);

#[model(hooks)]
pub struct Fielded {
    pub id: i64,
    pub title: String,
    #[default]
    pub slug: String,
}
slug_model!(
    Fielded,
    SlugOptions::create()
        .generate_slugs_from(vec![
            Field::new(|_| Some("Fixed".to_owned())),
            Field::column(Fielded::title)
        ])
        .save_slugs_to(Fielded::slug)
);

#[model(hooks)]
pub struct Dup {
    pub id: i64,
    pub title: String,
    #[default]
    pub slug: String,
}
slug_model!(
    Dup,
    SlugOptions::create()
        .generate_slugs_from(Dup::title)
        .save_slugs_to(Dup::slug)
        .allow_duplicate_slugs()
);

#[model(hooks)]
pub struct Short {
    pub id: i64,
    pub title: String,
    #[default]
    pub slug: String,
}
slug_model!(
    Short,
    SlugOptions::create()
        .generate_slugs_from(Short::title)
        .save_slugs_to(Short::slug)
        .slugs_should_be_no_longer_than(12)
);

#[model(hooks)]
pub struct NoCreate {
    pub id: i64,
    pub title: String,
    #[default]
    pub slug: String,
}
slug_model!(
    NoCreate,
    SlugOptions::create()
        .generate_slugs_from(NoCreate::title)
        .save_slugs_to(NoCreate::slug)
        .do_not_generate_slugs_on_create()
);

#[model(hooks)]
pub struct NoUpdate {
    pub id: i64,
    pub title: String,
    #[default]
    pub slug: String,
}
slug_model!(
    NoUpdate,
    SlugOptions::create()
        .generate_slugs_from(NoUpdate::title)
        .save_slugs_to(NoUpdate::slug)
        .do_not_generate_slugs_on_update()
);

#[model(hooks)]
pub struct Keep {
    pub id: i64,
    pub title: String,
    #[default]
    pub slug: String,
}
slug_model!(
    Keep,
    SlugOptions::create()
        .generate_slugs_from(Keep::title)
        .save_slugs_to(Keep::slug)
        .prevent_overwrite()
);

#[model(hooks)]
pub struct Start {
    pub id: i64,
    pub title: String,
    #[default]
    pub slug: String,
}
slug_model!(
    Start,
    SlugOptions::create()
        .generate_slugs_from(Start::title)
        .save_slugs_to(Start::slug)
        .start_slug_suffix_from(5)
);

#[model(hooks)]
pub struct Zero {
    pub id: i64,
    pub title: String,
    #[default]
    pub slug: String,
}
slug_model!(
    Zero,
    SlugOptions::create()
        .generate_slugs_from(Zero::title)
        .save_slugs_to(Zero::slug)
        .start_slug_suffix_from(0)
);

#[model(hooks)]
pub struct Scoped {
    pub id: i64,
    pub tenant_id: i64,
    pub title: String,
    #[default]
    pub slug: String,
}
slug_model!(
    Scoped,
    SlugOptions::create()
        .generate_slugs_from(Scoped::title)
        .save_slugs_to(Scoped::slug)
        .extra_scope(|query, input| match input.get(Scoped::tenant_id) {
            Some(tenant) => query.filter(Scoped::tenant_id.eq(*tenant)),
            None => query,
        })
);

#[model(hooks)]
pub struct Skipping {
    pub id: i64,
    pub title: String,
    #[default]
    pub slug: String,
}
slug_model!(
    Skipping,
    SlugOptions::create()
        .generate_slugs_from(Skipping::title)
        .save_slugs_to(Skipping::slug)
        .skip_generate_when(|input| input
            .text(Skipping::title)
            .is_some_and(|title| title.starts_with("draft")))
);

#[model(hooks)]
pub struct Suffixed {
    pub id: i64,
    pub title: String,
    #[default]
    pub slug: String,
}
slug_model!(
    Suffixed,
    SlugOptions::create()
        .generate_slugs_from(Suffixed::title)
        .save_slugs_to(Suffixed::slug)
        .using_suffix_generator(|_, iteration| format!("v{}", iteration + 1))
);

#[model(hooks)]
pub struct Stuck {
    pub id: i64,
    pub title: String,
    #[default]
    pub slug: String,
}
slug_model!(
    Stuck,
    SlugOptions::create()
        .generate_slugs_from(Stuck::title)
        .save_slugs_to(Stuck::slug)
        .using_suffix_generator(|_, _| "same".to_owned())
);

#[model(hooks)]
pub struct First {
    pub id: i64,
    pub title: String,
    #[default]
    pub slug: String,
}
slug_model!(
    First,
    SlugOptions::create()
        .generate_slugs_from(First::title)
        .save_slugs_to(First::slug)
        .use_suffix_on_first_occurrence()
);

#[model(hooks)]
pub struct FirstSuffixed {
    pub id: i64,
    pub title: String,
    #[default]
    pub slug: String,
}
slug_model!(
    FirstSuffixed,
    SlugOptions::create()
        .generate_slugs_from(FirstSuffixed::title)
        .save_slugs_to(FirstSuffixed::slug)
        .use_suffix_on_first_occurrence()
        .using_suffix_generator(|_, iteration| format!("n{iteration}"))
);

#[model(hooks)]
pub struct Healing {
    pub id: i64,
    pub title: String,
    #[default]
    pub slug: String,
}
slug_model!(
    Healing,
    SlugOptions::create()
        .generate_slugs_from(Healing::title)
        .save_slugs_to(Healing::slug)
        .self_healing("-")
);

#[model(hooks)]
pub struct Lang {
    pub id: i64,
    pub title: String,
    #[default]
    pub slug: String,
}
slug_model!(
    Lang,
    SlugOptions::create()
        .generate_slugs_from(Lang::title)
        .save_slugs_to(Lang::slug)
        .using_language_code("de")
);

#[model(hooks)]
pub struct NoColumn {
    pub id: i64,
    pub title: String,
    #[default]
    pub slug: String,
}
slug_model!(NoColumn, SlugOptions::create().generate_slugs_from(NoColumn::title));

#[model(hooks)]
pub struct NoSource {
    pub id: i64,
    pub title: String,
    #[default]
    pub slug: String,
}
slug_model!(NoSource, SlugOptions::create().save_slugs_to(NoSource::slug));

#[model(hooks)]
pub struct ZeroLength {
    pub id: i64,
    pub title: String,
    #[default]
    pub slug: String,
}
slug_model!(
    ZeroLength,
    SlugOptions::create()
        .generate_slugs_from(ZeroLength::title)
        .save_slugs_to(ZeroLength::slug)
        .slugs_should_be_no_longer_than(0)
);

fn state<M>(binding: &Binding<M>) -> &'static str {
    match binding {
        Binding::Found(_) => "found",
        Binding::Stale(_) => "stale",
        Binding::NotFound => "missing",
    }
}

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_config(|config, _| {
            let mut connection = ConnectionConfig::new("sqlite::memory:");
            connection.max_connections = 1;
            config.database.default = "app".into();
            config.database.add_connection("app", connection);
        })
}

/// A table with `id`, `title` and `slug`, plus the columns `extra` adds.
async fn table<M: Model>(extra: impl FnOnce(&mut db::schema::Blueprint)) -> laravel::Result<()> {
    db::default_connection()?
        .schema()
        .create(M::META.table, |table| {
            table.id();
            table.string("title").nullable();
            table.string("slug").default("");
            extra(table);
        })
        .await
}

#[tokio::test]
async fn a_slug_is_generated_on_create_and_made_unique() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<Basic>(|_| {}).await?;

            let first = create!(Basic { title: "Hello, World!" }).await?;
            let second = create!(Basic { title: "Hello World" }).await?;
            let third = create!(Basic { title: "hello world" }).await?;

            assert_eq!(first.slug, "hello-world");
            assert_eq!(second.slug, "hello-world-1");
            assert_eq!(third.slug, "hello-world-2");
            assert_eq!(Basic::find_or_fail(third.id).await?.slug, "hello-world-2");

            Ok(())
        })
        .await
}

#[tokio::test]
async fn a_custom_slug_on_create_is_kept_as_the_base_and_made_unique() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<Basic>(|_| {}).await?;

            let first = create!(Basic {
                title: "Whatever",
                slug: "my-own"
            })
            .await?;
            let second = create!(Basic {
                title: "Other",
                slug: "my-own"
            })
            .await?;

            assert_eq!(first.slug, "my-own");
            assert_eq!(second.slug, "my-own-1");

            Ok(())
        })
        .await
}

#[tokio::test]
async fn the_slug_follows_the_source_on_update_and_ignores_the_row_itself() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<Basic>(|_| {}).await?;

            let mut post = create!(Basic { title: "First Title" }).await?;

            update!(post { title: "Second Title" }).await?;
            assert_eq!(post.slug, "second-title");
            assert_eq!(Basic::find_or_fail(post.id).await?.slug, "second-title");

            // Saving the same title again must not turn the row's own slug into `-1`.
            update!(post { title: "Second Title!" }).await?;
            assert_eq!(post.slug, "second-title");

            Ok(())
        })
        .await
}

#[tokio::test]
async fn a_slug_set_in_an_update_is_kept_as_the_base() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<Basic>(|_| {}).await?;

            create!(Basic { title: "Taken" }).await?;
            let mut post = create!(Basic { title: "Mine" }).await?;

            update!(post { slug: "chosen" }).await?;
            assert_eq!(post.slug, "chosen");

            update!(post { slug: "taken" }).await?;
            assert_eq!(post.slug, "taken-1");

            Ok(())
        })
        .await
}

#[tokio::test]
async fn several_columns_use_the_separator_and_language() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<Person>(|table| {
                table.string("first_name");
                table.string("last_name").nullable();
            })
            .await?;

            let person = create!(Person {
                first_name: "Çağrı",
                last_name: Some("Şahin Öztürk".to_owned())
            })
            .await?;
            let alone = create!(Person {
                first_name: "Işık",
                last_name: None
            })
            .await?;
            let twin = create!(Person {
                first_name: "Işık",
                last_name: None
            })
            .await?;

            assert_eq!(person.slug, "cagri_sahin_ozturk");
            assert_eq!(alone.slug, "isik");
            assert_eq!(twin.slug, "isik_1");

            Ok(())
        })
        .await
}

#[tokio::test]
async fn a_closure_builds_the_source() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<Code>(|table| {
                table.big_integer("year");
            })
            .await?;

            let code = create!(Code {
                title: "Annual Report",
                year: 2026
            })
            .await?;

            assert_eq!(code.slug, "annual-report-2026");

            Ok(())
        })
        .await
}

#[tokio::test]
async fn fields_can_be_built_by_hand() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<Fielded>(|_| {}).await?;

            assert_eq!(create!(Fielded { title: "Part Two" }).await?.slug, "fixed-part-two");

            Ok(())
        })
        .await
}

#[tokio::test]
async fn duplicate_slugs_can_be_allowed() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<Dup>(|_| {}).await?;

            assert_eq!(create!(Dup { title: "Same" }).await?.slug, "same");
            assert_eq!(create!(Dup { title: "Same" }).await?.slug, "same");

            Ok(())
        })
        .await
}

#[tokio::test]
async fn the_source_is_cut_to_the_maximum_length_before_slugifying() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<Short>(|_| {}).await?;

            let first = create!(Short {
                title: "My Source String Is Long"
            })
            .await?;
            let second = create!(Short {
                title: "My Source String Is Long"
            })
            .await?;

            assert_eq!(first.slug, "my-source-st");
            // The suffix is not counted in the limit.
            assert_eq!(second.slug, "my-source-st-1");

            Ok(())
        })
        .await
}

#[tokio::test]
async fn generating_on_create_can_be_switched_off() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<NoCreate>(|_| {}).await?;

            let mut row = create!(NoCreate { title: "Not Now" }).await?;
            assert_eq!(row.slug, "");

            // Updates still generate.
            update!(row { title: "Now" }).await?;
            assert_eq!(row.slug, "now");

            Ok(())
        })
        .await
}

#[tokio::test]
async fn generating_on_update_can_be_switched_off() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<NoUpdate>(|_| {}).await?;

            let mut row = create!(NoUpdate { title: "Original" }).await?;
            update!(row { title: "Changed" }).await?;

            assert_eq!(row.slug, "original");
            assert_eq!(NoUpdate::find_or_fail(row.id).await?.slug, "original");

            Ok(())
        })
        .await
}

#[tokio::test]
async fn prevent_overwrite_keeps_a_slug_that_is_set() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<Keep>(|_| {}).await?;

            let generated = create!(Keep { title: "Generated" }).await?;
            let own = create!(Keep {
                title: "Ignored",
                slug: "Hand Written"
            })
            .await?;
            let mut row = generated;

            update!(row { title: "Changed" }).await?;

            assert_eq!(row.slug, "generated");
            // Not even slugified: the slug was set, so the generator stays out.
            assert_eq!(own.slug, "Hand Written");

            Ok(())
        })
        .await
}

#[tokio::test]
async fn the_suffix_can_start_from_any_number() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<Start>(|_| {}).await?;
            table::<Zero>(|_| {}).await?;

            create!(Start { title: "Post" }).await?;
            assert_eq!(create!(Start { title: "Post" }).await?.slug, "post-5");
            assert_eq!(create!(Start { title: "Post" }).await?.slug, "post-6");

            // Values below one become one.
            create!(Zero { title: "Post" }).await?;
            assert_eq!(create!(Zero { title: "Post" }).await?.slug, "post-1");

            Ok(())
        })
        .await
}

#[tokio::test]
async fn gaps_in_the_suffixes_are_filled() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<Basic>(|_| {}).await?;

            create!(Basic { title: "Gap" }).await?;
            let one = create!(Basic { title: "Gap" }).await?;
            create!(Basic { title: "Gap" }).await?;
            Basic::query().filter(Basic::id.eq(one.id)).delete().await?;

            assert_eq!(create!(Basic { title: "Gap" }).await?.slug, "gap-1");

            Ok(())
        })
        .await
}

#[tokio::test]
async fn an_extra_scope_limits_uniqueness() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<Scoped>(|table| {
                table.big_integer("tenant_id");
            })
            .await?;

            let first = create!(Scoped {
                tenant_id: 1,
                title: "Welcome"
            })
            .await?;
            let other = create!(Scoped {
                tenant_id: 2,
                title: "Welcome"
            })
            .await?;
            let again = create!(Scoped {
                tenant_id: 1,
                title: "Welcome"
            })
            .await?;

            assert_eq!(first.slug, "welcome");
            assert_eq!(other.slug, "welcome");
            assert_eq!(again.slug, "welcome-1");

            Ok(())
        })
        .await
}

#[tokio::test]
async fn generation_can_be_skipped_by_a_closure() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<Skipping>(|_| {}).await?;

            let mut draft = create!(Skipping { title: "draft one" }).await?;
            let live = create!(Skipping { title: "Live One" }).await?;

            assert_eq!(draft.slug, "");
            assert_eq!(live.slug, "live-one");

            // The same closure applies to updates.
            update!(draft { title: "draft two" }).await?;
            assert_eq!(draft.slug, "");
            update!(draft { title: "Published" }).await?;
            assert_eq!(draft.slug, "published");

            Ok(())
        })
        .await
}

#[tokio::test]
async fn a_suffix_generator_builds_the_suffix() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<Suffixed>(|_| {}).await?;

            let slugs = [
                create!(Suffixed { title: "Item" }).await?.slug,
                create!(Suffixed { title: "Item" }).await?.slug,
                create!(Suffixed { title: "Item" }).await?.slug,
            ];

            assert_eq!(slugs, ["item", "item-v1", "item-v2"]);

            Ok(())
        })
        .await
}

#[tokio::test]
async fn a_suffix_generator_that_never_finds_a_free_slug_fails() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<Stuck>(|_| {}).await?;

            create!(Stuck { title: "Item" }).await?;
            create!(Stuck { title: "Item" }).await?;
            let error = create!(Stuck { title: "Item" }).await.unwrap_err();

            assert!(error.to_string().contains("already taken"), "{error}");

            Ok(())
        })
        .await
}

#[tokio::test]
async fn the_suffix_can_be_used_on_the_first_occurrence() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<First>(|_| {}).await?;
            table::<FirstSuffixed>(|_| {}).await?;

            assert_eq!(create!(First { title: "Post" }).await?.slug, "post-1");
            assert_eq!(create!(First { title: "Post" }).await?.slug, "post-2");

            // Together with a suffix generator the first attempt is the forced one.
            assert_eq!(create!(FirstSuffixed { title: "Post" }).await?.slug, "post-n0");
            assert_eq!(create!(FirstSuffixed { title: "Post" }).await?.slug, "post-n1");

            Ok(())
        })
        .await
}

#[tokio::test]
async fn the_language_picks_the_transliteration_rules() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<Lang>(|_| {}).await?;

            assert_eq!(create!(Lang { title: "Über Größe" }).await?.slug, "ueber-groesse");

            Ok(())
        })
        .await
}

#[tokio::test]
async fn an_empty_source_sets_no_slug() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<Basic>(|_| {}).await?;

            assert_eq!(create!(Basic { title: "!!!" }).await?.slug, "");

            Ok(())
        })
        .await
}

#[tokio::test]
async fn find_by_slug_finds_a_row() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<Basic>(|_| {}).await?;

            let post = create!(Basic { title: "Find Me" }).await?;
            create!(Basic { title: "Other" }).await?;

            assert_eq!(
                Basic::find_by_slug("find-me").await?.map(|found| found.id),
                Some(post.id)
            );
            assert!(Basic::find_by_slug("nope").await?.is_none());
            assert_eq!(Basic::find_by_slug_or_fail("find-me").await?.id, post.id);
            assert!(Basic::find_by_slug_or_fail("nope").await.is_err());

            let narrowed = Basic::find_by_slug_with("find-me", |query| query.filter(Basic::title.eq("Other"))).await?;
            assert!(narrowed.is_none());
            let kept = Basic::find_by_slug_with("find-me", |query| query.filter(Basic::title.eq("Find Me"))).await?;
            assert!(kept.is_some());

            Ok(())
        })
        .await
}

#[tokio::test]
async fn the_route_key_is_the_slug_and_resolves_back() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<Basic>(|_| {}).await?;

            let post = create!(Basic { title: "Route Key" }).await?;

            assert_eq!(post.slug_route_key(), "route-key");
            assert_eq!(state(&Basic::resolve_slug_route_binding("route-key").await?), "found");
            assert_eq!(state(&Basic::resolve_slug_route_binding("missing").await?), "missing");

            Ok(())
        })
        .await
}

#[tokio::test]
async fn self_healing_urls_resolve_by_key_and_flag_stale_slugs() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<Healing>(|_| {}).await?;

            let mut post = create!(Healing { title: "Old Title" }).await?;
            let old_key = post.slug_route_key();

            assert_eq!(old_key, format!("old-title-{}", post.id));
            assert_eq!(state(&Healing::resolve_slug_route_binding(&old_key).await?), "found");

            update!(post { title: "New Title" }).await?;
            let new_key = post.slug_route_key();

            assert_eq!(new_key, format!("new-title-{}", post.id));
            assert_eq!(state(&Healing::resolve_slug_route_binding(&new_key).await?), "found");

            let stale = Healing::resolve_slug_route_binding(&old_key).await?;
            assert!(matches!(&stale, Binding::Stale(model) if model.slug_route_key() == new_key));
            assert_eq!(stale.into_model().map(|model| model.id), Some(post.id));

            assert_eq!(
                state(&Healing::resolve_slug_route_binding("no-key-here").await?),
                "missing"
            );
            assert_eq!(
                state(&Healing::resolve_slug_route_binding("slug-999").await?),
                "missing"
            );
            assert_eq!(
                state(&Healing::resolve_slug_route_binding(&post.id.to_string()).await?),
                "missing"
            );

            Ok(())
        })
        .await
}

#[tokio::test]
async fn generate_slug_fills_the_model_without_saving() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<Keep>(|_| {}).await?;

            let mut row = create!(Keep { title: "Kept" }).await?;
            row.title = "Changed".to_owned();

            // `prevent_overwrite` does not apply to an explicit call.
            row.generate_slug().await?;
            assert_eq!(row.slug, "changed");
            assert_eq!(Keep::find_or_fail(row.id).await?.slug, "kept");

            Ok(())
        })
        .await
}

#[tokio::test]
async fn incomplete_options_are_an_error() -> laravel::Result<()> {
    configure()
        .create()
        .scope(async || {
            table::<NoColumn>(|_| {}).await?;
            table::<NoSource>(|_| {}).await?;
            table::<ZeroLength>(|_| {}).await?;

            let no_column = create!(NoColumn { title: "x" }).await.unwrap_err();
            let no_source = create!(NoSource { title: "x" }).await.unwrap_err();
            let zero = create!(ZeroLength { title: "x" }).await.unwrap_err();

            assert!(no_column.to_string().contains("save_slugs_to"), "{no_column}");
            assert!(no_source.to_string().contains("generate_slugs_from"), "{no_source}");
            assert!(zero.to_string().contains("slugs_should_be_no_longer_than"), "{zero}");
            assert!(NoColumn::find_by_slug("x").await.is_err());

            Ok(())
        })
        .await
}

#[test]
fn options_validate_without_a_database() {
    assert!(matches!(
        SlugOptions::<Basic>::create().validate(),
        Err(Error::InvalidOption(_))
    ));
    assert!(Basic::slug_options().validate().is_ok());
    assert_eq!(Basic::slug_options().separator(), "-");
    assert_eq!(Basic::slug_options().maximum_length(), 250);
    assert_eq!(Short::slug_options().maximum_length(), 12);
    assert!(
        SlugOptions::<Basic>::create()
            .generate_slugs_from(Vec::new())
            .save_slugs_to(Basic::slug)
            .validate()
            .is_err()
    );
    assert!(format!("{:?}", Basic::slug_options()).contains("SlugOptions"));
}
