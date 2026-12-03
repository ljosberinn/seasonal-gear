use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use indexmap::IndexMap;
use laravel::config::Section;
use laravel::container::singleton;
use laravel::http::client::{Backoff, Client, Error, PendingRequest};
use laravel::prelude::*;
use laravel::stream::{self, StreamExt, TryStreamExt};
use laravel::task;
use tokio::io::AsyncWriteExt;

use super::db2::Db2Directory;
use crate::config::Gear;

pub const TABLES: [&str; 31] = [
    "Achievement",
    "ChallengeModeItemBonusOverride",
    "CraftingData",
    "Item",
    "ItemBonus",
    "ItemBonusListGroup",
    "ItemBonusListGroupEntry",
    "ItemBonusTree",
    "ItemBonusTreeNode",
    "ItemEffect",
    "ItemLimitCategory",
    "ItemNameDescription",
    "ItemScalingConfig",
    "ItemSet",
    "ItemSparse",
    "ItemSpecOverride",
    "ItemXBonusTree",
    "ItemXItemEffect",
    "JournalEncounter",
    "JournalEncounterItem",
    "JournalInstance",
    "JournalItemXDifficulty",
    "JournalTier",
    "JournalTierXInstance",
    "Map",
    "ModifierTree",
    "PlayerCondition",
    "RandPropPoints",
    "SharedString",
    "Spell",
    "WorldStateExpression",
];

/// CASC file data IDs of the game tables the stat formula needs.
pub const GAME_TABLES: [(&str, u32); 2] = [("stamina", 1_980_632), ("combat_ratings", 1_391_670)];

pub const FOREVER_TABLES: [&str; 15] = [
    "Item",
    "ItemEffect",
    "ItemSparse",
    "ItemXItemEffect",
    "RandPropPoints",
    "Spell",
    "SpellAuraOptions",
    "SpellDescriptionVariables",
    "SpellDuration",
    "SpellEffect",
    "SpellMisc",
    "SpellRadius",
    "SpellRange",
    "SpellTargetRestrictions",
    "SpellXDescriptionVariables",
];

/// Forever's ratings convert by character level rather than item level.
pub const FOREVER_GAME_TABLES: [(&str, u32); 1] = [("combat_ratings_by_level", 1_391_669)];

/// Sent only for tables that have hotfixes, with the time of the newest one.
const HOTFIX_HEADER: &str = "x-hotfix-modified-at";

/// While streaming, the client's timeout only bounds each wait for a chunk, so a body that
/// trickles in would never time out. Each attempt therefore gets a deadline for the whole
/// download; at three attempts a stalled table fails well within the refresh workflow's 20-minute
/// job limit.
const DOWNLOAD: Attempts = Attempts {
    count: 3,
    deadline: Duration::from_secs(180),
    backoff: Duration::from_secs(5),
};

struct Attempts {
    count: u32,
    deadline: Duration,
    backoff: Duration,
}

enum Failure {
    /// The body broke off, which a new request may get past.
    Interrupted(Error),
    /// The client already retried the request, or the file couldn't be written.
    Fatal(laravel::Error),
}

fn fatal(error: impl Into<laravel::Error>) -> Failure {
    Failure::Fatal(error.into())
}

pub struct WagoClient {
    http: Client,
    base_url: String,
    concurrency: usize,
}

#[singleton]
async fn wago_client(gear: Section<Gear>) -> laravel::Result<WagoClient> {
    Ok(WagoClient {
        http: Client::new()
            .user_agent(&gear.user_agent)
            .connect_timeout(10.seconds())
            .timeout(60.seconds()),
        base_url: gear.wago_base_url.trim_end_matches('/').to_owned(),
        concurrency: gear.wago_concurrency.max(1),
    })
}

impl WagoClient {
    pub async fn latest_live_build(&self) -> laravel::Result<String> {
        self.latest_build("wow").await
    }

    /// The latest build of a wago.tools product, such as `wow` or `wowf`.
    pub async fn latest_build(&self, product: &str) -> laravel::Result<String> {
        self.latest_builds()
            .await?
            .swap_remove(product)
            .ok_or_else(|| laravel::Error::msg(format!("wago.tools did not return a {product} build version.")))
    }

    /// wago.tools product key => its latest build version.
    pub async fn latest_builds(&self) -> laravel::Result<IndexMap<String, String>> {
        let products: IndexMap<String, serde_json::Value> = self.request("/api/builds/latest").await?.json()?;

        Ok(products
            .into_iter()
            .filter_map(|(product, details)| {
                let version = details.get("version")?.as_str().filter(|version| !version.is_empty())?;

                Some((product, version.to_owned()))
            })
            .collect())
    }

