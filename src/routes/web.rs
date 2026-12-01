use laravel::prelude::*;

use crate::http::handlers::{home, sitemap};
use crate::http::middleware;

pub fn routes(route: &mut Router) {
    route.middleware(middleware::cache_on_cdn()).group(|route| {
        route.get("/", home::show);
        route.get("/robots.txt", sitemap::robots);
    });
}
