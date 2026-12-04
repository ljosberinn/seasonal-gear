use std::collections::{HashMap, HashSet};
use std::fmt;
use std::marker::PhantomData;

use indexmap::IndexMap;
use serde::de::value::MapAccessDeserializer;
use serde::de::{self, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};

use super::Slot;
use super::classes::{Class, Spec};
use super::filter::{GearFilter, ItemSetFilter, SECONDARY_STATS, SourceType};

/// Secondaries at least this share of the next higher one read as roughly equal.
const NEAR_EQUAL_RATIO: f64 = 0.9;

const ITEM_CLASS_WEAPON: u32 = 2;
const ARMOR_SUBCLASS_SHIELD: u32 = 6;
const INVENTORY_TYPE_HELD_IN_OFF_HAND: u32 = 23;

/// Read side of the dataset written by `gear:import`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GearCatalog {
    pub build: String,
    /// Where Wowhead serves the version's tooltips, such as `ptr`; Retail's have no path.
    pub wowhead_path: Option<String>,
    pub season: Season,
    /// Season instances, each with its journal encounter IDs in Adventure Guide order. The main
    /// raid's end with the pseudo-encounter of its lieutenants' BoEs, whose ID is the raid's negated.
    #[serde(deserialize_with = "map_or_empty_list")]
    instances: IndexMap<i64, Instance>,
    #[serde(deserialize_with = "map_or_empty_list")]
    encounters: HashMap<i64, Encounter>,
    /// Upgrade track key => name, lowest first.
    #[serde(deserialize_with = "map_or_empty_list")]
    tracks: IndexMap<String, String>,
    items: Vec<Item>,
    sources: Vec<Source>,
}

#[derive(Debug, Deserialize)]
pub struct Season {
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct Instance {
    pub icon: Option<String>,
    /// Journal encounter IDs in Adventure Guide order.
    pub encounters: Vec<i64>,
}

#[derive(Debug, Deserialize)]
struct Encounter {
    icon: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: u32,
    pub name: String,
    pub slot: Slot,
    pub inventory_type: u32,
    pub class_id: u32,
    pub subclass_id: u32,
    pub quality: u32,
    /// A bitmask of ChrClasses IDs, or -1 for every class.
    pub allowable_class: i64,
    /// The loot spec override's ChrSpecialization IDs; empty means any spec.
    pub specs: Vec<u32>,
    pub primaries: Vec<String>,
    /// Secondary stat key => budget, in the dataset's order, which breaks ties.
    #[serde(deserialize_with = "map_or_empty_list")]
    pub secondaries: IndexMap<String, u32>,
    /// Crafted items take whichever secondaries the crafter picks, and random-stat drops can roll any.
    pub choice_stats: bool,
    /// Stat sets the item rolls one of, such as Fabled gear's Chronosurge and Vigilance.
    #[serde(default)]
    pub stat_rolls: Vec<Vec<RolledStat>>,
    /// The highest item level the item reaches.
    pub item_level: Option<u32>,
    /// The item's top rank by upgrade track key.
    #[serde(deserialize_with = "map_or_empty_list")]
    pub tracks: IndexMap<String, Rank>,
    pub default_bonus_lists: Vec<u32>,
    pub sockets: u32,
    pub on_use: bool,
    pub on_equip: bool,
    pub embellished: bool,
    pub item_set: Option<ItemSet>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RolledStat {
    pub name: String,
    pub amount: u32,
    pub bonus_list: u32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rank {
    pub bonus_list: u32,
    pub item_level: u32,
}

#[derive(Debug, Deserialize)]
pub struct ItemSet {
    pub id: u32,
    pub name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    item_id: u32,
    /// `None` for source types the site doesn't show.
    #[serde(rename = "type", deserialize_with = "source_type")]
    pub kind: Option<SourceType>,
    pub instance_id: Option<i64>,
    pub instance: Option<String>,
    pub encounter_id: Option<i64>,
    pub encounter: Option<String>,
}

impl Source {
    fn is_from_encounter(&self, encounter: Option<i64>) -> bool {
        encounter.is_none() || !self.kind.is_some_and(SourceType::drops_from_bosses) || self.encounter_id == encounter
    }

    fn boss(&self) -> Option<i64> {
        self.encounter_id
            .filter(|_| self.kind.is_some_and(SourceType::drops_from_bosses))
    }
}

/// A search result with the upgrade rank its link shows.
#[derive(Debug)]
pub struct Found<'a> {
    pub item: &'a Item,
    pub sources: Vec<&'a Source>,
    pub rank: Option<Rank>,
}

#[derive(Debug)]
pub struct Raid {
    pub instance_id: i64,
    pub name: String,
    /// Journal encounter ID and name of each boss that drops loot, in Adventure Guide order.
    pub encounters: Vec<(i64, String)>,
}

/// Result count per filter option, each counted against the other groups' active filters so it
/// previews what picking that option yields.
#[derive(Debug, Default)]
pub struct Counts {
    pub slots: HashMap<Slot, u32>,
    pub stats: HashMap<&'static str, u32>,
    pub sources: HashMap<SourceType, u32>,
    pub item_sets: HashMap<u32, u32>,
    pub encounters: HashMap<i64, u32>,
    pub any_slot: u32,
    pub any_stat: u32,
    pub any_source: u32,
    pub any_item_set: u32,
    pub has_item_set: u32,
    pub any_encounter: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Relation {
    Equal,
    NearlyEqual,
    Greater,
}

impl Relation {
    pub const fn symbol(&self) -> &'static str {
        match self {
            Self::Equal => "=",
            Self::NearlyEqual => "≈",
            Self::Greater => ">",
        }
    }
}

impl GearCatalog {
    /// Each boss's own achievement icon, else its instance's. Only raid bosses have achievements of
    /// their own, so dungeon bosses show their dungeon and the lieutenants' BoEs their raid.
    pub fn encounter_icons(&self) -> HashMap<i64, &str> {
        let mut icons = HashMap::new();

        for instance in self.instances.values() {
            for encounter in &instance.encounters {
                let own = self.encounters.get(encounter).and_then(|own| own.icon.as_deref());

                if let Some(icon) = own.or(instance.icon.as_deref()) {
                    icons.insert(*encounter, icon);
                }
            }
        }

        icons
    }

