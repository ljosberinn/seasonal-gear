use laravel::axum::Extension;
use laravel::container::Inject;
use laravel::view::{View, data, view};

use crate::gear::{GameVersion, GearCatalogs};

pub async fn index(Extension(version): Extension<GameVersion>, catalogs: Inject<GearCatalogs>) -> View {
    view("gear.index", data! { build => catalogs.build(version) })
}