    /// Downloads the tables with hotfixes applied, since hotfixes can change item stats, and
    /// records each table's newest hotfix for [`Db2Directory::hotfixes`]. Game tables are named by
    /// file name and CASC file data ID.
    pub async fn download(
        &self,
        build: &str,
        directory: &Path,
        tables: &[&str],
        game_tables: &[(&str, u32)],
    ) -> laravel::Result<()> {
        tokio::fs::create_dir_all(directory).await?;

        let mut downloads: Vec<(Option<String>, String, PathBuf)> = Vec::new();

        for table in tables {
            downloads.push((
                Some((*table).to_owned()),
                format!("/db2/{table}/csv?build={build}&useHotfixes=true"),
                Db2Directory::table_path(directory, table),
            ));
        }

        for (name, file_data_id) in game_tables {
            downloads.push((
                None,
                format!("/api/casc/{file_data_id}?version={build}"),
                Db2Directory::game_table_path(directory, name),
            ));
        }

        let downloaded: Vec<(Option<String>, Option<String>)> =
            stream::iter(downloads.into_iter().map(|(table, path, file)| async move {
                Ok::<_, laravel::Error>((table, self.save(&path, &file).await?))
            }))
            .buffer_unordered(self.concurrency)
            .try_collect()
            .await?;
        let hotfixes: BTreeMap<String, String> = downloaded
            .into_iter()
            .filter_map(|(table, hotfix)| table.zip(hotfix))
            .collect();

        // PHP's json_encode wrote an empty array as a list, and the datasets still record it so.
        let json = if hotfixes.is_empty() {
            "[]".to_owned()
        } else {
            serde_json::to_string(&hotfixes)?
        };
        tokio::fs::write(Db2Directory::hotfixes_path(directory), json).await?;

        Ok(())
    }

    /// Streams a response to a file, since ItemSparse alone is ~50 MB, and returns its hotfix time.
    async fn save(&self, path: &str, file: &Path) -> laravel::Result<Option<String>> {
        with_attempts(&DOWNLOAD, path, || async {
            let response = self.request(path).stream().await.map_err(fatal)?;
            let hotfix = response
                .header(HOTFIX_HEADER)
                .filter(|time| !time.is_empty())
                .map(str::to_owned);
            let mut writer = tokio::fs::File::create(file).await.map_err(fatal)?;
            let mut chunks = response.chunks();

            while let Some(chunk) = chunks.try_next().await.map_err(Failure::Interrupted)? {
                writer.write_all(&chunk).await.map_err(fatal)?;
            }

            writer.flush().await.map_err(fatal)?;

            Ok(hotfix)
        })
        .await
    }

    fn request(&self, path: &str) -> PendingRequest {
        self.http
            .get(format!("{}{path}", self.base_url))
            .retry(4, Backoff::exponential(2.seconds()))
            .retry_when(|error, _attempt| match error {
                Error::Connection(_) => true,
                Error::Status(response) => response.server_error() || response.status() == 429,
                _ => false,
            })
    }
}

/// Runs `attempt` until it succeeds, retrying one that was interrupted or ran past the deadline.
async fn with_attempts<T, F: Future<Output = Result<T, Failure>>>(
    attempts: &Attempts,
    label: &str,
    mut attempt: impl FnMut() -> F,
) -> laravel::Result<T> {
    let mut made = 0;

    loop {
        made += 1;

        let reason = match task::timeout(attempts.deadline, attempt()).await {
            Ok(Ok(value)) => return Ok(value),
            Ok(Err(Failure::Fatal(error))) => return Err(error),
            Ok(Err(Failure::Interrupted(error))) => error.to_string(),
            Err(_) => format!("it took longer than {:?}", attempts.deadline),
        };

        if made == attempts.count {
            return Err(laravel::Error::msg(format!(
                "Gave up on {label} after {made} attempts, as {reason}."
            )));
        }

        task::sleep(attempts.backoff).await;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    const QUICK: Attempts = Attempts {
        count: 3,
        deadline: Duration::from_millis(20),
        backoff: Duration::ZERO,
    };

    #[tokio::test]
    async fn retries_an_attempt_that_outlasts_the_deadline() {
        let made = AtomicU32::new(0);

        let value = with_attempts(&QUICK, "/db2/Item/csv", || async {
            if made.fetch_add(1, Ordering::SeqCst) == 0 {
                std::future::pending::<()>().await;
            }

            Ok("done")
        })
        .await
        .unwrap();

        assert_eq!(value, "done");
        assert_eq!(made.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn gives_up_after_the_last_attempt() {
        let made = AtomicU32::new(0);

        let error = with_attempts(&QUICK, "/db2/Item/csv", || async {
            made.fetch_add(1, Ordering::SeqCst);
            std::future::pending::<Result<(), Failure>>().await
        })
        .await
        .unwrap_err();

        assert_eq!(made.load(Ordering::SeqCst), 3);
        assert_eq!(
            error.to_string(),
            "Gave up on /db2/Item/csv after 3 attempts, as it took longer than 20ms."
        );
    }

    #[tokio::test]
    async fn fails_at_once_on_a_fatal_error() {
        let made = AtomicU32::new(0);

        let error = with_attempts(&QUICK, "/db2/Item/csv", || async {
            made.fetch_add(1, Ordering::SeqCst);
            Err::<(), _>(Failure::Fatal(laravel::Error::msg("disk full")))
        })
        .await
        .unwrap_err();

        assert_eq!(made.load(Ordering::SeqCst), 1);
        assert_eq!(error.to_string(), "disk full");
    }
}
