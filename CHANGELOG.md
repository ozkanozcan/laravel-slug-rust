# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project follows
[Semantic Versioning](https://semver.org/) (0.x releases may change the API between minor versions).

## [0.2.4] - 2026-12-25

### Changed

- Accept Laravel Rust 0.5 as well as 0.1 to 0.4 (`laravel-rust = ">=0.1, <0.6"`). No code changes; the package builds
  and its tests pass on 0.5.

## [0.2.3] - 2026-12-18

### Changed

- The `laravel` feature now accepts Laravel Rust 0.4 as well as 0.1 to 0.3 (`laravel-rust = ">=0.1, <0.5"`). No
  code changes; the package builds and its tests pass on 0.4.

## [0.2.2] - 2026-12-09

### Changed

- The `laravel` feature now accepts Laravel Rust 0.3 as well as 0.1 and 0.2 (`laravel-rust = ">=0.1, <0.4"`). No
  code changes; the package builds and its tests pass on 0.3.

## [0.2.1] - 2026-12-05

### Changed

- The `laravel` feature now accepts Laravel Rust 0.2 as well as 0.1 (`laravel-rust = ">=0.1, <0.3"`). No code
  changes; the package builds and its tests pass on both lines.

## [0.2.0] - 2026-12-02

### Added

- The `spatie` module, the API of `spatie/laravel-sluggable`: the `HasSlug` trait, the `SlugOptions` builder
  (`generate_slugs_from`, `generate_slugs_from_closure`, `save_slugs_to`, `allow_duplicate_slugs`,
  `slugs_should_be_no_longer_than`, `using_separator`, `using_language`, `do_not_generate_slugs_on_create`,
  `do_not_generate_slugs_on_update`, `prevent_overwrite`, `start_slug_suffix_from`, `use_suffix_on_first_occurrence`,
  `extra_scope`, `skip_generate_when`, `using_suffix_generator`, `self_healing`), the creating and updating hooks, the
  `slug_hooks!` macro, `find_by_slug`, `find_by_slug_with`, `find_by_slug_or_fail`, `generate_slug`, `slug_route_key`
  and `resolve_slug_route_binding`. The original API is unchanged.
- Standalone helpers: `slugify_source`, `source_string`, `next_free_slug`, `build_route_key`, `extract_route_key`.
- `Error::InvalidOption` for incomplete slug options.
- NOTICE with the `spatie/laravel-sluggable` copyright and license text.
- `HasTranslatableSlug` is not ported: Laravel Rust has no translations mechanism. See the README.

## [0.1.2] - 2026-12-02

### Changed

- The database backend is now chosen by the application: `laravel` enables only `laravel-rust/database`, and the new features `sqlite` (default), `postgres` and `mysql` enable the backend. `default-features = false, features = ["laravel", "postgres"]` builds without SQLite. `database-postgres` and `database-mysql` stay as aliases. The crate's tests keep using the in-memory SQLite through a dev-dependency.

## [0.1.1] - 2026-12-02

### Changed

- README states that this is a community package, not an official Laravel package, and links to the full list of OzSuite packages.

## [0.1.0] - 2026-12-02

First release: URL slugs for Laravel Rust models.

### Added

- `Slugifier` and `SlugOptions`: transliteration to ASCII before lowercasing, separator, maximum length with an
  optional word-boundary cut, lowercase switch, reserved words, literal replacements, a custom engine hook (`method`)
  and a custom unique-suffix hook (`suffix`).
- `transliterate` and `Locale`: explicit rules for Turkish (`ç ğ ı İ ö ş ü` to `c g i I o s u`), German
  (`ä ö ü ß` to `ae oe ue ss`), Danish and Norwegian (`æ ø å`), Ukrainian and Cyrillic in general; general Latin and
  other scripts through the `deunicode` tables. Apostrophes are dropped, so `don't` is `dont`.
- Unique slugs through the async `SlugLookup` trait: `post`, `post-2`, `post-3`, with a configurable separator, first
  suffix and suffix separator. Slices, `Vec`s, `HashSet`s and `BTreeSet`s are lookups out of the box.
- `laravel` feature (default): the `SlugConfig` section (`SLUG_SEPARATOR`, `SLUG_MAX_LENGTH`,
  `SLUG_MAX_LENGTH_KEEP_WORDS`, `SLUG_LOWERCASE`, `SLUG_TRANSLITERATE`, `SLUG_LOCALE`, `SLUG_RESERVED`,
  `SLUG_FIRST_SUFFIX`, `SLUG_UNIQUE`, `SLUG_ON_UPDATE`, `SLUG_INCLUDE_TRASHED`), `SlugServiceProvider`, the `HasSlug`
  trait with `creating` and `updating` functions for the model hooks, `Source` (one or more source columns), `Scope`
  (unique per tenant or any column), soft-delete handling, `find_by_slug` and `find_by_slug_or_fail`, and
  `generate_for` for previews and writes the hooks do not reach.

### Changed compared with the PHP package

- Laravel Rust 0.1 has no model observers or traits with hooks of their own. The hooks are wired in the model's
  `Hooks` implementation with two one-line calls.
- Laravel Rust has no soft-delete feature, so `HasSlug::slug_trashed_column` names the `deleted_at` column.
- A reserved slug is treated as taken and gets the first suffix (`create-2`), where the PHP package appends `-1`.
- The slug is generated on the create and update hooks (before the write). There is no `saved` event mode and no
  `slugging` / `slugged` events.
- Sources are columns of the model itself. Related-model fields (`author.name`) are not loaded; build the text and
  call `generate_for`.
