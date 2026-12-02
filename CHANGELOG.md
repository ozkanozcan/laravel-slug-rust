# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project follows
[Semantic Versioning](https://semver.org/) (0.x releases may change the API between minor versions).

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
