//! Aggregates season content (raid, tier set, dungeon) for the statistics pages: how many items each
//! spec can use, which secondary stats they carry, and where a spec or instance comes up short.

use std::cmp::Reverse;

use indexmap::IndexMap;

use super::catalog::{Found, Item, Source};
use super::classes::{CLASSES, Class, Spec};
use super::filter::{SECONDARY_STATS, SourceType};
use super::{GearCatalog, Slot};

/// Other sources' gear either can't reach the top upgrade track or picks its own stats, so it would blur the picture.
pub const SOURCES: [SourceType; 3] = [SourceType::Raid, SourceType::Tier, SourceType::Dungeon];

/// Every spec gets a full tier set in the same slots, so a per-source breakdown leaves tier out rather than repeat it on every row.
pub const BREAKDOWN_SOURCES: [SourceType; 2] = [SourceType::Raid, SourceType::Dungeon];

/// Secondary pairs in a fixed order.
pub const PAIRS: [&str; 6] = [
    "crit-haste",
    "crit-mastery",
    "crit-vers",
    "haste-mastery",
    "haste-vers",
    "mastery-vers",
];

/// Below this many rated items, a share swings too much on a single item to call it a lean.
const MIN_RATED_FOR_SKEW: u32 = 15;

pub fn stat_name(stat: &str) -> &'static str {
    match stat {
        "crit" => "Critical Strike",
        "haste" => "Haste",
        "mastery" => "Mastery",
        _ => "Versatility",
    }
}

/// How often each secondary and each pair of secondaries appears. Items without fixed secondaries
/// (most trinkets) count toward `items` but not `rated`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profile {
    pub items: u32,
    pub rated: u32,
    /// By `SECONDARY_STATS`.
    pub presence: [u32; 4],
    /// By `PAIRS`.
    pub pairs: [u32; 6],
}

impl Profile {
    pub fn of<'a>(items: impl IntoIterator<Item = &'a Item>) -> Self {
        let mut profile = Self::default();

        for item in items {
            profile.items += 1;

            if item.choice_stats || item.secondaries.is_empty() {
                continue;
            }

            profile.rated += 1;
            let stats: Vec<&str> = SECONDARY_STATS
                .into_iter()
                .filter(|stat| item.secondaries.contains_key(*stat))
                .collect();

            for stat in &stats {
                profile.presence[stat_index(stat)] += 1;
            }

            if let [first, second] = stats[..] {
                profile.pairs[pair_index(&format!("{first}-{second}"))] += 1;
            }
        }

        profile
    }

    /// Items that carry `key`, a secondary or a pair.
    pub fn count(&self, key: &str) -> u32 {
        if key.contains('-') {
            self.pairs[pair_index(key)]
        } else {
            self.presence[stat_index(key)]
        }
    }

    /// Share of rated items that carry `key`, a secondary or a pair.
    pub fn share(&self, key: &str) -> f64 {
        if self.rated == 0 {
            0.0
        } else {
            f64::from(self.count(key)) / f64::from(self.rated)
        }
    }

    /// Secondaries from rarest to commonest; ties keep their `SECONDARY_STATS` order.
    pub fn by_share(&self) -> Vec<(&'static str, f64)> {
        let mut shares: Vec<(&'static str, f64)> = SECONDARY_STATS
            .into_iter()
            .map(|stat| (stat, self.share(stat)))
            .collect();
        shares.sort_by(|a, b| a.1.total_cmp(&b.1));
        shares
    }
}

fn stat_index(stat: &str) -> usize {
    SECONDARY_STATS
        .iter()
        .position(|known| *known == stat)
        .expect("a secondary stat")
}

fn pair_index(pair: &str) -> usize {
    PAIRS.iter().position(|known| *known == pair).expect("a secondary pair")
}

/// Items per `SOURCES` type; an item from several types counts for each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BySource([u32; 3]);

impl BySource {
    fn of(items: &[(&Item, Vec<&Source>)]) -> Self {
        let mut counts = [0; 3];

        for (_, sources) in items {
            for (index, kind) in SOURCES.iter().enumerate() {
                if sources.iter().any(|source| source.kind == Some(*kind)) {
                    counts[index] += 1;
                }
            }
        }

        Self(counts)
    }

