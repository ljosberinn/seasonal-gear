//! The WoW Forever item dataset, every Uncommon or better weapon and armor piece with stats or
//! effects.

pub mod bonuses;
pub mod classifier;
pub mod sources;
pub mod spells;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

use indexmap::IndexMap;
use regex::Regex;
use serde::Serialize;

use self::bonuses::Bonus;
use self::classifier::{EffectClassifier, TRIGGER_EQUIP, TRIGGER_HIT, TRIGGER_USE};
use self::sources::{Reputation, Sources};
use self::spells::SpellDescriptions;
use super::db2::Db2Directory;
use crate::gear::Slot;
use crate::gear::forever::{ForeverStat, format_value};

const ITEM_CLASSES: [i64; 2] = [2, 4];
const MIN_QUALITY: i64 = 2;
const MAX_STATS: usize = 10;
const NO_STAT: i64 = -1;

/// Unshipped debug and placeholder items, e.g. "Test Haste Chest", "Ring of Uber Resists (TEST)",
/// "Flowing Ritual Robes DEPRECATED" or "90 Epic Frost Robes".
static PLACEHOLDER_ITEM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?-u:\b)test(?-u:\b)|(?-u:\b)deprecated(?-u:\b)|^[0-9]+ ").expect("the pattern is valid")
});

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dataset {
    pub build: String,
    /// Rating points per percent at the level cap, by stat key.
    pub ratings_per_percent: IndexMap<&'static str, f64>,
    pub items: Vec<Item>,
    /// Stat IDs [`ForeverStat`] doesn't know => how many items have them, which the import reports.
    #[serde(skip)]
    pub unknown_stats: BTreeMap<i64, usize>,
    /// Spells whose description had a variable that couldn't be filled in, which the import reports.
    #[serde(skip)]
    pub unresolved_spells: Vec<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: i64,
    pub name: String,
    pub quality: i64,
    pub item_level: i64,
    pub required_level: i64,
    pub inventory_type: i64,
    pub slot: &'static str,
    pub class_id: i64,
    pub subclass_id: i64,
    pub allowable_class: i64,
    pub stats: IndexMap<&'static str, i64>,
    pub effects: Vec<Line>,
    pub effect_categories: IndexMap<String, Option<f64>>,
    pub conditional_bonuses: Vec<Bonus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub honor_rank: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reputation: Option<Reputation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profession: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Line {
    pub trigger: &'static str,
    pub text: String,
}

/// An item's tooltip lines, their categories with the highest value it has in each, and its
/// conditional bonuses.
#[derive(Debug, Default)]
struct ItemEffects {
    lines: Vec<Line>,
    categories: IndexMap<String, Option<f64>>,
    /// By kind and condition.
    bonuses: IndexMap<(&'static str, String), Bonus>,
}

/// `ItemEffect.TriggerType` values that show on the tooltip, e.g. not the rune an item teaches.
fn effect_trigger(trigger_type: i64) -> Option<&'static str> {
    match trigger_type {
        TRIGGER_USE => Some("use"),
        TRIGGER_EQUIP => Some("equip"),
        TRIGGER_HIT => Some("hit"),
        _ => None,
    }
}

pub struct ForeverResolver<'a> {
    db2: &'a Db2Directory,
    max_level: i64,
}

impl<'a> ForeverResolver<'a> {
    pub const fn new(db2: &'a Db2Directory, max_level: i64) -> Self {
        Self { db2, max_level }
    }

