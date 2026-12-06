use laravel::testing::prelude::*;

const ALL_SOURCES: &str = "sources=raid&amp;sources=tier&amp;sources=dungeon&amp;sources=delve&amp;sources=world&amp;sources=crafted&amp;sources=fabled";

#[laravel::test]
async fn summary_covers_only_raid_tier_set_and_dungeon_items(app: Application) {
    app.get("/retail/statistics")
        .await
        .assert_ok()
        .assert_see_in_order(&[
            "Haste",
            "is the rarest secondary at 17% of items,",
            "Critical Strike",
            "the most common at 100%.",
        ])
        .assert_see_html(r#"href="http://localhost/retail/statistics/paladin/protection""#)
        .assert_see_html(r#"href="http://localhost/retail/statistics/instances/1320""#)
        .assert_see("Voidscar Arena");
}

#[laravel::test]
async fn summary_lists_raids_by_relevance_before_dungeons_by_name(app: Application) {
    let links: Vec<String> = [1320, 1317, 1324, 1309, 1313]
        .map(|id| format!(r#"href="http://localhost/retail/statistics/instances/{id}""#))
        .into();

    app.get("/retail/statistics")
        .await
        .assert_ok()
        .assert_see_in_order(&links.iter().map(String::as_str).collect::<Vec<_>>());
}

#[laravel::test]
async fn slot_counts_link_to_the_matching_gear(app: Application) {
    app.get("/retail/statistics")
        .await
        .assert_ok()
        .assert_see_html(r#"href="http://localhost/retail/paladin/protection?slot=head""#)
        // nothing from season content, so the link opens every source
        .assert_see_html(&format!(
            r#"href="http://localhost/retail/paladin/protection?slot=off-hand&amp;{ALL_SOURCES}""#
        ));

    app.get("/retail/statistics/paladin/protection")
        .await
        .assert_ok()
        .assert_see_html(r#"href="http://localhost/retail/paladin/protection?slot=head""#);
}

#[laravel::test]
async fn highlights_name_the_specs_with_the_fewest_and_most_items(app: Application) {
    app.get("/retail/statistics").await.assert_ok().assert_see_in_order(&[
        "icons/medium/",
        "has the fewest items",
        "icons/medium/",
        "the most",
        "can't fill every slot from season content.",
        "The most common gap is",
        "Two-Hand",
    ]);
}

#[laravel::test]
async fn source_breakdowns_leave_out_the_tier_set_column(app: Application) {
    for url in ["/retail/statistics", "/retail/statistics/paladin/protection"] {
        app.get(url)
            .await
            .assert_ok()
            .assert_see_in_order(&[
                r#"<th class="px-2 py-2">Raid</th>"#,
                r#"<th class="px-2 py-2">Dungeon</th>"#,
            ])
            .assert_dont_see_html(r#"<th class="px-2 py-2">Tier Set</th>"#);
    }
}

#[laravel::test]
async fn spec_page_breaks_down_slots(app: Application) {
    app.get("/retail/statistics/paladin/protection")
        .await
        .assert_ok()
        .assert_see("Protection Paladin")
        .assert_see_in_order(&["Head", "Off Hand"]);

    app.get("/retail/statistics/paladin/arcane").await.assert_not_found();
    app.get("/retail/statistics/tinker/arcane").await.assert_not_found();
}

#[laravel::test]
async fn previews_describe_the_statistics(app: Application) {
    app.get("/retail/statistics").await.assert_ok().assert_see(
        "spread across 40 specs, slots and secondary stats. Critical Strike is the most common secondary at 100%, Haste the rarest at 17%.",
    );

    app.get("/retail/statistics/paladin/protection")
        .await
        .assert_ok()
        .assert_see_html(r#"content="4 raid, tier set and dungeon items for Protection Paladin."#)
        .assert_see_html("icons/large/ability_paladin_shieldofthetemplar.jpg");

    app.get("/retail/statistics/instances/1320")
        .await
        .assert_ok()
        .assert_see_html(r#"content="5 items from The Venomous Abyss."#)
        .assert_see_html(
            r#"<meta property="og:image" content="https://wow.zamimg.com/images/wow/icons/large/8039569.jpg">"#,
        );
}

#[laravel::test]
async fn instance_page_lists_encounters_with_their_icons(app: Application) {
    app.get("/retail/statistics/instances/1320")
        .await
        .assert_ok()
        .assert_see_in_order(&[
            "Encounters",
            "icons/medium/inv_121_raid_achievement_alchemist.jpg",
            "Vashnik the Malignant",
            "icons/medium/inv_121_raid_achievement_ulatek.jpg",
            "Ula'tek",
            "Tier Set",
            "Loot",
            "icons/medium/inv_121_raid_achievement_tortollans.jpg",
            "The Lost Explorers",
        ]);

    app.get("/retail/statistics/instances/999").await.assert_not_found();
    app.get("/retail/statistics/instances/abc").await.assert_not_found();
}

#[laravel::test]
async fn instance_page_lists_the_loot_per_encounter_with_tier_pieces_under_their_token_boss(app: Application) {
    app.get("/retail/statistics/instances/1320")
        .await
        .assert_ok()
        .assert_see_in_order(&[
            "Armor",
            "Loot",
            "The Lost Explorers",
            "Calamitous Echo's Sundered Peaks",
            "Vashnik the Malignant",
            "Vile Alchemist's Band",
            "Ula'tek",
            "Aqirbane Reliquary",
            "Voracious Heart of Ula'tek",
            "BoEs via Lieutenants",
            "Bound Serpent's Jade Eye",
        ])
        .assert_see_html("item=268265?bonus=13987:13848&amp;ilvl=344")
        .assert_see_html(&format!(r#"href="http://localhost/retail?set=2070&amp;{ALL_SOURCES}""#));
}

#[laravel::test]
async fn instance_loot_rows_can_be_collected(app: Application) {
    app.get("/retail/statistics/instances/1320")
        .await
        .assert_ok()
        .assert_see_html(r#"tabindex="0" data-collect='{"#)
        .assert_see_html(
            r#""collect":{"key":"268265:344","slot":"neck","simc":",id=268265,bonus_id=13987/13848,ilevel=344"}"#,
        );
}

#[laravel::test]
async fn dungeon_page_shows_the_dungeon_icon_beside_its_bosses(app: Application) {
    app.get("/retail/statistics/instances/1313")
        .await
        .assert_ok()
        .assert_see_in_order(&[
            "Encounters",
            "icons/medium/inv_achievement_dungeon_voidscararena.jpg",
            "Taz'Rah",
            "Loot",
            "icons/medium/inv_achievement_dungeon_voidscararena.jpg",
            "Taz'Rah",
        ]);
}

#[laravel::test]
async fn marks_retail_as_the_game_version_of_the_statistics(app: Application) {
    app.get("/retail/statistics")
        .await
        .assert_ok()
        .assert_see_html(r#"href="http://localhost/retail" aria-current="true""#)
        .assert_see_html(r#"href="http://localhost/retail/statistics" aria-current="page""#);
}
