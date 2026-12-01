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
        .assert_redirect_to("http://localhost/retail?slot=head")
        .assert_header_missing("vercel-cdn-cache-control");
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
