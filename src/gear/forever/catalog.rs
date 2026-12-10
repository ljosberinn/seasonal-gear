use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use indexmap::IndexMap;
use laravel::config::Section;
use laravel::config::app::App;
use laravel::container::singleton;
use serde::Deserialize;

use super::effect::{BONUS_KINDS, OUTCOMES, TRIGGERS, parse_key};
use super::source::{self, Reputation};
use super::{ForeverClass, ForeverColumn, ForeverFilter, ForeverStat, Threshold, format_value, slug};
use crate::config::Forever;
use crate::gear::catalog::type_label;
use crate::gear::{Slot, Sort};

/// Bonus filter key matching every item with a conditional bonus.
pub const ANY_BONUS: &str = "any";

const ITEM_CLASS_WEAPON: u32 = 2;
const ARMOR_SUBCLASS_SHIELD: u32 = 6;
/// Miscellaneous weapons and fishing poles need no weapon skill.
const UNRESTRICTED_WEAPON_SUBCLASSES: [u32; 2] = [14, 20];

/// Read side of the dataset written by `forever:import`, with the filter options it offers worked
/// out once, since it only changes with a deployment.
#[derive(Debug, Deserialize)]
#[serde(from = "Dataset")]
pub struct ForeverCatalog {
    pub build: String,
    /// Rating per percent at the level cap, by stat key.
    pub ratings_per_percent: HashMap<String, f64>,
    items: Vec<Item>,
    effect_options: Vec<OptionGroup>,
    bonus_options: Vec<OptionGroup>,
    source_options: Vec<OptionGroup>,
    effect_thresholds: Thresholds,
    bonus_thresholds: Thresholds,
}

/// Threshold options by the key they narrow, each with its lowest value.
type Thresholds = HashMap<String, Vec<(String, f64)>>;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Dataset {
    build: String,
    ratings_per_percent: HashMap<String, f64>,
    items: Vec<Item>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: u32,
    pub name: String,
    pub quality: u8,
    pub item_level: u32,
    pub required_level: u32,
    pub inventory_type: u32,
    pub slot: Slot,
    pub class_id: u32,
    pub subclass_id: u32,
    pub allowable_class: i64,
    /// Stat key => value, negative for penalties.
    pub stats: IndexMap<String, i32>,
    pub effects: Vec<Effect>,
    /// Effect category key => the effect's value, for categories with a unit.
    pub effect_categories: IndexMap<String, Option<f64>>,
    pub conditional_bonuses: Vec<Bonus>,
    pub honor_rank: Option<u8>,
    pub reputation: Option<Reputation>,
    pub profession: Option<String>,
    #[serde(skip)]
    bonus_keys: IndexMap<String, Option<f64>>,
    #[serde(skip)]
    source_keys: HashSet<String>,
}

#[derive(Debug, Deserialize)]
pub struct Effect {
    pub trigger: String,
    pub text: String,
}

#[derive(Debug, Deserialize)]
pub struct Bonus {
    pub kind: String,
    pub condition: String,
    pub multiplier: Option<f64>,
}

/// Choices under an `<optgroup>`.
#[derive(Debug)]
pub struct OptionGroup {
    pub label: String,
    pub options: Vec<FilterOption>,
}

#[derive(Debug)]
pub struct FilterOption {
    pub value: String,
    pub label: String,
}

/// Result count per filter option, each counted against the other groups' active filters so it
/// previews what picking that option yields.
#[derive(Debug, Default)]
pub struct ForeverCounts {
    pub slots: HashMap<Slot, u32>,
    pub stats: HashMap<&'static str, u32>,
    pub effects: HashMap<String, u32>,
    pub bonuses: HashMap<String, u32>,
    pub sources: HashMap<String, u32>,
    pub any_slot: u32,
    pub any_stat: u32,
    pub any_effect: u32,
    pub any_bonus: u32,
    pub any_source: u32,
}

