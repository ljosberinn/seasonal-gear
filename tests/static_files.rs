use laravel::testing::prelude::*;

#[laravel::test]
async fn unfingerprinted_files_are_cached_on_the_cdn_and_briefly_by_browsers(app: Application) {
    app.get("/favicon.ico")
        .await
        .assert_ok()
        .assert_header("cache-control", "public, max-age=86400")
        .assert_header("vercel-cdn-cache-control", "max-age=31536000");

    // every page shows these, so without CDN caching each view would reach the container
    app.get("/images/game-versions/retail.webp")
        .await
        .assert_ok()
        .assert_header("cache-control", "public, max-age=86400")
        .assert_header("vercel-cdn-cache-control", "max-age=31536000");
}

#[laravel::test]
async fn missing_files_are_not_cached(app: Application) {
    app.get("/build/assets/missing.css")
        .await
        .assert_not_found()
        .assert_header_missing("vercel-cdn-cache-control");
}
