use laravel::testing::prelude::*;

const ALL_SOURCES: [(&str, &str); 7] = [
    ("sources", "raid"),
    ("sources", "tier"),
    ("sources", "dungeon"),
    ("sources", "delve"),
    ("sources", "world"),
    ("sources", "crafted"),
    ("sources", "fabled"),
];

fn with_ptr() -> Application {
    app::testing::configure()
        .with_env("GEAR_PTR_DATA_PATH", "tests/fixtures/ptr.json")
        .create()
}

#[laravel::test(app = with_ptr)]
async fn lists_the_bonus_stats_of_fabled_items(app: Application) {
    app.get("/ptr?sources=fabled")
        .await
        .assert_ok()
        .assert_see(r#"value="fabled""#)
        .assert_see("Protocloak of Thulian Order")
        .assert_see("+54 Chronosurge, +56 Vigilance")
        .assert_dont_see("Warding");
}

#[laravel::test(app = with_ptr)]
async fn links_fabled_items_with_their_label_and_bonus_stats(app: Application) {
    app.get("/ptr?sources=fabled")
        .await
        .assert_ok()
        .assert_see_html(r#"data-wowhead="bonus=13958:13960:14052:13955&amp;ilvl=389""#);
}

#[laravel::test]
async fn shows_only_source_types_the_season_has(app: Application) {
    app.get("/retail")
        .await
        .assert_ok()
        .assert_see(r#"value="crafted""#)
        .assert_dont_see(r#"value="fabled""#);
}

fn retail(path: &str, query: &[(&str, &str)]) -> String {
    let query = form_urlencoded::Serializer::new(String::new())
        .extend_pairs(query)
        .finish();

    if query.is_empty() {
        format!("/retail{path}")
    } else {
        format!("/retail{path}?{query}")
    }
}

/// The attribute as the page prints a link to the Retail page.
fn href(path: &str, query: &[(&str, &str)]) -> String {
    format!(
        r#"href="http://localhost{}""#,
        retail(path, query).replace('&', "&amp;")
    )
}

fn with(
    query: &[(&'static str, &'static str)],
    more: &[(&'static str, &'static str)],
) -> Vec<(&'static str, &'static str)> {
    [query, more].concat()
}

async fn export_rows(app: &Application, url: &str) -> Vec<serde_json::Value> {
    let response = app.get(url).await;
    response.assert_ok();
    let body = response.text();
    let rows = body
        .split_once("<script type=\"application/json\" data-export-rows>")
        .and_then(|(_, rest)| rest.split_once("</script>"))
        .map(|(rows, _)| rows)
        .expect("the page lists export rows");

    serde_json::from_str(rows).unwrap()
}

#[laravel::test]
async fn defaults_to_raid_tier_set_and_dungeon_sources(app: Application) {
    app.get("/retail")
        .await
        .assert_ok()
        .assert_see("Test Season")
        .assert_see("12.1.5.70961")
        .assert_see_in_order(&["Visor of the Predator", "Worldroot Canopy"])
        .assert_see("Vile Alchemist's Band")
        .assert_see("Calamitous Echo")
        .assert_dont_see("Hasty Helm")
        .assert_dont_see("Greatsword of Testing")
        .assert_dont_see("Martyr");
}

#[laravel::test]
async fn hides_catalyst_items(app: Application) {
    app.get(retail("", &ALL_SOURCES))
        .await
        .assert_ok()
        .assert_see("Hasty Helm")
        .assert_dont_see("Catalyzed Cowl");

    app.get(retail("", &[("sources", "catalyst")]))
        .await
        .assert_ok()
        .assert_see("Visor of the Predator")
        .assert_dont_see("Catalyzed Cowl");
}

#[laravel::test]
async fn item_links_carry_the_best_upgrade_rank_by_default(app: Application) {
    app.get("/retail")
        .await
        .assert_ok()
        .assert_see_html("wow.zamimg.com/js/tooltips.js")
        .assert_see_html("item=268249?bonus=12854&amp;ilvl=334")
        .assert_see_html(r#"data-wowhead="bonus=13987:13848&amp;ilvl=344""#);
}

#[laravel::test]
async fn upgrade_track_picks_the_linked_rank_or_the_nearest_reachable_track(app: Application) {
    app.get(retail("", &with(&ALL_SOURCES, &[("track", "hero")])))
        .await
        .assert_ok()
        .assert_see_html(r#"data-wowhead="bonus=12846&amp;ilvl=321""#)
        .assert_dont_see_html("bonus=12854")
        .assert_dont_see_html("bonus=13848");

    // delve gear tops out at Hero
    app.get(retail("", &[("track", "myth"), ("sources", "delve")]))
        .await
        .assert_ok()
        .assert_see_html(r#"data-wowhead="bonus=12846&amp;ilvl=321""#)
        .assert_dont_see_html("bonus=12854");

    app.get(retail("", &[("track", "myth")]))
        .await
        .assert_ok()
        .assert_see_html(r#"data-wowhead="bonus=13987:13848&amp;ilvl=344""#);
}

#[laravel::test]
async fn crafted_item_links_carry_the_crafted_step_of_the_track(app: Application) {
    app.get(retail("", &[("sources", "crafted")]))
        .await
        .assert_ok()
        .assert_see_html(r#"data-wowhead="bonus=12497:13751&amp;ilvl=331""#);

    app.get(retail("", &[("sources", "crafted"), ("track", "hero")]))
        .await
        .assert_ok()
        .assert_see_html(r#"data-wowhead="bonus=12497:13751&amp;ilvl=318""#);
}

#[laravel::test]
async fn item_links_keep_default_bonus_lists_on_every_track(app: Application) {
    app.get(retail("", &[("track", "hero")]))
        .await
        .assert_ok()
        .assert_see_html(r#"data-wowhead="bonus=13987:12846&amp;ilvl=321""#);
}

#[laravel::test]
async fn orders_by_potential_item_level_before_stat_matches(app: Application) {
    app.get(retail("", &with(&ALL_SOURCES, &[("stats", "crit")])))
        .await
        .assert_ok()
        .assert_see_in_order(&["Aqirbane Reliquary", "Visor of the Predator", "Hasty Helm"]);
}

#[laravel::test]
async fn filters_by_slot_and_all_selected_stats(app: Application) {
    app.get(retail(
        "",
        &with(
            &ALL_SOURCES,
            &[("slot", "head"), ("stats", "mastery"), ("stats", "crit")],
        ),
    ))
    .await
    .assert_ok()
    .assert_see("Visor of the Predator")
    .assert_see("Worldroot Canopy")
    .assert_see("Martyr's Crown")
    .assert_dont_see("Vile Alchemist")
    .assert_dont_see("Hasty Helm");
}

#[laravel::test]
async fn filters_by_source_type(app: Application) {
    app.get(retail("", &[("sources", "raid")]))
        .await
        .assert_ok()
        .assert_see("Vile Alchemist")
        .assert_dont_see("Visor of the Predator")
        .assert_dont_see("Martyr");
}

#[laravel::test]
async fn filters_raid_loot_by_encounter_and_leaves_other_sources_alone(app: Application) {
    app.get(retail("", &[("sources", "raid"), ("encounter", "2895")]))
        .await
        .assert_ok()
        .assert_see("Aqirbane Reliquary")
        .assert_see("Voracious Heart")
        .assert_dont_see("Vile Alchemist")
        .assert_see_html(r#"<input type="hidden" name="encounter" value="2895">"#);

    app.get(retail(
        "",
        &[("sources", "raid"), ("sources", "dungeon"), ("encounter", "2895")],
    ))
    .await
    .assert_ok()
    .assert_see("Aqirbane Reliquary")
    .assert_see("Visor of the Predator")
    .assert_dont_see("Vile Alchemist");
}

#[laravel::test]
async fn picked_boss_narrows_tier_pieces_to_the_ones_its_tokens_make(app: Application) {
    app.get(retail(
        "",
        &[("sources", "raid"), ("sources", "tier"), ("encounter", "2894")],
    ))
    .await
    .assert_ok()
    .assert_see("Calamitous Echo")
    .assert_dont_see("Aqirbane Reliquary");

    app.get(retail(
        "",
        &[("sources", "raid"), ("sources", "tier"), ("encounter", "2895")],
    ))
    .await
    .assert_ok()
    .assert_see("Aqirbane Reliquary")
    .assert_dont_see("Calamitous Echo");
}

#[laravel::test]
async fn tier_pieces_name_the_boss_that_drops_their_token(app: Application) {
    app.get(retail("", &[("sources", "tier")]))
        .await
        .assert_ok()
        .assert_see_in_order(&[
            "Calamitous Echo's Sundered Peaks",
            "icons/medium/inv_121_raid_achievement_tortollans.jpg",
            "The Lost Explorers",
            "The Venomous Abyss",
        ]);
}

#[laravel::test]
async fn sources_show_the_icon_of_the_boss_they_drop_from(app: Application) {
    app.get(retail("", &[("sources", "raid")]))
        .await
        .assert_ok()
        .assert_see_in_order(&[
            "Vile Alchemist's Band",
            "icons/medium/inv_121_raid_achievement_alchemist.jpg",
            "Vashnik the Malignant",
            "The Venomous Abyss",
            "icons/medium/achievement_boss_elitenagamale.jpg",
            "Nymrissa Wavecaller",
            "The Tidebound Grotto",
        ]);
}

#[laravel::test]
async fn dungeon_sources_show_the_dungeon_icon(app: Application) {
    app.get(retail("", &[("sources", "dungeon")]))
        .await
        .assert_ok()
        .assert_see_in_order(&[
            "Visor of the Predator",
            "icons/medium/inv_achievement_dungeon_voidscararena.jpg",
            "Taz'Rah",
            "Voidscar Arena",
        ]);
}

#[laravel::test]
async fn lieutenant_drops_are_filtered_like_loot_of_a_boss_of_their_raid(app: Application) {
    app.get(retail("", &[("sources", "raid")]))
        .await
        .assert_ok()
        .assert_see_in_order(&[
            "Bound Serpent's Jade Eye",
            "Random",
            "icons/medium/8039569.jpg",
            "BoEs via Lieutenants",
            "The Venomous Abyss",
        ]);

    app.get(retail(
        "",
        &[("sources", "raid"), ("sources", "tier"), ("encounter", "-1320")],
    ))
    .await
    .assert_ok()
    .assert_see("Bound Serpent")
    .assert_dont_see("Aqirbane Reliquary")
    .assert_dont_see("Calamitous Echo");

    app.get(retail("", &[("sources", "raid"), ("encounter", "2895")]))
        .await
        .assert_ok()
        .assert_dont_see("Bound Serpent");
}

#[laravel::test]
async fn only_crafted_items_let_the_player_choose_their_secondaries(app: Application) {
    app.get(retail("", &[("sources", "crafted")]))
        .await
        .assert_ok()
        .assert_see("Your Choice")
        .assert_dont_see("Random");
}

#[laravel::test]
async fn ignores_the_encounter_without_an_explicit_raid_source(app: Application) {
    // unticking every source falls back to the defaults
    app.get(retail("", &[("encounter", "2895")]))
        .await
        .assert_ok()
        .assert_see("Vile Alchemist")
        .assert_dont_see_html(r#"name="encounter""#);

    // unticking Raid leaves the boss in the form
    app.get(retail(
        "",
        &[("sources", "dungeon"), ("sources", "world"), ("encounter", "2895")],
    ))
    .await
    .assert_ok()
    .assert_see("Greatsword of Testing")
    .assert_dont_see_html(r#"name="encounter""#);
}

#[laravel::test]
async fn raid_card_offers_every_boss_with_its_icon_by_raid_in_journal_order(app: Application) {
    let boss = |encounter: &'static str| {
        href(
            "",
            &[("sources", "raid"), ("sources", "tier"), ("encounter", encounter)],
        )
    };

    app.get(retail("", &[("sources", "dungeon")]))
        .await
        .assert_ok()
        .assert_see_in_order(&[
            &href("", &[("sources", "raid"), ("sources", "tier"), ("sources", "dungeon")]),
            "All Encounters",
            // the main raid leads, though it sorts last by name and journal instance ID
            "The Venomous Abyss",
            // a boss whose only loot here is its tier token
            &boss("2894"),
            "icons/medium/inv_121_raid_achievement_tortollans.jpg",
            "The Lost Explorers",
            &boss("2882"),
            "icons/medium/inv_121_raid_achievement_alchemist.jpg",
            "Vashnik the Malignant",
            &boss("2895"),
            "icons/medium/inv_121_raid_achievement_ulatek.jpg",
            "Ula'tek",
            // the lieutenants have no achievement, so they show the raid's icon
            &boss("-1320"),
            "icons/medium/8039569.jpg",
            "BoEs via Lieutenants",
            "The Tidebound Grotto",
            &boss("2849"),
            "icons/medium/achievement_boss_elitenagamale.jpg",
            "Nymrissa Wavecaller",
            "The Unbinding of Kith'ix",
            &boss("2896"),
            "icons/medium/8214194.jpg",
            "Kith'ix",
        ]);
}

#[laravel::test]
async fn raid_card_names_the_picked_boss_with_its_icon(app: Application) {
    app.get(retail("", &[("sources", "raid"), ("encounter", "2895")]))
        .await
        .assert_ok()
        .assert_see_in_order(&[
            "icons/medium/inv_121_raid_achievement_ulatek.jpg",
            r#"value="raid""#,
            "Ula'tek",
            "All Encounters",
        ]);
}

#[laravel::test]
async fn all_sources_replaces_the_picked_boss(app: Application) {
    // an active card would carry aria-current between its href and class
    app.get(retail("", &with(&ALL_SOURCES, &[("encounter", "2895")])))
        .await
        .assert_ok()
        .assert_see_html(&format!(r#"{} class="#, href("", &ALL_SOURCES)));
}

#[laravel::test]
async fn filters_by_item_set(app: Application) {
    app.get(retail("", &with(&ALL_SOURCES, &[("set", "any")])))
        .await
        .assert_ok()
        .assert_see("Aqirbane Reliquary")
        .assert_see("Calamitous Echo")
        .assert_see("Greatsword of Testing")
        .assert_dont_see("Visor of the Predator");

    app.get(retail("", &with(&ALL_SOURCES, &[("set", "2070")])))
        .await
        .assert_ok()
        .assert_see_in_order(&["Aqirbane Reliquary", "Voracious Heart", "Greatsword of Testing"])
        .assert_dont_see("Calamitous Echo");
}

#[laravel::test]
async fn set_filter_only_offers_sets_with_matching_items(app: Application) {
    app.get("/retail")
        .await
        .assert_ok()
        .assert_see_html("Bite of Zul&#039;jan (2)</option>")
        .assert_see_html("Echo of Calamity (1)</option>")
        .assert_dont_see("Catalyzed Regalia");

    // the tier set is another class's
    app.get("/retail/hunter")
        .await
        .assert_ok()
        .assert_dont_see_html("Echo of Calamity (0)</option>");
}

#[laravel::test]
async fn set_filter_lists_class_restricted_sets_after_the_other_sets(app: Application) {
    app.get("/retail").await.assert_ok().assert_see_in_order(&[
        r#"<optgroup label="Sets">"#,
        "Bite of Zul'jan (2)",
        r#"<optgroup label="Class Sets">"#,
        "Echo of Calamity (1)",
    ]);

    app.get("/retail/hunter")
        .await
        .assert_ok()
        .assert_see_html(r#"<optgroup label="Sets">"#)
        .assert_dont_see_html(r#"<optgroup label="Class Sets">"#);
}

#[laravel::test]
async fn set_name_links_to_every_piece_of_the_set(app: Application) {
    let set_url = href("", &with(&[("set", "2070")], &with(&ALL_SOURCES, &[("track", "hero")])));

    // slot, stats and the boss would hide pieces of the set
    app.get(retail("", &[("slot", "neck"), ("stats", "crit"), ("track", "hero")]))
        .await
        .assert_ok()
        .assert_see_html(&set_url);

    app.get(retail(
        "",
        &[("track", "hero"), ("sources", "raid"), ("encounter", "2895")],
    ))
    .await
    .assert_ok()
    .assert_see_html(&set_url);

    app.get(retail(
        "",
        &with(&[("set", "2070")], &with(&ALL_SOURCES, &[("track", "hero")])),
    ))
    .await
    .assert_ok()
    .assert_see("Greatsword of Testing");
}

#[laravel::test]
async fn class_route_limits_armor_type_and_class_restricted_items(app: Application) {
    app.get("/retail/evoker")
        .await
        .assert_ok()
        .assert_see("Calamitous Echo")
        .assert_see("Vile Alchemist")
        .assert_dont_see("Worldroot Canopy")
        .assert_dont_see("Visor of the Predator");

    app.get("/retail/hunter")
        .await
        .assert_ok()
        .assert_dont_see("Calamitous Echo");
}

#[laravel::test]
async fn spec_route_limits_primary_stat_and_weapons(app: Application) {
    app.get(retail("/paladin/retribution", &ALL_SOURCES))
        .await
        .assert_ok()
        .assert_see("Visor of the Predator")
        .assert_see("Greatsword of Testing")
        .assert_dont_see("Staff of Testing")
        .assert_dont_see("Bulwark of Testing");

    app.get(retail("/paladin/protection", &ALL_SOURCES))
        .await
        .assert_ok()
        .assert_see("Bulwark of Testing")
        .assert_dont_see("Greatsword of Testing");
}

#[laravel::test]
async fn spec_route_links_the_spec_on_archon(app: Application) {
    app.get("/retail/demon-hunter/devourer")
        .await
        .assert_ok()
        .assert_see_html("https://www.archon.gg/wow/builds/devourer/demon-hunter/mythic-plus/overview/10/all-dungeons/this-week?utm_source=seasonal-gear")
        .assert_see_html("builds/specs/demonhunter-3.jpg")
        .assert_see_html("Devourer Demon Hunter</span> players currently use");

    app.get("/retail/demon-hunter")
        .await
        .assert_ok()
        .assert_dont_see("archon.gg");
}

#[laravel::test]
async fn preview_describes_the_selection(app: Application) {
    app.get("/retail")
        .await
        .assert_ok()
        .assert_see_html(
            r#"<meta property="og:description" content="7 items available in Test Season. 12.1.5 (Build 70961)">"#,
        )
        .assert_see_html(r#"<meta property="og:image" content="http://localhost/logo.jpg">"#)
        .assert_see_html(r#"<meta name="twitter:image" content="http://localhost/logo-large.jpg">"#);

    app.get(retail("/paladin/retribution", &[("stats", "haste"), ("stats", "vers"), ("sources", "world")]))
        .await
        .assert_ok()
        .assert_see_html(r#"<meta property="og:description" content="1 item available for Retribution Paladin using Haste/Vers from World. 12.1.5 (Build 70961)">"#)
        .assert_see_html(r#"<meta property="og:image" content="https://wow.zamimg.com/images/wow/icons/large/spell_holy_auraoflight.jpg">"#);

    app.get(retail("/paladin", &with(&ALL_SOURCES, &[("slot", "head")])))
        .await
        .assert_ok()
        .assert_see_html(r#"content="2 Head items available for Paladins from all sources.""#)
        .assert_see_html("icons/large/classicon_paladin.jpg");

    app.get(retail("", &[("set", "2070")]))
        .await
        .assert_ok()
        .assert_see_html(r#"content="2 items of Bite of Zul&#039;jan available in Test Season.""#);

    app.get(retail("", &[("set", "any")]))
        .await
        .assert_ok()
        .assert_see_html(r#"content="3 items with a set bonus available in Test Season.""#);

    app.get(retail(
        "",
        &[("sources", "raid"), ("sources", "dungeon"), ("encounter", "2895")],
    ))
    .await
    .assert_ok()
    .assert_see_html(r#"content="4 items available in Test Season from Ula&#039;tek and Dungeon.""#);

    app.get(retail(
        "",
        &[("sources", "raid"), ("sources", "tier"), ("encounter", "2894")],
    ))
    .await
    .assert_ok()
    .assert_see_html(r#"content="1 item available in Test Season from The Lost Explorers.""#);

    app.get(retail(
        "",
        &[("sources", "raid"), ("sources", "tier"), ("encounter", "-1320")],
    ))
    .await
    .assert_ok()
    .assert_see_html(r#"content="1 item available in Test Season from BoEs via Lieutenants.""#);
}

#[laravel::test]
async fn spec_override_limits_items_without_a_primary_stat(app: Application) {
    app.get("/retail/warrior/arms")
        .await
        .assert_ok()
        .assert_see("Voracious Heart");

    app.get("/retail/evoker/augmentation")
        .await
        .assert_ok()
        .assert_see("Vile Alchemist")
        .assert_dont_see("Voracious Heart");
}

#[laravel::test]
async fn marks_embellished_crafted_items(app: Application) {
    app.get(retail("", &[("sources", "crafted")]))
        .await
        .assert_ok()
        .assert_see_in_order(&["Martyr's Crown", "Embellished"]);

    app.get("/retail").await.assert_ok().assert_dont_see("Embellished");
}

#[laravel::test]
async fn type_column_only_shows_when_it_tells_items_apart(app: Application) {
    app.get("/retail")
        .await
        .assert_ok()
        .assert_see_html("?sort=type")
        .assert_see("1 Socket | On Use");

    // the slot implies the type
    let response = app.get(retail("", &[("slot", "head")])).await;
    response.assert_ok().assert_dont_see_html("sort=type");
    assert!(!response.text().contains("sort=slot"));

    // jewelry and trinkets have none
    app.get(retail("", &[("sources", "raid")]))
        .await
        .assert_ok()
        .assert_dont_see_html("sort=type");
}

#[laravel::test]
async fn sorts_by_a_column_and_keeps_the_default_order_for_ties(app: Application) {
    app.get(retail("", &[("sort", "slot")]))
        .await
        .assert_ok()
        .assert_see_in_order(&[
            "Vile Alchemist",
            "Visor of the Predator",
            "Worldroot Canopy",
            "Bound Serpent",
        ]);

    app.get(retail("", &[("sort", "-slot")]))
        .await
        .assert_ok()
        .assert_see_in_order(&[
            "Bound Serpent",
            "Visor of the Predator",
            "Worldroot Canopy",
            "Vile Alchemist",
        ]);

    app.get(retail("", &[("sort", "-item")]))
        .await
        .assert_ok()
        .assert_see_in_order(&["Worldroot Canopy", "Visor of the Predator", "Aqirbane Reliquary"]);

    let rows = export_rows(&app, &retail("", &[("sort", "-item")])).await;
    assert_eq!(rows[0]["name"], "Worldroot Canopy");
}

#[laravel::test]
async fn items_without_a_type_stay_last_in_either_direction(app: Application) {
    app.get(retail("", &[("sort", "type")]))
        .await
        .assert_ok()
        .assert_see_in_order(&["Worldroot Canopy", "Visor of the Predator", "Bound Serpent"]);

    app.get(retail("", &[("sort", "-type")]))
        .await
        .assert_ok()
        .assert_see_in_order(&["Visor of the Predator", "Worldroot Canopy", "Bound Serpent"]);
}

#[laravel::test]
async fn column_headers_cycle_through_ascending_descending_and_the_default_order(app: Application) {
    app.get("/retail")
        .await
        .assert_ok()
        .assert_see_html(&href("", &[("sort", "slot")]))
        .assert_dont_see_html("aria-sort")
        .assert_dont_see_html(r#"name="sort""#);

    app.get(retail("", &[("stats", "crit"), ("sort", "slot")]))
        .await
        .assert_ok()
        .assert_see_html(r#"<th aria-sort="ascending""#)
        .assert_see_html(&href("", &[("stats", "crit"), ("sort", "-slot")]))
        .assert_see_html(&href("", &[("stats", "crit"), ("sort", "item")]))
        .assert_see_html(r#"<input type="hidden" name="sort" value="slot">"#);

    app.get(retail("", &[("sort", "-slot"), ("stats", "crit")]))
        .await
        .assert_ok()
        .assert_see_html(r#"<th aria-sort="descending""#)
        .assert_see_html(&format!("{} class=\"group", href("", &[("stats", "crit")])));
}

#[laravel::test]
async fn ignores_unknown_sorts_and_sorts_by_hidden_columns(app: Application) {
    app.get(retail("", &[("sort", "bogus")]))
        .await
        .assert_ok()
        .assert_dont_see_html("aria-sort")
        .assert_dont_see_html(r#"name="sort""#)
        .assert_see_in_order(&["Visor of the Predator", "Worldroot Canopy"]);

    // a picked slot hides the type column
    app.get(retail("", &[("slot", "head"), ("sort", "type")]))
        .await
        .assert_ok()
        .assert_dont_see_html(r#"name="sort""#)
        .assert_see_in_order(&["Visor of the Predator", "Worldroot Canopy"]);
}

#[laravel::test]
async fn collapses_whitespace_between_tags(app: Application) {
    let response = app.get("/retail").await;
    response.assert_ok();

    assert!(
        !response.text().split('>').skip(1).any(|rest| {
            let gap = rest.len() - rest.trim_start().len();
            gap >= 2 && rest.trim_start().starts_with('<')
        }),
        "found whitespace between tags that wasn't collapsed"
    );
}

#[laravel::test]
async fn lists_classes_alphabetically(app: Application) {
    app.get("/retail").await.assert_ok().assert_see_in_order(&[
        "All Classes",
        "Death Knight",
        "Demon Hunter",
        "Druid",
        "Evoker",
        "Hunter",
        "Mage",
        "Monk",
        "Paladin",
        "Priest",
        "Rogue",
        "Shaman",
        "Warlock",
        "Warrior",
    ]);
}

#[laravel::test]
async fn unknown_class_or_spec_is_not_found(app: Application) {
    app.get("/retail/tinker").await.assert_not_found();
    app.get("/retail/paladin/arcane").await.assert_not_found();
}

#[laravel::test]
async fn links_to_the_statistics(app: Application) {
    app.get("/retail")
        .await
        .assert_ok()
        .assert_see_html(r#"href="http://localhost/retail/statistics""#);
}

#[laravel::test]
async fn exports_the_listed_items_with_equipment_slots(app: Application) {
    assert_eq!(
        export_rows(&app, &retail("", &[("sources", "raid")])).await,
        serde_json::json!([
            {"id": 268265, "name": "Aqirbane Reliquary", "slot": "neck", "max_itemlevel": 344},
            {"id": 271638, "name": "Bound Serpent's Jade Eye", "slot": "neck", "max_itemlevel": 334},
            {"id": 268249, "name": "Vile Alchemist's Band", "slot": "finger", "max_itemlevel": 334},
            {"id": 270175, "name": "Voracious Heart of Ula'tek", "slot": "trinket", "max_itemlevel": 334},
        ])
        .as_array()
        .unwrap()
        .clone()
    );

    let slots: Vec<(String, String)> = export_rows(&app, &retail("", &ALL_SOURCES))
        .await
        .into_iter()
        .filter(|row| ["Greatsword of Testing", "Bulwark of Testing"].contains(&row["name"].as_str().unwrap()))
        .map(|row| {
            (
                row["name"].as_str().unwrap().to_owned(),
                row["slot"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        slots,
        [
            ("Greatsword of Testing".to_owned(), "main_hand".to_owned()),
            ("Bulwark of Testing".to_owned(), "off_hand".to_owned()),
        ]
    );
}

#[laravel::test]
async fn export_item_level_matches_the_linked_upgrade_rank(app: Application) {
    let levels: Vec<(String, u64)> = export_rows(&app, &retail("", &with(&ALL_SOURCES, &[("track", "hero")])))
        .await
        .into_iter()
        .filter(|row| ["Aqirbane Reliquary", "Martyr's Crown"].contains(&row["name"].as_str().unwrap()))
        .map(|row| {
            (
                row["name"].as_str().unwrap().to_owned(),
                row["max_itemlevel"].as_u64().unwrap(),
            )
        })
        .collect();

    assert_eq!(
        levels,
        [
            ("Aqirbane Reliquary".to_owned(), 321),
            ("Martyr's Crown".to_owned(), 318)
        ]
    );
}

#[laravel::test]
async fn export_is_named_after_the_selection(app: Application) {
    app.get("/retail/paladin/protection")
        .await
        .assert_ok()
        .assert_see_html(r#"data-export="seasonal-gear-paladin-protection""#);
}

#[laravel::test]
async fn hides_the_export_without_items(app: Application) {
    app.get(retail("", &[("slot", "legs")]))
        .await
        .assert_ok()
        .assert_see("No items match these filters.")
        .assert_dont_see_html("data-export");
}

#[laravel::test]
async fn rows_carry_their_simc_line(app: Application) {
    app.get("/retail")
        .await
        .assert_ok()
        .assert_see_html(r#"tabindex="0" data-collect='{"#)
        .assert_see_html(
            r#""collect":{"key":"268265:344","slot":"neck","simc":",id=268265,bonus_id=13987/13848,ilevel=344"}"#,
        )
        .assert_see_html(r#""slot":"finger","simc":",id=268249,bonus_id=12854,ilevel=334""#)
        // the apostrophe would end the single-quoted attribute
        .assert_see_html(r#""name":"Vile Alchemist\u0027s Band""#);

    // Hero and Myth versions are collected apart
    app.get(retail("", &with(&ALL_SOURCES, &[("track", "hero")])))
        .await
        .assert_ok()
        .assert_see_html(r#""key":"268265:321""#)
        .assert_see_html(r#""slot":"main_hand","simc":",id=900002,bonus_id=12846,ilevel=321""#)
        .assert_see_html(r#""slot":"off_hand""#);
}

#[laravel::test]
async fn crafted_rows_carry_their_crafting_quality_and_track_specific_key(app: Application) {
    app.get(retail("", &[("sources", "crafted")]))
        .await
        .assert_ok()
        .assert_see_html(
            r#""key":"239652:331","slot":"head","simc":",id=239652,bonus_id=12497/13751,ilevel=331,crafting_quality=5""#,
        );

    // every track uses the same reagent bonus list, so the key tells them apart by item level
    app.get(retail("", &[("sources", "crafted"), ("track", "hero")]))
        .await
        .assert_ok()
        .assert_see_html(r#""key":"239652:318""#);
}

#[laravel::test]
async fn filters_items_above_their_tracks_cap(app: Application) {
    app.get(retail("", &[("above_cap", "1")]))
        .await
        .assert_ok()
        .assert_see("Aqirbane Reliquary")
        .assert_dont_see("Vile Alchemist's Band")
        .assert_see_html(r#"name="above_cap" value="1" class="sr-only" checked"#)
        .assert_see_html(r#"content="1 item above the upgrade cap available in Test Season.""#);
}

#[laravel::test]
async fn above_cap_chip_counts_against_the_other_filters(app: Application) {
    let count = async |url: String| {
        let response = app.get(&url).await;
        response.assert_ok();
        let body = response.text();
        let (_, chip) = body.split_once("Above Cap").expect("the page has the chip");
        let (chip, _) = chip.split_once("</span>").expect("the chip shows a count");
        let (_, count) = chip.rsplit_once('>').unwrap();

        count.to_owned()
    };

    assert_eq!(count(retail("", &[("slot", "neck")])).await, "1");
    assert_eq!(count(retail("", &[("slot", "head")])).await, "0");
}

#[laravel::test(app = with_ptr)]
async fn fixed_above_cap_ranks_count_as_above_the_cap(app: Application) {
    app.get("/ptr?sources=fabled&sources=raid&above_cap=1")
        .await
        .assert_ok()
        .assert_see("Protocloak of Thulian Order")
        .assert_dont_see("Vile Alchemist's Band");
}

#[laravel::test]
async fn ignores_unknown_filter_values(app: Application) {
    // a shared link may name an option a later dataset no longer has
    app.get(retail(
        "",
        &[
            ("stats", "leech"),
            ("stats", "crit"),
            ("slot", "tabard"),
            ("track", "explorer"),
            ("set", "9999"),
            ("above_cap", "yes"),
        ],
    ))
    .await
    .assert_ok()
    .assert_see_html(r#"content="7 items available in Test Season using Crit."#);

    app.get(retail("", &[("sources", "raid"), ("encounter", "1")]))
        .await
        .assert_ok()
        .assert_dont_see_html(r#"name="encounter""#);
}
