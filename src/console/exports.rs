//! What the import commands share about wago.tools exports and the datasets made from them.

use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use laravel::console::Console;
use serde::Serialize;

use crate::import::php;

/// Where the hotfix times a dataset was imported with are recorded. They sit beside the dataset
/// rather than in it, so a hotfix that changes no item leaves the dataset alone and Vercel's
/// ignored build step (`ignoreCommand` in vercel.json) skips the deployment.
pub fn hotfixes_path(dataset: &Path) -> PathBuf {
    dataset.with_extension("hotfixes.json")
}

/// Whether the dataset it would overwrite already has the build and every hotfix in the downloaded
/// exports. Prints the tables whose hotfixes changed otherwise.
pub fn is_up_to_date(console: &mut Console, output: &Path, build: &str, hotfixes: &IndexMap<String, String>) -> bool {
    let read = |path: &Path| -> Option<serde_json::Value> {
        std::fs::read(path)
            .ok()
            .and_then(|json| serde_json::from_slice(&json).ok())
    };

    let previous_build = read(output).and_then(|previous| previous.get("build")?.as_str().map(str::to_owned));

    if previous_build.as_deref() != Some(build) {
        return false;
    }

    let recorded: IndexMap<String, String> = read(&hotfixes_path(output))
        .as_ref()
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

pub fn write_dataset(
    console: &mut Console,
    output: &Path,
    dataset: &impl Serialize,
    hotfixes: &IndexMap<String, String>,
) -> laravel::Result<()> {
    if let Some(directory) = output.parent() {
        std::fs::create_dir_all(directory)?;
    }

    std::fs::write(output, php::pretty_json(dataset)? + "\n")?;
    std::fs::write(hotfixes_path(output), php::pretty_json(hotfixes)? + "\n")?;
    console.info(format!("Wrote {}", output.display()));

    Ok(())
}

/// Removes a dataset along with its recorded hotfixes.
pub fn remove_dataset(output: &Path) -> laravel::Result<()> {
    for path in [output.to_owned(), hotfixes_path(output)] {
        match std::fs::remove_file(path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
    }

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
