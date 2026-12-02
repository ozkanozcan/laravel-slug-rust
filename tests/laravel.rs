//! The Laravel Rust integration against the framework's in-memory SQLite: hooks, scopes, soft deletes, the config
//! section and the explicit `generate_for` API.
#![cfg(feature = "laravel")]

use laravel::config::database::ConnectionConfig;
use laravel::db::{self, Builder};
use laravel::foundation::ApplicationBuilder;
use laravel::model::{Changes, Column, Draft, Hooks, create, model, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel_slug::{HasSlug, Locale, Scope, SlugConfig, SlugServiceProvider, SlugSettings, Source};

/// Scoped by tenant, with a soft-delete column. Settings come from the `slug` config section.
#[model(hooks)]
pub struct Post {
    pub id: i64,
    pub tenant_id: i64,
    pub title: String,
    #[default]
    pub slug: String,
    pub deleted_at: Option<Timestamp>,
}

impl Hooks for Post {
    async fn creating(draft: &mut Draft<Self>) -> laravel::Result<()> {
        laravel_slug::creating(draft).await
    }

    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        laravel_slug::updating(self, changes).await
    }
}

impl HasSlug for Post {
    fn slug_column() -> Column<Self, String> {
        Post::slug
    }

    fn set_slug(&mut self, slug: String) {
        self.slug = slug;
    }

    fn slug_query() -> Builder<Self> {
        Post::query()
    }

    fn slug_sources() -> Vec<Source<Self>> {
        vec![Source::column(Post::title)]
    }

    fn slug_scope() -> Vec<Scope<Self>> {
        vec![Scope::column(Post::tenant_id)]
    }

    fn slug_trashed_column() -> Option<Column<Self, Option<Timestamp>>> {
        Some(Post::deleted_at)
    }
}

/// Two source columns, Turkish rules, a length limit, reserved words and regeneration on update.
#[model(hooks)]
pub struct Page {
    pub id: i64,
    pub title: String,
    pub subtitle: Option<String>,
    #[default]
    pub slug: String,
}

impl Hooks for Page {
    async fn creating(draft: &mut Draft<Self>) -> laravel::Result<()> {
        laravel_slug::creating(draft).await
    }

    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        laravel_slug::updating(self, changes).await
    }
}

impl HasSlug for Page {
    fn slug_column() -> Column<Self, String> {
        Page::slug
    }

    fn set_slug(&mut self, slug: String) {
        self.slug = slug;
    }

    fn slug_query() -> Builder<Self> {
        Page::query()
    }

    fn slug_sources() -> Vec<Source<Self>> {
        vec![Source::column(Page::title), Source::column(Page::subtitle)]
    }

    fn slug_settings() -> SlugSettings {
        SlugSettings::default()
            .locale(Locale::Turkish)
            .max_length(30)
            .reserved(["yeni"])
            .on_update(true)
    }
}

/// Not unique: the plain slug is used even when it exists.
#[model(hooks)]
pub struct Tag {
    pub id: i64,
    pub name: String,
    #[default]
    pub slug: String,
}

impl Hooks for Tag {
    async fn creating(draft: &mut Draft<Self>) -> laravel::Result<()> {
        laravel_slug::creating(draft).await
    }
}

impl HasSlug for Tag {
    fn slug_column() -> Column<Self, String> {
        Tag::slug
    }

    fn set_slug(&mut self, slug: String) {
        self.slug = slug;
    }

    fn slug_query() -> Builder<Self> {
        Tag::query()
    }

    fn slug_sources() -> Vec<Source<Self>> {
        vec![Source::column(Tag::name)]
    }

    fn slug_settings() -> SlugSettings {
        SlugSettings::default().unique(false)
    }
}

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(SlugServiceProvider);
        })
        .with_config(|config, _| {
            let mut connection = ConnectionConfig::new("sqlite::memory:");
            connection.max_connections = 1;
            config.database.default = "app".into();
            config.database.add_connection("app", connection);
        })
}

async fn create_tables() -> laravel::Result<()> {
    let connection = db::default_connection()?;

    connection
        .schema()
        .create("posts", |table| {
            table.id();
            table.big_integer("tenant_id");
            table.string("title");
            table.string("slug").default("");
            table.soft_deletes();
        })
        .await?;
    connection
        .schema()
        .create("pages", |table| {
            table.id();
            table.string("title");
            table.string("subtitle").nullable();
            table.string("slug").default("");
        })
        .await?;
    connection
        .schema()
        .create("tags", |table| {
            table.id();
            table.string("name");
            table.string("slug").default("");
        })
        .await?;

    Ok(())
}

