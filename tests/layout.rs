use laravel::testing::prelude::*;

fn with_ptr() -> Application {
    app::testing::configure()
        .with_env("GEAR_PTR_DATA_PATH", "tests/fixtures/ptr.json")
        .create()
}

fn with_stale_ptr() -> Application {
    app::testing::configure()
        .with_env("GEAR_PTR_DATA_PATH", "tests/fixtures/ptr-live.json")
        .create()
}

#[laravel::test]
async fn pages_render_inside_the_layout(app: Application) {
    app.get("/retail")
        .await
        .assert_ok()
        .assert_see("<title>Seasonal Gear</title>")
        .assert_see("Build 12.1.5.70961")
        .assert_see(r#"<a href="http://localhost/retail" aria-current="page""#)
        .assert_see(r#"<a href="http://localhost/retail/statistics" class="#)
        .assert_see(r#"<a href="http://localhost/forever" class="#)
        .assert_see("View Source")
        .assert_dont_see("http://localhost/ptr");
}

#[laravel::test]
async fn pages_name_the_public_url_as_canonical() {
    let app = app::testing::configure()
        .with_env("APP_URL", "https://seasonal-gear.web.app")
        .create();

    app.get("/retail?slot=head")
        .header("host", "seasonal-gear-184700642941.us-east1.run.app")
        .await
        .assert_ok()
        .assert_see_html(r#"<link rel="canonical" href="https://seasonal-gear.web.app/retail?slot=head">"#)
        .assert_see_html(r#"<meta property="og:url" content="https://seasonal-gear.web.app/retail?slot=head">"#);
}

#[laravel::test]
async fn deployed_pages_show_when_they_were_built() {
    let app = app::testing::configure()
        .with_env("BUILT_AT", "2026-12-08T23:27:49+01:00")
        .create();

    app.get("/retail")
        .await
        .assert_ok()
        .assert_see_html(r#"<time datetime="2026-12-08T22:27:49+00:00" data-relative-time="Built""#);
}

#[laravel::test]
async fn local_pages_show_no_build_time(app: Application) {
    app.get("/retail")
        .await
        .assert_ok()
        .assert_dont_see_html("data-relative-time=\"Built\"");
}

#[laravel::test]
async fn game_version_pages_offer_the_collection(app: Application) {
    app.get("/retail")
        .await
        .assert_ok()
        .assert_see_html(r#"data-collection-version="retail""#)
        .assert_see_html(r#"<dialog id="collection""#);

    app.get("/retail/statistics/instances/1320")
        .await
        .assert_ok()
        .assert_see_html(r#"<dialog id="collection""#);

    // Forever has no upgrade tracks to collect at
    app.get("/forever")
        .await
        .assert_ok()
        .assert_dont_see_html("data-collection-version")
        .assert_dont_see_html(r#"<dialog id="collection""#);
}

#[laravel::test]
async fn header_and_footer_match_the_page_width(app: Application) {
    app.get("/retail").await.assert_ok().assert_dont_see_html("max-w-4xl");
}

#[laravel::test]
async fn whitespace_between_tags_is_collapsed(app: Application) {
    app.get("/retail")
        .await
        .assert_ok()
        .assert_see_html("<head>\n<meta charset=\"utf-8\">")
        .assert_dont_see(">\n        <");
}

#[laravel::test]
async fn missing_ptr_redirects_to_retail(app: Application) {
    app.get("/ptr?slot=head")
        .await
        .assert_status(302)
        .assert_redirect_to("http://localhost/retail?slot=head");
}

#[laravel::test(app = with_stale_ptr)]
async fn ptr_of_a_live_patch_redirects_to_retail(app: Application) {
    app.get("/ptr").await.assert_redirect_to("http://localhost/retail");
}

#[laravel::test(app = with_ptr)]
async fn ptr_pages_are_marked_as_ptr(app: Application) {
    app.get("/ptr")
        .await
        .assert_ok()
        .assert_see("<title>PTR | Seasonal Gear</title>")
        .assert_see("Build 12.1.7.71087")
        .assert_see(r#"<a href="http://localhost/ptr" aria-current="page""#)
        .assert_see(r#"<a href="http://localhost/ptr/statistics" class="#);

    app.get("/retail")
        .await
        .assert_ok()
        .assert_see(r#"<a href="http://localhost/ptr" class="#);
}
