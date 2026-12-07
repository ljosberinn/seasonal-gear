# Seasonal Gear

Browse every item obtainable in the current World of Warcraft season, filtered by class, spec, slot and source, with per-spec statistics and an item browser for WoW Forever.

Built with [Laravel for Rust](https://crates.io/crates/laravel-rust) and Tailwind CSS, and served from Cloud Run behind Firebase Hosting at https://seasonal-gear.web.app.

## Development

Requires the Rust toolchain pinned in `rust-toolchain.toml` and Node.js 24.

```shell
cp .env.example .env
npm install
npm run dev
cargo run -- serve
```

```shell
cargo test
```

## Data

The item datasets in `resources/data/` are generated from the game's client data on [wago.tools](https://wago.tools). A scheduled workflow (`.github/workflows/refresh-gear-data.yml`) refreshes them every ten minutes and commits any change, which deploys it.

```shell
cargo run --release -- gear:import
cargo run --release -- gear:import --ptr
cargo run --release -- forever:import
```