    pub fn get(self, kind: SourceType) -> u32 {
        SOURCES
            .iter()
            .position(|known| *known == kind)
            .map_or(0, |index| self.0[index])
    }
}

#[derive(Debug)]
pub struct Overall {
    pub profile: Profile,
    pub by_source: BySource,
}

#[derive(Debug)]
pub struct SpecRow {
    pub class: &'static Class,
    pub spec: &'static Spec,
    pub by_source: BySource,
    pub profile: Profile,
    /// Season items per slot in `Slot::ALL` order; `None` when no source at all has one for the spec.
    pub coverage: [Option<u32>; 17],
}

impl SpecRow {
    pub fn coverage(&self, slot: Slot) -> Option<u32> {
        self.coverage[slot_index(slot)]
    }
}

#[derive(Debug)]
pub struct SpecStatistics {
    pub by_source: BySource,
    pub profile: Profile,
    pub slots: Vec<SlotRow>,
}

#[derive(Debug)]
pub struct SlotRow {
    pub slot: Slot,
    pub items: u32,
    pub by_source: BySource,
    pub pairs: [u32; 6],
    /// Single-secondary and stat-less items (most trinkets), which have no pair column.
    pub other: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstanceKind {
    Raid,
    Dungeon,
}

impl InstanceKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Raid => SourceType::Raid.label(),
            Self::Dungeon => SourceType::Dungeon.label(),
        }
    }
}

#[derive(Debug)]
pub struct InstanceRow {
    pub id: i64,
    pub name: String,
    pub kind: InstanceKind,
    pub icon: Option<String>,
    pub profile: Profile,
}

#[derive(Debug)]
pub struct InstanceStatistics<'a> {
    pub name: String,
    pub kind: InstanceKind,
    pub icon: Option<String>,
    pub profile: Profile,
    pub encounters: Vec<EncounterRow>,
    pub loot: Vec<LootGroup<'a>>,
    /// Armor pieces per slot and armor type.
    pub armor: IndexMap<Slot, IndexMap<&'static str, u32>>,
}

#[derive(Debug)]
pub struct EncounterRow {
    pub name: String,
    pub icon: Option<String>,
    pub profile: Profile,
}

#[derive(Debug)]
pub struct LootGroup<'a> {
    pub name: String,
    pub icon: Option<String>,
    /// By slot, then name, each with the rank its tooltip links.
    pub items: Vec<Found<'a>>,
}

#[derive(Debug, Default)]
pub struct Highlights<'a> {
    /// The specs with the fewest and the most items.
    pub items: Option<(&'a SpecRow, &'a SpecRow)>,
    pub stats: Option<StatsHighlight>,
    pub gaps: Option<Gaps>,
    pub lean: Option<Lean<'a>>,
}

#[derive(Debug, PartialEq)]
pub struct StatsHighlight {
    pub rarest: &'static str,
    pub rarest_share: f64,
    pub commonest: &'static str,
    pub commonest_share: f64,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Gaps {
    /// Specs that can't fill every slot from season content.
    pub specs: usize,
    pub of: usize,
    /// The slot most specs miss, and how many do.
    pub slot: Slot,
    pub slot_specs: u32,
}

#[derive(Debug)]
pub struct Lean<'a> {
    pub instance: &'a InstanceRow,
    pub stat: &'static str,
    pub share: f64,
    pub overall: f64,
}

/// Where an instance's loot groups: under its boss, else under its source type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Group {
    Encounter(i64),
    Kind(SourceType),
}

impl Group {
    const fn encounter(self) -> Option<i64> {
        match self {
            Self::Encounter(id) => Some(id),
            Self::Kind(_) => None,
        }
    }
}

pub struct GearStatistics<'a> {
    catalog: &'a GearCatalog,
}

impl<'a> GearStatistics<'a> {
    pub const fn new(catalog: &'a GearCatalog) -> Self {
        Self { catalog }
    }