impl From<Dataset> for ForeverCatalog {
    fn from(dataset: Dataset) -> Self {
        let mut items = dataset.items;

        for item in &mut items {
            item.bonus_keys = bonus_keys(&item.conditional_bonuses);
            item.source_keys = source::keys(item);
        }

        let effect_options = effect_options(&items);
        let bonus_options = bonus_options(&items);
        let source_options = source::options(&items);

        Self {
            build: dataset.build,
            ratings_per_percent: dataset.ratings_per_percent,
            effect_thresholds: thresholds(&effect_options),
            bonus_thresholds: thresholds(&bonus_options),
            items,
            effect_options,
            bonus_options,
            source_options,
        }
    }
}

impl ForeverCatalog {
    /// Grouped by slot in slot order, then by the picked column within a slot, then highest value
    /// first for a picked effect or bonus that has one, then highest item level first.
    pub fn search(&self, filter: &ForeverFilter) -> Vec<&Item> {
        let mut results: Vec<&Item> = self
            .items
            .iter()
            .filter(|item| {
                matches_slot(item, filter)
                    && matches_levels(item, filter)
                    && has_stats(item, &filter.stats)
                    && matches_threshold(&item.effect_categories, filter.effect.as_ref())
                    && matches_threshold(&item.bonus_keys, filter.bonus.as_ref())
                    && matches_source(item, filter.source.as_deref())
                    && matches_class(item, filter.class)
            })
            .collect();
        let value = |values: &IndexMap<String, Option<f64>>, picked: Option<&Threshold>| {
            picked.map_or(0.0, |picked| values.get(&picked.key).copied().flatten().unwrap_or(0.0))
        };

        results.sort_by(|a, b| {
            slot_order(a.slot)
                .cmp(&slot_order(b.slot))
                .then_with(|| filter.sort.map_or(Ordering::Equal, |sort| by_column(sort, a, b)))
                .then_with(|| {
                    value(&b.effect_categories, filter.effect.as_ref())
                        .total_cmp(&value(&a.effect_categories, filter.effect.as_ref()))
                })
                .then_with(|| {
                    value(&b.bonus_keys, filter.bonus.as_ref()).total_cmp(&value(&a.bonus_keys, filter.bonus.as_ref()))
                })
                .then_with(|| b.item_level.cmp(&a.item_level))
                .then_with(|| a.name.cmp(&b.name))
        });

        results
    }

    /// Effect choices by trigger label: each category the dataset has, followed by one "at least"
    /// choice per higher value for categories with a unit.
    pub fn effect_options(&self) -> &[OptionGroup] {
        &self.effect_options
    }

    /// Conditional bonus choices: any bonus, then by kind its "any" choice followed by each
    /// condition alphabetically, each with "at least" choices for its higher multipliers.
    pub fn bonus_options(&self) -> &[OptionGroup] {
        &self.bonus_options
    }

    /// Honor ranks, reputations and professions; see [`source::options`].
    pub fn source_options(&self) -> &[OptionGroup] {
        &self.source_options
    }

    pub fn has_effect_option(&self, value: &str) -> bool {
        has_option(&self.effect_options, value)
    }

    pub fn has_bonus_option(&self, value: &str) -> bool {
        has_option(&self.bonus_options, value)
    }

    pub fn has_source_option(&self, value: &str) -> bool {
        has_option(&self.source_options, value)
    }

    /// Stats are AND-ed, so a stat counts the items that also have every already picked stat.
    pub fn counts(&self, filter: &ForeverFilter) -> ForeverCounts {
        let mut counts = ForeverCounts::default();

        for item in &self.items {
            if !matches_levels(item, filter) || !matches_class(item, filter.class) {
                continue;
            }

            let matches_slot = matches_slot(item, filter);
            let matches_stats = has_stats(item, &filter.stats);
            let matches_effect = matches_threshold(&item.effect_categories, filter.effect.as_ref());
            let matches_bonus = matches_threshold(&item.bonus_keys, filter.bonus.as_ref());
            let matches_source = matches_source(item, filter.source.as_deref());

            if matches_stats && matches_effect && matches_bonus && matches_source {
                counts.any_slot += 1;
                *counts.slots.entry(item.slot).or_default() += 1;
            }

            if !matches_slot {
                continue;
            }

            if matches_stats && matches_effect && matches_bonus {
                counts.any_source += 1;

                for key in &item.source_keys {
                    *counts.sources.entry(key.clone()).or_default() += 1;
                }
            }

            if !matches_source {
                continue;
            }

            if matches_effect && matches_bonus {
                counts.any_stat += 1;

                if matches_stats {
                    for (key, value) in &item.stats {
                        if let Some(stat) = ForeverStat::find(key).filter(|_| *value > 0) {
                            *counts.stats.entry(stat.key).or_default() += 1;
                        }
                    }
                }
            }

            if matches_stats && matches_bonus {
                counts.any_effect += 1;
                count_values(&mut counts.effects, &item.effect_categories, &self.effect_thresholds);
            }

            if matches_stats && matches_effect {
                counts.any_bonus += 1;
                count_values(&mut counts.bonuses, &item.bonus_keys, &self.bonus_thresholds);
            }
        }

        counts
    }
}

