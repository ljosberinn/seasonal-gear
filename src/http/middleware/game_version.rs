use laravel::container::Inject;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::gear::{GameVersion, GearCatalogs};

/// Serves a gear or statistics route from its game version's dataset. Handlers read the version
/// as an `Extension<GameVersion>`, and views as `game_version`.
#[middleware]
pub async fn serve_game_version(
    catalogs: Inject<GearCatalogs>,
    mut request: Request,
    next: Next,
    version: GameVersion,
) -> Response {
    if !catalogs.is_available(version) {
        // temporary, since the PTR returns with the next patch
        let rest = request
            .path()
            .strip_prefix(&format!("/{}", version.value()))
            .unwrap_or_default();
        let query = request
            .uri()
            .query()
            .map(|query| format!("?{query}"))
            .unwrap_or_default();
        let retail = GameVersion::Retail.value();

        return Response::new(Redirect::to(laravel::url::to(&format!("/{retail}{rest}{query}"))));
    }

    request.extensions_mut().insert(version);
    laravel::view::share("game_version", version);

    next.run(request).await
}