    pub fn overall(&self) -> Overall {
        let items = self.catalog.from_sources(&SOURCES, None);

        Overall {
            profile: Profile::of(items.iter().map(|(item, _)| *item)),
            by_source: BySource::of(&items),
        }
    }

    /// One row per spec, classes alphabetically.
    pub fn specs(&self) -> Vec<SpecRow> {
        let all = self.catalog.from_sources(&[], None);
        let mut classes: Vec<&'static Class> = CLASSES.iter().collect();
        classes.sort_by_key(|class| class.name);

        classes
            .into_iter()
            .flat_map(|class| class.specs.iter().map(move |spec| (class, spec)))
            .map(|(class, spec)| {
                let usable = self.usable(&all, class, spec);
                let seasonal = seasonal(&usable);

                SpecRow {
                    class,
                    spec,
                    by_source: BySource::of(&seasonal),
                    profile: Profile::of(seasonal.iter().map(|(item, _)| *item)),
                    coverage: coverage(&usable, &seasonal),
                }
            })
            .collect()
    }

    pub fn spec(&self, class: &Class, spec: &Spec) -> SpecStatistics {
        let all = self.catalog.from_sources(&[], None);
        let usable = self.usable(&all, class, spec);
        let seasonal = seasonal(&usable);
        let slots = Slot::ALL
            .into_iter()
            .zip(coverage(&usable, &seasonal))
            .filter_map(|(slot, count)| {
                let count = count?;
                let in_slot: Vec<(&Item, Vec<&Source>)> =
                    seasonal.iter().filter(|(item, _)| item.slot == slot).cloned().collect();
                let profile = Profile::of(in_slot.iter().map(|(item, _)| *item));

                Some(SlotRow {
                    slot,
                    items: count,
                    by_source: BySource::of(&in_slot),
                    pairs: profile.pairs,
                    other: profile.items - profile.pairs.iter().sum::<u32>(),
                })
            })
            .collect();

        SpecStatistics {
            by_source: BySource::of(&seasonal),
            profile: Profile::of(seasonal.iter().map(|(item, _)| *item)),
            slots,
        }
    }

    /// Raids first in `GearCatalog::raid_order()`, then dungeons by name. Tier pieces count toward
    /// the raid whose tokens they come from.
    pub fn instances(&self) -> Vec<InstanceRow> {
        struct Group<'a> {
            name: String,
            kind: InstanceKind,
            items: Vec<&'a Item>,
        }

        let mut groups: IndexMap<i64, Group<'_>> = IndexMap::new();

        for (item, sources) in self.catalog.from_sources(&SOURCES, None) {
            for source in sources {
                let Some(id) = source.instance_id else { continue };
                let group = groups.entry(id).or_insert_with(|| Group {
                    name: String::new(),
                    kind: InstanceKind::Raid,
                    items: Vec::new(),
                });

                group.name = source.instance.clone().unwrap_or_default();
                group.kind = kind_of(source);

                if !group.items.iter().any(|known| known.id == item.id) {
                    group.items.push(item);
                }
            }
        }

        let raid_order = self.catalog.raid_order();
        let mut rows: Vec<InstanceRow> = groups
            .into_iter()
            .map(|(id, group)| InstanceRow {
                id,
                name: group.name,
                kind: group.kind,
                icon: self.catalog.instance(id).and_then(|instance| instance.icon.clone()),
                profile: Profile::of(group.items),
            })
            .collect();

        rows.sort_by(|a, b| {
            let key = |row: &InstanceRow| {
                (
                    row.kind == InstanceKind::Dungeon,
                    raid_order.iter().position(|id| *id == row.id).unwrap_or(usize::MAX),
                )
            };

            key(a).cmp(&key(b)).then_with(|| a.name.cmp(&b.name))
        });