impl Item {
    pub fn type_label(&self) -> &'static str {
        type_label(self.class_id, self.subclass_id, self.slot, self.inventory_type)
    }

    /// Whether the class can equip the item, limited to its best armor type the way the retail list is.
    pub fn is_usable_by(&self, class: &ForeverClass) -> bool {
        if self.allowable_class > 0 && self.allowable_class & class.mask() == 0 {
            return false;
        }

        if self.class_id == ITEM_CLASS_WEAPON {
            return class.weapons.contains(&self.subclass_id)
                || UNRESTRICTED_WEAPON_SUBCLASSES.contains(&self.subclass_id);
        }

        if self.subclass_id == ARMOR_SUBCLASS_SHIELD {
            return class.shield;
        }

        !self.slot.is_armor() || self.subclass_id == class.armor
    }
}

fn by_column(sort: Sort<ForeverColumn>, a: &Item, b: &Item) -> Ordering {
    match sort.column {
        ForeverColumn::Item => sort.order(a.name.cmp(&b.name)),
        ForeverColumn::Type => sort.labels(a.type_label(), b.type_label()),
        ForeverColumn::ItemLevel => sort.order(a.item_level.cmp(&b.item_level)),
        // like the level filter, no requirement counts as level one
        ForeverColumn::RequiredLevel => sort.order(a.required_level.max(1).cmp(&b.required_level.max(1))),
    }
}

fn slot_order(slot: Slot) -> usize {
    Slot::ALL.iter().position(|known| *known == slot).unwrap_or(usize::MAX)
}

fn matches_class(item: &Item, class: Option<&ForeverClass>) -> bool {
    class.is_none_or(|class| item.is_usable_by(class))
}

fn matches_slot(item: &Item, filter: &ForeverFilter) -> bool {
    filter.slot.is_none_or(|slot| item.slot == slot)
}

fn matches_levels(item: &Item, filter: &ForeverFilter) -> bool {
    // Items without a requirement are wearable from level 1.
    let level = item.required_level.max(1);

    filter.min_level.is_none_or(|min| level >= min)
        && filter.max_level.is_none_or(|max| level <= max)
        && filter.min_item_level.is_none_or(|min| item.item_level >= min)
        && filter.max_item_level.is_none_or(|max| item.item_level <= max)
}

fn matches_source(item: &Item, picked: Option<&str>) -> bool {
    picked.is_none_or(|picked| item.source_keys.contains(picked))
}

fn matches_threshold(values: &IndexMap<String, Option<f64>>, picked: Option<&Threshold>) -> bool {
    let Some(picked) = picked else {
        return true;
    };

    values
        .get(&picked.key)
        .is_some_and(|value| picked.min.is_none_or(|min| value.unwrap_or(0.0) >= min))
}

/// Penalties such as Fletcher's Gloves' negative Parry don't count as having the stat.
fn has_stats(item: &Item, stats: &[&ForeverStat]) -> bool {
    stats
        .iter()
        .all(|stat| item.stats.get(stat.key).is_some_and(|value| *value > 0))
}

fn count_values(counts: &mut HashMap<String, u32>, values: &IndexMap<String, Option<f64>>, thresholds: &Thresholds) {
    for (key, value) in values {
        *counts.entry(key.clone()).or_default() += 1;

        for (option, threshold) in thresholds.get(key).into_iter().flatten() {
            if value.is_some_and(|value| value >= *threshold) {
                *counts.entry(option.clone()).or_default() += 1;
            }
        }
    }
}

