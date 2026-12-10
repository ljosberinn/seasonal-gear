use laravel::testing::prelude::*;

const META: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) \
    Chrome/145.0.0.0 Safari/537.36 (compatible; meta-externalagent/1.1 \
    (+https://developers.facebook.com/docs/sharing/webmasters/crawler))";

#[laravel::test]
async fn crawlers_that_ignore_robots_txt_are_turned_away(app: Application) {
    app.get("/retail?slot=head")
        .header("user-agent", META)
        .await
        .assert_forbidden();

    app.get("/retail").header("user-agent", META).await.assert_forbidden();
}

#[laravel::test]
async fn crawlers_that_ignore_robots_txt_may_still_read_it(app: Application) {
    app.get("/robots.txt").header("user-agent", META).await.assert_ok();
}

#[laravel::test]
async fn other_agents_get_the_page(app: Application) {
    app.get("/retail?slot=head")
        .header(
            "user-agent",
            "facebookexternalhit/1.1 (+http://www.facebook.com/externalhit_uatext.php)",
        )
        .await
        .assert_ok();
}
