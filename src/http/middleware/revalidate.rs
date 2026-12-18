use laravel::config::Section;
use laravel::http::{Method, Next, header, middleware};
use laravel::prelude::*;

use crate::config::Deployment;

/// Hosting's CDN keeps pages at the edge until the next production deploy, whose Hosting release
/// purges it. The day only bounds how long a deploy whose release failed serves stale pages.
const CACHE_CONTROL: &str = "public, max-age=0, must-revalidate, s-maxage=86400";

/// Pages only change when a deployment ships new data or code, which browsers can't see, so they
/// revalidate every time. One tag per deployment names every page's current version, so a
/// revalidation gets its 304 before the page renders. The framework's `CacheHeaders::etag` would
/// hash every rendered body instead, and skips those over 1 MB, which the gear pages are.
///
/// Without a deployment, as in local development, templates can change while the process runs,
/// so pages get no tag.
#[middleware]
pub async fn revalidate_per_deployment(deployment: Section<Deployment>, request: Request, next: Next) -> Response {
    let cacheable = matches!(*request.method(), Method::GET | Method::HEAD);
    // weak, since compression serves one version in several encodings
    let etag = deployment
        .revision
        .as_ref()
        .filter(|_| cacheable)
        .map(|revision| format!("W/\"{revision}\""));

    if let Some(etag) = &etag
        && request
            .header(header::IF_NONE_MATCH)
            .is_some_and(|tags| matches_etag(tags, etag))
    {
        return Response::default()
            .with_status(StatusCode::NOT_MODIFIED)
            .with_header(header::ETAG, etag.as_str())
            .with_header(header::CACHE_CONTROL, CACHE_CONTROL);
    }

    let response = next.run(request).await;
    if !cacheable || response.status() != StatusCode::OK {
        return response;
    }

    let response = response.with_header(header::CACHE_CONTROL, CACHE_CONTROL);
    match etag {
        Some(etag) => response.with_header(header::ETAG, etag),
        None => response,
    }
}

/// `If-None-Match` compares weakly, so a tag matches with or without its `W/` prefix.
fn matches_etag(tags: &str, etag: &str) -> bool {
    let etag = etag.trim_start_matches("W/");
    tags.split(',')
        .map(|tag| tag.trim().trim_start_matches("W/"))
        .any(|tag| tag == "*" || tag == etag)
}