    /// Raids by relevance: the one whose bosses drop tier tokens is the season's main raid, then the
    /// one with the most bosses, which also leads when no tier piece could be traced to its token.
    /// Smaller raids follow in journal order. `SeasonResolver::primaryRaid()` applies the same rule
    /// to tie lieutenant drops to the main raid.
    pub fn raid_order(&self) -> Vec<i64> {
        let boss_sources = || {
            self.sources
                .iter()
                .filter(|source| source.kind.is_some_and(SourceType::drops_from_bosses))
                .filter_map(|source| Some((source.kind?, source.instance_id?)))
        };
        let tier_instances: HashSet<i64> = boss_sources()
            .filter(|(kind, _)| *kind == SourceType::Tier)
            .map(|(_, instance)| instance)
            .collect();
        let mut ids: Vec<i64> = Vec::new();

        for (_, instance) in boss_sources() {
            if !ids.contains(&instance) {
                ids.push(instance);
            }
        }

        ids.sort_by_key(|id| {
            let bosses = self.instances.get(id).map_or(0, |instance| instance.encounters.len());

            (!tier_instances.contains(id), std::cmp::Reverse(bosses), *id)
        });

        ids
    }

    /// Raids in `raid_order()`, each with its bosses that drop loot.
    pub fn raids(&self) -> Vec<Raid> {
        let mut raids: IndexMap<i64, Raid> = IndexMap::new();

        for source in &self.sources {
            let (Some(boss), Some(instance_id)) = (source.boss(), source.instance_id) else {
                continue;
            };
            let raid = raids.entry(instance_id).or_insert_with(|| Raid {
                instance_id,
                name: source.instance.clone().unwrap_or_default(),
                encounters: Vec::new(),
            });

            if !raid.encounters.iter().any(|(id, _)| *id == boss) {
                raid.encounters
                    .push((boss, source.encounter.clone().unwrap_or_default()));
            }
        }

        for raid in raids.values_mut() {
            let journal = self
                .instances
                .get(&raid.instance_id)
                .map(|instance| &instance.encounters);
            raid.encounters.sort_by_key(|(id, _)| {
                journal
                    .and_then(|journal| journal.iter().position(|encounter| encounter == id))
                    .unwrap_or(usize::MAX)
            });
        }

        let order = self.raid_order();
        let mut raids: Vec<Raid> = raids.into_values().collect();
        raids.sort_by_key(|raid| order.iter().position(|id| *id == raid.instance_id));

        raids
    }