        rows
    }

    /// Encounters and loot follow the Adventure Guide, with items that have no encounter last under
    /// their source type. The loot lists tier pieces under the boss that drops their token. The
    /// per-encounter stat profiles rate tier pieces apart, since a boss's pieces for every class
    /// would outweigh its own loot.
    pub fn instance(&self, instance_id: i64) -> Option<InstanceStatistics<'a>> {
        let mut items: Vec<&Item> = Vec::new();
        let mut encounters: IndexMap<Group, (String, Vec<&Item>)> = IndexMap::new();
        let mut loot: IndexMap<Group, (String, Vec<&Item>)> = IndexMap::new();
        let mut name = None;
        let mut kind = InstanceKind::Raid;

        for (item, sources) in self.catalog.from_sources(&SOURCES, None) {
            for source in sources {
                if source.instance_id != Some(instance_id) {
                    continue;
                }

                let Some(source_type) = source.kind else { continue };
                name = source.instance.clone();

                if source_type == SourceType::Dungeon {
                    kind = InstanceKind::Dungeon;
                }

                add_unique(&mut items, item);

                let loot_group = source.encounter_id.map_or(Group::Kind(source_type), Group::Encounter);
                let loot_name = source
                    .encounter
                    .clone()
                    .unwrap_or_else(|| source_type.label().to_owned());
                let entry = loot.entry(loot_group).or_default();
                entry.0.clone_from(&loot_name);
                add_unique(&mut entry.1, item);

                let (encounter_group, encounter_name) = if source_type == SourceType::Tier {
                    (Group::Kind(SourceType::Tier), source_type.label().to_owned())
                } else {
                    (loot_group, loot_name)
                };
                let entry = encounters.entry(encounter_group).or_default();
                entry.0 = encounter_name;
                add_unique(&mut entry.1, item);
            }
        }

        let name = name?;
        let mut armor: IndexMap<Slot, IndexMap<&'static str, u32>> = IndexMap::new();

        for item in items.iter().filter(|item| item.slot.is_armor()) {
            *armor
                .entry(item.slot)
                .or_default()
                .entry(item.type_label())
                .or_default() += 1;
        }

        let instance = self.catalog.instance(instance_id);
        let journal = instance
            .map(|instance| instance.encounters.as_slice())
            .unwrap_or_default();
        let icons = self.catalog.encounter_icons();
        let icon = |group: Group| {
            group
                .encounter()
                .and_then(|id| icons.get(&id))
                .map(|icon| (*icon).to_owned())
        };
        let in_journal_order = |groups: IndexMap<Group, (String, Vec<&'a Item>)>| {
            let mut groups: Vec<(Group, (String, Vec<&'a Item>))> = groups.into_iter().collect();
            groups.sort_by_key(|(group, _)| {
                group
                    .encounter()
                    .and_then(|id| journal.iter().position(|known| *known == id))
                    .unwrap_or(usize::MAX)
            });
            groups
        };

        Some(InstanceStatistics {
            name,
            kind,
            icon: instance.and_then(|instance| instance.icon.clone()),
            profile: Profile::of(items),
            encounters: in_journal_order(encounters)
                .into_iter()
                .map(|(group, (name, items))| EncounterRow {
                    name,
                    icon: icon(group),
                    profile: Profile::of(items),
                })
                .collect(),
            loot: in_journal_order(loot)
                .into_iter()
                .map(|(group, (name, mut items))| {
                    items.sort_by(|a, b| {
                        slot_index(a.slot)
                            .cmp(&slot_index(b.slot))
                            .then_with(|| a.name.cmp(&b.name))
                    });

                    LootGroup {
                        name,
                        icon: icon(group),
                        items: items
                            .into_iter()
                            .map(|item| Found {
                                item,
                                sources: Vec::new(),
                                rank: self.catalog.rank_for(item, None),
                            })
                            .collect(),
                    }
                })
                .collect(),
            armor,
        })
    }

    /// Items the spec can use from any source, so a slot season content leaves empty can be told
    /// apart from a slot the spec never fills.
    fn usable<'b>(
        &self,
        all: &[(&'b Item, Vec<&'b Source>)],
        class: &Class,
        spec: &Spec,
    ) -> Vec<(&'b Item, Vec<&'b Source>)> {
        all.iter()
            .filter(|(item, _)| self.catalog.is_usable_by(item, class, &[spec]))
            .cloned()
            .collect()
    }
}

