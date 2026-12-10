mod exports;

use app::import::forever::ForeverResolver;
use app::import::forever::classifier::EffectClassifier;
use app::import::forever::spells::SpellDescriptions;
use exports::{Exports, Sources, Spell, SpellEffect, aura, points};
use laravel::http::client::{self, Request};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const BUILD: &str = "1.60.1.71139";

fn spell(id: i64, description: &'static str, effects: Vec<SpellEffect>) -> Spell {
    Spell {
        id,
        description: Some(description),
        effects,
        ..Spell::default()
    }
}

fn values(spell: Spell) -> Spell {
    Spell {
        description: None,
        ..spell
    }
}

fn resolve(exports: &Exports) -> Value {
    let dataset = ForeverResolver::new(&exports.db2(), 60).resolve(BUILD).unwrap();

    serde_json::to_value(&dataset).unwrap()
}

fn item(dataset: &Value, id: i64) -> &Value {
    dataset["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == id)
        .unwrap_or_else(|| panic!("item {id} is missing"))
}

/// Spells are 1.60.1.71139 DB2 rows; expected text matches Wowhead's Forever tooltips.
#[test]
fn fills_in_description_variables() {
    let templates: Vec<(&str, Vec<Spell>, &str)> = vec![
        (
            "effect points and another spell's values",
            vec![
                spell(
                    17350,
                    "Has a chance when struck in combat to increase your chance to block by $17351s1% for $17351d. Undead that strike you are $s2 times as likely to activate this effect.",
                    vec![points(0.0), points(2.0)],
                ),
                Spell {
                    duration: Some(10000),
                    ..spell(17351, "Chance to block increased by $s1%.", vec![points(18.0)])
                },
            ],
            "Has a chance when struck in combat to increase your chance to block by 18% for 10 sec. Undead that strike you are 2 times as likely to activate this effect.",
        ),
        (
            "points that roll within a variance",
            vec![spell(
                29647,
                "Strike the target with a Flaming Shell for $s1 Fire damage.",
                vec![SpellEffect {
                    variance: 0.36363637447,
                    ..points(38.5)
                }],
            )],
            "Strike the target with a Flaming Shell for 32 to 46 Fire damage.",
        ),
        (
            "a token followed by a letter",
            vec![spell(
                1_292_851,
                "Blasts a target for $s1 Nature damage. Mechanical targets take $s2x damage.",
                vec![
                    SpellEffect {
                        variance: 0.66666668653,
                        ..points(28.0)
                    },
                    points(2.0),
                ],
            )],
            "Blasts a target for 19 to 37 Nature damage. Mechanical targets take 2x damage.",
        ),
        (
            "an expression with the proc chance",
            vec![Spell {
                proc_chance: Some(3),
                ..spell(
                    15600,
                    "${$h/3}% chance on Melee hit to gain $s1 extra attack.",
                    vec![points(1.0), points(3.0)],
                )
            }],
            "1% chance on Melee hit to gain 1 extra attack.",
        ),
        (
            "an expression with decimals",
            vec![spell(
                1_318_954,
                "Improves your chance to get a Critical Strike with Melee and Ranged attacks by ${$s1}.1%.",
                vec![points(1.0)],
            )],
            "Improves your chance to get a Critical Strike with Melee and Ranged attacks by 1.0%.",
        ),
        (
            "an expression with the duration",
            vec![Spell {
                duration: Some(27000),
                ..spell(
                    1133,
                    "Restores ${($s1/5)*$d} mana over $d.  Must remain seated while drinking.",
                    vec![points(249.0)],
                )
            }],
            "Restores 1345 mana over 27 sec. Must remain seated while drinking.",
        ),
        (
            "the total of a regeneration aura without a period",
            vec![Spell {
                duration: Some(30000),
                ..spell(
                    1135,
                    "Restores $o1 mana over $d.  Must remain seated while drinking.",
                    vec![aura(415.0, 85)],
                )
            }],
            "Restores 2490 mana over 30 sec. Must remain seated while drinking.",
        ),
        (
            "a divided negative value",
            vec![spell(
                24429,
                "Reduces the cooldown of Counterspell by $/1000;s1 sec.",
                vec![points(-2000.0)],
            )],
            "Reduces the cooldown of Counterspell by 2 sec.",
        ),
        (
            "a condition on the reader's spells",
            vec![
                spell(
                    1_249_118,
                    "Your casts of $?s2060[Greater Heal]?s5185[Healing Touch][Greater Heal or Healing Touch] grant up to $1249119s1 increased healing.",
                    vec![SpellEffect {
                        variance: 0.5,
                        ..points(0.0)
                    }],
                ),
                values(spell(1_249_119, "", vec![points(22.0)])),
            ],
            "Your casts of Greater Heal or Healing Touch grant up to 22 increased healing.",
        ),
        (
            "plurals and pronouns",
            vec![spell(
                14134,
                "Purifies $ghis:her; target, removing $m1 disease $leffect:effects; and $m2 poison $leffect:effects;.",
                vec![points(1.0), points(3.0)],
            )],
            "Purifies his target, removing 1 disease effect and 3 poison effects.",
        ),
        (
            "another spell's description",
            vec![
                spell(1_314_143, "$@spelldesc16939", vec![]),
                spell(
                    16939,
                    "Chance on hit to grant nearby party members $s1% increased critical strike chance.",
                    vec![points(4.0)],
                ),
            ],
            "Chance on hit to grant nearby party members 4% increased critical strike chance.",
        ),
        (
            "an effect index the spell lacks",
            vec![spell(
                1_216_997,
                "Reduces all damage taken from players and their pets by $s2%.",
                vec![points(5.0)],
            )],
            "Reduces all damage taken from players and their pets by 5%.",
        ),
    ];

    for (name, spells, expected) in templates {
        let exports = Exports::new();
        exports.write(&[], &[], &spells);
        let descriptions = SpellDescriptions::new(&exports.db2()).unwrap();

        assert_eq!(descriptions.render(spells[0].id).as_deref(), Some(expected), "{name}");
    }
}

#[test]
fn renders_nothing_without_a_description() {
    let exports = Exports::new();
    exports.write(&[], &[], &[values(spell(17351, "", vec![points(18.0)]))]);

    assert_eq!(SpellDescriptions::new(&exports.db2()).unwrap().render(17351), None);
}

#[test]
fn reports_variables_it_cannot_fill_in() {
    let exports = Exports::new();
    exports.write(&[], &[], &[spell(419_417, "Returns you to $z.", vec![])]);
    let descriptions = SpellDescriptions::new(&exports.db2()).unwrap();

    assert_eq!(descriptions.render(419_417).as_deref(), Some("Returns you to ?."));
    assert_eq!(descriptions.unresolved_spells(), [419_417]);
}

#[test]
fn reports_only_variables_of_items_it_keeps() {
    let exports = Exports::new();
    exports.write(
        &[(900_001, "Poor Ring", 4, 0, 0, 45, 40, 11, -1, &[(7, 6428)])],
        &[(900_001, 0, 419_417, -1)],
        &[spell(419_417, "Returns you to $z.", vec![])],
    );
    let dataset = ForeverResolver::new(&exports.db2(), 60).resolve(BUILD).unwrap();

    assert!(dataset.items.is_empty());
    assert!(dataset.unresolved_spells.is_empty());
}

const USE: i64 = 0;
const EQUIP: i64 = 1;
const HIT: i64 = 2;

/// Spells are 1.60.1.71139 DB2 rows, named by the item effect they back.
#[test]
fn classifies_effects_by_what_their_spells_do() {
    let trigger = |aura_points: f64, aura_id: i64, trigger_spell: i64| SpellEffect {
        trigger_spell,
        ..aura(aura_points, aura_id)
    };
    let on_enemy = |effect: SpellEffect| SpellEffect {
        targets: (6, 0),
        ..effect
    };
    let effect = |effect_id: i64| SpellEffect {
        effect: effect_id,
        ..points(1.0)
    };
    let with_flags = |spell: Spell, flags: i64| Spell {
        proc_flags: Some(flags),
        ..spell
    };
    let cases: Vec<(&str, i64, Vec<Spell>, Value)> = vec![
        (
            "Argent Defender: a block buff when struck",
            EQUIP,
            vec![
                with_flags(
                    values(spell(
                        17350,
                        "",
                        vec![
                            trigger(1.0, 42, 17351),
                            SpellEffect {
                                effect: 3,
                                ..points(2.0)
                            },
                        ],
                    )),
                    0x28,
                ),
                values(spell(17351, "", vec![aura(18.0, 51)])),
            ],
            json!({ "struck-stats": null }),
        ),
        (
            "Sporid Cape: a damage shield",
            EQUIP,
            vec![values(spell(1_291_698, "", vec![aura(1.0, 15), aura(1.0, 4)]))],
            json!({ "struck-damage": null }),
        ),
        (
            "Hand of Justice: extra attacks on melee hits",
            EQUIP,
            vec![
                with_flags(
                    values(spell(15600, "", vec![trigger(1.0, 42, 15601), aura(3.0, 4)])),
                    0x14,
                ),
                values(spell(15601, "", vec![effect(19)])),
            ],
            json!({ "hit-extra-attacks": null }),
        ),
        (
            "swim speed carries its percentage",
            EQUIP,
            vec![values(spell(8747, "", vec![aura(15.0, 58)]))],
            json!({ "equip-swim-speed": 15.0 }),
        ),
        (
            "stealth detection counts levels of five points",
            EQUIP,
            vec![values(spell(12418, "", vec![aura(15.0, 17)]))],
            json!({ "equip-stealth-detection": 3.0 }),
        ),
        (
            "threat reduction carries its percentage",
            USE,
            vec![values(spell(26400, "", vec![aura(-70.0, 10)]))],
            json!({ "use-threat-reduction": 70.0 }),
        ),
        (
            "a stun on the target",
            HIT,
            vec![values(spell(56, "", vec![on_enemy(aura(1.0, 12))]))],
            json!({ "hit-crowd-control": null }),
        ),
        (
            "a lowered stat on the target",
            HIT,
            vec![values(spell(13524, "", vec![on_enemy(aura(-40.0, 99))]))],
            json!({ "hit-weaken": null }),
        ),
        (
            "a penalty is no category of its own",
            EQUIP,
            vec![values(spell(1_291_748, "", vec![aura(-25.0, 33)]))],
            json!({ "equip-other": null }),
        ),
    ];

    for (name, trigger_type, spells, expected) in cases {
        let exports = Exports::new();
        exports.write(&[], &[], &spells);
        let categories = EffectClassifier::new(&exports.db2())
            .unwrap()
            .classify(trigger_type, spells[0].id);

        assert_eq!(serde_json::to_value(&categories).unwrap(), expected, "{name}");
    }
}

/// Inputs are 1.60.1.71139 DB2 rows; expected values were read from Wowhead's Forever tooltips.
#[test]
fn computes_stats_from_the_slot_and_quality_budget() {
    let exports = Exports::new();
    exports.write(
        &[
            (
                275_000,
                "Zarmok's Plated Signet",
                4,
                0,
                3,
                45,
                40,
                11,
                -1,
                &[(48, 7857), (7, 6428), (31, 3571)],
            ),
            (11307, "Massive Longbow", 2, 2, 2, 47, 42, 15, -1, &[(48, 15000)]),
            (
                19431,
                "Styleen's Impeding Scarab",
                4,
                0,
                4,
                75,
                60,
                12,
                -1,
                &[(15, 6250), (48, 6000), (12, 3250)],
            ),
            (
                22417,
                "Dreadnaught Legplates",
                4,
                4,
                4,
                88,
                60,
                7,
                -1,
                &[(4, 3966), (7, 6379), (12, 2241), (13, 2069), (48, 5517)],
            ),
        ],
        &[],
        &[],
    );
    let dataset = resolve(&exports);
    let stats = |id: i64| serde_json::to_string(&item(&dataset, id)["stats"]).unwrap();

    assert_eq!(stats(275_000), r#"{"sta":9,"block-value":11,"hit":5}"#);
    assert_eq!(stats(11307), r#"{"block-value":9}"#);
    assert_eq!(stats(19431), r#"{"defense":13,"block":25,"block-value":24}"#);
    assert_eq!(
        stats(22417),
        r#"{"str":23,"sta":37,"defense":13,"dodge":12,"block-value":32}"#
    );
    assert_eq!(item(&dataset, 275_000)["slot"], "finger");
}

/// Requirements and recipes are 1.60.1.71346 DB2 rows; item levels share the test stat budget.
#[test]
fn reads_sources_from_requirements_and_profession_recipes() {
    let creates = |spell: i64, item: i64| Spell {
        id: spell,
        effects: vec![SpellEffect {
            effect: 24,
            item_type: item,
            ..points(1.0)
        }],
        ..Spell::default()
    };
    let exports = Exports::new();
    exports.write_with_sources(
        &[
            (16442, "Marshal's Silk Leggings", 4, 1, 4, 75, 60, 7, -1, &[(7, 5000)]),
            (20041, "Highlander's Plate Girdle", 4, 4, 3, 75, 58, 6, -1, &[(7, 5000)]),
            (
                234_016,
                "Signet Ring of the Bronze Dragonflight",
                4,
                0,
                4,
                75,
                60,
                11,
                -1,
                &[(7, 5000)],
            ),
            (16984, "Black Dragonscale Boots", 4, 3, 4, 75, 56, 8, -1, &[(7, 5000)]),
            (18608, "Benediction", 2, 10, 4, 75, 60, 17, -1, &[(7, 5000)]),
        ],
        &[],
        &[creates(20855, 16984), creates(23151, 18608)],
        Sources {
            requirements: &[(16442, 16, 0, 0), (20041, 0, 509, 5), (234_016, 0, 910, 3)],
            factions: &[
                (509, "The League of Arathor", 891),
                (891, "Alliance Forces", 0),
                (910, "Brood of Nozdormu", 0),
            ],
            skill_lines: &[(165, "Leatherworking", 11)],
            recipes: &[(20855, 165)],
        },
    );
    let dataset = resolve(&exports);
    let sources = |id: i64| {
        let item = item(&dataset, id);

        [&item["honorRank"], &item["reputation"], &item["profession"]].map(Value::clone)
    };

    assert_eq!(sources(16442), [json!(12), Value::Null, Value::Null]);
    assert_eq!(
        sources(20041),
        [
            Value::Null,
            json!({"faction": "The League of Arathor", "standing": 5, "pvp": true}),
            Value::Null
        ]
    );
    assert_eq!(
        sources(234_016)[1],
        json!({"faction": "Brood of Nozdormu", "standing": 3, "pvp": false})
    );
    assert_eq!(sources(16984), [Value::Null, Value::Null, json!("Leatherworking")]);
    // created by a quest's spell rather than a recipe
    assert_eq!(sources(18608), [Value::Null, Value::Null, Value::Null]);
    assert!(item(&dataset, 18608).get("profession").is_none());
}

#[test]
fn reads_rating_conversions_at_the_level_cap() {
    let exports = Exports::new();
    exports.write(&[], &[], &[]);

    assert_eq!(
        serde_json::to_string(&resolve(&exports)["ratingsPerPercent"]).unwrap(),
        r#"{"dodge":12.0,"parry":15.0,"block":5.0,"hit":10.0,"crit":14.0,"haste":10.0,"expertise":10.0}"#
    );
}

#[test]
fn rounds_a_stat_listed_twice_once() {
    // 2 × 1786 × 14 / 10000 = 5.0; rounding each 2.5 separately would give 6.
    let exports = Exports::new();
    exports.write(
        &[(
            900_001,
            "Doubled Ring",
            4,
            0,
            3,
            45,
            40,
            11,
            -1,
            &[(7, 1786), (7, 1786)],
        )],
        &[],
        &[],
    );

    assert_eq!(resolve(&exports)["items"][0]["stats"], json!({ "sta": 5 }));
}

#[test]
fn skips_items_nobody_can_use_or_that_lack_stats() {
    let exports = Exports::new();
    let stamina: &[(i64, i64)] = &[(7, 6428)];
    exports.write(
        &[
            (900_001, "Poor Ring", 4, 0, 0, 45, 40, 11, -1, stamina),
            (900_002, "Test Haste Chest", 4, 4, 4, 45, 40, 5, -1, &[(36, 6428)]),
            (
                900_003,
                "Ring of Uber Resists (TEST)",
                4,
                0,
                4,
                45,
                40,
                11,
                -1,
                &[(55, 6428)],
            ),
            (900_004, "Placeholder Ring", 4, 0, 3, 45, 70, 11, -1, stamina),
            (900_005, "Plain Ring", 4, 0, 3, 45, 40, 11, -1, &[]),
            (900_006, "Fancy Shirt", 4, 0, 3, 45, 40, 4, -1, stamina),
            (
                900_007,
                "Flowing Ritual Robes DEPRECATED",
                4,
                0,
                3,
                45,
                40,
                20,
                -1,
                stamina,
            ),
            (
                900_008,
                "Deprecated Silver-thread Cowl",
                4,
                0,
                3,
                45,
                40,
                1,
                -1,
                stamina,
            ),
            (900_009, "90 Epic Frost Robes", 4, 0, 4, 45, 40, 20, -1, stamina),
            (900_010, "Kept Ring", 4, 0, 3, 45, 40, 11, -1, stamina),
        ],
        &[],
        &[],
    );
    let ids: Vec<i64> = resolve(&exports)["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_i64().unwrap())
        .collect();

    assert_eq!(ids, [900_010]);
}

#[test]
fn reports_stat_ids_it_cannot_name() {
    let exports = Exports::new();
    exports.write(
        &[(
            900_001,
            "Mystery Ring",
            4,
            0,
            3,
            45,
            40,
            11,
            -1,
            &[(7, 6428), (999, 5000)],
        )],
        &[],
        &[],
    );
    let dataset = ForeverResolver::new(&exports.db2(), 60).resolve(BUILD).unwrap();

    assert_eq!(dataset.unknown_stats.into_iter().collect::<Vec<_>>(), [(999, 1)]);
    assert_eq!(dataset.items[0].stats.iter().collect::<Vec<_>>(), [(&"sta", &9)]);
}

/// Wowhead's tooltips read e.g. "Equip: Has a chance when struck in combat to increase your chance
/// to block by 18%…".
#[test]
fn adds_use_equip_and_chance_on_hit_lines_with_their_cooldowns() {
    let exports = Exports::new();
    let stamina: &[(i64, i64)] = &[(7, 6428)];
    exports.write(
        &[
            (13243, "Argent Defender", 4, 6, 3, 45, 0, 14, -1, stamina),
            (18820, "Talisman of Ephemeral Power", 4, 0, 3, 45, 60, 12, -1, stamina),
            (12798, "Annihilator", 2, 0, 3, 45, 58, 13, -1, stamina),
        ],
        &[(13243, 1, 17350, -1), (18820, 0, 23271, 90000), (12798, 2, 16928, -1)],
        &[
            Spell {
                proc_cooldown: Some(20000),
                ..spell(
                    17350,
                    "Has a chance when struck in combat to increase your chance to block by $17351s1% for $17351d.",
                    vec![],
                )
            },
            Spell {
                duration: Some(10000),
                ..values(spell(17351, "", vec![points(18.0)]))
            },
            Spell {
                duration: Some(15000),
                ..spell(
                    23271,
                    "Increases damage and healing done by magical spells and effects by up to $s1 for $d.",
                    vec![points(175.0)],
                )
            },
            spell(
                16928,
                "Reduces an enemy's armor by $s1. Stacks up to 3 times.",
                vec![points(200.0)],
            ),
        ],
    );
    let dataset = resolve(&exports);

    assert_eq!(
        item(&dataset, 13243)["effects"],
        json!([{ "trigger": "equip", "text": "Has a chance when struck in combat to increase your chance to block by 18% for 10 sec. (20s cooldown)" }])
    );
    assert_eq!(
        item(&dataset, 18820)["effects"],
        json!([{ "trigger": "use", "text": "Increases damage and healing done by magical spells and effects by up to 175 for 15 sec. (1 Min, 30 Sec Cooldown)" }])
    );
    assert_eq!(
        item(&dataset, 12798)["effects"],
        json!([{ "trigger": "hit", "text": "Reduces an enemy's armor by 200. Stacks up to 3 times." }])
    );
}

#[test]
fn keeps_items_whose_only_bonus_is_an_effect() {
    let exports = Exports::new();
    exports.write(
        &[
            (6629, "Sporid Cape", 4, 1, 3, 45, 17, 16, -1, &[]),
            (900_001, "Rune Bracers", 4, 1, 3, 45, 17, 9, -1, &[]),
            (900_002, "Silent Bracers", 4, 1, 3, 45, 17, 9, -1, &[]),
        ],
        &[
            (6629, 1, 1_291_698, -1),
            (900_001, 6, 900_010, -1),
            (900_002, 1, 900_011, -1),
        ],
        &[
            spell(
                1_291_698,
                "When struck in combat, inflicts $s2 Nature damage to the attacker.",
                vec![aura(1.0, 15), aura(1.0, 4)],
            ),
            spell(900_010, "Engrave your bracers with a rune.", vec![]),
            values(spell(900_011, "", vec![points(50.0)])),
        ],
    );
    let dataset = resolve(&exports);

    assert_eq!(dataset["items"].as_array().unwrap().len(), 1);
    assert_eq!(dataset["items"][0]["id"], 6629);
    assert_eq!(dataset["items"][0]["stats"], json!({}));
    assert_eq!(
        dataset["items"][0]["effects"],
        json!([{ "trigger": "equip", "text": "When struck in combat, inflicts 1 Nature damage to the attacker." }])
    );
    assert_eq!(
        dataset["items"][0]["effectCategories"],
        json!({ "struck-damage": null })
    );
}

#[test]
fn keeps_the_highest_value_of_an_effect_category() {
    let exports = Exports::new();
    exports.write(
        &[(900_001, "Fishy Boots", 4, 1, 3, 45, 17, 8, -1, &[])],
        &[(900_001, 1, 24090, -1), (900_001, 1, 8747, -1)],
        &[
            spell(
                24090,
                "Increases running and swimming speed by $s1%.",
                vec![aura(8.0, 31), aura(8.0, 58)],
            ),
            spell(8747, "Increases swim speed by $s1%.", vec![aura(15.0, 58)]),
        ],
    );

    assert_eq!(
        serde_json::to_string(&resolve(&exports)["items"][0]["effectCategories"]).unwrap(),
        r#"{"equip-run-speed":8.0,"equip-swim-speed":15.0}"#
    );
}

#[test]
fn reads_conditional_bonuses_from_the_rendered_effect_text() {
    let exports = Exports::new();
    exports.write(
        &[(273_840, "Cursed Murloc Eye", 4, 0, 3, 29, 24, 12, -1, &[])],
        &[(273_840, 1, 1_292_674, -1)],
        &[
            spell(
                1_292_674,
                "Spells and attacks deal $1292675s1 Shadow damage. Deals $s1 times as much damage to Murlocs.",
                vec![trigger_spell(aura(4.0, 42), 1_292_675)],
            ),
            values(spell(
                1_292_675,
                "",
                vec![SpellEffect {
                    effect: 2,
                    targets: (6, 0),
                    ..points(2.0)
                }],
            )),
        ],
    );

    assert_eq!(
        resolve(&exports)["items"][0]["conditionalBonuses"],
        json!([{ "kind": "target", "condition": "Murlocs", "multiplier": 4.0 }])
    );
}

fn trigger_spell(effect: SpellEffect, trigger_spell: i64) -> SpellEffect {
    SpellEffect {
        trigger_spell,
        ..effect
    }
}

#[laravel::test]
async fn writes_the_dataset_and_warns_about_unknown_stats(app: Application) {
    let exports = Exports::new();
    exports.write(
        &[(
            275_000,
            "Zarmok's Plated Signet",
            4,
            0,
            3,
            45,
            40,
            11,
            -1,
            &[(48, 7857), (7, 6428), (31, 3571), (999, 5000)],
        )],
        &[],
        &[],
    );
    std::fs::write(exports.path("hotfixes.json"), r#"{"ItemSparse":"2026-11-26 04:47:19"}"#).unwrap();
    let output = exports.path("forever.json");

    app.command_args(import(&exports, &output))
        .await
        .assert_successful()
        .assert_error_output_contains(r#"Skipped unknown stat IDs (ID => stat count): {"999":1}"#);

    let dataset = exports::read(&output);
    assert_eq!(dataset["build"], BUILD);
    // recorded beside the dataset, so a hotfix that changes no item leaves it untouched
    assert!(dataset.get("hotfixes").is_none());
    assert_eq!(
        exports::read(&exports.path("forever.hotfixes.json")),
        json!({ "ItemSparse": "2026-11-26 04:47:19" })
    );
    assert_eq!(
        dataset["items"][0]["stats"],
        json!({ "sta": 9, "block-value": 11, "hit": 5 })
    );
    assert!(dataset.get("unknownStats").is_none());
}

#[laravel::test]
async fn warns_about_spell_descriptions_it_cannot_fill_in(app: Application) {
    let exports = Exports::new();
    exports.write(
        &[(900_001, "Homing Ring", 4, 0, 3, 45, 40, 11, -1, &[])],
        &[(900_001, 0, 419_417, -1)],
        &[spell(419_417, "Returns you to $z.", vec![])],
    );
    let output = exports.path("forever.json");

    app.command_args(import(&exports, &output))
        .await
        .assert_successful()
        .assert_error_output_contains("Spell descriptions with variables left unfilled: 419417");

    assert!(exports::read(&output).get("unresolvedSpells").is_none());
}

#[laravel::test]
async fn fails_without_writing_when_no_item_resolves(app: Application) {
    let exports = Exports::new();
    exports.write(&[(900_001, "Plain Ring", 4, 0, 3, 45, 40, 11, -1, &[])], &[], &[]);
    let output = exports.path("forever.json");

    app.command_args(import(&exports, &output))
        .await
        .assert_failed()
        .assert_error_output_contains("No items resolved.");

    assert!(!output.exists());
}

/// Builds of their own, since the import downloads into the application's storage directory.
const UNCHANGED_BUILD: &str = "1.60.1.1";
const HOTFIXED_BUILD: &str = "1.60.1.2";

#[laravel::test]
async fn keeps_the_dataset_while_build_and_hotfixes_are_unchanged(app: Application) {
    let exports = Exports::new();
    let output = exports.path("forever.json");
    let previous = format!(r#"{{"build":"{UNCHANGED_BUILD}"}}"#);
    std::fs::write(&output, &previous).unwrap();
    std::fs::write(
        exports.path("forever.hotfixes.json"),
        r#"{"ItemSparse":"2026-11-26 04:47:19"}"#,
    )
    .unwrap();
    let _http = fake_wago(&exports, "2026-11-26 04:47:19");

    app.command_args(download(&output, UNCHANGED_BUILD))
        .await
        .assert_successful()
        .assert_error_output_contains(&format!(
            "Dataset already has build {UNCHANGED_BUILD} and its current hotfixes."
        ));

    assert_eq!(std::fs::read_to_string(&output).unwrap(), previous);
    assert!(!downloads(UNCHANGED_BUILD).exists());
}

#[laravel::test]
async fn lists_tables_with_new_hotfixes_before_importing(app: Application) {
    let exports = Exports::new();
    let output = exports.path("forever.json");
    std::fs::write(&output, format!(r#"{{"build":"{HOTFIXED_BUILD}"}}"#)).unwrap();
    std::fs::write(
        exports.path("forever.hotfixes.json"),
        r#"{"ItemSparse":"2026-11-18 08:40:18"}"#,
    )
    .unwrap();
    let _http = fake_wago(&exports, "2026-11-26 04:47:19");

    let result = app.command_args(download(&output, HOTFIXED_BUILD)).await;
    // a failed import keeps its exports for a look
    let _ = std::fs::remove_dir_all(downloads(HOTFIXED_BUILD));

    result
        .assert_failed()
        .assert_output_contains("2026-11-18 08:40:18")
        .assert_output_contains("2026-11-26 04:47:19")
        .assert_error_output_contains("No items resolved.");
}

fn import(exports: &Exports, output: &std::path::Path) -> Vec<String> {
    vec![
        "forever:import".to_owned(),
        format!("--from={}", exports.directory.display()),
        format!("--build={BUILD}"),
        format!("--output={}", output.display()),
    ]
}

fn download(output: &std::path::Path, build: &str) -> Vec<String> {
    vec![
        "forever:import".to_owned(),
        format!("--build={build}"),
        format!("--output={}", output.display()),
    ]
}

fn downloads(build: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("storage/app/private/db2/wowf-{build}"))
}

/// Serves exports without items, so an import that gets past the hotfix check resolves nothing.
fn fake_wago(exports: &Exports, item_sparse_hotfix: &'static str) -> client::HttpFake {
    exports.write(&[], &[], &[]);
    let directory = exports.directory.clone();

    client::fake().with("*", move |request: &Request| {
        let url = request.url();

        if url.contains("/api/casc/") {
            let table = std::fs::read(directory.join("gt_combat_ratings_by_level.txt")).unwrap();

            return client::response().body(table);
        }

        let table = url
            .split("/db2/")
            .nth(1)
            .and_then(|rest| rest.split('/').next())
            .unwrap();
        let response = client::response().body(std::fs::read(directory.join(format!("{table}.csv"))).unwrap());

        if table == "ItemSparse" {
            response.header("X-Hotfix-Modified-At", item_sparse_hotfix)
        } else {
            response
        }
    })
}
