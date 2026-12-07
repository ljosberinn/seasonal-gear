use laravel::config::Section;
use laravel::config::app::App;
use laravel::container::Inject;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::gear::GearCatalogs;

/// Shares what `components.layout` needs on every page.
#[middleware]
pub async fn share_layout(app: Section<App>, catalogs: Inject<GearCatalogs>, request: Request, next: Next) -> Response {
    let query = request
        .uri()
        .query()
        .map(|query| format!("?{query}"))
        .unwrap_or_default();
    // From APP_URL rather than the request, because Firebase Hosting and Cloud Run serve the same
    // pages on several hosts and search engines should index only the public one.
    laravel::view::share("canonical_url", format!("{}{}{query}", app.url, request.path()));
    laravel::view::share("game_versions", catalogs.available());

    next.run(request).await
}
