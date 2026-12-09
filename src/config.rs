use std::path::PathBuf;

use laravel::config::Section;
use laravel::config::app::App;
use laravel::time::Timestamp;

use crate::gear::GameVersion;

/// Where `gear:import` writes each game version's dataset, relative to the application's base path,
/// and the services it imports from. The datasets default to `resources/data/gear.json` and
/// `resources/data/ptr.json`.
#[derive(Clone, Debug, Section)]
pub struct Gear {
    #[env("GEAR_DATA_PATH")]
    pub data_path: Option<String>,
    #[env("GEAR_PTR_DATA_PATH")]
    pub ptr_data_path: Option<String>,
    #[env(
        "GEAR_USER_AGENT",
        default = "seasonal-gear (+https://github.com/ljosberinn/seasonal-gear)"
    )]
    pub user_agent: String,
    #[env("WAGO_BASE_URL", default = "https://wago.tools")]
    pub wago_base_url: String,
    #[env("WAGO_CONCURRENCY", default = 6)]
    pub wago_concurrency: usize,
    /// Wowhead's achievement data names icons the way wow.zamimg.com serves them: by name
    /// once Wowhead knows it, by file data ID before that. The client listfile can't tell the two
    /// apart.
    #[env("WOWHEAD_BASE_URL", default = "https://nether.wowhead.com")]
    pub wowhead_base_url: String,
}

impl Gear {
    pub fn dataset_path(&self, app: &App, version: GameVersion) -> PathBuf {
        let (configured, default) = match version {
            GameVersion::Retail => (&self.data_path, "data/gear.json"),
            GameVersion::Ptr => (&self.ptr_data_path, "data/ptr.json"),
        };

        configured
            .as_ref()
            .map_or_else(|| app.resource_path(default), |path| app.base_path.join(path))
    }
}

/// The running deployment. Cloud Run names a new revision for every deploy and sets `K_REVISION`
/// in its instances; nothing sets either variable locally.
#[derive(Clone, Debug, Section)]
pub struct Deployment {
    #[env("K_REVISION")]
    pub revision: Option<String>,
    /// The deployed commit's time, baked into the image by the Dockerfile. A file's mtime can't
    /// stand in: Docker reuses a cached layer, timestamps and all, when its content is unchanged.
    #[env("BUILT_AT")]
    pub built_at: Option<Timestamp>,
}

/// Where `forever:import` writes the WoW Forever dataset, relative to the application's base path.
/// It defaults to `resources/data/forever.json`.
#[derive(Clone, Debug, Section)]
pub struct Forever {
    #[env("FOREVER_DATA_PATH")]
    pub data_path: Option<String>,
}

impl Forever {
    /// wago.tools product.
    pub const PRODUCT: &str = "wowf";

    pub fn dataset_path(&self, app: &App) -> PathBuf {
        self.data_path.as_ref().map_or_else(
            || app.resource_path("data/forever.json"),
            |path| app.base_path.join(path),
        )
    }
}
