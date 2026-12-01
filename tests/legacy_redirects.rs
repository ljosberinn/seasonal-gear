use laravel::testing::prelude::*;

#[laravel::test]
async fn retail_pages_moved_permanently_under_retail(app: Application) {
    for (from, to) in [
        ("/paladin", "/retail/paladin"),
        ("/death-knight/blood?slot=head", "/retail/death-knight/blood?slot=head"),
        ("/statistics", "/retail/statistics"),
        ("/statistics/instances/1320", "/retail/statistics/instances/1320"),
        ("/statistics/mage/frost", "/retail/statistics/mage/frost"),
    ] {
        app.get(from)
            .await
            .assert_status(301)
            .assert_redirect_to(format!("http://localhost{to}"));
    }
}

#[laravel::test]
async fn unknown_root_paths_are_not_found(app: Application) {
    app.get("/tinker").await.assert_not_found();
    app.get("/statisticsx").await.assert_not_found();
    app.get("/Paladin").await.assert_not_found();
}
