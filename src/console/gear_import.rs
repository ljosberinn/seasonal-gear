use std::collections::BTreeMap;
use std::path::PathBuf;

use laravel::config::Section;
use laravel::config::app::App;
use laravel::console::{Console, command};
use laravel::container::Inject;

use super::exports::{discard_exports, is_up_to_date, write_dataset};
use crate::config::Gear;
use crate::gear::{GameVersion, PtrBuild};
use crate::import::db2::Db2Directory;
use crate::import::gear::SeasonResolver;
use crate::import::gear::season::PTR_PRODUCTS;
use crate::import::wago::{GAME_TABLES, TABLES, WagoClient};
use crate::import::wowhead::WowheadClient;

/// Source types the dataset must contain; a missing one means the season config or DB2 drifted.
const REQUIRED_SOURCE_TYPES: [&str; 7] = ["raid", "dungeon", "tier", "catalyst", "delve", "world", "crafted"];

/// Download DB2 tables from wago.tools and write the current season item dataset.
#[command("gear:import")]
#[allow(clippy::too_many_arguments)]
pub async fn import_gear(
    /// Game build to import; defaults to the latest live build on wago.tools.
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
    /// Import the PTR dataset from whichever of wowt and wowxptr is furthest ahead; removes it
    /// when neither is ahead of live.
    #[arg(long)]
    ptr: bool,
    /// Where to write the dataset; defaults to the game version's configured data path.
    #[arg(long)]
    output: Option<PathBuf>,
    console: &mut Console,
    wago: Inject<WagoClient>,
    wowhead: Inject<WowheadClient>,
    gear: Section<Gear>,
    app: Section<App>,
) -> laravel::Result<u8> {
    let version = if ptr { GameVersion::Ptr } else { GameVersion::Retail };
    let output = output.unwrap_or_else(|| gear.dataset_path(&app, version));
    let mut ptr_build = None;

    if version == GameVersion::Ptr {
        ptr_build = latest_ptr_build(console, &wago, build.as_deref()).await?;

        if ptr_build.is_none() {
            if output.exists() {
                std::fs::remove_file(&output)?;
            }

            return Ok(0);
        }
    }

    let build = match (&ptr_build, build) {
        (Some(ptr), _) => ptr.version.clone(),
        (None, Some(build)) => build,
        (None, None) => wago.latest_live_build().await?,
    };
    let directory = from.clone().unwrap_or_else(|| {
        let prefix = ptr_build
            .as_ref()
            .map(|ptr| format!("{}-", ptr.product))
            .unwrap_or_default();

        app.storage_path(format!("app/private/db2/{prefix}{build}"))
    });

    if from.is_none() {
        console
            .spin(format!("Downloading DB2 exports for {build}"), async || {
                wago.download(&build, &directory, &TABLES, &GAME_TABLES).await
            })
            .await?;

        if !force && is_up_to_date(console, &output, &build, &Db2Directory::new(&directory).hotfixes()?) {
            console.info(format!("Dataset already has build {build} and its current hotfixes."));
            discard_exports(console, &directory, keep)?;

            return Ok(0);
        }
    }

    let mut dataset = console
        .spin("Resolving season items", async || {
            let (directory, build) = (directory.clone(), build.clone());

            tokio::task::spawn_blocking(move || {
                SeasonResolver::new(&Db2Directory::new(directory), version.season(), version.expansion())
                    .resolve(&build)
            })
            .await?
        })
        .await?;

    dataset.wowhead_path = ptr_build.map(|ptr| ptr.wowhead_path);

    console
        .spin("Resolving instance and boss icons on Wowhead", async || {
            let achievement_ids: Vec<i64> = dataset
                .instances
                .values()
                .filter_map(|instance| instance.achievement_id)
                .chain(dataset.encounters.values().map(|encounter| encounter.achievement_id))
                .filter(|id| *id != 0)
                .collect();
            let icons = wowhead
                .achievement_icons(dataset.wowhead_path.as_deref(), &achievement_ids)
                .await;

            for instance in dataset.instances.values_mut() {
                instance.icon = instance.achievement_id.and_then(|id| icons.get(&id).cloned());
            }

            for encounter in dataset.encounters.values_mut() {
                encounter.icon = icons.get(&encounter.achievement_id).cloned();
            }

            Ok::<_, laravel::Error>(())
        })
        .await?;

    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();

    for source in &dataset.sources {
        *counts.entry(source.kind).or_default() += 1;
    }

    console.table(
        ["Source", "Entries"],
        counts
            .iter()
            .map(|(kind, count)| [(*kind).to_owned(), count.to_string()]),
    );
    console.line(format!("{} items", dataset.items.len()));

    let missing: Vec<&str> = REQUIRED_SOURCE_TYPES
        .into_iter()
        .filter(|kind| !counts.contains_key(kind))
        .collect();

    if !missing.is_empty() {
        console.error(format!("No items for source types: {}", missing.join(", ")));

        return Ok(1);
    }

    let untraced_tier_pieces = dataset
        .sources
        .iter()
        .filter(|source| source.kind == "tier" && source.encounter_id.is_none())
        .count();

    if untraced_tier_pieces > 0 {
        // tokens are matched by the slot named in their use spell's text, which a reword breaks
        console.warn(format!(
            "{untraced_tier_pieces} tier pieces match no token, so they name no boss."
        ));
    }

    // the lieutenants' pseudo-encounter has a negative ID and no achievement
    let mut iconless_bosses: BTreeMap<i64, &str> = BTreeMap::new();

    for source in &dataset.sources {
        if let (Some(id), Some(name)) = (source.encounter_id, &source.encounter)
            && source.kind == "raid"
            && id > 0
            && dataset
                .encounters
                .get(&id)
                .is_none_or(|encounter| encounter.icon.is_none())
        {
            iconless_bosses.insert(id, name);
        }
    }

    if !iconless_bosses.is_empty() {
        let mut names: Vec<&str> = iconless_bosses.into_values().collect();
        names.sort_unstable();
        // bosses are matched to their achievement by its "Mythic: <boss>" title, which a rename breaks
        console.warn(format!("Raid bosses without an icon: {}", names.join(", ")));
    }

    write_dataset(console, &output, &dataset)?;

    if from.is_none() {
        discard_exports(console, &directory, keep)?;
    }

    Ok(0)
}

/// An explicit build skips the ahead-of-live check, so a PTR build can be re-imported after its
/// patch shipped.
async fn latest_ptr_build(
    console: &mut Console,
    wago: &WagoClient,
    build: Option<&str>,
) -> laravel::Result<Option<PtrBuild>> {
    let builds = wago.latest_builds().await?;

    if let Some(build) = build {
        let ptr_product = |product: &str| PTR_PRODUCTS.iter().find(|(known, _)| *known == product);
        let product = builds
            .iter()
            .find(|(product, version)| *version == build && ptr_product(product).is_some())
            .map_or("ptr", |(product, _)| product.as_str());
        let wowhead_path = ptr_product(product).map_or("ptr", |(_, path)| *path);

        return Ok(Some(PtrBuild {
            product: product.to_owned(),
            version: build.to_owned(),
            wowhead_path: wowhead_path.to_owned(),
        }));
    }

    let ptr = PtrBuild::latest(&builds);

    if ptr.is_none() {
        console.info(format!(
            "No PTR build is ahead of live {}.",
            builds.get("wow").map_or("", String::as_str)
        ));
    }

    Ok(ptr)
}
