use laravel::container::Inject;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::gear::GearCatalogs;

/// Shares what `components.layout` needs on every page.
#[middleware]
pub async fn share_layout(catalogs: Inject<GearCatalogs>, request: Request, next: Next) -> Response {
    let query = request
        .uri()
        .query()
        .map(|query| format!("?{query}"))
        .unwrap_or_default();
    laravel::view::share("current_url", laravel::url::to(&format!("{}{query}", request.path())));
    laravel::view::share("game_versions", catalogs.available());

    next.run(request).await
}
