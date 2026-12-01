use laravel::testing::prelude::*;

#[laravel::test]
async fn robots_points_crawlers_to_the_sitemap(app: Application) {
    app.get("/robots.txt")
        .await
        .assert_ok()
        .assert_header("content-type", "text/plain; charset=utf-8")
        .assert_see("Sitemap: http://localhost/sitemap.xml");
}
