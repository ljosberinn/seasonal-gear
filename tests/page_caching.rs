use laravel::testing::prelude::*;

#[laravel::test]
async fn pages_are_revalidated_by_browsers(app: Application) {
    let response = app.get("/robots.txt").await;
    response
        .assert_ok()
        .assert_header("cache-control", "public, must-revalidate, max-age=0")
        .assert_header_missing("set-cookie");
    let etag = response.header("etag").expect("an etag").to_owned();

    app.get("/robots.txt")
        .header("if-none-match", &etag)
        .await
        .assert_status(304);
}

#[laravel::test]
async fn pages_are_compressed_for_browsers_that_accept_it(app: Application) {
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
