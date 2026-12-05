# laravel-slug

> Part of **OzSuite**, open-source packages for Laravel Rust by Özkan Özcan. A community package, not an official Laravel package. See [all OzSuite packages](https://github.com/ozkanozcan/laravel-rust-packages).

The Laravel Rust counterpart of [spatie/laravel-sluggable](https://github.com/spatie/laravel-sluggable) (created by
Freek Van der Herten and Spatie, MIT licensed): generate unique URL slugs when models are saved, with the same
options. Transliteration is correct for Turkish, German and Cyrillic, and the core works without the framework.

Two APIs live in this crate and both stay supported:

- [`laravel_slug::spatie`](#spatie-compatible-api): the option names and behavior of `spatie/laravel-sluggable`
  (`generate_slugs_from`, `save_slugs_to`, `extra_scope`, `find_by_slug` and so on). Start here if you know the PHP
  package.
- The original API (`HasSlug`, `SlugSettings`, `SLUG_*` configuration) below, with Turkish-aware rules, reserved
  words and a `slug` config section.

> **Beta notice.** Laravel Rust (`laravel-rust` 0.1.x and 0.2.x) is in beta and its API may change before 1.0. All framework
> code in this crate lives in the `integration` module behind the `laravel` feature, so a framework change only
> touches that layer. The slug engine and the uniqueness logic do not depend on the framework.

## Installation

```shell
cargo add laravel-slug
```

Use only the slug engine, without Laravel Rust:

```shell
cargo add laravel-slug --no-default-features
```

## Plain Rust

```rust
use laravel_slug::{Locale, SlugOptions, Slugifier, slugify};

assert_eq!(slugify("Hello, World!"), "hello-world");
assert_eq!(slugify("Привет, мир!"), "privet-mir");

let turkish = Slugifier::new(SlugOptions::new().locale(Locale::Turkish).max_length(40));
assert_eq!(turkish.slugify("İstanbul'da Çarşı, Şeker ve Öğüt"), "istanbulda-carsi-seker-ve-ogut");

let german = Slugifier::new(SlugOptions::new().locale(Locale::German));
assert_eq!(german.slugify("Über Größe"), "ueber-groesse");
```

Transliteration runs **before** lowercasing, so `İ` becomes `i` and not `i` plus a combining dot.

| Input | Default | `Locale::Turkish` | `Locale::German` |
| --- | --- | --- | --- |
| `ç ğ ı İ ö ş ü` | `c g i i o s u` | `c g i i o s u` | `c g i i oe s ue` |
| `ä ö ü ß` | `a o u ss` | `a o u ss` | `ae oe ue ss` |
| `ж х щ ь` | `zh kh shch` (sign dropped) | same | same |

Other locales: `Locale::Danish` (also Norwegian, `æ ø å` to `ae oe aa`) and `Locale::Ukrainian`. General Latin
(`é ñ ł þ`), Greek and other scripts go through the `deunicode` tables.

### Options

`SlugOptions` is a builder:

| Option | Default | Meaning |
| --- | --- | --- |
| `separator` | `-` | Between words and before the unique suffix. |
| `max_length` | none | Longest slug in characters, before the unique suffix. |
| `max_length_keep_words` | `true` | Cut on a word boundary: `my source string` at 12 is `my-source`. |
| `lowercase` | `true` | Lowercase the slug. |
| `transliterate` | `true` | ASCII output. `false` keeps letters of any script. |
| `locale` | `Default` | Transliteration language. |
| `reserved` | none | Slugs that may never be used as they are. |
| `replace(from, to)` | none | Literal replacement before transliteration, for example `("&", " and ")`. |
| `first_suffix` | `2` | First suffix for a taken slug. |
| `suffix_separator` | the separator | A different separator for the suffix only. |
| `method(\|text, separator\| ..)` | none | Replaces the built-in engine (the counterpart of `method`). |
| `suffix(\|ctx\| ..)` | none | Replaces the numeric suffix (the counterpart of `uniqueSuffix`). |

### Unique slugs

Uniqueness goes through the async `SlugLookup` trait: given a base slug and a separator, return the existing slugs that
equal the base or start with the base and the separator. A database does this in one query. Slices, `Vec`s,
`HashSet`s and `BTreeSet`s of strings implement it, which is handy in tests:

```rust
let existing = vec!["my-post".to_owned(), "my-post-2".to_owned()];
let slug = Slugifier::default().unique("My Post", &existing).await?;

assert_eq!(slug, "my-post-3");
```

A free base is returned as it is, even when `my-post-2` exists. Otherwise the suffix is one more than the highest
numeric suffix in use (never below `first_suffix`), like the PHP package. The suffix is not counted in `max_length`,
so leave a few characters of room in the column. Two concurrent requests can still pick the same slug: keep a unique
index on the column and retry on a violation.

## Spatie-compatible API

`laravel_slug::spatie` follows `spatie/laravel-sluggable`: a `HasSlug` trait, a `SlugOptions` builder and the same
option names in snake case. Implement `HasSlug` for the model, return the options, and forward the model's hooks
(Laravel Rust has no trait that boots model events by itself, so the hooks are wired once, in one line):

```rust
use laravel::db::Builder;
use laravel::model::model;
use laravel_slug::spatie::{HasSlug, SlugOptions};

#[model(hooks)]
pub struct Post {
    pub id: i64,
    pub title: String,
    #[default] // lets `create!` leave the slug out; the hook fills it in
    pub slug: String,
}

laravel_slug::slug_hooks!(Post); // implements `Hooks` with the slug hooks

impl HasSlug for Post {
    fn slug_options() -> SlugOptions<Self> {
        SlugOptions::create()
            .generate_slugs_from(Post::title)
            .save_slugs_to(Post::slug)
    }

    fn set_slug(&mut self, slug: String) { self.slug = slug; }
    fn slug_query() -> Builder<Self> { Post::query() }
}
```

`create!(Post { title: "Hello, World!" })` stores `hello-world`; the next one stores `hello-world-1`. A model that
needs its own hooks implements `Hooks` by hand and calls `laravel_slug::spatie::creating(draft).await` and
`laravel_slug::spatie::updating(self, changes).await`. Implement either this trait or the original
`laravel_slug::HasSlug` for a model, not both.

### Options

| PHP (`SlugOptions`) | Rust | Default |
| --- | --- | --- |
| `create()` | `SlugOptions::create()` | |
| `generateSlugsFrom('title')`, array | `generate_slugs_from(Post::title)`, `(Post::first, Post::last)` or `Vec<Field>` | required |
| `generateSlugsFrom(fn)` | `generate_slugs_from_closure(\|input\| ..)` | |
| `saveSlugsTo('slug')` | `save_slugs_to(Post::slug)` | required |
| `allowDuplicateSlugs()` | `allow_duplicate_slugs()` | unique |
| `slugsShouldBeNoLongerThan(n)` | `slugs_should_be_no_longer_than(n)` | 250 |
| `usingSeparator('_')` | `using_separator("_")` | `-` |
| `usingLanguage('tr')` | `using_language(Locale::Turkish)` or `using_language_code("tr")` | `en` |
| `doNotGenerateSlugsOnCreate()` | `do_not_generate_slugs_on_create()` | on |
| `doNotGenerateSlugsOnUpdate()` | `do_not_generate_slugs_on_update()` | on |
| `preventOverwrite()` | `prevent_overwrite()` | off |
| `startSlugSuffixFrom(n)` | `start_slug_suffix_from(n)` | 1 |
| `useSuffixOnFirstOccurrence()` | `use_suffix_on_first_occurrence()` | off |
| `extraScope(fn($query))` | `extra_scope(\|query, input\| ..)` | none |
| `skipGenerateWhen(fn)` | `skip_generate_when(\|input\| ..)` | none |
| `usingSuffixGenerator(fn)` | `using_suffix_generator(\|slug, iteration\| ..)` | none |
| `selfHealing($separator)` | `self_healing("-")` | off |

Closures receive a `SlugInput`, which reads a column of the row being written: `input.get(Post::tenant_id)` or
`input.text(Post::title)`. It is a create's draft in the creating hook and the model in the updating hook.

```rust
SlugOptions::create()
    .generate_slugs_from((Person::first_name, Person::last_name)) // joined with the separator
    .save_slugs_to(Person::slug)
    .using_language(Locale::Turkish)
    .slugs_should_be_no_longer_than(40)
    .extra_scope(|query, input| match input.get(Person::tenant_id) {
        Some(tenant) => query.filter(Person::tenant_id.eq(*tenant)),
        None => query,
    })
    .skip_generate_when(|input| input.text(Person::first_name).is_some_and(|name| name.starts_with("draft")))
```

Behavior follows the PHP package:

- The source text is cut to the maximum length **before** it is slugified, and the unique suffix is not counted.
- A taken slug gets the first free number from `start_slug_suffix_from`: `post`, `post-1`, `post-2`. A gap left by a
  deleted row is filled.
- The slug follows its source on every update, unless the update sets a slug itself (it becomes the base and is made
  unique), `prevent_overwrite` is on and the slug is set, or updates are switched off. The row itself never counts as
  taken. A column counts as set when it is not empty, because a Rust `String` has no `null`.
- A slug set in `create!` is the base for the unique check, like in PHP. Soft-deleted rows count as taken (Laravel Rust
  has no soft-delete scope that would hide them).
- `using_suffix_generator` checks one candidate per query, with the base slug and the attempt number from `0`.
  A generator that never finds a free slug gives up after 10,000 attempts with an error.
- Invalid options (no source, no slug column, a zero maximum length) fail the write with `Error::InvalidOption`.

Differences from PHP: when the source produces no slug (empty or punctuation only) no slug is written, where PHP
writes `-1`; options reference typed columns (`Post::slug`) instead of strings; related-model fields (`author.name`)
are not loaded, so use `generate_slugs_from_closure` over a column that holds the text, or `generate_for`.

### Finding and route keys

```rust
let post = Post::find_by_slug("hello-world").await?;                       // Option<Post>
let post = Post::find_by_slug_or_fail("hello-world").await?;               // ModelNotFound, answers 404
let post = Post::find_by_slug_with("hello-world", |query| {                // $additionalQuery
    query.filter(Post::published.eq(true))
}).await?;
post.generate_slug().await?;                                               // generateSlug(), does not save
```

For route model binding by slug, set `#[model(route_key = "slug")]` on the model. With `self_healing("-")`,
`post.slug_route_key()` is `hello-world-42` (the slug and the key) and
`Post::resolve_slug_route_binding(value)` finds the row by the key, returning `Binding::Found(post)`,
`Binding::Stale(post)` when the slug part is outdated (redirect to `post.slug_route_key()`, PHP answers `308`) or
`Binding::NotFound`. Without self-healing, `slug_route_key()` is the slug and `resolve_slug_route_binding` is
`find_by_slug`.

### Translatable slugs

`HasTranslatableSlug` is not ported. `spatie/laravel-sluggable` builds it on `spatie/laravel-translatable`, which
stores a translation per locale in a JSON column and keeps a current app locale. Laravel Rust 0.1 has neither a
translations mechanism (no translatable attributes, no `lang` files, no current application locale) nor a typed
accessor for one key of a JSON column, so there is nothing for the trait to hook into. For a multilingual site keep
one row per locale, with a `locale` column and `extra_scope` so each language has its own unique slugs, or store the
slugs in a related table.

### Not ported

`HasSlugWithUuids`, `HasSlugWithUlids` and the translatable variants: Rust models pick their key type
(`i64`, `Uuid`, `Ulid`, `String`) per model and the same `HasSlug` handles all of them, so no variant is needed. The
`#[Sluggable]` attribute has no Rust counterpart; options come from `slug_options()`. The `SelfHealing` facade and its
stale-URL redirect handler belong to the HTTP layer: act on `Binding::Stale` in your route.

### Standalone helpers

These do not need a database and are available without the `laravel` feature: `slugify_source` (`Str::slug` with a
locale), `source_string` (join and cut), `next_free_slug` (the suffix algorithm over a list), `build_route_key` and
`extract_route_key`.

## Laravel Rust (original API)

Register the provider in `src/app.rs`. It is optional, it only adds the `slug` config section:

```rust
use laravel::Application;
use laravel_slug::SlugServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(SlugServiceProvider);
})
```

### Configuration

Defaults for every model, from the environment:

| Variable | Default | Meaning |
| --- | --- | --- |
| `SLUG_SEPARATOR` | `-` | Word and suffix separator. |
| `SLUG_MAX_LENGTH` | none | Longest slug in characters. |
| `SLUG_MAX_LENGTH_KEEP_WORDS` | `true` | Cut on a word boundary. |
| `SLUG_LOWERCASE` | `true` | Lowercase slugs. |
| `SLUG_TRANSLITERATE` | `true` | ASCII output. |
| `SLUG_LOCALE` | `default` | `default`, `tr`, `de`, `da` (also `nb`, `nn`, `no`) or `uk`. |
| `SLUG_RESERVED` | none | Comma-separated reserved slugs, for example `create,edit,admin`. |
| `SLUG_FIRST_SUFFIX` | `2` | First unique suffix. |
| `SLUG_UNIQUE` | `true` | Make slugs unique. |
| `SLUG_ON_UPDATE` | `false` | Regenerate when a source column changes on update. |
| `SLUG_INCLUDE_TRASHED` | `false` | Count soft-deleted rows for uniqueness. |

To change one field in code, use `config.section_mut::<SlugConfig>()` in `with_config`.

### A model with a slug

Laravel Rust runs a model's `Hooks` before every create and update of that model. That is the extension point this
crate uses: implement `HasSlug` for the model and forward the two hooks.

```rust
use laravel::db::Builder;
use laravel::model::{Changes, Column, Draft, Hooks, model};
use laravel::time::Timestamp;
use laravel_slug::{HasSlug, Scope, Source};

#[model(hooks)]
pub struct Post {
    pub id: i64,
    pub tenant_id: i64,
    pub title: String,
    #[default] // lets `create!` leave the slug out; the hook fills it in
    pub slug: String,
    pub deleted_at: Option<Timestamp>,
}

impl HasSlug for Post {
    fn slug_column() -> Column<Self, String> { Post::slug }
    fn set_slug(&mut self, slug: String) { self.slug = slug; }
    fn slug_query() -> Builder<Self> { Post::query() }
    fn slug_sources() -> Vec<Source<Self>> { vec![Source::column(Post::title)] }

    // Optional: unique per tenant instead of in the whole table.
    fn slug_scope() -> Vec<Scope<Self>> { vec![Scope::column(Post::tenant_id)] }
    // Optional: name the soft-delete column to honour `SLUG_INCLUDE_TRASHED`.
    fn slug_trashed_column() -> Option<Column<Self, Option<Timestamp>>> { Some(Post::deleted_at) }
}

impl Hooks for Post {
    async fn creating(draft: &mut Draft<Self>) -> laravel::Result<()> {
        laravel_slug::creating(draft).await
    }

    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        laravel_slug::updating(self, changes).await
    }
}
```

Now `create!(Post { tenant_id: 1, title: "Hello, World!" })` stores `hello-world`; the second one in the same tenant
stores `hello-world-2`; another tenant gets `hello-world` again.

- **Sources.** `slug_sources` may list several columns, they are joined with a space (`first_name last_name`).
  `Source::column` accepts strings, numbers, booleans and `Option`s of them. Empty values contribute nothing.
  `Source::new` takes closures for computed sources. Related-model fields are not loaded by the hooks; build the text
  yourself and use `generate_for`.
- **Create.** A slug already set in `create!` is kept as it is. When the sources produce nothing (empty title,
  punctuation only) no slug is set, so keep a database default on the column.
- **Update.** By default an update never changes a non-empty slug. To regenerate one, update it to an empty string with
  the other changes: `update!(post { title: "New", slug: "" })`. With `SLUG_ON_UPDATE=true` (or
  `SlugSettings::on_update(true)`) the slug follows its source columns. The row itself is ignored when checking
  uniqueness, so an unchanged title never turns `post` into `post-2`. A slug set explicitly in an update is kept.
- **Per-model settings.** Override `slug_settings()`: `SlugSettings::from_config().max_length(80).unique(false)`.
  `SlugSettings` also takes `locale`, `reserved`, `on_update`, `include_trashed` and a full `SlugOptions`.
- **Soft deletes.** Laravel Rust has no soft-delete trait, so name the column with `slug_trashed_column`. Trashed rows
  are ignored for uniqueness unless `include_trashed` is on, and `find_by_slug` skips them.
- **Finding by slug.** `Post::find_by_slug("hello-world").await?` returns an `Option`;
  `find_by_slug_or_fail` returns a `ModelNotFound` error that answers `404`. For route model binding set
  `#[model(route_key = "slug")]` on the model.
- **One slug column per model.** The PHP package allows several; here a model has one.

### Without the hooks

Hooks run for writes of one model (`create!`, `update!`, `save`). Query writes such as `Post::query().insert(..)`
run no hooks. Use the explicit API there, or to preview a slug before saving:

```rust
let slug = laravel_slug::generate_for::<Post>("Hello World")
    .scoped(Post::tenant_id.eq(7))
    .await?;
let own = laravel_slug::generate_for::<Post>("Hello World").ignoring(post.id).await?;
```

`generate_for` uses the model's `slug_settings()`, or `.with_settings(..)`.

Complete examples: [`examples/model.rs`](examples/model.rs), [`examples/spatie.rs`](examples/spatie.rs) and, without the
framework, [`examples/plain.rs`](examples/plain.rs).

## Feature flags

| Feature | Default | Enables |
| --- | --- | --- |
| `laravel` | yes | The `spatie` module, `SlugConfig`, `SlugServiceProvider`, `HasSlug`, the hook functions and `generate_for`. Enables `laravel-rust/database` (models need it) but no backend. |
| `sqlite` | yes | `laravel-rust/database-sqlite`. |
| `postgres` | no | `laravel-rust/database-postgres`. |
| `mysql` | no | `laravel-rust/database-mysql`. |

With `--no-default-features` you get `Slugifier`, `SlugOptions`, `Locale`, `transliterate`, `SlugLookup` and the standalone helpers only.

`laravel-rust` 0.1.4 does not compile its `database` feature without a backend, so one of `sqlite` (default), `postgres` or
`mysql` must be on, or you enable a backend on `laravel-rust` yourself. For a PostgreSQL application:

```toml
laravel-slug = { version = "0.2", default-features = false, features = ["laravel", "postgres"] }
```

(`database-postgres` and `database-mysql` still work as aliases.) The crate's lookups use the model query builder, so
they run on whatever connection the model uses. The crate's own tests always run on the in-memory SQLite.

## Testing

```shell
cargo test
cargo test --no-default-features
```

The core is covered by pure unit tests (Turkish, German, Cyrillic, length, reserved words, uniqueness with in-memory
lookups). The model integration runs against the framework's in-memory SQLite; no external service is used.

## OzSuite packages

OzSuite is a family of open-source packages for Laravel Rust, maintained by Özkan Özcan. The full, up-to-date list lives at [ozkanozcan/laravel-rust-packages](https://github.com/ozkanozcan/laravel-rust-packages).

## Support and custom work

This package is built and maintained by [Özkan Özcan](https://ozkanozcan.com). See it running in the
[live demo](https://rustdemo.ozkanozcan.com).

Need a fix sooner, a custom feature, a port of another Laravel package, or a project moved to Laravel Rust?
[Hire me](https://ozkanozcan.com/laravel-rust/?utm_source=github&utm_medium=readme&utm_campaign=laravel-slug-rust): I reply within one working day.

## License

MIT. See [LICENSE](LICENSE). The API mirrors `spatie/laravel-sluggable` (MIT, Copyright (c) Spatie bvba); its notice is in
[NOTICE](NOTICE).