    /// Every raid boss in `raids()`, by journal encounter ID.
    pub fn raid_encounters(&self) -> IndexMap<i64, String> {
        self.raids().into_iter().flat_map(|raid| raid.encounters).collect()
    }

    /// Shown source types the dataset has items for; Fabled gear, for one, only exists some seasons.
    pub fn source_types(&self) -> Vec<SourceType> {
        SourceType::ALL
            .into_iter()
            .filter(|kind| self.sources.iter().any(|source| source.kind == Some(*kind)))
            .collect()
    }

    pub fn instance(&self, id: i64) -> Option<&Instance> {
        self.instances.get(&id)
    }

    pub const fn tracks(&self) -> &IndexMap<String, String> {
        &self.tracks
    }

    /// Item sets with at least one piece from a shown source type, by name.
    pub fn item_sets(&self) -> IndexMap<u32, &str> {
        let mut sets: Vec<(u32, &str)> = Vec::new();

        for (item, _) in self.from_sources(&[], None) {
            if let Some(set) = &item.item_set
                && !sets.iter().any(|(id, _)| *id == set.id)
            {
                sets.push((set.id, &set.name));
            }
        }

        sets.sort_by(|a, b| a.1.cmp(b.1));
        sets.into_iter().collect()
    }

    /// Item sets whose pieces only some classes can use, i.e. tier sets.
    pub fn class_set_ids(&self) -> HashSet<u32> {
        self.from_sources(&[], None)
            .into_iter()
            .filter(|(item, _)| item.allowable_class > 0)
            .filter_map(|(item, _)| item.item_set.as_ref().map(|set| set.id))
            .collect()
    }

    /// Matching items, highest potential item level first.
    pub fn search(&self, filter: &GearFilter) -> Vec<Found<'_>> {
        let mut results: Vec<Found<'_>> = self
            .from_sources(&filter.sources, filter.encounter)
            .into_iter()
            .filter(|(item, _)| self.matches(item, filter))
            .map(|(item, sources)| Found {
                item,
                sources,
                rank: self.rank_for(item, filter.track.as_deref()),
            })
            .collect();

        results.sort_by(|a, b| {
            let key = |found: &Found<'_>| (found.item.item_level.unwrap_or(0), stat_weight(found.item, filter));

            key(b).cmp(&key(a)).then_with(|| a.item.name.cmp(&b.item.name))
        });

        results
    }

    /// Unsorted and unfiltered apart from the sources, for callers that aggregate rather than list.
    /// Empty `sources` means all; `encounter` is the boss that raid and tier sources must drop from.
    pub fn from_sources(&self, sources: &[SourceType], encounter: Option<i64>) -> Vec<(&Item, Vec<&Source>)> {
        let mut by_item: HashMap<u32, Vec<&Source>> = HashMap::new();

        for source in &self.sources {
            let Some(kind) = source.kind else { continue };

            if source.is_from_encounter(encounter) && (sources.is_empty() || sources.contains(&kind)) {
                by_item.entry(source.item_id).or_default().push(source);
            }
        }

        self.items
            .iter()
            .filter_map(|item| by_item.remove(&item.id).map(|sources| (item, sources)))
            .collect()
    }