/// Takeaways for the summary page, as data so the page can show spec and instance icons and stat colors.
pub fn highlights<'a>(overall: &Overall, specs: &'a [SpecRow], instances: &'a [InstanceRow]) -> Highlights<'a> {
    let mut highlights = Highlights::default();

    if !specs.is_empty() {
        let mut by_items: Vec<&SpecRow> = specs.iter().collect();
        by_items.sort_by_key(|spec| spec.profile.items);
        highlights.items = by_items.first().copied().zip(by_items.last().copied());
    }

    if overall.profile.rated > 0 {
        let shares = overall.profile.by_share();
        let (rarest, rarest_share) = shares[0];
        let (commonest, commonest_share) = shares[shares.len() - 1];
        highlights.stats = Some(StatsHighlight {
            rarest,
            rarest_share,
            commonest,
            commonest_share,
        });
    }

    let mut gap_slots: IndexMap<Slot, u32> = IndexMap::new();
    let mut specs_with_gaps = 0;

    for spec in specs {
        let gaps: Vec<Slot> = Slot::ALL
            .into_iter()
            .filter(|slot| spec.coverage(*slot) == Some(0))
            .collect();
        specs_with_gaps += usize::from(!gaps.is_empty());

        for slot in gaps {
            *gap_slots.entry(slot).or_default() += 1;
        }
    }

    let mut gap_slots: Vec<(Slot, u32)> = gap_slots.into_iter().collect();
    gap_slots.sort_by_key(|(_, count)| Reverse(*count));

    if let Some((slot, slot_specs)) = gap_slots.first().copied() {
        highlights.gaps = Some(Gaps {
            specs: specs_with_gaps,
            of: specs.len(),
            slot,
            slot_specs,
        });
    }

    let mut leans: Vec<Lean<'a>> = instances
        .iter()
        .filter(|instance| instance.profile.rated >= MIN_RATED_FOR_SKEW)
        .flat_map(|instance| {
            SECONDARY_STATS.into_iter().map(move |stat| Lean {
                instance,
                stat,
                share: instance.profile.share(stat),
                overall: overall.profile.share(stat),
            })
        })
        .collect();
    leans.sort_by(|a, b| (b.share - b.overall).abs().total_cmp(&(a.share - a.overall).abs()));
    highlights.lean = leans.into_iter().next();

    highlights
}

fn kind_of(source: &Source) -> InstanceKind {
    if source.kind == Some(SourceType::Dungeon) {
        InstanceKind::Dungeon
    } else {
        InstanceKind::Raid
    }
}

fn add_unique<'a>(items: &mut Vec<&'a Item>, item: &'a Item) {
    if !items.iter().any(|known| known.id == item.id) {
        items.push(item);
    }
}

fn seasonal<'b>(items: &[(&'b Item, Vec<&'b Source>)]) -> Vec<(&'b Item, Vec<&'b Source>)> {
    items
        .iter()
        .filter(|(_, sources)| {
            sources
                .iter()
                .any(|source| source.kind.is_some_and(|kind| SOURCES.contains(&kind)))
        })
        .cloned()
        .collect()
}

fn coverage(usable: &[(&Item, Vec<&Source>)], seasonal: &[(&Item, Vec<&Source>)]) -> [Option<u32>; 17] {
    Slot::ALL.map(|slot| {
        let count = |items: &[(&Item, Vec<&Source>)]| items.iter().filter(|(item, _)| item.slot == slot).count() as u32;

        (count(usable) > 0).then(|| count(seasonal))
    })
}

