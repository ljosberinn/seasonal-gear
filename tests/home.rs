use laravel::testing::prelude::*;

#[laravel::test]
async fn home_redirects_to_retail_and_keeps_the_query(app: Application) {
    app.get("/?slot=head&stats[]=haste")
        .await
        .assert_status(302)
        .assert_redirect_to("http://localhost/retail?slot=head&stats[]=haste")
        .assert_header_missing("vercel-cdn-cache-control");
}

#[laravel::test]
async fn health_check_responds(app: Application) {
    app.get("/up").await.assert_ok();
}
