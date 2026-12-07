use laravel::testing::prelude::*;

#[laravel::test]
async fn unfingerprinted_files_are_cached_briefly_by_browsers(app: Application) {
    app.get("/favicon.ico")
        .await
        .assert_ok()
        .assert_header("cache-control", "public, max-age=86400");

    app.get("/images/game-versions/retail.webp")
        .await
        .assert_ok()
        .assert_header("cache-control", "public, max-age=86400");
}

#[laravel::test]
async fn missing_files_are_not_cached(app: Application) {
    app.get("/build/assets/missing.css")
        .await
        .assert_not_found()
        .assert_header_missing("cache-control");
}