/// Bonus filter keys the item matches, with its highest multiplier for each: [`ANY_BONUS`], the
/// bonus kind, and the kind with its condition, e.g. `target-earth-elementals`.
fn bonus_keys(bonuses: &[Bonus]) -> IndexMap<String, Option<f64>> {
    let mut values: IndexMap<String, Option<f64>> = IndexMap::new();

    for bonus in bonuses {
        for key in [ANY_BONUS.to_owned(), bonus.kind.clone(), bonus_key(bonus)] {
            let previous = values.get(&key).copied().flatten();
            let value = bonus
                .multiplier
                .map(|multiplier| previous.map_or(multiplier, |previous| previous.max(multiplier)))
                .or(previous);
            values.insert(key, value);
        }
    }

    values
}

fn bonus_key(bonus: &Bonus) -> String {
    format!("{}-{}", bonus.kind, slug(&bonus.condition))
}

/// Distinct values per key, by their formatted value, in the order the items have them.
type ValuesByKey = IndexMap<String, IndexMap<String, f64>>;

fn collect_values<'a>(values: &mut ValuesByKey, entries: impl IntoIterator<Item = (&'a String, &'a Option<f64>)>) {
    for (key, value) in entries {
        let values = values.entry(key.clone()).or_default();

        if let Some(value) = value {
            values.insert(format_value(*value), *value);
        }
    }
}

fn effect_options(items: &[Item]) -> Vec<OptionGroup> {
    let mut values = ValuesByKey::new();

    for item in items {
        collect_values(&mut values, &item.effect_categories);
    }

    let mut categories: Vec<(&String, (usize, usize))> = values
        .keys()
        .filter_map(|key| parse_key(key).map(|category| (key, category)))
        .collect();
    categories.sort_by_key(|(_, category)| *category);
    let mut groups: IndexMap<&str, Vec<FilterOption>> = IndexMap::new();

    for (key, (trigger, outcome)) in categories {
        let outcome = &OUTCOMES[outcome];
        let unit = outcome.unit.unwrap_or_default();
        groups
            .entry(TRIGGERS[trigger].label)
            .or_default()
            .extend(with_thresholds(key, outcome.label, &values[key], |value| {
                format!("{value}{unit}")
            }));
    }

    groups
        .into_iter()
        .map(|(label, options)| OptionGroup {
            label: label.to_owned(),
            options,
        })
        .collect()
}

fn bonus_options(items: &[Item]) -> Vec<OptionGroup> {
    let mut values = ValuesByKey::new();
    let mut conditions: Vec<IndexMap<String, &str>> = BONUS_KINDS.iter().map(|_| IndexMap::new()).collect();

    for item in items {
        for bonus in &item.conditional_bonuses {
            if let Some(kind) = BONUS_KINDS.iter().position(|kind| kind.value == bonus.kind) {
                conditions[kind].insert(bonus_key(bonus), &bonus.condition);
            }
        }

        collect_values(&mut values, &item.bonus_keys);
    }

    let multiplier = |value: &str| format!("{value}×");
    let mut groups = Vec::new();

    if let Some(any) = values.get(ANY_BONUS) {
        groups.push(OptionGroup {
            label: "All conditions".to_owned(),
            options: with_thresholds(ANY_BONUS, "Any condition", any, multiplier),
        });
    }

    for (kind, mut conditions) in BONUS_KINDS.iter().zip(conditions) {
        if conditions.is_empty() {
            continue;
        }

        conditions.sort_by_cached_key(|_, condition| condition.to_lowercase());
        let mut options = with_thresholds(kind.value, kind.any_label, &values[kind.value], multiplier);

        for (key, condition) in &conditions {
            options.extend(with_thresholds(key, condition, &values[key.as_str()], multiplier));
        }

        groups.push(OptionGroup {
            label: kind.label.to_owned(),
            options,
        });
    }

    groups
}

