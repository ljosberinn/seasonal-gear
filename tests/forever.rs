use laravel::Application;
use laravel::testing::prelude::*;

fn with_dataset(name: &str) -> Application {
    app::testing::configure()
        .with_envs([("FOREVER_DATA_PATH", format!("tests/fixtures/{name}.json"))])
        .create()
}

fn effects() -> Application {
    with_dataset("forever-effects")
}

fn swimming() -> Application {
    with_dataset("forever-swimming")
}

fn conditional() -> Application {
    with_dataset("forever-conditional")
}

fn filler() -> Application {
    with_dataset("forever-filler")
}

fn sources() -> Application {
    with_dataset("forever-sources")
}

#[laravel::test]
async fn lists_items_in_slot_tables_by_descending_item_level(app: Application) {
    app.get("/forever")
        .await
        .assert_ok()
        .assert_see("1.60.1.71139")
        .assert_see_in_order(&[
            ">Head</h2>",
            "Inquisition Crown",
            ">Hands</h2>",
            ">Legs</h2>",
            "Dreadnaught Legplates",
            "Ghostweave Leggings",
            ">Finger</h2>",
            "Zarmok",
            "Minor Channeling Ring",
            ">Trinket</h2>",
            ">Off Hand</h2>",
            ">Ranged</h2>",
        ])
        .assert_see_html(r#"href="https://www.wowhead.com/forever/item=275000""#)
        .assert_dont_see_html(">ID</th>")
        .assert_dont_see("Allocation");
}

#[laravel::test]
async fn shows_ratings_as_percentages_at_the_level_cap(app: Application) {
    app.get("/forever")
        .await
        .assert_ok()
        .assert_see("+0.5% Hit")
        .assert_see("+11 Block Value")
        .assert_see("+5.0% Block")
        .assert_see("-1.0% Parry")
        .assert_see("+1.0% Critical Strike");
}

#[laravel::test(app = effects)]
async fn shows_effects_after_the_stats(app: Application) {
    app.get("/forever")
        .await
        .assert_ok()
        .assert_see_in_order(&[
            "Argent Defender",
            "+11 Stamina",
            "Equip: Has a chance when struck in combat to increase your chance to block by 18% for 10 sec. (20s cooldown)",
        ])
        .assert_see("Use: Increases damage and healing done by magical spells and effects by up to 175 for 15 sec. (1 Min, 30 Sec Cooldown)");
}

#[laravel::test(app = swimming)]
async fn effect_select_groups_categories_by_trigger_with_thresholds_for_values(app: Application) {
    app.get("/forever")
        .await
        .assert_ok()
        .assert_see_html(r#"<option value="">Any Effect (13)</option>"#)
        .assert_see_in_order(&[
            r#"<optgroup label="Equip">"#,
            "Swim speed (3)",
            "Swim speed ≥ 8% (2)",
            "Swim speed ≥ 15% (1)",
            r#"<optgroup label="When struck">"#,
            "Damage (1)",
        ]);
}

#[laravel::test(app = swimming)]
async fn effect_filter_keeps_items_with_that_effect(app: Application) {
    app.get("/forever?effect=struck-damage")
        .await
        .assert_ok()
        .assert_see("Sporid Cape")
        .assert_dont_see("Fishy Boots")
        .assert_dont_see("Zarmok");
}

#[laravel::test(app = swimming)]
async fn effect_threshold_keeps_items_with_at_least_that_value_highest_first(app: Application) {
    app.get("/forever?effect=equip-swim-speed:8")
        .await
        .assert_ok()
        .assert_see_in_order(&["Fishy Boots", "Damp Boots"])
        .assert_see_html(r#"<option value="equip-swim-speed:8" selected>"#)
        .assert_dont_see("Slightly Wet Boots")
        .assert_dont_see("Sporid Cape");
}

#[laravel::test(app = conditional)]
async fn bonus_select_offers_any_condition_then_kinds_with_their_conditions(app: Application) {
    app.get("/forever")
        .await
        .assert_ok()
        .assert_see_html(r#"<option value="">Any Conditional Bonus (13)</option>"#)
        .assert_see_in_order(&[
            r#"<optgroup label="All conditions">"#,
            "Any condition (4)",
            "Any condition ≥ 3× (2)",
            "Any condition ≥ 4× (1)",
            r#"<optgroup label="Against target">"#,
            "Any target (3)",
            "Any target ≥ 3× (2)",
            "Any target ≥ 4× (1)",
            "Murlocs (1)",
            "Plants (2)",
            "Plants ≥ 3× (1)",
            r#"<optgroup label="In area">"#,
            "Any area (1)",
            "Marsh and Swamp (1)",
        ])
        .assert_dont_see_html(r#"<optgroup label="Situational">"#);
}

#[laravel::test(app = conditional)]
async fn bonus_filter_keeps_items_with_that_condition_highest_multiplier_first(app: Application) {
    app.get("/forever?bonus=target-plants")
        .await
        .assert_ok()
        .assert_see_in_order(&["Weed Whacker", "Everlook Pathcarver"])
        .assert_dont_see("Cursed Murloc Eye")
        .assert_dont_see("Unearthed Barrier");

    app.get("/forever?bonus=area")
        .await
        .assert_ok()
        .assert_see("Unearthed Barrier")
        .assert_dont_see("Weed Whacker");
}

#[laravel::test(app = conditional)]
async fn bonus_threshold_keeps_items_with_at_least_that_multiplier(app: Application) {
    app.get("/forever?bonus=any:3")
        .await
        .assert_ok()
        .assert_see("Weed Whacker")
        .assert_see("Cursed Murloc Eye")
        .assert_dont_see("Everlook Pathcarver")
        .assert_dont_see("Unearthed Barrier");
}

#[laravel::test(app = sources)]
async fn source_select_offers_ranks_and_battleground_factions_then_reputations_and_professions(app: Application) {
    app.get("/forever")
        .await
        .assert_ok()
        .assert_see_html(r#"<option value="">Any Source (9)</option>"#)
        .assert_see_in_order(&[
            r#"<optgroup label="PvP">"#,
            "Rank 8 - Knight-Captain / Legionnaire (1)",
            "Rank 12 - Marshal / General (2)",
            "The League of Arathor (2)",
            "The League of Arathor - Honored (1)",
            "The League of Arathor - Revered (2)",
            r#"<optgroup label="Reputation">"#,
            "Brood of Nozdormu (1)",
            "Brood of Nozdormu - Neutral (1)",
            r#"<optgroup label="Crafted">"#,
            "Any profession (2)",
            "Blacksmithing (1)",
            "Leatherworking (1)",
            r#"<optgroup label="Other">"#,
            "No known source (2)",
        ])
        .assert_see_html(r#"<option value="faction-the-league-of-arathor:honored">&nbsp;&nbsp;&nbsp;The League of Arathor - Honored (1)</option>"#)
        .assert_see_html(r#"<option value="rank-12">Rank 12 - Marshal / General (2)</option>"#);
}

#[laravel::test(app = sources)]
async fn source_filter_takes_lower_ranks_and_standings_too(app: Application) {
    app.get("/forever?source=rank-12")
        .await
        .assert_ok()
        .assert_see("Marshal&#039;s Silk Leggings")
        .assert_see("Knight-Captain&#039;s Silk Leggings")
        .assert_see_html(r#"<option value="rank-12" selected>"#)
        .assert_dont_see("Highlander");

    app.get("/forever?source=rank-8")
        .await
        .assert_ok()
        .assert_see("Knight-Captain&#039;s Silk Leggings")
        .assert_dont_see("Marshal&#039;s Silk Leggings");

    app.get("/forever?source=faction-the-league-of-arathor:honored")
        .await
        .assert_ok()
        .assert_see("Highlander&#039;s Plate Girdle")
        .assert_dont_see("Highlander&#039;s Plate Greaves");

    app.get("/forever?source=crafted:leatherworking")
        .await
        .assert_ok()
        .assert_see("Black Dragonscale Boots")
        .assert_dont_see("Ornate Thorium Handaxe")
        .assert_dont_see("Zarmok");

    app.get("/forever?source=unknown")
        .await
        .assert_ok()
        .assert_see("Zarmok")
        .assert_see("Plain Hood")
        .assert_dont_see("Silk Leggings")
        .assert_dont_see("Highlander")
        .assert_dont_see("Black Dragonscale Boots");
}

#[laravel::test(app = sources)]
async fn source_counts_follow_the_other_filters(app: Application) {
    app.get("/forever?slot=feet")
        .await
        .assert_ok()
        .assert_see_html(r#"<option value="">Any Source (2)</option>"#)
        .assert_see("The League of Arathor (1)")
        .assert_see("Leatherworking (1)");

    app.get("/forever?source=crafted")
        .await
        .assert_ok()
        .assert_see_html(r#"<option value="">Any Slot (2)</option>"#);
}

#[laravel::test(app = sources)]
async fn source_column_shows_only_in_tables_with_a_source(app: Application) {
    app.get("/forever").await.assert_ok().assert_see_in_order(&[
        ">Head</h2>",
        "Plain Hood",
        ">Legs</h2>",
        ">Source</th>",
        "Rank 12 - Marshal / General",
        ">Feet</h2>",
        "The League of Arathor - Revered",
        "Leatherworking",
        ">Finger</h2>",
        "Brood of Nozdormu - Neutral",
    ]);

    app.get("/forever?slot=head")
        .await
        .assert_ok()
        .assert_see("Plain Hood")
        .assert_dont_see_html(">Source</th>");
}

#[laravel::test]
async fn class_filter_keeps_the_best_armor_type_and_trainable_weapons(app: Application) {
    app.get("/forever?class=warrior")
        .await
        .assert_ok()
        .assert_see("Dreadnaught Legplates")
        .assert_see("Barrier Shield")
        .assert_see("Zarmok")
        .assert_dont_see("Ghostweave Leggings")
        .assert_dont_see("Nether Force Wand")
        .assert_dont_see("Inquisition Crown");

    app.get("/forever?class=mage")
        .await
        .assert_ok()
        .assert_see("Ghostweave Leggings")
        .assert_see("Nether Force Wand")
        .assert_dont_see("Dreadnaught Legplates")
        .assert_dont_see("Barrier Shield");

    app.get("/forever?class=paladin")
        .await
        .assert_ok()
        .assert_see("Inquisition Crown");
}

#[laravel::test]
async fn stat_filter_requires_every_picked_stat(app: Application) {
    app.get("/forever?stats=block-value&stats=hit")
        .await
        .assert_ok()
        .assert_see("Zarmok")
        .assert_dont_see("Dreadnaught Legplates")
        .assert_dont_see("Barrier Shield");
}

#[laravel::test]
async fn stat_penalties_do_not_match_the_stat_filter(app: Application) {
    app.get("/forever?stats=parry")
        .await
        .assert_ok()
        .assert_dont_see("Fletcher")
        .assert_see("No items match these filters.");
}

#[laravel::test]
async fn preview_describes_the_selection_and_names_the_build(app: Application) {
    app.get("/forever?slot=legs")
        .await
        .assert_ok()
        .assert_see_html(
            r#"<meta property="og:description" content="2 Legs items available in WoW Forever. 1.60.1 (Build 71139)">"#,
        )
        .assert_see_html(r#"<meta property="og:image" content="http://localhost/logo.jpg">"#);

    app.get("/forever?class=warrior&stats=hit&stats=block-value")
        .await
        .assert_ok()
        .assert_see_html(
            r#"<meta property="og:description" content="1 item available for Warriors using Hit/Block Value. 1.60.1 (Build 71139)">"#,
        )
        .assert_see_html("icons/large/classicon_warrior.jpg");
}

#[laravel::test]
async fn slot_filter_shows_only_that_slot(app: Application) {
    app.get("/forever?slot=legs")
        .await
        .assert_ok()
        .assert_see("Dreadnaught Legplates")
        .assert_dont_see("Zarmok");
}

#[laravel::test]
async fn required_level_range_is_inclusive_and_counts_no_requirement_as_level_one(app: Application) {
    app.get("/forever?min_level=40&max_level=50")
        .await
        .assert_ok()
        .assert_see("Zarmok")
        .assert_see("Ghostweave Leggings")
        .assert_dont_see("Dreadnaught Legplates")
        .assert_dont_see("Minor Channeling Ring");

    app.get("/forever?min_level=1&max_level=1")
        .await
        .assert_ok()
        .assert_see("Minor Channeling Ring")
        .assert_dont_see("Zarmok");
}

#[laravel::test]
async fn item_level_range_is_inclusive(app: Application) {
    app.get("/forever?min_item_level=55&max_item_level=75")
        .await
        .assert_ok()
        .assert_see("Ghostweave Leggings")
        .assert_see("Barrier Shield")
        .assert_see("Styleen")
        .assert_dont_see("Dreadnaught Legplates")
        .assert_dont_see("Zarmok");
}

#[laravel::test]
async fn level_inputs_are_bounded_except_for_the_highest_item_level(app: Application) {
    app.get("/forever")
        .await
        .assert_ok()
        .assert_see_html(r#"name="max_level" min="1" max="60" value="""#)
        .assert_see_html(r#"name="max_item_level" min="1" value="""#);

    app.get("/forever?min_item_level=1000")
        .await
        .assert_ok()
        .assert_see("No items match these filters.");
}

#[laravel::test]
async fn level_ranges_can_be_open_ended(app: Application) {
    app.get("/forever?min_item_level=85&max_item_level=")
        .await
        .assert_ok()
        .assert_see("Dreadnaught Legplates")
        .assert_see("Inquisition Crown")
        .assert_dont_see("Ghostweave Leggings");

    app.get("/forever?max_level=1")
        .await
        .assert_ok()
        .assert_see("Minor Channeling Ring")
        .assert_dont_see("Zarmok");
}

#[laravel::test]
async fn required_level_bounds_typed_the_wrong_way_round_still_form_a_range(app: Application) {
    app.get("/forever?min_level=50&max_level=40")
        .await
        .assert_ok()
        .assert_see("Zarmok")
        .assert_see("Ghostweave Leggings")
        .assert_dont_see("Dreadnaught Legplates")
        .assert_see_html(r#"name="min_level" min="1" max="60" value="40""#);
}

#[laravel::test(app = filler)]
async fn paginates_a_hundred_items_per_page_and_keeps_the_filters(app: Application) {
    app.get("/forever?slot=back")
        .await
        .assert_ok()
        .assert_see("Filler Cloak 100")
        .assert_dont_see("Page 1 of");

    app.get("/forever?stats=sta")
        .await
        .assert_ok()
        .assert_see("Filler Cloak 100")
        .assert_dont_see("Zarmok")
        .assert_see("Page 1 of 2")
        .assert_see("| showing 1–100")
        .assert_see_html(r#"href="http://localhost/forever?stats=sta&amp;page=2" rel="next""#);

    app.get("/forever?stats=sta&page=2")
        .await
        .assert_ok()
        .assert_see("Zarmok")
        .assert_dont_see("Filler Cloak")
        .assert_see_html(r#"href="http://localhost/forever?stats=sta&amp;page=1" rel="prev""#);
}

#[laravel::test]
async fn class_links_keep_the_filters_but_reset_the_page(app: Application) {
    app.get("/forever?slot=legs&class=mage&page=2&effect=")
        .await
        .assert_ok()
        .assert_see_html(r#"href="http://localhost/forever?slot=legs&amp;class=warrior""#)
        .assert_see_html(r#"href="http://localhost/forever?slot=legs""#)
        .assert_see_html(r#"<input type="hidden" name="class" value="mage">"#);
}

#[laravel::test]
async fn class_cards_show_no_counts(app: Application) {
    app.get("/forever")
        .await
        .assert_ok()
        .assert_see_html(r#"<span class="grow">All</span>"#)
        .assert_see_html(r#"<span class="grow">Mage</span>"#)
        .assert_dont_see_html(r#"<span class="grow">Mage</span><span"#);
}

#[laravel::test]
async fn colors_main_stats_except_stamina(app: Application) {
    app.get("/forever")
        .await
        .assert_ok()
        .assert_see_html(r#"<span class="whitespace-nowrap text-blue-600 dark:text-blue-400">+12 Intellect</span>"#)
        .assert_see_html(r#"<span class="whitespace-nowrap text-amber-800 dark:text-amber-600">+23 Strength</span>"#)
        .assert_see_html(r#"<span class="whitespace-nowrap">+37 Stamina</span>"#);
}

#[laravel::test]
async fn stats_without_matches_get_a_dashed_chip(app: Application) {
    app.get("/forever")
        .await
        .assert_ok()
        .assert_see_html(r#"dark:hover:text-gray-100 border-dashed">"#)
        .assert_see_html(r#"<details>"#);

    // a picked rarer stat opens the collapsed groups
    app.get("/forever?stats=fire-resistance")
        .await
        .assert_ok()
        .assert_see_html(r#"<details open>"#);
}

#[laravel::test]
async fn marks_forever_as_the_current_game_version(app: Application) {
    app.get("/forever")
        .await
        .assert_ok()
        .assert_see_html(r#"href="http://localhost/forever" aria-current="page""#);
}

#[laravel::test]
async fn hides_the_retail_only_statistics_link(app: Application) {
    app.get("/forever")
        .await
        .assert_ok()
        .assert_dont_see_html(r#"href="http://localhost/retail/statistics""#);
}

#[laravel::test(app = swimming)]
async fn ignores_unknown_filter_values(app: Application) {
    for query in [
        "class=death-knight",
        "stats=mastery",
        "slot=tabard",
        "min_level=0",
        "max_level=61",
        "min_item_level=0",
        "effect=equip-flying",
        "effect=equip-swim-speed:9",
        "bonus=target-murlocs",
        "source=rank-12",
    ] {
        app.get(format!("/forever?{query}"))
            .await
            .assert_ok()
            .assert_see("Zarmok")
            .assert_dont_see("Reset Filters");
    }
}

#[laravel::test]
async fn sorts_within_every_slot_table(app: Application) {
    app.get("/forever?slot=legs&sort=required_level")
        .await
        .assert_ok()
        .assert_see_in_order(&["Ghostweave Leggings", "Dreadnaught Legplates"])
        .assert_see_html(r#"<th aria-sort="ascending""#)
        .assert_see_html(r#"href="http://localhost/forever?slot=legs&amp;sort=-required_level""#)
        .assert_see_html(r#"<input type="hidden" name="sort" value="required_level">"#);

    app.get("/forever?slot=legs&sort=-item")
        .await
        .assert_ok()
        .assert_see_in_order(&["Ghostweave Leggings", "Dreadnaught Legplates"]);

    let body = app.get("/forever?sort=-item_level").await.text();
    assert_eq!(
        body.matches(r#"<th aria-sort="descending""#).count(),
        body.matches("</h2>").count(),
    );
}

#[laravel::test(app = filler)]
async fn sorting_starts_over_on_the_first_page(app: Application) {
    app.get("/forever?stats=sta&page=2")
        .await
        .assert_ok()
        .assert_see_html(r#"href="http://localhost/forever?stats=sta&amp;sort=item""#);
}
