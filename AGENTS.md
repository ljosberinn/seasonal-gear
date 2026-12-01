# Seasonal Gear

Item browser for the current World of Warcraft season and WoW Forever, built with [Laravel for Rust](https://crates.io/crates/laravel-rust) (`laravel-rust` 0.1, MiniJinja views, no database). Deployed to Vercel as a container from `Dockerfile`.

## Layout

- `src/routes/web.rs`: routes. The router has no parameter constraints, so each game version's routes are registered once per version.
- `src/http/handlers/`: one module per page. `src/http/middleware/`: CDN caching, whitespace collapsing, game version, layout data.
- `src/gear/`: the read side. Catalogs load the datasets in `resources/data/*.json` once (`#[singleton]`) and filter them per request.
- `src/import/` and `src/console/`: the `gear:import` and `forever:import` commands, which download DB2 tables from wago.tools and write the datasets. `docs/dbc-current-season.md` documents how an item's source is resolved; the season itself is pinned in `src/import/gear/season.rs`.
- `resources/views/`: MiniJinja templates, `components/` holds the shared macros.
- `tests/*.rs`: HTTP and command tests against `tests/fixtures/`, which `src/testing.rs` points the app at. Edit the fixtures by hand.

## Verify

```shell
cargo fmt
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

CI has no `.env`, while local tests read one. Move `.env` aside and rerun `cargo test` when a change touches configuration.

## Run

```shell
npm run dev
cargo run -- serve
cargo run -- gear:import --help
```

The `laravel` CLI 0.3 fails on Windows with "application has no binary" after building; run `target/debug/seasonal-gear.exe` directly. Framework docs for the installed version ship with the crate, under `~/.cargo/registry/src/*/laravel-rust-<version>/docs/`; read them rather than guessing APIs.

## Conventions

- The datasets' format, number formatting and rounding come from the earlier PHP app; `src/import/php.rs` and `src/support.rs` keep them. An import change should leave unrelated output byte-identical: run the import with `--from=<exports> --output=<file>` before and after and compare.
- Views escape like Blade (`'` as `&#039;`). `assert_see` escapes its whole argument, so mixed text and markup needs `assert_see_html`.
- Don't name a page variable `icon`: the layout imports the icon component under that name.
- Tailwind scans `resources/` and `src/http/`, so class names built in handlers must be written out in full.
- Comments explain why, not what.