    pub fn resolve(&self, build: &str) -> laravel::Result<Dataset> {
        let item_classes = self
            .db2
            .keyed("Item", "ID", |row| ITEM_CLASSES.contains(&row.int("ClassID")))?;
        let mut candidates = Vec::new();

        for row in self.db2.rows("ItemSparse")? {
            let row = row?;
            let item = item_classes.get(&row.int("ID"));
            let slot = Slot::from_inventory_type(row.int("InventoryType"));

            // Requirements above the level cap only show up on placeholder items.
            let (Some(item), Some(slot)) = (item, slot) else {
                continue;
            };

            if row.int("OverallQualityID") < MIN_QUALITY
                || row.int("RequiredLevel") > self.max_level
                || PLACEHOLDER_ITEM.is_match(row.get("Display_lang"))
            {
                continue;
            }

            candidates.push((row, item, slot));
        }

        // Rendering only these items' effects keeps unshipped items out of the unresolved spell report.
        let candidate_ids = candidates.iter().map(|(row, _, _)| row.int("ID")).collect();
        let spells = SpellDescriptions::new(self.db2)?;
        let mut effects = self.effects(&candidate_ids, &spells, &EffectClassifier::new(self.db2)?)?;
        let points = self.db2.keyed("RandPropPoints", "ID", |_| true)?;
        let sources = Sources::new(self.db2)?;
        let mut items = Vec::new();
        let mut unknown_stats: BTreeMap<i64, usize> = BTreeMap::new();

        for (row, item, slot) in candidates {
            let quality = row.int("OverallQualityID");
            let budget = points.get(&row.int("ItemLevel")).map_or(0, |points| {
                points.int(&budget_column(quality, row.int("InventoryType")))
            });
            let mut allocations: IndexMap<i64, i64> = IndexMap::new();

            for index in 0..MAX_STATS {
                let stat = row.int(&format!("StatModifier_bonusStat_{index}"));
                let allocation = row.int(&format!("StatPercentEditor_{index}"));

                if stat != NO_STAT && allocation != 0 {
                    *allocations.entry(stat).or_default() += allocation;
                }
            }

            let mut stats: Vec<(usize, &'static ForeverStat, i64)> = Vec::new();

            for (stat_id, allocation) in allocations {
                let Some((order, stat)) = ForeverStat::all().enumerate().find(|(_, stat)| stat.id == stat_id) else {
                    *unknown_stats.entry(stat_id).or_default() += 1;
                    continue;
                };

                // A stat listed twice is rounded once, like the retail stat formula does.
                #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
                let value = ((allocation * budget) as f64 / 10000.0).round() as i64;

                if value != 0 {
                    stats.push((order, stat, value));
                }
            }

            let item_effects = effects.swap_remove(&row.int("ID")).unwrap_or_default();

            if stats.is_empty() && item_effects.lines.is_empty() {
                continue;
            }

            stats.sort_by_key(|(order, _, _)| *order);

            items.push(Item {
                id: row.int("ID"),
                name: row.get("Display_lang").to_owned(),
                quality,
                item_level: row.int("ItemLevel"),
                required_level: row.int("RequiredLevel"),
                inventory_type: row.int("InventoryType"),
                slot: slot.value(),
                class_id: item.int("ClassID"),
                subclass_id: item.int("SubclassID"),
                allowable_class: row.int("AllowableClass"),
                stats: stats.into_iter().map(|(_, stat, value)| (stat.key, value)).collect(),
                effects: item_effects.lines,
                effect_categories: item_effects.categories,
                conditional_bonuses: item_effects.bonuses.into_values().collect(),
                honor_rank: Sources::honor_rank(&row),
                reputation: sources.reputation(&row),
                profession: sources.profession(row.int("ID")),
            });
        }

        items.sort_by_key(|item| item.id);

        Ok(Dataset {
            build: build.to_owned(),
            ratings_per_percent: self.ratings_per_percent()?,
            items,
            unknown_stats,
            unresolved_spells: spells.unresolved_spells(),
        })
    }

    /// Each item's use, equip and chance on hit effects in tooltip order, by item ID.
    fn effects(
        &self,
        items: &HashSet<i64>,
        spells: &SpellDescriptions,
        classifier: &EffectClassifier,
    ) -> laravel::Result<IndexMap<i64, ItemEffects>> {
        let mut links: HashMap<i64, Vec<i64>> = HashMap::new();

        for row in self.db2.rows("ItemXItemEffect")? {
            let row = row?;

            if items.contains(&row.int("ItemID")) {
                links
                    .entry(row.int("ItemEffectID"))
                    .or_default()
                    .push(row.int("ItemID"));
            }
        }

        let mut item_effects = self.db2.keyed("ItemEffect", "ID", |row| {
            links.contains_key(&row.int("ID")) && effect_trigger(row.int("TriggerType")).is_some()
        })?;
        item_effects.sort_by_cached_key(|_, effect| (effect.int("LegacySlotIndex"), effect.int("ID")));
        let mut result: IndexMap<i64, ItemEffects> = IndexMap::new();

        for effect in item_effects.values() {
            let spell_id = effect.int("SpellID");
            let trigger_type = effect.int("TriggerType");
            let trigger = effect_trigger(trigger_type).expect("only tooltip triggers are kept");

            // Spells without a description only carry values for other spells, like the damage a
            // use effect deals.
            let Some(text) = spells.render(spell_id).filter(|text| !text.is_empty()) else {
                continue;
            };

            let cooldown = if trigger == "use" {
                let cooldown = effect.int("CoolDownMSec").max(0);

                format_use_cooldown(if cooldown == 0 {
                    effect.int("CategoryCoolDownMSec").max(0)
                } else {
                    cooldown
                })
            } else if spells.mentions_proc_cooldown(spell_id) {
                String::new()
            } else {
                format_proc_cooldown(spells.proc_cooldown(spell_id))
            };
            let categories = classifier.classify(trigger_type, spell_id);
            let bonuses = bonuses::parse(&text);
            let line = format!("{text} {cooldown}").trim_matches(is_trimmed).to_owned();

            for item_id in &links[&effect.int("ID")] {
                let entry = result.entry(*item_id).or_default();
                entry.lines.push(Line {
                    trigger,
                    text: line.clone(),
                });

                for (key, value) in &categories {
                    let previous = entry.categories.get(key).copied().flatten();
                    let merged = match value {
                        Some(value) => Some(previous.map_or(*value, |previous| previous.max(*value))),
                        None => previous,
                    };
                    entry.categories.insert(key.clone(), merged);
                }

                for bonus in &bonuses {
                    let key = (bonus.kind, bonus.condition.clone());
                    let previous = entry.bonuses.get(&key).and_then(|bonus| bonus.multiplier);
                    let multiplier = match bonus.multiplier {
                        Some(multiplier) => Some(previous.map_or(multiplier, |previous| previous.max(multiplier))),
                        None => previous,
                    };
                    entry.bonuses.insert(
                        key,
                        Bonus {
                            multiplier,
                            ..bonus.clone()
                        },
                    );
                }
            }
        }

        for entry in result.values_mut() {
            entry.categories.sort_keys();
        }

        Ok(result)
    }

    /// Rating points per percent at the level cap, by stat key.
    fn ratings_per_percent(&self) -> laravel::Result<IndexMap<&'static str, f64>> {
        let table = self.db2.game_table("combat_ratings_by_level")?;
        let ratings = table
            .get(&self.max_level)
            .ok_or_else(|| laravel::Error::msg(format!("No combat ratings for level {}", self.max_level)))?;

        ForeverStat::all()
            .filter_map(|stat| Some((stat.key, stat.rating_column()?)))
            .map(|(key, column)| {
                let rating = ratings
                    .get(column)
                    .copied()
                    .ok_or_else(|| laravel::Error::msg(format!("No {column} combat rating")))?;

                Ok((key, rating))
            })
            .collect()
    }
}