#[tokio::test]
async fn a_slug_is_generated_when_a_model_is_created() -> laravel::Result<()> {
    let app = configure().create();

    app.scope(async || {
        create_tables().await?;

        let post = create!(Post {
            tenant_id: 1,
            title: "Hello, World!"
        })
        .await?;

        assert_eq!(post.slug, "hello-world");
        assert_eq!(Post::find_or_fail(post.id).await?.slug, "hello-world");

        Ok(())
    })
    .await
}

#[tokio::test]
async fn taken_slugs_get_a_suffix() -> laravel::Result<()> {
    let app = configure().create();

    app.scope(async || {
        create_tables().await?;

        let slugs = [
            create!(Post {
                tenant_id: 1,
                title: "Same Title"
            })
            .await?
            .slug,
            create!(Post {
                tenant_id: 1,
                title: "Same Title"
            })
            .await?
            .slug,
            create!(Post {
                tenant_id: 1,
                title: "same title"
            })
            .await?
            .slug,
        ];

        assert_eq!(slugs, ["same-title", "same-title-2", "same-title-3"]);

        Ok(())
    })
    .await
}

#[tokio::test]
async fn turkish_titles_are_transliterated() -> laravel::Result<()> {
    let app = configure().with_env("SLUG_LOCALE", "tr").create();

    app.scope(async || {
        create_tables().await?;

        let post = create!(Post {
            tenant_id: 1,
            title: "Çocuklar İçin Şeker, Öğüt ve Ğ"
        })
        .await?;

        assert_eq!(post.slug, "cocuklar-icin-seker-ogut-ve-g");

        Ok(())
    })
    .await
}

#[tokio::test]
async fn uniqueness_can_be_scoped_to_a_column() -> laravel::Result<()> {
    let app = configure().create();

    app.scope(async || {
        create_tables().await?;

        let first = create!(Post {
            tenant_id: 1,
            title: "Welcome"
        })
        .await?;
        let other_tenant = create!(Post {
            tenant_id: 2,
            title: "Welcome"
        })
        .await?;
        let second = create!(Post {
            tenant_id: 1,
            title: "Welcome"
        })
        .await?;

        assert_eq!(first.slug, "welcome");
        assert_eq!(other_tenant.slug, "welcome");
        assert_eq!(second.slug, "welcome-2");

        Ok(())
    })
    .await
}

#[tokio::test]
async fn soft_deleted_rows_do_not_count_by_default() -> laravel::Result<()> {
    let app = configure().create();

    app.scope(async || {
        create_tables().await?;

        let mut trashed = create!(Post {
            tenant_id: 1,
            title: "Old News"
        })
        .await?;
        update!(trashed {
            deleted_at: Some(Timestamp::now())
        })
        .await?;
        let fresh = create!(Post {
            tenant_id: 1,
            title: "Old News"
        })
        .await?;

        assert_eq!(fresh.slug, "old-news");

        Ok(())
    })
    .await
}

#[tokio::test]
async fn soft_deleted_rows_count_when_included() -> laravel::Result<()> {
    let app = configure().with_env("SLUG_INCLUDE_TRASHED", "true").create();

    app.scope(async || {
        create_tables().await?;

        let mut trashed = create!(Post {
            tenant_id: 1,
            title: "Old News"
        })
        .await?;
        update!(trashed {
            deleted_at: Some(Timestamp::now())
        })
        .await?;
        let fresh = create!(Post {
            tenant_id: 1,
            title: "Old News"
        })
        .await?;

        assert_eq!(fresh.slug, "old-news-2");

        Ok(())
    })
    .await
}

#[tokio::test]
async fn updating_other_columns_keeps_the_slug() -> laravel::Result<()> {
    let app = configure().create();

    app.scope(async || {
        create_tables().await?;

        let mut post = create!(Post {
            tenant_id: 1,
            title: "First Title"
        })
        .await?;
        update!(post {
            title: "A Different Title"
        })
        .await?;

        assert_eq!(post.slug, "first-title");
        assert_eq!(Post::find_or_fail(post.id).await?.slug, "first-title");

        Ok(())
    })
    .await
}