    /// Stats are AND-ed, so a stat counts items that also have every already picked stat. The
    /// picked boss narrows the raid and tier counts, but not the boss options or all sources, which
    /// replace it.
    pub fn counts(&self, filter: &GearFilter) -> Counts {
        let mut by_item: HashMap<u32, Vec<&Source>> = HashMap::new();

        for source in self.sources.iter().filter(|source| source.kind.is_some()) {
            by_item.entry(source.item_id).or_default().push(source);
        }

        let mut counts = Counts::default();

        for item in &self.items {
            let Some(sources) = by_item.get(&item.id) else { continue };

            if filter
                .class
                .is_some_and(|class| !self.is_usable_by(item, class, &filter.specs))
            {
                continue;
            }

            let mut kinds: Vec<SourceType> = Vec::new();
            let mut bosses: Vec<i64> = Vec::new();

            for source in sources {
                if let Some(kind) = source.kind
                    && source.is_from_encounter(filter.encounter)
                    && !kinds.contains(&kind)
                {
                    kinds.push(kind);
                }

                if let Some(boss) = source.boss()
                    && !bosses.contains(&boss)
                {
                    bosses.push(boss);
                }
            }

            let matches_slot = filter.slot.is_none_or(|slot| item.slot == slot);
            let matches_stats = has_stats(item, &filter.stats);
            let matches_source = filter.sources.is_empty() || kinds.iter().any(|kind| filter.sources.contains(kind));
            let matches_item_set = is_in_item_set(item, filter.item_set);

            if matches_stats && matches_source && matches_item_set {
                counts.any_slot += 1;
                *counts.slots.entry(item.slot).or_default() += 1;
            }

            if matches_slot && matches_source && matches_item_set {
                counts.any_stat += 1;

                for stat in SECONDARY_STATS {
                    if has_stats(item, &[filter.stats.as_slice(), &[stat]].concat()) {
                        *counts.stats.entry(stat).or_default() += 1;
                    }
                }
            }

            if matches_slot && matches_stats && matches_item_set {
                counts.any_source += 1;

                for kind in kinds {
                    *counts.sources.entry(kind).or_default() += 1;
                }

                if !bosses.is_empty() {
                    counts.any_encounter += 1;
                }

                for boss in bosses {
                    *counts.encounters.entry(boss).or_default() += 1;
                }
            }

            if matches_slot && matches_stats && matches_source {
                counts.any_item_set += 1;

                if let Some(set) = &item.item_set {
                    counts.has_item_set += 1;
                    *counts.item_sets.entry(set.id).or_default() += 1;
                }
            }
        }

        counts
    }

    pub fn is_usable_by(&self, item: &Item, class: &Class, specs: &[&Spec]) -> bool {
        if item.allowable_class > 0 && item.allowable_class & (1 << (class.id - 1)) == 0 {
            return false;
        }

        if item.slot.is_armor() && item.subclass_id != class.armor {
            return false;
        }

        if specs.is_empty() {
            class.specs.iter().any(|spec| is_usable_by_spec(item, spec))
        } else {
            specs.iter().any(|spec| is_usable_by_spec(item, spec))
        }
    }

    /// The item's top rank on `track`, or on its reachable track nearest to it; without a track,
    /// the item's best rank.
    pub fn rank_for(&self, item: &Item, track: Option<&str>) -> Option<Rank> {
        let Some(track) = track else {
            return item.tracks.values().fold(None, |best: Option<Rank>, rank| match best {
                Some(best) if best.item_level >= rank.item_level => Some(best),
                _ => Some(*rank),
            });
        };

        let position = |key: &str| self.tracks.get_index_of(key).unwrap_or(usize::MAX);
        let wanted = position(track);

        item.tracks
            .iter()
            .min_by_key(|(key, _)| position(key).abs_diff(wanted))
            .map(|(_, rank)| *rank)
    }

    fn matches(&self, item: &Item, filter: &GearFilter) -> bool {
        filter.slot.is_none_or(|slot| item.slot == slot)
            && has_stats(item, &filter.stats)
            && is_in_item_set(item, filter.item_set)
            && filter
                .class
                .is_none_or(|class| self.is_usable_by(item, class, &filter.specs))
    }
}

impl Item {
    /// Wowhead tooltip query for the item at `rank`: its default bonus lists, its first stat roll's
    /// and the rank's.
    pub fn wowhead_params(&self, rank: Option<Rank>) -> Option<String> {
        let mut bonus_lists = self.default_bonus_lists.clone();
        bonus_lists.extend(
            self.stat_rolls
                .first()
                .into_iter()
                .flatten()
                .map(|stat| stat.bonus_list),
        );
        bonus_lists.extend(rank.map(|rank| rank.bonus_list));
        bonus_lists.dedup();

        if bonus_lists.is_empty() {
            return None;
        }

        let bonus = bonus_lists.iter().map(u32::to_string).collect::<Vec<_>>().join(":");

        Some(match rank {
            Some(rank) => format!("bonus={bonus}&ilvl={}", rank.item_level),
            None => format!("bonus={bonus}"),
        })
    }

