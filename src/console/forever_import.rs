use std::path::PathBuf;

use laravel::config::Section;
use laravel::config::app::App;
use laravel::console::{Console, command};
use laravel::container::Inject;

use super::exports::{discard_exports, is_up_to_date, write_dataset};
use crate::config::Forever;
use crate::gear::forever::MAX_LEVEL;
use crate::import::db2::Db2Directory;
use crate::import::forever::ForeverResolver;
use crate::import::wago::{FOREVER_GAME_TABLES, FOREVER_TABLES, WagoClient};

/// Download DB2 tables from wago.tools and write the WoW Forever item dataset.
#[command("forever:import")]
pub async fn import_forever(
    /// Game build to import; defaults to the latest WoW Forever build on wago.tools.
    #[arg(long)]
    build: Option<String>,
    /// Directory with previously downloaded exports; skips downloading.
    #[arg(long)]
    from: Option<PathBuf>,
    /// Keep the downloaded exports and print their location.
    #[arg(long)]
    keep: bool,
    /// Write the dataset even when it already has the build and its current hotfixes.
    #[arg(long)]
    force: bool,
    /// Where to write the dataset; defaults to the configured Forever data path.
    #[arg(long)]
    output: Option<PathBuf>,
    console: &mut Console,
    wago: Inject<WagoClient>,
    forever: Section<Forever>,
    app: Section<App>,
) -> laravel::Result<u8> {
    let build = match build {
        Some(build) => build,
        None => wago.latest_build(Forever::PRODUCT).await?,
    };
    let directory = from
        .clone()
        .unwrap_or_else(|| app.storage_path(format!("app/private/db2/{}-{build}", Forever::PRODUCT)));
    let output = output.unwrap_or_else(|| forever.dataset_path(&app));

    if from.is_none() {
        console
            .spin(format!("Downloading DB2 exports for {build}"), async || {
                wago.download(&build, &directory, &FOREVER_TABLES, &FOREVER_GAME_TABLES)
                    .await
            })
            .await?;
    }

    let hotfixes = Db2Directory::new(&directory).hotfixes()?;

    if from.is_none() && !force && is_up_to_date(console, &output, &build, &hotfixes) {
        console.info(format!("Dataset already has build {build} and its current hotfixes."));
        discard_exports(console, &directory, keep)?;

        return Ok(0);
    }

    let dataset = console
        .spin("Resolving items", async || {
            let (directory, build) = (directory.clone(), build.clone());

            tokio::task::spawn_blocking(move || {
                ForeverResolver::new(&Db2Directory::new(directory), i64::from(MAX_LEVEL)).resolve(&build)
            })
            .await?
        })
        .await?;

    console.line(format!("{} items", dataset.items.len()));

    // New Forever stat IDs only show up here; they need decoding against Wowhead before
    // ForeverStat lists them.
    if !dataset.unknown_stats.is_empty() {
        console.warn(format!(
            "Skipped unknown stat IDs (ID => stat count): {}",
            serde_json::to_string(&dataset.unknown_stats)?
        ));
    }

    if !dataset.unresolved_spells.is_empty() {
        let spells: Vec<String> = dataset.unresolved_spells.iter().map(ToString::to_string).collect();
        console.warn(format!(
            "Spell descriptions with variables left unfilled: {}",
            spells.join(", ")
        ));
    }

    if dataset.items.is_empty() {
        console.error("No items resolved.");

        return Ok(1);
    }

    write_dataset(console, &output, &dataset, &hotfixes)?;

    if from.is_none() {
        discard_exports(console, &directory, keep)?;
    }

    Ok(0)
}
