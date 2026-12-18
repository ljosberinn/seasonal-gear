# Seasonal Gear

Item browser for the current World of Warcraft season and WoW Forever, built with [Laravel for Rust](https://crates.io/crates/laravel-rust) (`laravel-rust` 0.2, MiniJinja views, no database). Runs on Cloud Run as a container from `Dockerfile`, behind Firebase Hosting at https://seasonal-gear.web.app.

## Layout

- `src/app.rs`: application configuration: routing, middleware, views, and in-memory session and cache stores.
- `src/config.rs`: config sections for the dataset paths and import services. Tests point the dataset paths at `tests/fixtures/`.
- `src/routes/web.rs`: routes. The router has no parameter constraints, so each game version's routes are registered once per version.
- `src/http/handlers/`: one module per page. `src/http/middleware/`: blocking crawlers that ignore robots.txt, static file caching, whitespace collapsing, game version, layout data.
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

- Cloud Run service `seasonal-gear` in project `seasonal-gear`, region `us-east1`. Firebase Hosting (`firebase.json`) forwards every request to it. The app compresses its own responses.
- Hosting's CDN keeps pages for a day (`s-maxage`), so production deploys release Hosting after Cloud Run, which purges that cache and ships `firebase.json`. Anything that changes the serving revision without a Hosting release leaves stale pages at the edge.
- `.github/workflows/deploy.yml` deploys the newest `main` on push, when called, and by hand. Pull requests from this repository get a preview at `https://pr-<n>---seasonal-gear-184700642941.us-east1.run.app`.
- A preview deploy pins production traffic to the revision then serving and leaves the preview's image on the service; production deploys move traffic back to the latest revision. A manual `gcloud run services update` after a preview builds its revision from the preview's image.
- Pages carry a weak ETag of the Cloud Run revision (`K_REVISION`), so a page may only change with a deploy. Locally they get none.
- Generated links use the host the request arrived on (Hosting sends `X-Forwarded-Host`); the canonical link and `og:url` use `APP_URL`.
- The old `seasonal-gear.vercel.app` serves only a permanent redirect to `web.app`, deployed outside this repository.
- `gcloud` lives in `%LOCALAPPDATA%\Google\Cloud SDK\google-cloud-sdk\bin`, which isn't on the agent shell's `PATH`.
- `rust-toolchain.toml` and the `FROM rust:` tag in `Dockerfile` pin the same Rust; bump both together.
- The Dockerfile caches dependencies with stub crate roots. A direct dependency that `laravel-rust` doesn't pull in must be named in the stub `lib.rs`, or Cargo's `unused_dependencies` lint warns.
- `.github/workflows/refresh-gear-data.yml` reimports every ten minutes, commits changed datasets to `main` and calls the deploy itself, because a push with `GITHUB_TOKEN` triggers no workflow. Don't hand-edit `resources/data/`; rebase branches that touch it.
- Each dataset's hotfix times live beside it in `*.hotfixes.json`, which the site never reads. They're gitignored: the refresh workflow keeps them in the Actions cache, so a hotfix that changes no item commits nothing and nothing deploys.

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
