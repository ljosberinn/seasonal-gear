use laravel::http::middleware::CacheHeaders;
use laravel::prelude::*;

use crate::gear::GameVersion;
use crate::http::handlers::{forever, gear, home, legacy, sitemap, statistics};
use crate::http::middleware::{serve_game_version, share_layout};

pub fn routes(route: &mut Router) {
    // Pages only change when a deployment ships a new dataset or new code, which browsers can't
    // see, so they revalidate every time and get a 304 while the page is unchanged.
    let revalidate = CacheHeaders::new()
        .public()
        .max_age(0.seconds())
        .must_revalidate()
        .etag();

    route.middleware(revalidate).group(|route| {
        route.get("/", home::show);
        route.get("/sitemap.xml", sitemap::sitemap);
        route.get("/robots.txt", sitemap::robots);

        route.middleware(share_layout).group(|route| {
            // a group per version, since the router has no parameter constraints and a
            // `{game_version}` segment would catch every other path
            for version in GameVersion::ALL {
                route
                    .prefix(&format!("/{}", version.value()))
                    .middleware(serve_game_version(version))
                    .group(|route| {
                        route.get("/statistics", statistics::index);
                        route.get("/statistics/instances/{instance}", statistics::instance);
                        route.get("/statistics/{class}/{spec}", statistics::spec);
                        route.get("/{class?}/{spec?}", gear::index);
                    });
            }

            route.get("/forever", forever::index);
        });

        route.fallback(legacy::redirect_to_retail);
    });
}
