use laravel::http::{Next, middleware};
use laravel::prelude::*;

/// Vite fingerprints these file names, so browsers can keep them across deployments.
const FINGERPRINTED: &str = "public, max-age=31536000, immutable";

/// Other files keep their names across deployments, so browsers get a day and the CDN, which
/// Vercel empties per deployment, gets a year.
const UNFINGERPRINTED: &str = "public, max-age=86400";
const CDN_MAX_AGE: &str = "max-age=31536000";

#[middleware]
pub async fn cache_static_files(request: Request, next: Next) -> Response {
    let path = request.path().to_owned();
    let response = next.run(request).await;

    if response.status() != StatusCode::OK {
        return response;
    }

    if path.starts_with("/build/assets/") {
        return response
            .with_header("cache-control", FINGERPRINTED)
            .with_header("vercel-cdn-cache-control", CDN_MAX_AGE);
    }

    if path.starts_with("/build/")
        || path.starts_with("/images/")
        || matches!(path.as_str(), "/favicon.ico" | "/logo.jpg" | "/logo-large.jpg")
    {
        return response
            .with_header("cache-control", UNFINGERPRINTED)
            .with_header("vercel-cdn-cache-control", CDN_MAX_AGE);
    }

    response
}
