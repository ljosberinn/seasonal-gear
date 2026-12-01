use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use laravel::config::Section;
use laravel::config::app::App;
use laravel::container::singleton;
use serde::Deserialize;

use super::{GameVersion, is_patch_ahead};
use crate::config::Gear;

/// The datasets of each game version, read once since they only change with a deployment.
#[derive(Debug)]
pub struct GearCatalogs {
    retail: Catalog,
    ptr: Option<Catalog>,
}

#[derive(Debug, Deserialize)]
struct Catalog {
    build: String,
}

impl GearCatalogs {
    /// The PTR's dataset is optional, since it's only imported while a PTR runs.
    pub async fn load(retail: &Path, ptr: &Path) -> laravel::Result<Self> {
        let ptr = match tokio::fs::read(ptr).await {
            Ok(json) => Some(serde_json::from_slice(&json)?),
            Err(error) if error.kind() == ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };

        Ok(Self {
            retail: serde_json::from_slice(&tokio::fs::read(retail).await?)?,
            ptr,
        })
    }

    /// The game build the version's dataset was imported from, such as `12.1.5.70961`.
    pub fn build(&self, version: GameVersion) -> Option<&str> {
        self.catalog(version).map(|catalog| catalog.build.as_str())
    }

    /// PTR stays hidden unless its dataset is a patch ahead of Retail's, which also covers a stale
    /// `ptr.json` left behind after the patch went live.
    pub fn is_available(&self, version: GameVersion) -> bool {
        match version {
            GameVersion::Retail => true,
            GameVersion::Ptr => self
                .ptr
                .as_ref()
                .is_some_and(|ptr| is_patch_ahead(&ptr.build, &self.retail.build)),
        }
    }

    pub fn available(&self) -> Vec<GameVersion> {
        GameVersion::ALL
            .into_iter()
            .filter(|version| self.is_available(*version))
            .collect()
    }

    fn catalog(&self, version: GameVersion) -> Option<&Catalog> {
        match version {
            GameVersion::Retail => Some(&self.retail),
            GameVersion::Ptr => self.ptr.as_ref(),
        }
    }
}

#[singleton]
async fn gear_catalogs(gear: Section<Gear>, app: Section<App>) -> laravel::Result<GearCatalogs> {
    let path = |configured: &Option<String>, default: &str| -> PathBuf {
        configured
            .as_ref()
            .map_or_else(|| app.resource_path(default), |path| app.base_path.join(path))
    };

    GearCatalogs::load(
        &path(&gear.data_path, "data/gear.json"),
        &path(&gear.ptr_data_path, "data/ptr.json"),
    )
    .await
}