#[tokio::test]
async fn an_emptied_slug_is_regenerated_on_update() -> laravel::Result<()> {
    let app = configure().create();

    app.scope(async || {
        create_tables().await?;

        let mut post = create!(Post {
            tenant_id: 1,
            title: "First Title"
        })
        .await?;
        update!(post {
            title: "Second Title",
            slug: ""
        })
        .await?;

        assert_eq!(post.slug, "second-title");
        assert_eq!(Post::find_or_fail(post.id).await?.slug, "second-title");

        Ok(())
    })
    .await
}

#[tokio::test]
async fn a_slug_set_by_the_caller_is_kept() -> laravel::Result<()> {
    let app = configure().create();

    app.scope(async || {
        create_tables().await?;

        let mut post = create!(Post {
            tenant_id: 1,
            title: "Whatever",
            slug: "my-own-slug"
        })
        .await?;
        assert_eq!(post.slug, "my-own-slug");

        update!(post { slug: "another-one" }).await?;
        assert_eq!(Post::find_or_fail(post.id).await?.slug, "another-one");

        Ok(())
    })
    .await
}

#[tokio::test]
async fn on_update_follows_the_sources_and_ignores_the_row_itself() -> laravel::Result<()> {
    let app = configure().create();

    app.scope(async || {
        create_tables().await?;

        let mut page = create!(Page {
            title: "Çarşı Rehberi",
            subtitle: Some("Güncel".to_owned())
        })
        .await?;
        let other = create!(Page { title: "Yeni Sayfa" }).await?;

        assert_eq!(page.slug, "carsi-rehberi-guncel");
        assert_eq!(other.slug, "yeni-sayfa");

        update!(page {
            subtitle: Some("Şubat".to_owned())
        })
        .await?;
        assert_eq!(page.slug, "carsi-rehberi-subat");
        assert_eq!(Page::find_or_fail(page.id).await?.slug, "carsi-rehberi-subat");

        // The same text again must not turn the row's own slug into `-2`.
        update!(page {
            subtitle: Some("Şubat".to_owned()),
            title: "Çarşı  Rehberi"
        })
        .await?;
        assert_eq!(page.slug, "carsi-rehberi-subat");

        Ok(())
    })
    .await
}

#[tokio::test]
async fn settings_cover_max_length_and_reserved_words() -> laravel::Result<()> {
    let app = configure().create();

    app.scope(async || {
        create_tables().await?;

        let long = create!(Page {
            title: "Çok Uzun Bir Başlık Burada Biter"
        })
        .await?;
        let reserved = create!(Page { title: "Yeni" }).await?;

        assert_eq!(long.slug, "cok-uzun-bir-baslik-burada");
        assert_eq!(reserved.slug, "yeni-2");

        Ok(())
    })
    .await
}

#[tokio::test]
async fn a_model_can_opt_out_of_uniqueness() -> laravel::Result<()> {
    let app = configure().create();

    app.scope(async || {
        create_tables().await?;

        let first = create!(Tag { name: "Rust" }).await?;
        let second = create!(Tag { name: "Rust" }).await?;

        assert_eq!(first.slug, "rust");
        assert_eq!(second.slug, "rust");

        Ok(())
    })
    .await
}

#[tokio::test]
async fn empty_sources_set_no_slug() -> laravel::Result<()> {
    let app = configure().create();

    app.scope(async || {
        create_tables().await?;

        let post = create!(Post {
            tenant_id: 1,
            title: "!!!"
        })
        .await?;

        assert_eq!(post.slug, "");

        Ok(())
    })
    .await
}

#[tokio::test]
async fn find_by_slug_skips_trashed_rows() -> laravel::Result<()> {
    let app = configure().create();

    app.scope(async || {
        create_tables().await?;

        let mut post = create!(Post {
            tenant_id: 1,
            title: "Findable"
        })
        .await?;

        assert_eq!(
            Post::find_by_slug("findable").await?.map(|found| found.id),
            Some(post.id)
        );
        assert!(Post::find_by_slug("missing").await?.is_none());
        assert_eq!(Post::find_by_slug_or_fail("findable").await?.id, post.id);
        assert!(Post::find_by_slug_or_fail("missing").await.is_err());

        update!(post {
            deleted_at: Some(Timestamp::now())
        })
        .await?;

        assert!(Post::find_by_slug("findable").await?.is_none());

        Ok(())
    })
    .await
}

