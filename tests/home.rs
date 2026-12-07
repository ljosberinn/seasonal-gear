use laravel::testing::prelude::*;

#[laravel::test]
async fn home_redirects_to_retail_and_keeps_the_query(app: Application) {
    app.get("/?slot=head&stats=haste")
        .await
        .assert_status(302)
        .assert_redirect_to("http://localhost/retail?slot=head&stats=haste");
}

fn production() -> Application {
    app::testing::configure().with_env("APP_ENV", "production").create()
}

#[laravel::test(app = production)]
async fn any_host_is_served_in_production(app: Application) {
    app.get("/robots.txt")
        .header("host", "pr-7---seasonal-gear-184700642941.us-east1.run.app")
        .await
        .assert_ok()
        .assert_see("Sitemap: http://pr-7---seasonal-gear-184700642941.us-east1.run.app/sitemap.xml");
}

#[laravel::test]
async fn health_check_responds(app: Application) {
    app.get("/up").await.assert_ok();
}