const fn is_trimmed(char: char) -> bool {
    matches!(char, ' ' | '\t' | '\n' | '\r' | '\0' | '\x0B')
}

/// The game's wording, e.g. "(1 Min, 30 Sec Cooldown)".
fn format_use_cooldown(milliseconds: i64) -> String {
    let mut seconds = milliseconds / 1000;
    let mut parts = Vec::new();

    for (unit, length) in [("Day", 86400), ("Hour", 3600), ("Min", 60), ("Sec", 1)] {
        let count = seconds / length;
        seconds %= length;

        if count > 0 {
            let plural = if count > 1 && matches!(unit, "Day" | "Hour") {
                "s"
            } else {
                ""
            };
            parts.push(format!("{count} {unit}{plural}"));
        }
    }

    if parts.is_empty() {
        String::new()
    } else {
        format!("({} Cooldown)", parts.join(", "))
    }
}

/// The game doesn't show internal cooldowns; this is Wowhead's wording, e.g. "(20s cooldown)".
/// Sub-second ones only stop a proc from triggering itself, so they're left out.
#[allow(clippy::cast_precision_loss)]
fn format_proc_cooldown(milliseconds: i64) -> String {
    if milliseconds < 1000 {
        return String::new();
    }

    format!("({}s cooldown)", format_value(milliseconds as f64 / 1000.0))
}

/// `RandPropPoints` column holding the stat budget for an item's quality and slot.
fn budget_column(quality: i64, inventory_type: i64) -> String {
    let tier = match quality {
        4.. => "Epic",
        3 => "Superior",
        _ => "Good",
    };
    let slot_group = match inventory_type {
        1 | 5 | 7 | 17 | 20 => 0,
        3 | 6 | 8 | 10 | 12 => 1,
        2 | 9 | 11 | 14 | 16 | 22 | 23 => 2,
        13 | 21 => 3,
        _ => 4,
    };

    format!("{tier}_{slot_group}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cooldowns_read_like_tooltips() {
        assert_eq!(format_use_cooldown(90_000), "(1 Min, 30 Sec Cooldown)");
        assert_eq!(format_use_cooldown(7_200_000), "(2 Hours Cooldown)");
        assert_eq!(format_use_cooldown(0), "");
        assert_eq!(format_proc_cooldown(20_000), "(20s cooldown)");
        assert_eq!(format_proc_cooldown(1_500), "(1.5s cooldown)");
        assert_eq!(format_proc_cooldown(500), "");
    }
}