    pub fn type_label(&self) -> &'static str {
        type_label(self.class_id, self.subclass_id, self.slot, self.inventory_type)
    }

    /// Secondary stats from highest to lowest, each with how it compares to the one before it.
    pub fn ranked_secondaries(&self) -> Vec<(&str, Option<Relation>)> {
        let mut secondaries: Vec<(&str, u32)> = self
            .secondaries
            .iter()
            .map(|(stat, value)| (stat.as_str(), *value))
            .collect();
        secondaries.sort_by_key(|(_, value)| std::cmp::Reverse(*value));

        let mut previous: Option<u32> = None;

        secondaries
            .into_iter()
            .map(|(stat, value)| {
                let relation = previous.map(|previous| {
                    if value == previous {
                        Relation::Equal
                    } else if f64::from(value) >= f64::from(previous) * NEAR_EQUAL_RATIO {
                        Relation::NearlyEqual
                    } else {
                        Relation::Greater
                    }
                });
                previous = Some(value);

                (stat, relation)
            })
            .collect()
    }
}

fn has_stats(item: &Item, stats: &[&str]) -> bool {
    item.choice_stats || stats.iter().all(|stat| item.secondaries.contains_key(*stat))
}

fn is_in_item_set(item: &Item, filter: Option<ItemSetFilter>) -> bool {
    match filter {
        None => true,
        Some(ItemSetFilter::Any) => item.item_set.is_some(),
        Some(ItemSetFilter::Id(id)) => item.item_set.as_ref().is_some_and(|set| set.id == id),
    }
}

fn is_usable_by_spec(item: &Item, spec: &Spec) -> bool {
    // The override is the loot spec list; it's how primary-less trinkets are limited to Str/Agi specs.
    if !item.specs.is_empty() && !item.specs.contains(&spec.id) {
        return false;
    }

    if !item.primaries.is_empty() && !item.primaries.iter().any(|primary| primary == spec.primary) {
        return false;
    }

    if item.class_id == ITEM_CLASS_WEAPON {
        spec.weapons.contains(&item.subclass_id)
    } else if item.subclass_id == ARMOR_SUBCLASS_SHIELD {
        spec.shield
    } else if item.inventory_type == INVENTORY_TYPE_HELD_IN_OFF_HAND {
        spec.off_hand
    } else {
        true
    }
}

fn stat_weight(item: &Item, filter: &GearFilter) -> u32 {
    filter.stats.iter().filter_map(|stat| item.secondaries.get(*stat)).sum()
}

pub(super) fn type_label(class_id: u32, subclass_id: u32, slot: Slot, inventory_type: u32) -> &'static str {
    if class_id == ITEM_CLASS_WEAPON {
        return match subclass_id {
            0 | 1 => "Axe",
            2 => "Bow",
            3 => "Gun",
            4 | 5 => "Mace",
            6 => "Polearm",
            7 | 8 => "Sword",
            9 => "Warglaive",
            10 => "Staff",
            13 => "Fist Weapon",
            15 => "Dagger",
            16 => "Thrown",
            18 => "Crossbow",
            19 => "Wand",
            20 => "Fishing Pole",
            _ => "Weapon",
        };
    }

    // Cloaks are cloth for every class, so the armor type would only suggest otherwise.
    if slot == Slot::Back {
        return "";
    }

    if inventory_type == INVENTORY_TYPE_HELD_IN_OFF_HAND {
        return "Off-Hand";
    }

    match subclass_id {
        1 => "Cloth",
        2 => "Leather",
        3 => "Mail",
        4 => "Plate",
        6 => "Shield",
        _ => "",
    }
}

