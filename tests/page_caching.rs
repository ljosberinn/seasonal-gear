use laravel::testing::prelude::*;

#[laravel::test]
async fn pages_are_cacheable_on_the_cdn_and_revalidated_by_browsers(app: Application) {
    let response = app.get("/robots.txt").await;
    response
        .assert_ok()
        .assert_header("vercel-cdn-cache-control", "max-age=31536000")
        .assert_header("cache-control", "public, must-revalidate, max-age=0")
        .assert_header_missing("set-cookie");
    let etag = response.header("etag").expect("an etag").to_owned();

    app.get("/robots.txt")
        .header("if-none-match", &etag)
        .await
        .assert_status(304)
        .assert_header_present("vercel-cdn-cache-control");
}

#[laravel::test]
async fn errors_are_not_cached(app: Application) {
    app.get("/bard")
        .await
        .assert_not_found()
        .assert_header_missing("vercel-cdn-cache-control");
}
