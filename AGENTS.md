# Seasonal Gear

Item browser for the current World of Warcraft season and WoW Forever, built with [Laravel for Rust](https://crates.io/crates/laravel-rust) (`laravel-rust` 0.2, MiniJinja views, no database). Deployed to Vercel as a container from `Dockerfile`.

## Layout

- `src/app.rs`: application configuration: routing, middleware, views, and in-memory session and cache stores.
- `src/config.rs`: config sections for the dataset paths and import services. Tests point the dataset paths at `tests/fixtures/`.
- `src/routes/web.rs`: routes. The router has no parameter constraints, so each game version's routes are registered once per version.
- `src/http/handlers/`: one module per page. `src/http/middleware/`: CDN caching, static file caching, whitespace collapsing, game version, layout data.
- `src/view/`: MiniJinja setup: the `fonts()` function, the `build_label` filter and the shared `built_at`.
- `src/gear/`: the read side. Catalogs load the datasets in `resources/data/*.json` once (`#[singleton]`) and filter them per request.
- `src/import/` and `src/console/`: the `gear:import` and `forever:import` commands, which download DB2 tables from wago.tools and write the datasets. `docs/dbc-current-season.md` documents how an item's source is resolved; the season itself is pinned in `src/import/gear/season.rs`.
- `resources/views/`: MiniJinja templates, `components/` holds the shared macros.
- `tests/*.rs`: HTTP and command tests against `tests/fixtures/`, which `src/testing.rs` points the app at. Edit the fixtures by hand. `tests/exports/` writes the DB2 exports the import tests read.

## Verify

```shell
cargo fmt
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
npm run build
```

CI has no `.env`, while local tests read one. Move `.env` aside and rerun `cargo test` when a change touches configuration.

## Run

```shell
npm run dev
cargo run -- serve
cargo run -- gear:import --help
```

The `laravel` CLI 0.3 fails on Windows with "application has no binary" after building; run `target/debug/seasonal-gear.exe` directly.

## Deploy and data

- `rust-toolchain.toml` and the `FROM rust:` tag in `Dockerfile` pin the same Rust; bump both together.
- The Vercel CLI never uploads `.dockerignore`, so `.vercelignore` repeats it; change both together.
- The Dockerfile caches dependencies with stub crate roots. A direct dependency that `laravel-rust` doesn't pull in must be named in the stub `lib.rs`, or Cargo's `unused_dependencies` lint warns.
- `.github/workflows/refresh-gear-data.yml` reimports every ten minutes and commits changed datasets to `main`, which deploys them. Don't hand-edit `resources/data/`; rebase branches that touch it.
- Each dataset's hotfix times live beside it in `*.hotfixes.json`, which the site never reads. They're gitignored: the refresh workflow keeps them in the Actions cache, so a hotfix that changes no item commits nothing. Every deployment empties the CDN cache and starts new instances, and Vercel ignores `ignoreCommand` on a service, so don't rely on it to skip one.

## Conventions

- Read the framework docs for the installed version rather than guessing APIs: `.agents/skills/writing-laravel-rust-apps/scripts/docs-path.sh` prints their directory.
- An import change should leave unrelated output unchanged: run the import with `--from=<exports> --output=<file>` before and after and compare.
- Views escape like Blade (`'` as `&#039;`). `assert_see` escapes its whole argument, so mixed text and markup needs `assert_see_html`.
- Don't name a page variable `icon`: the layout imports the icon component under that name.
- Tailwind scans `resources/` and `src/http/`, so class names built in handlers must be written out in full.
- Comments explain why, not what.

## Skills

Load the relevant skill under `.agents/skills/` when working in these areas:

- `writing-laravel-rust-apps`: the framework's skill from the application skeleton, for finding docs and framework idioms. Its Inertia, database and CRUD guidance doesn't apply here, and this file's conventions win where they differ.
- `upgrading-laravel-rust`: the skeleton's skill for bumping `laravel-rust` and applying its bundled upgrade guide. Also compare the import output before and after, as above.
- `tailwindcss-development`: Tailwind CSS v4 in the MiniJinja views.