/// A choice followed by one "at least" choice per higher value; the lowest value would match the
/// same items as the choice itself.
fn with_thresholds(
    key: &str,
    label: &str,
    values: &IndexMap<String, f64>,
    format: impl Fn(&str) -> String,
) -> Vec<FilterOption> {
    let mut sorted: Vec<(&String, &f64)> = values.iter().collect();
    sorted.sort_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    let mut options = vec![FilterOption {
        value: key.to_owned(),
        label: label.to_owned(),
    }];

    for (value, _) in sorted.into_iter().skip(1) {
        options.push(FilterOption {
            value: format!("{key}:{value}"),
            label: format!("{label} ≥ {}", format(value)),
        });
    }

    options
}

fn thresholds(groups: &[OptionGroup]) -> Thresholds {
    let mut thresholds = Thresholds::new();

    for option in groups.iter().flat_map(|group| &group.options) {
        if let Some((key, value)) = option.value.split_once(':')
            && let Ok(value) = value.parse()
        {
            thresholds
                .entry(key.to_owned())
                .or_default()
                .push((option.value.clone(), value));
        }
    }

    thresholds
}

fn has_option(groups: &[OptionGroup], value: &str) -> bool {
    groups
        .iter()
        .flat_map(|group| &group.options)
        .any(|option| option.value == value)
}

#[singleton]
async fn forever_catalog(forever: Section<Forever>, app: Section<App>) -> laravel::Result<ForeverCatalog> {
    Ok(serde_json::from_slice(
        &tokio::fs::read(forever.dataset_path(&app)).await?,
    )?)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn catalog(items: serde_json::Value) -> ForeverCatalog {
        serde_json::from_value(json!({"build": "1.60.1.71139", "ratingsPerPercent": {}, "items": items})).unwrap()
    }

    fn item(id: u32, extra: serde_json::Value) -> serde_json::Value {
        let mut item = json!({
            "id": id, "name": format!("Item {id}"), "quality": 3, "itemLevel": 40, "requiredLevel": 35,
            "inventoryType": 8, "slot": "feet", "classId": 4, "subclassId": 1, "allowableClass": -1,
            "stats": {}, "effects": [], "effectCategories": {}, "conditionalBonuses": [],
        });
        item.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        item
    }

    fn labels(groups: &[OptionGroup]) -> Vec<(String, Vec<String>)> {
        groups
            .iter()
            .map(|group| {
                (
                    group.label.clone(),
                    group.options.iter().map(|option| option.value.clone()).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn effect_options_group_by_trigger_with_thresholds_above_the_lowest_value() {
        let catalog = catalog(json!([
            item(1, json!({"effectCategories": {"struck-damage": null}})),
            item(2, json!({"effectCategories": {"equip-swim-speed": 15.0}})),
            item(
                3,
                json!({"effectCategories": {"equip-swim-speed": 5.0, "equip-flying": 1.0}})
            ),
            item(4, json!({"effectCategories": {"equip-swim-speed": 8.0}})),
        ]));

        assert_eq!(
            labels(catalog.effect_options()),
            [
                (
                    "Equip".to_owned(),
                    vec![
                        "equip-swim-speed".to_owned(),
                        "equip-swim-speed:8".to_owned(),
                        "equip-swim-speed:15".to_owned()
                    ]
                ),
                ("When struck".to_owned(), vec!["struck-damage".to_owned()]),
            ]
        );
        assert_eq!(catalog.effect_options()[0].options[2].label, "Swim speed ≥ 15%");
    }

    #[test]
    fn bonus_keys_keep_the_highest_multiplier() {
        let bonus = |kind: &str, condition: &str, multiplier: Option<f64>| Bonus {
            kind: kind.to_owned(),
            condition: condition.to_owned(),
            multiplier,
        };
        let keys = bonus_keys(&[
            bonus("target", "Earth Elementals", Some(2.0)),
            bonus("target", "Titan-forged", None),
            bonus("target", "Earth Elementals", Some(3.0)),
        ]);

        assert_eq!(
            keys.into_iter().collect::<Vec<_>>(),
            [
                ("any".to_owned(), Some(3.0)),
                ("target".to_owned(), Some(3.0)),
                ("target-earth-elementals".to_owned(), Some(3.0)),
                ("target-titan-forged".to_owned(), None),
            ]
        );
    }
}
