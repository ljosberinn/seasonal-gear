use laravel::testing::prelude::*;

fn deployed() -> Application {
    app::testing::configure()
        .with_env("K_REVISION", "seasonal-gear-00042-abc")
        .create()
}

#[laravel::test(app = deployed)]
async fn pages_are_tagged_with_the_deployment_cached_on_the_cdn_and_revalidated_by_browsers(app: Application) {
    app.get("/retail")
        .await
        .assert_ok()
        .assert_header("cache-control", "public, max-age=0, must-revalidate, s-maxage=86400")
        .assert_header("etag", "W/\"seasonal-gear-00042-abc\"")
        .assert_header_missing("set-cookie");

    app.get("/retail")
        .header("if-none-match", "\"seasonal-gear-00042-abc\"")
        .await
        .assert_status(304)
        .assert_header("etag", "W/\"seasonal-gear-00042-abc\"")
        .assert_header("cache-control", "public, max-age=0, must-revalidate, s-maxage=86400");
}

#[laravel::test(app = deployed)]
async fn an_earlier_deployment_gets_the_page(app: Application) {
    app.get("/retail")
        .header("if-none-match", "W/\"seasonal-gear-00041-xyz\"")
        .await
        .assert_ok();
}

#[laravel::test(app = deployed)]
async fn errors_and_redirects_are_not_tagged(app: Application) {
    app.get("/bard").await.assert_not_found().assert_header_missing("etag");
    app.get("/").await.assert_status(302).assert_header_missing("etag");
}

#[laravel::test]
async fn pages_are_not_tagged_outside_a_deployment(app: Application) {
    app.get("/retail")
        .await
        .assert_ok()
        .assert_header("cache-control", "public, max-age=0, must-revalidate, s-maxage=86400")
        .assert_header_missing("etag");
}

#[laravel::test]
async fn pages_are_compressed_for_browsers_that_accept_it(app: Application) {
    app.get("/retail")
        .header("accept-encoding", "gzip, deflate, br, zstd")
        .await
        .assert_ok()
        .assert_header("content-encoding", "br");

    app.get("/retail")
        .header("accept-encoding", "gzip")
        .await
        .assert_ok()
        .assert_header("content-encoding", "gzip");

    app.get("/retail")
        .await
        .assert_ok()
        .assert_header_missing("content-encoding");
}
