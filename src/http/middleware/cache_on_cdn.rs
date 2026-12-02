use laravel::http::middleware::CacheHeaders;
use laravel::http::{IntoMiddleware, Method, Next, middleware};
use laravel::prelude::*;

/// A year, the longest Vercel keeps a response.
const CDN_MAX_AGE: u32 = 31_536_000;

/// Pages only change when a deployment ships a new dataset or new code, and Vercel keys its CDN
/// cache by deployment, so the CDN can keep a page for its maximum lifetime. Browsers can't see
/// deployments, so they revalidate every time and get a 304 while the page is unchanged.
pub fn cache_on_cdn() -> impl IntoMiddleware {
    (
        CacheHeaders::new()
            .public()
            .max_age(0.seconds())
            .must_revalidate()
            .etag(),
        vercel_cdn_cache_control,
    )
}

/// Vercel reads this header ahead of Cache-Control and doesn't forward it to the browser.
#[middleware]
async fn vercel_cdn_cache_control(request: Request, next: Next) -> Response {
    let cacheable = matches!(*request.method(), Method::GET | Method::HEAD);
    let response = next.run(request).await;

    if !cacheable || response.status() != StatusCode::OK {
        return response;
    }

    response.with_header("vercel-cdn-cache-control", format!("max-age={CDN_MAX_AGE}"))
}
