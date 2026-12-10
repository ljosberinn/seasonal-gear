use std::collections::HashSet;

use laravel::testing::prelude::*;

fn with_ptr() -> Application {
    app::testing::configure()
        .with_env("GEAR_PTR_DATA_PATH", "tests/fixtures/ptr.json")
        .create()
}

async fn sitemap_urls(app: &Application) -> Vec<String> {
    let response = app.get("/sitemap.xml").await;
    response.assert_ok();

    response
        .text()
        .split("<loc>")
        .skip(1)
        .filter_map(|rest| rest.split_once("</loc>"))
        .map(|(url, _)| url.to_owned())
        .collect()
}

fn assert_unique(urls: &[String]) {
    let unique: HashSet<_> = urls.iter().collect();

    assert_eq!(unique.len(), urls.len(), "the sitemap lists a URL twice");
}

#[laravel::test]
async fn sitemap_lists_every_page_without_filters(app: Application) {
    app.get("/sitemap.xml")
        .await
        .assert_ok()
        .assert_header("content-type", "application/xml")
        .assert_see_html(r#"<?xml version="1.0" encoding="UTF-8"?>"#);

    let urls = sitemap_urls(&app).await;

    for expected in [
        "http://localhost/retail",
        "http://localhost/retail/paladin",
        "http://localhost/retail/paladin/protection",
        "http://localhost/retail/statistics",
        "http://localhost/retail/statistics/paladin/protection",
        "http://localhost/retail/statistics/instances/1320",
        "http://localhost/forever",
    ] {
        assert!(urls.iter().any(|url| url == expected), "{expected} is missing");
    }

    assert!(!urls.iter().any(|url| url.contains("/ptr")));
    assert_unique(&urls);
}

#[laravel::test(app = with_ptr)]
async fn sitemap_lists_ptr_pages_while_ptr_is_ahead(app: Application) {
    let urls = sitemap_urls(&app).await;

    for expected in [
        "http://localhost/ptr",
        "http://localhost/ptr/paladin/protection",
        "http://localhost/ptr/statistics/paladin/protection",
        "http://localhost/ptr/statistics/instances/1320",
        "http://localhost/retail/paladin/protection",
    ] {
        assert!(urls.iter().any(|url| url == expected), "{expected} is missing");
    }

    assert_unique(&urls);
}

#[laravel::test(app = with_ptr)]
async fn sitemap_urls_are_pages(app: Application) {
    // URLs of one route only differ in config keys and instance IDs, so one of each is enough
    let mut routes = HashSet::new();

    for url in sitemap_urls(&app).await {
        let path = url.trim_start_matches("http://localhost").to_owned();
        let route: Vec<&str> = path
            .split('/')
            .map(|segment| match segment {
                "" | "retail" | "ptr" | "statistics" | "instances" | "forever" => segment,
                _ => "_",
            })
            .collect();

        if routes.insert(route.join("/")) {
            app.get(&path).await.assert_ok();
        }
    }

    assert_eq!(routes.len(), 13, "{routes:?}");
}

#[laravel::test]
async fn robots_points_crawlers_to_the_sitemap(app: Application) {
    app.get("/robots.txt")
        .await
        .assert_ok()
        .assert_header("content-type", "text/plain; charset=utf-8")
        .assert_see("Sitemap: http://localhost/sitemap.xml");
}

#[laravel::test]
async fn robots_keeps_crawlers_off_filtered_pages(app: Application) {
    app.get("/robots.txt")
        .await
        .assert_ok()
        .assert_see("User-agent: *\nDisallow: /*?\n");
}
