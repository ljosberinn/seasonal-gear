use laravel::prelude::*;

use crate::gear::GameVersion;
use crate::http::handlers::{gear, home, legacy, sitemap};
use crate::http::middleware::{self, serve_game_version, share_layout};

pub fn routes(route: &mut Router) {
    route.middleware(middleware::cache_on_cdn()).group(|route| {
        route.get("/", home::show);
        route.get("/robots.txt", sitemap::robots);

        route.middleware(share_layout).group(|route| {
            // a group per version, since the router has no parameter constraints and a
            // `{game_version}` segment would catch every other path
            for version in GameVersion::ALL {
                route
                    .prefix(&format!("/{}", version.value()))
                    .middleware(serve_game_version(version))
                    .group(|route| {
                        route.get("/{class?}/{spec?}", gear::index);
                    });
            }
        });

        route.fallback(legacy::redirect_to_retail);
    });
}
