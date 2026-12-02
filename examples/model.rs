//! A model whose slug is generated from its title when it is created.
//!
//! ```shell
//! cargo run --example model
//! ```
//!
//! The example boots a tiny application with an in-memory SQLite database. In a real application you register
//! `SlugServiceProvider` in `src/app.rs`, create the table in a migration and use the model from your handlers.

use laravel::Application;
use laravel::config::database::ConnectionConfig;
use laravel::db::{self, Builder};
use laravel::model::{Changes, Column, Draft, Hooks, create, model};
use laravel_slug::{HasSlug, Scope, SlugServiceProvider, SlugSettings, Source};

#[model(hooks)]
pub struct Post {
    pub id: i64,
    pub tenant_id: i64,
    pub title: String,
    // The column has a database default, so `create!` may leave it out and the hook fills it in.
    #[default]
    pub slug: String,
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

    // Two tenants may both have a post called "Hello", one tenant may not.
    fn slug_scope() -> Vec<Scope<Self>> {
        vec![Scope::column(Post::tenant_id)]
    }

    fn slug_settings() -> SlugSettings {
        SlugSettings::from_config()
            .locale(laravel_slug::Locale::Turkish)
            .max_length(60)
    }
}

impl Hooks for Post {
    async fn creating(draft: &mut Draft<Self>) -> laravel::Result<()> {
        laravel_slug::creating(draft).await
    }

    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        laravel_slug::updating(self, changes).await
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> laravel::Result<()> {
    let app = Application::configure()
        .with_providers(|providers| {
            providers.add(SlugServiceProvider);
        })
        .with_config(|config, _| {
            let mut connection = ConnectionConfig::new("sqlite::memory:");
            connection.max_connections = 1;
            config.database.default = "app".into();
            config.database.add_connection("app", connection);
        })
        .create();

    app.scope(async || {
        db::default_connection()?
            .schema()
            .create("posts", |table| {
                table.id();
                table.big_integer("tenant_id");
                table.string("title");
                table.string("slug").default("");
            })
            .await?;

        for title in ["İstanbul'da Bir Gün", "İstanbul'da Bir Gün", "Çay Saati"] {
            let post = create!(Post { tenant_id: 1, title }).await?;

            println!("{} -> {}", post.title, post.slug);
        }

        let found = Post::find_by_slug("istanbulda-bir-gun-2").await?;

        println!("found: {}", found.is_some());

        Ok(())
    })
    .await
}
