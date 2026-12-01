use laravel::prelude::*;

/// Served from here rather than public/ because the Sitemap line needs an absolute URL on whichever host serves it.
pub async fn robots() -> Response {
    let body = format!(
        "User-agent: *\nDisallow:\n\nSitemap: {}\n",
        laravel::url::to("/sitemap.xml")
    );

    Response::new(body).with_header("content-type", "text/plain; charset=utf-8")
}
