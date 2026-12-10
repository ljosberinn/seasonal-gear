use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use laravel::http::layer;
use tower_http::compression::CompressionLayer;

use crate::http::middleware::{block_crawlers, cache_static_files, collapse_html_whitespace};
use crate::{routes, view};

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        // Nothing reads a session or the cache, so neither may depend on a store or a database.
        .with_envs([("SESSION_DRIVER", "memory"), ("CACHE_STORE", "memory")])
        .with_config(|config, env| {
            // Deployments don't set APP_NAME, so the framework's "Laravel" would title every page.
            if env.get::<String>("APP_NAME").is_none() {
                config.app.name = "Seasonal Gear".to_owned();
            }
        })
        .with_routing(|routing, _| {
            // Outside the `web` group: nothing reads a session and there are no forms, and a shared
            // cache won't store a response that sets a cookie.
            routing.routes(routes::web::routes).health("/up");
        })
        .with_middleware(|middleware, _| {
            // Cloud Run terminates TLS in front of the container; without this, generated URLs use http://.
            middleware.trust_proxies(["*"]);
            // PR previews get their own run.app hosts, and Cloud Run only routes hosts it serves anyway.
            middleware.trust_hosts(["*"]);
            // No CDN sits in front of Cloud Run to compress for us. First, so it compresses the
            // body the other middleware produce.
            middleware.append(layer(CompressionLayer::new()));
            middleware.append(block_crawlers);
            middleware.append(cache_static_files);
            middleware.append(collapse_html_whitespace);
        })
        .with_views(view::configure)
}

pub fn create() -> Application {
    configure().create()
}
