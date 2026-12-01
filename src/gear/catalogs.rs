use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::{GameVersion, GearCatalog, is_patch_ahead};
use crate::config::Gear;
use laravel::config::Section;
use laravel::config::app::App;
use laravel::container::singleton;

/// The datasets of each game version, read once since they only change with a deployment.
#[derive(Debug)]
pub struct GearCatalogs {
    retail: GearCatalog,
    ptr: Option<GearCatalog>,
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

    pub const fn get(&self, version: GameVersion) -> Option<&GearCatalog> {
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
