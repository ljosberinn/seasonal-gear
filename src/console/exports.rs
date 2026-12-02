//! What the import commands share about wago.tools exports and the datasets made from them.

use std::path::Path;

use indexmap::IndexMap;
use laravel::console::Console;
use serde::Serialize;

use crate::import::php;

/// Whether the dataset it would overwrite already has the build and every hotfix in the downloaded
/// exports. Prints the tables whose hotfixes changed otherwise.
pub fn is_up_to_date(console: &mut Console, output: &Path, build: &str, hotfixes: &IndexMap<String, String>) -> bool {
    let previous: Option<serde_json::Value> = std::fs::read(output)
        .ok()
        .and_then(|json| serde_json::from_slice(&json).ok());

    let Some(previous) =
        previous.filter(|previous| previous.get("build").and_then(|build| build.as_str()) == Some(build))
    else {
        return false;
    };

    let recorded: IndexMap<String, String> = previous
        .get("hotfixes")
        .and_then(|hotfixes| hotfixes.as_object())
        .into_iter()
        .flatten()
        .map(|(table, time)| (table.clone(), time.as_str().unwrap_or_default().to_owned()))
        .collect();
    let mut changed: Vec<&String> = hotfixes
        .keys()
        .chain(recorded.keys())
        .filter(|table| hotfixes.get(*table) != recorded.get(*table))
        .collect();

    if changed.is_empty() {
        return true;
    }

    changed.sort_unstable();
    changed.dedup();
    console.table(
        ["Table", "Recorded hotfix", "Current hotfix"],
        changed.into_iter().map(|table| {
            let time = |times: &IndexMap<String, String>| times.get(table).cloned().unwrap_or_else(|| "-".to_owned());

            [table.clone(), time(&recorded), time(hotfixes)]
        }),
    );

    false
}

pub fn write_dataset(console: &mut Console, output: &Path, dataset: &impl Serialize) -> laravel::Result<()> {
    if let Some(directory) = output.parent() {
        std::fs::create_dir_all(directory)?;
    }

    std::fs::write(output, php::pretty_json(dataset)? + "\n")?;
    console.info(format!("Wrote {}", output.display()));

    Ok(())
}

pub fn discard_exports(console: &mut Console, directory: &Path, keep: bool) -> laravel::Result<()> {
    if keep {
        console.line(format!("Exports kept in {}", directory.display()));
    } else if directory.exists() {
        std::fs::remove_dir_all(directory)?;
    }

    Ok(())
}