/// PHP's `json_encode` writes an empty array as `[]`, whatever it stands for.
pub(super) fn map_or_empty_list<'de, D, M>(deserializer: D) -> Result<M, D::Error>
where
    D: Deserializer<'de>,
    M: Deserialize<'de> + Default,
{
    // a visitor rather than an untagged enum, which would buffer the keys and so no longer parse
    // JSON's string keys as integers
    struct MapOrEmptyList<M>(PhantomData<M>);

    impl<'de, M: Deserialize<'de> + Default> Visitor<'de> for MapOrEmptyList<M> {
        type Value = M;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a map or an empty list")
        }

        fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<M, A::Error> {
            M::deserialize(MapAccessDeserializer::new(map))
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<M, A::Error> {
            match seq.next_element::<IgnoredAny>()? {
                Some(_) => Err(de::Error::invalid_length(1, &self)),
                None => Ok(M::default()),
            }
        }
    }

    deserializer.deserialize_any(MapOrEmptyList(PhantomData))
}

fn source_type<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<SourceType>, D::Error> {
    Ok(SourceType::from_key(&String::deserialize(deserializer)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(secondaries: &[(&str, u32)]) -> Item {
        serde_json::from_value(serde_json::json!({
            "id": 1, "name": "Cloak", "slot": "back", "inventoryType": 16, "classId": 4, "subclassId": 1,
            "quality": 4, "allowableClass": -1, "specs": [], "primaries": [],
            "secondaries": secondaries.iter().map(|(stat, value)| ((*stat).to_owned(), *value)).collect::<IndexMap<_, _>>(),
            "choiceStats": false, "itemLevel": 334, "tracks": [], "defaultBonusLists": [], "sockets": 0,
            "onUse": false, "onEquip": false, "embellished": false, "itemSet": null,
        }))
        .unwrap()
    }

    fn ranked(secondaries: &[(&str, u32)]) -> String {
        item(secondaries)
            .ranked_secondaries()
            .into_iter()
            .map(|(stat, relation)| {
                relation.map_or_else(|| stat.to_owned(), |relation| format!("{} {stat}", relation.symbol()))
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn ranks_secondaries_by_value_with_their_relation() {
        assert_eq!(ranked(&[("vers", 2154), ("crit", 4846)]), "crit > vers");
        assert_eq!(ranked(&[("mastery", 3500), ("crit", 3500)]), "mastery = crit");
        assert_eq!(ranked(&[("haste", 3220), ("crit", 3500)]), "crit ≈ haste");
        assert_eq!(ranked(&[("haste", 3115), ("crit", 3500)]), "crit > haste");
        assert_eq!(ranked(&[("crit", 143)]), "crit");
        assert_eq!(
            ranked(&[("crit", 101), ("mastery", 101), ("haste", 101), ("vers", 101)]),
            "crit = mastery = haste = vers"
        );
    }

    fn fixture(edit: impl FnOnce(&mut serde_json::Value)) -> GearCatalog {
        let mut dataset: serde_json::Value =
            serde_json::from_str(include_str!("../../tests/fixtures/gear.json")).unwrap();
        edit(&mut dataset);

        serde_json::from_str(&dataset.to_string()).unwrap()
    }

    fn edit_tier_sources(dataset: &mut serde_json::Value, edit: impl Fn(&mut serde_json::Value)) {
        for source in dataset["sources"].as_array_mut().unwrap() {
            if source["type"] == "tier" {
                edit(source);
            }
        }
    }

    fn sorted<K: Ord + Copy>(counts: &HashMap<K, u32>) -> Vec<(K, u32)> {
        let mut counts: Vec<(K, u32)> = counts
            .iter()
            .filter(|(_, count)| **count > 0)
            .map(|(key, count)| (*key, *count))
            .collect();
        counts.sort_unstable();
        counts
    }

    #[test]
    fn raid_order_leads_with_the_raid_dropping_tier_tokens_even_with_fewer_bosses() {
        let catalog = fixture(|dataset| {
            edit_tier_sources(dataset, |source| {
                source["instanceId"] = 1317.into();
                source["instance"] = "The Tidebound Grotto".into();
                source["encounterId"] = 2849.into();
                source["encounter"] = "Nymrissa Wavecaller".into();
            });
        });

        assert_eq!(catalog.raid_order(), [1317, 1320, 1324]);
    }

    #[test]
    fn raid_order_falls_back_to_the_most_bosses_then_journal_order_without_traced_tier_pieces() {
        let catalog = fixture(|dataset| {
            edit_tier_sources(dataset, |source| {
                for key in ["instanceId", "instance", "encounterId", "encounter"] {
                    source[key] = serde_json::Value::Null;
                }
            });
        });

        assert_eq!(catalog.raid_order(), [1320, 1317, 1324]);
    }

    #[test]
    fn bosses_without_an_icon_of_their_own_show_their_instance_icon() {
        let icons = fixture(|_| {})
            .encounter_icons()
            .into_iter()
            .map(|(id, icon)| (id, icon.to_owned()))
            .collect::<HashMap<_, _>>();

        assert_eq!(icons[&2895], "inv_121_raid_achievement_ulatek");
        assert_eq!(icons[&2791], "inv_achievement_dungeon_voidscararena");
        // Wowhead had no icon for the boss's own achievement
        assert_eq!(icons[&2888], "8039569");
        // neither the boss nor its dungeon has one
        assert!(!icons.contains_key(&2769));
    }

    #[test]
    fn counts_raid_and_tier_loot_of_the_picked_boss_and_every_boss_against_the_other_groups_filters() {
        let counts = fixture(|_| {}).counts(&GearFilter {
            stats: vec!["crit"],
            sources: SourceType::DEFAULTS.to_vec(),
            encounter: Some(2895),
            ..GearFilter::default()
        });

        assert_eq!(counts.sources.get(&SourceType::Raid), Some(&2));
        assert_eq!(counts.sources.get(&SourceType::Tier).copied().unwrap_or(0), 0);
        assert_eq!(counts.any_stat, 4);
        assert_eq!(counts.any_source, 10);
        assert_eq!(counts.any_encounter, 5);
        assert_eq!(
            sorted(&counts.encounters),
            [(-1320, 1), (2849, 1), (2882, 1), (2894, 1), (2895, 2), (2896, 1)]
        );
    }

    #[test]
    fn counts_each_option_against_the_other_groups_filters() {
        let counts = fixture(|_| {}).counts(&GearFilter {
            slot: Some(Slot::Head),
            stats: vec!["crit"],
            sources: vec![SourceType::Dungeon],
            ..GearFilter::default()
        });

        assert_eq!(counts.any_source, 4);
        assert_eq!(
            sorted(
                &counts
                    .sources
                    .iter()
                    .map(|(kind, count)| (kind.key(), *count))
                    .collect()
            ),
            [("crafted", 1), ("delve", 1), ("dungeon", 2)]
        );
        assert_eq!(counts.any_stat, 2);
        assert_eq!(sorted(&counts.stats), [("crit", 2), ("mastery", 2)]);
        assert_eq!(counts.any_slot, 2);
        assert_eq!(
            sorted(
                &counts
                    .slots
                    .iter()
                    .map(|(slot, count)| (slot.value(), *count))
                    .collect()
            ),
            [("head", 2)]
        );
    }

    #[test]
    fn counts_items_in_sets_against_the_other_groups_filters() {
        let counts = fixture(|_| {}).counts(&GearFilter {
            sources: vec![SourceType::Raid, SourceType::World],
            item_set: Some(ItemSetFilter::Id(2070)),
            ..GearFilter::default()
        });

        assert_eq!(counts.any_item_set, 7);
        assert_eq!(counts.has_item_set, 3);
        assert_eq!(sorted(&counts.item_sets), [(2070, 3)]);
        assert_eq!(
            sorted(
                &counts
                    .sources
                    .iter()
                    .map(|(kind, count)| (kind.key(), *count))
                    .collect()
            ),
            [("raid", 2), ("world", 1)]
        );
    }

    #[test]
    fn cloaks_have_no_armor_type() {
        let mut cloak = item(&[]);
        assert_eq!(cloak.type_label(), "");

        cloak.slot = Slot::Head;
        cloak.inventory_type = 1;
        assert_eq!(cloak.type_label(), "Cloth");

        cloak.slot = Slot::OffHand;
        cloak.inventory_type = INVENTORY_TYPE_HELD_IN_OFF_HAND;
        assert_eq!(cloak.type_label(), "Off-Hand");
    }
}