fn slot_index(slot: Slot) -> usize {
    Slot::ALL
        .iter()
        .position(|known| *known == slot)
        .expect("every slot is listed")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> GearCatalog {
        serde_json::from_str(include_str!("../../tests/fixtures/gear.json")).unwrap()
    }

    fn item(secondaries: &[(&str, u32)], choice_stats: bool) -> Item {
        serde_json::from_value(serde_json::json!({
            "id": 1, "name": "Ring", "slot": "finger", "inventoryType": 11, "classId": 4, "subclassId": 0,
            "quality": 4, "allowableClass": -1, "specs": [], "primaries": [],
            "secondaries": secondaries.iter().map(|(stat, value)| ((*stat).to_owned(), *value)).collect::<IndexMap<_, _>>(),
            "choiceStats": choice_stats, "itemLevel": 334, "tracks": [], "defaultBonusLists": [], "sockets": 0,
            "onUse": false, "onEquip": false, "embellished": false, "itemSet": null,
        }))
        .unwrap()
    }

    fn profile(rated: u32, presence: [u32; 4]) -> Profile {
        Profile {
            items: rated,
            rated,
            presence,
            pairs: [0; 6],
        }
    }

    #[test]
    fn profile_counts_stats_and_pairs_of_items_with_fixed_secondaries() {
        let items = [
            item(&[("mastery", 3500), ("crit", 3500)], false),
            item(&[("haste", 4000), ("crit", 3000)], false),
            item(&[("crit", 6666)], false),
            item(&[], false),
            item(&[], true),
        ];
        let profile = Profile::of(&items);

        assert_eq!(profile.items, 5);
        assert_eq!(profile.rated, 3);
        assert_eq!(profile.presence, [3, 1, 1, 0]);
        assert_eq!(profile.pairs, [1, 1, 0, 0, 0, 0]);
        assert_eq!(profile.share("crit"), 1.0);
        assert_eq!(profile.share("crit-haste"), 1.0 / 3.0);
    }

    #[test]
    fn lean_picks_the_largest_gap_to_the_overall_share_among_large_enough_instances() {
        let overall = Overall {
            profile: profile(100, [50, 50, 50, 50]),
            by_source: BySource::default(),
        };
        let instance = |name: &str, profile: Profile| InstanceRow {
            id: 0,
            name: name.to_owned(),
            kind: InstanceKind::Raid,
            icon: None,
            profile,
        };
        let instances = [
            instance("Even Keep", profile(20, [10, 10, 10, 10])),
            instance("Versless Vault", profile(20, [14, 13, 12, 1])),
            // further off, but too small to count
            instance("Tiny Den", profile(4, [4, 4, 0, 0])),
        ];

        let lean = highlights(&overall, &[], &instances).lean.unwrap();

        assert_eq!(lean.instance.name, "Versless Vault");
        assert_eq!(lean.stat, "vers");
        assert_eq!(lean.share, 0.05);
        assert_eq!(lean.overall, 0.5);
    }

    #[test]
    fn overall_covers_only_raid_tier_set_and_dungeon_items() {
        let catalog = catalog();
        let overall = GearStatistics::new(&catalog).overall();

        // the delve, world, crafted and catalyst items stay out
        assert_eq!(overall.profile.items, 7);
        assert_eq!(overall.by_source, BySource([4, 1, 2]));
    }

    #[test]
    fn instances_list_raids_by_relevance_before_dungeons_by_name() {
        let catalog = catalog();
        let names: Vec<String> = GearStatistics::new(&catalog)
            .instances()
            .into_iter()
            .map(|row| row.name)
            .collect();

        assert_eq!(
            names,
            [
                "The Venomous Abyss",
                "The Tidebound Grotto",
                "The Unbinding of Kith'ix",
                "The Blinding Vale",
                "Voidscar Arena"
            ]
        );
    }

    #[test]
    fn highlights_name_specs_stats_and_gaps() {
        let catalog = catalog();
        let statistics = GearStatistics::new(&catalog);
        let (overall, specs, instances) = (statistics.overall(), statistics.specs(), statistics.instances());
        let highlights = highlights(&overall, &specs, &instances);

        assert_eq!(
            highlights.stats,
            Some(StatsHighlight {
                rarest: "haste",
                rarest_share: 1.0 / 6.0,
                commonest: "crit",
                commonest_share: 1.0
            })
        );
        // the world-drop two-handers outnumber the delve shield
        assert_eq!(highlights.gaps.map(|gaps| gaps.slot), Some(Slot::TwoHand));
        // no fixture instance has enough rated items to call a lean
        assert!(highlights.lean.is_none());
    }

    #[test]
    fn coverage_tells_empty_slots_from_unusable_ones() {
        let catalog = catalog();
        let specs = GearStatistics::new(&catalog).specs();
        let spec = |class: &str, spec: &str| {
            specs
                .iter()
                .find(|row| row.class.key == class && row.spec.key == spec)
                .unwrap()
        };

        // the only shield is a delve drop
        assert_eq!(spec("paladin", "protection").coverage(Slot::OffHand), Some(0));
        assert_eq!(spec("paladin", "retribution").coverage(Slot::OffHand), None);
        assert_eq!(spec("paladin", "retribution").coverage(Slot::Head), Some(1));
        // Holy wields one-handers only, so the world-drop Intellect maul isn't a gap for it
        assert_eq!(spec("paladin", "holy").coverage(Slot::TwoHand), None);
    }

    #[test]
    fn instance_counts_tier_pieces_toward_the_raid_in_a_stat_row_of_their_own() {
        let catalog = catalog();
        let instance = GearStatistics::new(&catalog).instance(1320).unwrap();

        assert_eq!(instance.kind, InstanceKind::Raid);
        assert_eq!(instance.profile.items, 5);
        // the tier piece's boss drops nothing else here, so it gets no row
        let names: Vec<&str> = instance.encounters.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(
            names,
            ["Vashnik the Malignant", "Ula'tek", "BoEs via Lieutenants", "Tier Set"]
        );
        assert!(GearStatistics::new(&catalog).instance(999).is_none());
    }

    #[test]
    fn instance_lists_the_loot_per_encounter_with_tier_pieces_under_their_token_boss() {
        let catalog = catalog();
        let instance = GearStatistics::new(&catalog).instance(1320).unwrap();

        let names: Vec<&str> = instance.loot.iter().map(|group| group.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "The Lost Explorers",
                "Vashnik the Malignant",
                "Ula'tek",
                "BoEs via Lieutenants"
            ]
        );
        // by slot within an encounter, each item with the rank its tooltip links
        let ids: Vec<u32> = instance.loot[2].items.iter().map(|found| found.item.id).collect();
        assert_eq!(ids, [268265, 270175]);
        let rank = instance.loot[2].items[0].rank.unwrap();
        assert_eq!((rank.bonus_list, rank.item_level), (13848, 344));
    }

    #[test]
    fn instance_shows_boss_icons_beside_encounters_and_their_loot() {
        let catalog = catalog();
        let statistics = GearStatistics::new(&catalog);
        let instance = statistics.instance(1320).unwrap();

        // tier pieces come from several bosses, so their row has no icon of its own; the lieutenants show their raid's
        let icons: Vec<Option<&str>> = instance.encounters.iter().map(|row| row.icon.as_deref()).collect();
        assert_eq!(
            icons,
            [
                Some("inv_121_raid_achievement_alchemist"),
                Some("inv_121_raid_achievement_ulatek"),
                Some("8039569"),
                None
            ]
        );
        let icons: Vec<Option<&str>> = instance.loot.iter().map(|group| group.icon.as_deref()).collect();
        assert_eq!(
            icons,
            [
                Some("inv_121_raid_achievement_tortollans"),
                Some("inv_121_raid_achievement_alchemist"),
                Some("inv_121_raid_achievement_ulatek"),
                Some("8039569")
            ]
        );

        let dungeon = statistics.instance(1313).unwrap();
        assert_eq!(
            dungeon.encounters[0].icon.as_deref(),
            Some("inv_achievement_dungeon_voidscararena")
        );
        assert_eq!(
            dungeon.loot[0].icon.as_deref(),
            Some("inv_achievement_dungeon_voidscararena")
        );
    }

    #[test]
    fn pairs_follow_the_secondary_order() {
        let pairs: Vec<String> = SECONDARY_STATS
            .iter()
            .enumerate()
            .flat_map(|(index, first)| {
                SECONDARY_STATS[index + 1..]
                    .iter()
                    .map(move |second| format!("{first}-{second}"))
            })
            .collect();

        assert_eq!(pairs, PAIRS);
    }
}