#[tokio::test]
async fn generate_for_previews_the_unique_slug() -> laravel::Result<()> {
    let app = configure().create();

    app.scope(async || {
        create_tables().await?;

        let post = create!(Post {
            tenant_id: 1,
            title: "Preview Me"
        })
        .await?;

        let taken = laravel_slug::generate_for::<Post>("Preview Me").await?;
        let other_scope = laravel_slug::generate_for::<Post>("Preview Me")
            .scoped(Post::tenant_id.eq(2))
            .await?;
        let own = laravel_slug::generate_for::<Post>("Preview Me")
            .ignoring(post.id)
            .await?;

        assert_eq!(taken, "preview-me-2");
        assert_eq!(other_scope, "preview-me");
        assert_eq!(own, "preview-me");
        assert!(laravel_slug::generate_for::<Post>("???").await.is_err());

        Ok(())
    })
    .await
}

#[tokio::test]
async fn the_config_section_has_defaults() {
    let app = configure().create();
    let config = app.config().section::<SlugConfig>().clone();

    assert_eq!(config.separator, "-");
    assert_eq!(config.max_length, None);
    assert!(config.max_length_keep_words);
    assert!(config.lowercase);
    assert!(config.transliterate);
    assert_eq!(config.locale, Locale::Default);
    assert!(config.reserved.is_empty());
    assert_eq!(config.first_suffix, 2);
    assert!(config.unique);
    assert!(!config.on_update);
    assert!(!config.include_trashed);
}

#[tokio::test]
async fn the_config_section_reads_the_environment() {
    let app = configure()
        .with_envs([
            ("SLUG_SEPARATOR", "_"),
            ("SLUG_MAX_LENGTH", "40"),
            ("SLUG_MAX_LENGTH_KEEP_WORDS", "false"),
            ("SLUG_LOWERCASE", "false"),
            ("SLUG_TRANSLITERATE", "false"),
            ("SLUG_LOCALE", "de"),
            ("SLUG_RESERVED", "create,edit"),
            ("SLUG_FIRST_SUFFIX", "1"),
            ("SLUG_UNIQUE", "false"),
            ("SLUG_ON_UPDATE", "true"),
            ("SLUG_INCLUDE_TRASHED", "true"),
        ])
        .create();
    let config = app.config().section::<SlugConfig>().clone();
    let settings = SlugSettings::from(&config);

    assert_eq!(config.separator, "_");
    assert_eq!(config.max_length, Some(40));
    assert_eq!(config.locale, Locale::German);
    assert_eq!(config.reserved, ["create", "edit"]);
    assert_eq!(settings.options.first_suffix, 1);
    assert!(!settings.options.max_length_keep_words);
    assert!(!settings.options.lowercase);
    assert!(!settings.options.transliterate);
    assert!(!settings.unique);
    assert!(settings.on_update);
    assert!(settings.include_trashed);
}

#[tokio::test]
async fn config_values_drive_the_generated_slugs() -> laravel::Result<()> {
    let app = configure()
        .with_envs([
            ("SLUG_SEPARATOR", "_"),
            ("SLUG_FIRST_SUFFIX", "1"),
            ("SLUG_RESERVED", "admin"),
        ])
        .create();

    app.scope(async || {
        create_tables().await?;

        let first = create!(Post {
            tenant_id: 1,
            title: "Big News"
        })
        .await?;
        let second = create!(Post {
            tenant_id: 1,
            title: "Big News"
        })
        .await?;
        let reserved = create!(Post {
            tenant_id: 1,
            title: "Admin"
        })
        .await?;

        assert_eq!(first.slug, "big_news");
        assert_eq!(second.slug, "big_news_1");
        assert_eq!(reserved.slug, "admin_1");

        Ok(())
    })
    .await
}

#[tokio::test]
async fn settings_fall_back_to_defaults_without_the_provider() {
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .create();

    app.scope(async || {
        let settings = SlugSettings::from_config();

        assert_eq!(settings.options.separator, "-");
        assert!(settings.unique);
    })
    .await;
}
