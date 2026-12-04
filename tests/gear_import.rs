use std::path::PathBuf;

use app::import::db2::Db2Directory;
use app::import::wago::WagoClient;
use app::import::wowhead::WowheadClient;
use laravel::http::client::{self, Request};
use laravel::testing::prelude::*;
use serde_json::json;

const USER_AGENT: &str = "seasonal-gear (+https://github.com/ljosberinn/seasonal-gear)";

/// A path in the system's temp directory that's removed again when the test ends.
struct TempPath(PathBuf);

impl TempPath {
    fn new(name: &str) -> Self {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();

        Self(std::env::temp_dir().join(format!("{name}-{unique}")))
    }
}

impl Drop for TempPath {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fake_builds() -> client::HttpFake {
    client::fake().with(
        "*/api/builds/latest",
        json!({
            "wow": { "version": "12.1.5.70961" },
            "wowt": { "version": "12.1.5.71200" },
            "wowxptr": { "version": "12.1.5.70340" },
        }),
    )
}

#[laravel::test]
async fn deletes_the_ptr_dataset_and_its_hotfixes_when_no_ptr_is_ahead(app: Application) {
    let http = fake_builds();
    let output = TempPath::new("ptr.json");
    let hotfixes = TempPath(output.0.with_extension("hotfixes.json"));
    std::fs::write(&output.0, r#"{"build":"12.1.7.71087"}"#).unwrap();
    std::fs::write(&hotfixes.0, r#"{"ItemSparse":"2026-11-26 04:47:19"}"#).unwrap();

    app.command_args(["gear:import", "--ptr", "--output", output.0.to_str().unwrap()])
        .await
        .assert_successful()
        .assert_error_output_contains("No PTR build is ahead of live 12.1.5.70961.");

    assert!(!output.0.exists());
    assert!(!hotfixes.0.exists());
    http.assert_sent_count(1);
}

#[laravel::test]
async fn reports_no_ptr_without_a_dataset_to_delete(app: Application) {
    let _http = fake_builds();
    let output = TempPath::new("ptr.json");

    app.command_args(["gear:import", "--ptr", "--output", output.0.to_str().unwrap()])
        .await
        .assert_successful()
        .assert_error_output_contains("No PTR build is ahead of live 12.1.5.70961.");

    assert!(!output.0.exists());
}

#[laravel::test]
async fn identifies_the_repository_in_requests(app: Application) {
    let http = client::fake().with("*/api/builds/latest", json!({ "wow": { "version": "12.1.5.70961" } }));
    let wago = app.resolve::<WagoClient>().await;

    assert_eq!(wago.latest_live_build().await.unwrap(), "12.1.5.70961");
    http.assert_sent(|request: &Request| request.has_header("user-agent", USER_AGENT));
}

#[laravel::test]
async fn reads_the_latest_build_of_the_requested_product(app: Application) {
    let _http = client::fake().with(
        "*/api/builds/latest",
        json!({ "wow": { "version": "12.1.5.70961" }, "wowf": { "version": "1.60.1.71139" } }),
    );
    let wago = app.resolve::<WagoClient>().await;

    assert_eq!(wago.latest_build("wowf").await.unwrap(), "1.60.1.71139");
}

#[laravel::test]
async fn reads_every_products_latest_build(app: Application) {
    let _http = client::fake().with(
        "*/api/builds/latest",
        json!({ "wow": { "version": "12.1.5.70961" }, "wowt": { "version": "12.1.7.71087" }, "wowx": {} }),
    );
    let builds = app.resolve::<WagoClient>().await.latest_builds().await.unwrap();

    assert_eq!(
        builds.into_iter().collect::<Vec<_>>(),
        [
            ("wow".to_owned(), "12.1.5.70961".to_owned()),
            ("wowt".to_owned(), "12.1.7.71087".to_owned()),
        ]
    );
}

#[laravel::test]
async fn records_the_hotfix_times_of_downloaded_tables(app: Application) {
    let _http = client::fake()
        .with(
            "*/db2/ItemSparse/csv*",
            client::response()
                .body("ID")
                .header("X-Hotfix-Modified-At", "2026-11-18 08:40:18"),
        )
        .with("*/db2/Item/csv*", "ID")
        .with("*/api/casc/*", "Level");
    let directory = TempPath::new("wago");

    app.resolve::<WagoClient>()
        .await
        .download(
            "1.60.1.71139",
            &directory.0,
            &["ItemSparse", "Item"],
            &[("combat_ratings_by_level", 1_391_669)],
        )
        .await
        .unwrap();

    let hotfixes = Db2Directory::new(&directory.0).hotfixes().unwrap();
    assert_eq!(
        hotfixes.into_iter().collect::<Vec<_>>(),
        [("ItemSparse".to_owned(), "2026-11-18 08:40:18".to_owned())]
    );
    assert!(directory.0.join("gt_combat_ratings_by_level.txt").exists());
}

#[laravel::test]
async fn keeps_the_icon_key_wowhead_serves_for_the_requested_achievements(app: Application) {
    let http = client::fake().with(
        "*/data/achievement-names",
        json!([
            { "id": 63521, "icon": "8039569", "name_enus": "The Venomous Abyss" },
            { "id": 61508, "icon": "INV_Achievement_Dungeon_VoidscarArena", "name_enus": "Voidscar Arena" },
            { "id": 61639, "icon": "inv_achievement_dungeon_maisarahills", "name_enus": "Maisara Caverns" },
            { "id": 2, "icon": null, "name_enus": "Iconless" },
        ]),
    );

    let icons = app
        .resolve::<WowheadClient>()
        .await
        .achievement_icons(None, &[63521, 61508, 2, 1, 63521])
        .await;

    assert_eq!(icons.len(), 2);
    assert_eq!(icons[&63521], "8039569");
    assert_eq!(icons[&61508], "inv_achievement_dungeon_voidscararena");
    http.assert_sent_count(1);
    http.assert_sent(|request: &Request| {
        request.url() == "https://nether.wowhead.com/data/achievement-names"
            && request.has_header("user-agent", USER_AGENT)
    });
}

#[laravel::test]
async fn reads_achievement_icons_from_the_ptr_data_environment(app: Application) {
    let http = client::fake().with(
        "*/ptr-2/data/achievement-names",
        json!([{ "id": 64522, "icon": "8572854", "name_enus": "The Worldcore" }]),
    );

    let icons = app
        .resolve::<WowheadClient>()
        .await
        .achievement_icons(Some("ptr-2"), &[64522])
        .await;

    assert_eq!(icons[&64522], "8572854");
    http.assert_sent(|request: &Request| request.url() == "https://nether.wowhead.com/ptr-2/data/achievement-names");
}

#[laravel::test]
async fn resolves_no_icons_when_wowhead_fails(app: Application) {
    let _http = client::fake().with("*/data/achievement-names", 503);

    let icons = app
        .resolve::<WowheadClient>()
        .await
        .achievement_icons(None, &[63521])
        .await;

    assert!(icons.is_empty());
}
