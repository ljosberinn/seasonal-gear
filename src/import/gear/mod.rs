//! Every item obtainable in the configured season, resolved from DB2 exports. The chain is
//! documented in docs/dbc-current-season.md.

pub mod season;
pub mod stats;
pub mod world_state;

use std::collections::{HashMap, HashSet};

use indexmap::{IndexMap, IndexSet};
use serde::Serialize;

use self::season::{Expansion, Season};
use self::stats::{SECONDARY_KEYS, StatCalculator, primaries, stat_key};
use super::db2::{Db2Directory, Keyed, Row};
use crate::gear::Slot;
use crate::support::slug;

const CURRENT_SEASON_TIER: &str = "9000";
const MODIFIER_TIME_EVENT_PASSED: i64 = 289;
const RAID_DIFFICULTIES: [&str; 4] = ["14", "15", "16", "17"];
const DUNGEON_MYTHIC_DIFFICULTY: &str = "23";
const ITEM_CLASS_WEAPON: i64 = 2;
const ITEM_CLASS_ARMOR: i64 = 4;
const ITEM_CLASS_MISC: i64 = 15;
const ARMOR_SUBCLASS_COSMETIC: i64 = 5;
const INVENTORY_TYPE_NECK: i64 = 2;
const INVENTORY_TYPE_TRINKET: i64 = 12;
const BONUS_SOCKET: i64 = 6;
/// Tertiary stats and chance sockets carry this type; it marks a random roll, not a guaranteed bonus.
const BONUS_RANDOM_ROLL_TOAST: i64 = 9;
const BONUS_BONDING: i64 = 16;
const BIND_ON_EQUIP: i64 = 2;
const BONUS_ITEM_EFFECT: i64 = 23;
const BONUS_UPGRADE_TRACK: i64 = 34;
const BONUS_LIMIT_CATEGORY: i64 = 35;
const BONUS_FLAT_STAT: i64 = 44;
const BONUS_ITEM_LEVEL: i64 = 49;
const ENTRY_FLAG_ABOVE_CAP: i64 = 0x1;
const ACHIEVEMENT_FLAG_STATISTIC: i64 = 0x1;
const ITEM_EFFECT_ON_USE: &str = "0";
const ITEM_EFFECT_ON_EQUIP: &str = "1";

/// Pseudo-encounter of the main raid for the gear its lieutenants drop, which the journal lists
/// under no encounter. Its ID is the raid's journal instance ID negated, so it can't clash with a
/// journal one.
const LIEUTENANT_ENCOUNTER: &str = "BoEs via Lieutenants";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dataset {
    pub build: String,
    pub season: SeasonName,
    pub instances: IndexMap<i64, Instance>,
    pub encounters: IndexMap<i64, Encounter>,
    /// Upgrade track key => name, lowest first.
    pub tracks: IndexMap<String, String>,
    pub items: Vec<Item>,
    pub sources: Vec<Source>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wowhead_path: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SeasonName {
    pub slug: &'static str,
    pub name: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    pub name: String,
    pub achievement_id: Option<i64>,
    pub encounters: Vec<i64>,
    /// Resolved on Wowhead by `gear:import`.
    pub icon: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Encounter {
    pub achievement_id: i64,
    /// Resolved on Wowhead by `gear:import`.
    pub icon: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rank {
    pub bonus_list: i64,
    pub item_level: i64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub above_cap: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub item_id: i64,
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub instance_id: Option<i64>,
    pub instance: Option<String>,
    pub encounter_id: Option<i64>,
    pub encounter: Option<String>,
    pub item_level: Option<i64>,
    #[serde(skip)]
    tracks: IndexMap<String, Rank>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: i64,
    pub name: String,
    pub slot: &'static str,
    pub inventory_type: i64,
    pub class_id: i64,
    pub subclass_id: i64,
    pub quality: i64,
    pub allowable_class: i64,
    pub specs: Vec<i64>,
    pub primaries: Vec<&'static str>,
    pub secondaries: IndexMap<&'static str, i64>,
    pub choice_stats: bool,
    /// Flat stats outside the item level budget, such as Fabled gear's Chronosurge and Vigilance.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bonus_stats: Vec<BonusStat>,
    pub item_level: Option<i64>,
    pub tracks: IndexMap<String, Rank>,
    pub default_bonus_lists: Vec<i64>,
    pub stats: Option<IndexMap<&'static str, i64>>,
    pub sockets: i64,
    pub on_use: bool,
    pub on_equip: bool,
    pub embellished: bool,
    pub item_set: Option<ItemSet>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BonusStat {
    pub name: String,
    /// Shown as is: it doesn't scale with item level.
    pub amount: i64,
}

#[derive(Debug, Serialize)]
pub struct ItemSet {
    pub id: i64,
    pub name: Option<String>,
}

#[derive(Clone, Debug)]
struct InstanceInfo {
    name: String,
    kind: &'static str,
    map_id: i64,
}

#[derive(Clone, Debug, Default)]
struct Drop {
    instance_id: Option<i64>,
    instance: Option<String>,
    encounter_id: Option<i64>,
    encounter: Option<String>,
}

impl Source {
    fn new(item_id: i64, kind: &'static str, drop: Drop) -> Self {
        Self {
            item_id,
            kind,
            instance_id: drop.instance_id,
            instance: drop.instance,
            encounter_id: drop.encounter_id,
            encounter: drop.encounter,
            item_level: None,
            tracks: IndexMap::new(),
        }
    }

    fn drop(&self) -> Drop {
        Drop {
            instance_id: self.instance_id,
            instance: self.instance.clone(),
            encounter_id: self.encounter_id,
            encounter: self.encounter.clone(),
        }
    }
}

struct TierToken {
    class_mask: i64,
    slot: Slot,
    drop: Drop,
}

#[derive(Clone, Debug)]
struct TreeNode {
    context: i64,
    child_list: i64,
    child_group: i64,
    child_tree: i64,
    points_mod_set: i64,
}

#[derive(Debug)]
struct Track {
    key: String,
    name: String,
    top: Rank,
    above_cap: Rank,
    ascendant: Option<Rank>,
}

impl Track {
    /// Past the 6/6 rank, except through the Ascendant upgrade, which every fully upgraded item of
    /// the slot gets.
    fn is_above_cap(&self, rank: Rank) -> bool {
        rank.item_level > self.top.item_level
            && self
                .ascendant
                .is_none_or(|ascendant| ascendant.bonus_list != rank.bonus_list)
    }
}

pub struct SeasonResolver<'a> {
    db2: &'a Db2Directory,
    season: &'static Season,
    expansion: &'static Expansion,
    tree_nodes: IndexMap<i64, Vec<TreeNode>>,
    /// Source bonus tree => the trees it's replaced by in Mythic+ while the season runs.
    challenge_mode_overrides: HashMap<i64, Vec<i64>>,
    /// Season group ID => track, lowest first.
    tracks: IndexMap<i64, Track>,
    reach_memo: HashMap<i64, IndexMap<i64, bool>>,
    end_time_event: i64,
}

fn ids<'a>(rows: impl IntoIterator<Item = &'a Row>, column: &str) -> HashSet<i64> {
    rows.into_iter().map(|row| row.int(column)).collect()
}

impl<'a> SeasonResolver<'a> {
    pub fn new(db2: &'a Db2Directory, season: &'static Season, expansion: &'static Expansion) -> Self {
        Self {
            db2,
            season,
            expansion,
            tree_nodes: IndexMap::new(),
            challenge_mode_overrides: HashMap::new(),
            tracks: IndexMap::new(),
            reach_memo: HashMap::new(),
            end_time_event: i64::MAX,
        }
    }

    pub fn resolve(mut self, build: &str) -> laravel::Result<Dataset> {
        let instances = self.season_instances()?;
        let journal = self.journal_sources(&instances)?;
        let tree_items = self.bonus_tree_items()?;
        let crafted = self.crafted_items()?;
        self.load_bonus_trees()?;
        let lieutenant_drops = self.lieutenant_drops(&journal)?;

        let candidates: HashSet<i64> = journal
            .iter()
            .map(|source| source.item_id)
            .chain(tree_items.keys().copied())
            .chain(crafted.iter().copied())
            .chain(lieutenant_drops.iter().copied())
            .collect();

        let items = self
            .db2
            .keyed("Item", "ID", |row| candidates.contains(&row.int("ID")))?;
        let sparse = self
            .db2
            .keyed("ItemSparse", "ID", |row| candidates.contains(&row.int("ID")))?;
        let item_trees = self.db2.grouped("ItemXBonusTree", "ItemID", |row| {
            candidates.contains(&row.int("ItemID"))
        })?;

        let (junk, mut sources): (Vec<Source>, Vec<Source>) = journal.iter().cloned().partition(|source| {
            items
                .get(&source.item_id)
                .is_some_and(|item| item.int("ClassID") == ITEM_CLASS_MISC && item.int("SubclassID") == 0)
        });

        let tier_tokens = self.tier_tokens(&junk, &sparse)?;
        let mut encounter_order = self.encounter_order(&instances)?;

        if !lieutenant_drops.is_empty() {
            let (raid_id, raid_name) = primary_raid(&journal, &tier_tokens, &encounter_order);
            // after the bosses, wherever the raid's encounters are listed
            encounter_order.entry(raid_id).or_default().push(-raid_id);

            for item_id in &lieutenant_drops {
                sources.push(Source::new(
                    *item_id,
                    "raid",
                    Drop {
                        instance_id: Some(raid_id),
                        instance: Some(raid_name.clone()),
                        encounter_id: Some(-raid_id),
                        encounter: Some(LIEUTENANT_ENCOUNTER.to_owned()),
                    },
                ));
            }
        }

        let expansion_id = |item_id: i64| sparse.get(&item_id).map_or(-1, |row| row.int("ExpansionID"));

        for (item_id, kinds) in &tree_items {
            if expansion_id(*item_id) != self.season.expansion_id {
                continue;
            }

            for kind in kinds {
                let piece = &sparse[item_id];

                if *kind == "catalyst" && piece.int("ItemSet") != 0 {
                    let drops = token_drops(piece, &tier_tokens);

                    for drop in if drops.is_empty() { vec![Drop::default()] } else { drops } {
                        sources.push(Source::new(*item_id, "tier", drop));
                    }

                    continue;
                }

                sources.push(Source::new(*item_id, kind, Drop::default()));
            }
        }

        for item_id in &crafted {
            if expansion_id(*item_id) == self.season.expansion_id {
                sources.push(Source::new(*item_id, "crafted", Drop::default()));
            }
        }

        sources.retain(|source| is_gear(items.get(&source.item_id), sparse.get(&source.item_id)));

        let is_ascendable = |item_id: i64| {
            items[&item_id].int("ClassID") == ITEM_CLASS_WEAPON
                || [INVENTORY_TYPE_NECK, INVENTORY_TYPE_TRINKET].contains(&sparse[&item_id].int("InventoryType"))
        };
        let fixed_ranks = self.fixed_ranks(&sources, &sparse, &item_trees)?;
        let sources = self.with_item_levels(sources, &item_trees, &fixed_ranks, is_ascendable)?;
        let sources = self.with_minimum_track(sources)?;
        let achievements = self.icon_achievements(&instances)?;

        Ok(Dataset {
            build: build.to_owned(),
            season: SeasonName {
                slug: self.season.slug,
                name: self.season.name,
            },
            instances: instance_achievements(&instances, &achievements)
                .into_iter()
                .map(|(id, (name, achievement_id))| {
                    let encounters = encounter_order.get(&id).cloned().unwrap_or_default();

                    (
                        id,
                        Instance {
                            name,
                            achievement_id,
                            encounters,
                            icon: None,
                        },
                    )
                })
                .collect(),
            encounters: self.encounter_achievements(&instances, &achievements)?,
            tracks: self
                .tracks
                .values()
                .map(|track| (track.key.clone(), track.name.clone()))
                .collect(),
            items: self.describe_items(&sources, &items, &sparse, &item_trees)?,
            sources: sort_sources(sources),
            wowhead_path: None,
        })
    }

    /// Journal instance ID => details.
    fn season_instances(&mut self) -> laravel::Result<IndexMap<i64, InstanceInfo>> {
        let mut tier = None;

        for row in self.db2.rows("JournalTier")? {
            let row = row?;

            if row.get("Expansion") == CURRENT_SEASON_TIER {
                tier = Some(row.get("ID").to_owned());
            }
        }

        let tier = tier.ok_or_else(|| laravel::Error::msg("No \"Current Season\" journal tier found."))?;
        let tier_instances = self
            .db2
            .keyed("JournalTierXInstance", "ID", |row| row.get("JournalTierID") == tier)?;
        let condition_ids = ids(tier_instances.values(), "AvailabilityCondition");
        let conditions = self
            .db2
            .keyed("PlayerCondition", "ID", |row| condition_ids.contains(&row.int("ID")))?;
        let tree_ids = ids(conditions.values(), "ModifierTreeID");
        let modifiers = self.db2.grouped("ModifierTree", "Parent", |row| {
            tree_ids.contains(&row.int("Parent")) && row.int("Type") == MODIFIER_TIME_EVENT_PASSED
        })?;
        let expression_ids = ids(conditions.values(), "WorldStateExpressionID");
        let expressions = self.db2.keyed("WorldStateExpression", "ID", |row| {
            expression_ids.contains(&row.int("ID"))
        })?;
        let mut windows: HashMap<i64, (Option<i64>, Option<i64>)> = HashMap::new();

        for (id, condition) in &conditions {
            let children = modifiers
                .get(&condition.int("ModifierTreeID"))
                .map(Vec::as_slice)
                .unwrap_or_default();
            let modifier = |operator: &str| {
                children
                    .iter()
                    .find(|child| child.get("Operator") == operator)
                    .map(|child| child.int("Asset"))
            };
            let mut window = (modifier("2"), modifier("3"));

            // 12.2's Season 3 condition gates through an expression instead
            if window.0.is_none()
                && let Some(expression) = expressions.get(&condition.int("WorldStateExpressionID"))
            {
                let gates = world_state::time_event_gates(expression.get("Expression"))?;
                let gate = |passed: bool| gates.iter().find(|gate| gate.1 == passed).map(|gate| gate.0);
                window = (gate(true), gate(false));
            }

            windows.insert(*id, window);
        }

        let mut instance_ids = HashSet::new();
        let mut end_time_event = None;

        for row in tier_instances.values() {
            let (start, end) = windows
                .get(&row.int("AvailabilityCondition"))
                .copied()
                .unwrap_or_default();

            if start == Some(self.season.start_time_event) {
                instance_ids.insert(row.int("JournalInstanceID"));
                end_time_event = end;
            }
        }

        if instance_ids.is_empty() {
            return Err(laravel::Error::msg(format!(
                "No journal instances start at TimeEvent {}.",
                self.season.start_time_event
            )));
        }

        self.end_time_event = match end_time_event {
            Some(end) => end,
            None => self.track_end_time_event()?.unwrap_or(i64::MAX),
        };

        let journal_instances = self
            .db2
            .keyed("JournalInstance", "ID", |row| instance_ids.contains(&row.int("ID")))?;
        let map_ids = ids(journal_instances.values(), "MapID");
        let maps = self.db2.keyed("Map", "ID", |row| map_ids.contains(&row.int("ID")))?;

        Ok(journal_instances
            .into_iter()
            .map(|(id, instance)| {
                let is_raid = maps
                    .get(&instance.int("MapID"))
                    .is_some_and(|map| map.get("InstanceType") == "2");

                (
                    id,
                    InstanceInfo {
                        name: instance.get("Name_lang").to_owned(),
                        kind: if is_raid { "raid" } else { "dungeon" },
                        map_id: instance.int("MapID"),
                    },
                )
            })
            .collect())
    }

    /// The TimeEvent that ends the season's upgrade tracks, whose condition fails with "The season
    /// has ended.", for a journal condition that names no end.
    fn track_end_time_event(&self) -> laravel::Result<Option<i64>> {
        let groups = self.db2.keyed("ItemBonusListGroup", "ID", |row| {
            row.int("ItemGroupIlvlScalingID") == self.season.ilvl_scaling_id
        })?;
        let condition_ids = ids(groups.values(), "PlayerConditionID");
        let conditions = self
            .db2
            .keyed("PlayerCondition", "ID", |row| condition_ids.contains(&row.int("ID")))?;
        let tree_ids = ids(conditions.values(), "ModifierTreeID");
        let mut ends = HashSet::new();

        for row in self.db2.rows("ModifierTree")? {
            let row = row?;

            if tree_ids.contains(&row.int("Parent")) && row.int("Type") == MODIFIER_TIME_EVENT_PASSED {
                ends.insert(row.int("Asset"));
            }
        }

        match ends.len() {
            0 => Ok(None),
            1 => Ok(ends.into_iter().next()),
            _ => Err(laravel::Error::msg(format!(
                "The season's upgrade tracks end at several TimeEvents: {ends:?}"
            ))),
        }
    }

    /// TimeEvent IDs mostly grow over time, but not always: Season 3 runs from 2771 until 1886. So
    /// those below the season's end have passed, and so have those up to its start.
    fn time_event_passed(&self, time_event: i64) -> bool {
        time_event != self.end_time_event
            && (time_event < self.end_time_event || time_event <= self.season.start_time_event)
    }

    /// Achievements that can stand for an instance or boss with their icon, by map ID. Statistics
    /// are skipped since they all use one generic icon. `gear:import` resolves the icons
    /// themselves through Wowhead.
    fn icon_achievements(&self, instances: &IndexMap<i64, InstanceInfo>) -> laravel::Result<IndexMap<i64, Vec<Row>>> {
        let map_ids: HashSet<i64> = instances.values().map(|instance| instance.map_id).collect();

        self.db2.grouped("Achievement", "Instance_ID", |row| {
            map_ids.contains(&row.int("Instance_ID"))
                && row.get("IconFileID") != "0"
                && row.int("Flags") & ACHIEVEMENT_FLAG_STATISTIC == 0
        })
    }

    /// The achievement whose icon stands for each boss: its "Mythic: <boss>" one, which every raid
    /// boss gets. Dungeon bosses have none, so they're left out.
    fn encounter_achievements(
        &self,
        instances: &IndexMap<i64, InstanceInfo>,
        achievements: &IndexMap<i64, Vec<Row>>,
    ) -> laravel::Result<IndexMap<i64, Encounter>> {
        let encounters = self.season_encounters(instances)?;
        let mut result = IndexMap::new();

        for (id, encounter) in &encounters {
            let instance = &instances[&encounter.int("JournalInstanceID")];
            let title = format!("Mythic: {}", encounter.get("Name_lang"));
            let achievement_id = achievements
                .get(&instance.map_id)
                .into_iter()
                .flatten()
                .rfind(|row| row.get("Title_lang") == title);

            if let Some(achievement) = achievement_id {
                result.insert(
                    *id,
                    Encounter {
                        achievement_id: achievement.int("ID"),
                        icon: None,
                    },
                );
            }
        }

        result.sort_keys();

        Ok(result)
    }

    fn season_encounters(&self, instances: &IndexMap<i64, InstanceInfo>) -> laravel::Result<Keyed> {
        self.db2.keyed("JournalEncounter", "ID", |row| {
            instances.contains_key(&row.int("JournalInstanceID"))
        })
    }

    /// Journal encounter IDs per journal instance ID, in the order the Adventure Guide lists them.
    fn encounter_order(&self, instances: &IndexMap<i64, InstanceInfo>) -> laravel::Result<IndexMap<i64, Vec<i64>>> {
        let mut encounters: Vec<Row> = self.season_encounters(instances)?.into_values().collect();
        encounters.sort_by_key(|encounter| (encounter.int("OrderIndex"), encounter.int("ID")));
        let mut result: IndexMap<i64, Vec<i64>> = IndexMap::new();

        for encounter in encounters {
            result
                .entry(encounter.int("JournalInstanceID"))
                .or_default()
                .push(encounter.int("ID"));
        }

        Ok(result)
    }

    fn journal_sources(&self, instances: &IndexMap<i64, InstanceInfo>) -> laravel::Result<Vec<Source>> {
        let encounters = self.season_encounters(instances)?;
        let entries = self.db2.keyed("JournalEncounterItem", "ID", |row| {
            encounters.contains_key(&row.int("JournalEncounterID"))
        })?;
        let expression_ids = ids(entries.values(), "WorldStateExpressionID");
        let expressions = self.db2.keyed("WorldStateExpression", "ID", |row| {
            expression_ids.contains(&row.int("ID"))
        })?;
        let difficulties = self
            .db2
            .grouped("JournalItemXDifficulty", "JournalEncounterItemID", |row| {
                entries.contains_key(&row.int("JournalEncounterItemID"))
            })?;
        let mut result = Vec::new();

        for entry in entries.values() {
            if let Some(expression) = expressions.get(&entry.int("WorldStateExpressionID"))
                && !world_state::evaluate(expression.get("Expression"), |time_event| {
                    self.time_event_passed(time_event)
                })?
            {
                continue;
            }

            let encounter = &encounters[&entry.int("JournalEncounterID")];
            let instance = &instances[&encounter.int("JournalInstanceID")];
            let allowed: &[&str] = if instance.kind == "dungeon" {
                &[DUNGEON_MYTHIC_DIFFICULTY]
            } else {
                &RAID_DIFFICULTIES
            };
            let entry_difficulties = difficulties
                .get(&entry.int("ID"))
                .map(Vec::as_slice)
                .unwrap_or_default();

            if !entry_difficulties.is_empty()
                && !entry_difficulties
                    .iter()
                    .any(|row| allowed.contains(&row.get("DifficultyID")))
            {
                continue;
            }

            result.push(Source::new(
                entry.int("ItemID"),
                instance.kind,
                Drop {
                    instance_id: Some(encounter.int("JournalInstanceID")),
                    instance: Some(instance.name.clone()),
                    encounter_id: Some(encounter.int("ID")),
                    encounter: Some(encounter.get("Name_lang").to_owned()),
                },
            ));
        }

        Ok(result)
    }

    /// Tier tokens among the journal's junk-class items, each with the classes and slot it makes a
    /// set piece for. The token's use spell creates the piece from a server-side loot table
    /// (SpellEffect 157), so the spell's description is the only client-side record of the slot.
    /// The junk also includes toys and hearthstones.
    fn tier_tokens(&self, junk: &[Source], sparse: &Keyed) -> laravel::Result<Vec<TierToken>> {
        let item_ids: HashSet<i64> = junk.iter().map(|source| source.item_id).collect();
        let links = self
            .db2
            .grouped("ItemXItemEffect", "ItemID", |row| item_ids.contains(&row.int("ItemID")))?;
        let effect_ids = ids(links.values().flatten(), "ItemEffectID");
        let effects = self.db2.keyed("ItemEffect", "ID", |row| {
            effect_ids.contains(&row.int("ID")) && row.get("TriggerType") == ITEM_EFFECT_ON_USE
        })?;
        let spell_ids = ids(effects.values(), "SpellID");
        let spells = self
            .db2
            .keyed("Spell", "ID", |row| spell_ids.contains(&row.int("ID")))?;
        let mut tokens = Vec::new();

        for source in junk {
            let class_mask = sparse.get(&source.item_id).map_or(-1, |row| row.int("AllowableClass"));
            let slot = links.get(&source.item_id).into_iter().flatten().find_map(|link| {
                let description = effects
                    .get(&link.int("ItemEffectID"))
                    .and_then(|effect| spells.get(&effect.int("SpellID")))
                    .map_or("", |spell| spell.get("Description_lang"));

                Slot::from_set_token_description(description)
            });

            if let Some(slot) = slot
                && class_mask > 0
            {
                tokens.push(TierToken {
                    class_mask,
                    slot,
                    drop: source.drop(),
                });
            }
        }

        Ok(tokens)
    }

    /// Raid gear the journal leaves out because trash such as the raid's lieutenants drops it. It
    /// shares a bonus tree with the raids' journal loot, which gives it the same upgrade tracks, and
    /// has another that binds it on equip.
    fn lieutenant_drops(&mut self, journal: &[Source]) -> laravel::Result<Vec<i64>> {
        let journal_items: HashSet<i64> = journal.iter().map(|source| source.item_id).collect();
        let raid_items: HashSet<i64> = journal
            .iter()
            .filter(|source| source.kind == "raid")
            .map(|source| source.item_id)
            .collect();
        let binds_on_equip = self.db2.keyed("ItemBonus", "ParentItemBonusListID", |row| {
            row.int("Type") == BONUS_BONDING && row.int("Value_0") == BIND_ON_EQUIP
        })?;
        let binding_trees: HashSet<i64> = self
            .tree_nodes
            .iter()
            .filter(|(_, nodes)| nodes.iter().any(|node| binds_on_equip.contains_key(&node.child_list)))
            .map(|(tree, _)| *tree)
            .collect();
        let mut raid_trees = HashSet::new();
        let mut bound_items = HashSet::new();

        for row in self.db2.rows("ItemXBonusTree")? {
            let row = row?;
            let tree = row.int("ItemBonusTreeID");

            if binding_trees.contains(&tree) {
                if !journal_items.contains(&row.int("ItemID")) {
                    bound_items.insert(row.int("ItemID"));
                }
            } else if raid_items.contains(&row.int("ItemID")) && !self.reachable_groups(tree).is_empty() {
                raid_trees.insert(tree);
            }
        }

        let mut result = IndexSet::new();

        for row in self.db2.rows("ItemXBonusTree")? {
            let row = row?;

            if bound_items.contains(&row.int("ItemID")) && raid_trees.contains(&row.int("ItemBonusTreeID")) {
                result.insert(row.int("ItemID"));
            }
        }

        Ok(result.into_iter().collect())
    }

    /// Item ID => source types.
    fn bonus_tree_items(&self) -> laravel::Result<IndexMap<i64, IndexSet<&'static str>>> {
        let mut tree_kinds: HashMap<i64, Vec<&'static str>> = HashMap::new();

        for tree in self.season.catalyst_bonus_trees {
            tree_kinds.entry(*tree).or_default().push("catalyst");
        }

        for tree in self.season.fabled_bonus_trees {
            tree_kinds.entry(*tree).or_default().push("fabled");
        }

        for (kind, pool) in [("delve", &self.expansion.delve), ("world", &self.expansion.world)] {
            for tree in pool.bonus_trees {
                tree_kinds.entry(*tree).or_default().push(kind);
            }
        }

        let mut result: IndexMap<i64, IndexSet<&'static str>> = IndexMap::new();

        for row in self.db2.rows("ItemXBonusTree")? {
            let row = row?;

            for kind in tree_kinds.get(&row.int("ItemBonusTreeID")).into_iter().flatten() {
                result.entry(row.int("ItemID")).or_default().insert(kind);
            }
        }

        Ok(result)
    }

    fn crafted_items(&self) -> laravel::Result<Vec<i64>> {
        let trees = self.expansion.crafted.bonus_trees;
        let mut result = IndexSet::new();

        for row in self.db2.rows("CraftingData")? {
            let row = row?;

            if row.get("CraftedItemID") != "0" && trees.contains(&row.int("ItemBonusTreeID")) {
                result.insert(row.int("CraftedItemID"));
            }
        }

        Ok(result.into_iter().collect())
    }

    fn load_bonus_trees(&mut self) -> laravel::Result<()> {
        self.tree_nodes = self
            .db2
            .grouped("ItemBonusTreeNode", "ParentItemBonusTreeID", |_| true)?
            .into_iter()
            .map(|(tree, nodes)| {
                let nodes = nodes
                    .iter()
                    .map(|node| TreeNode {
                        context: node.int("ItemContext"),
                        child_list: node.int("ChildItemBonusListID"),
                        child_group: node.int("ChildItemBonusListGroupID"),
                        child_tree: node.int("ChildItemBonusTreeID"),
                        points_mod_set: node.int("IblGroupPointsModSetID"),
                    })
                    .collect();

                (tree, nodes)
            })
            .collect();

        for row in self.db2.rows("ChallengeModeItemBonusOverride")? {
            let row = row?;
            let required_passed = row.int("RequiredTimeEventPassed");
            let required_not_passed = row.int("RequiredTimeEventNotPassed");

            if (required_passed == 0 || self.time_event_passed(required_passed))
                && (required_not_passed == 0 || !self.time_event_passed(required_not_passed))
            {
                self.challenge_mode_overrides
                    .entry(row.int("SrcItemBonusTreeID"))
                    .or_default()
                    .push(row.int("DstItemBonusTreeID"));
            }
        }

        let groups = self.db2.keyed("ItemBonusListGroup", "ID", |row| {
            row.int("ItemGroupIlvlScalingID") == self.season.ilvl_scaling_id
        })?;
        // group => (highest rank, its bonus list) below and above the cap
        let mut top_lists: IndexMap<i64, [Option<(i64, i64)>; 2]> = IndexMap::new();
        let mut ascendant_lists: IndexMap<i64, Option<i64>> = self
            .season
            .ascendant_bonus_lists
            .iter()
            .map(|list| (*list, None))
            .collect();

        for entry in self.db2.rows("ItemBonusListGroupEntry")? {
            let entry = entry?;
            let group = entry.int("ItemBonusListGroupID");

            if !groups.contains_key(&group) {
                continue;
            }

            let list = entry.int("ItemBonusListID");

            if let Some(ascendant) = ascendant_lists.get_mut(&list) {
                *ascendant = Some(group);
            }

            let tier = usize::from(entry.int("Flags") & ENTRY_FLAG_ABOVE_CAP != 0);
            let rank = entry.int("SequenceValue");
            let top = &mut top_lists.entry(group).or_default()[tier];

            if top.is_none_or(|(highest, _)| rank > highest) {
                *top = Some((rank, list));
            }
        }

        let list_ids: HashSet<i64> = ascendant_lists
            .keys()
            .copied()
            .chain(top_lists.values().flatten().flatten().map(|(_, list)| *list))
            .collect();
        let mut scaling_ids = HashMap::new();
        let mut name_ids = HashMap::new();

        for bonus in self.db2.rows("ItemBonus")? {
            let bonus = bonus?;
            let list = bonus.int("ParentItemBonusListID");

            if !list_ids.contains(&list) {
                continue;
            }

            match bonus.int("Type") {
                BONUS_ITEM_LEVEL => _ = scaling_ids.insert(list, bonus.int("Value_0")),
                BONUS_UPGRADE_TRACK => _ = name_ids.insert(list, bonus.int("Value_1")),
                _ => {}
            }
        }

        let scaling_config_ids: HashSet<i64> = scaling_ids.values().copied().collect();
        let scaling = self.db2.keyed("ItemScalingConfig", "ID", |row| {
            scaling_config_ids.contains(&row.int("ID"))
        })?;
        let string_ids: HashSet<i64> = name_ids.values().copied().collect();
        let names = self
            .db2
            .keyed("SharedString", "ID", |row| string_ids.contains(&row.int("ID")))?;
        let rank = |list: i64| -> laravel::Result<Rank> {
            let item_level = scaling_ids
                .get(&list)
                .and_then(|id| scaling.get(id))
                .map(|config| config.int("ItemLevel"))
                .ok_or_else(|| laravel::Error::msg(format!("Bonus list {list} sets no item level.")))?;

            Ok(Rank {
                bonus_list: list,
                item_level,
                above_cap: false,
            })
        };

        for (group, [top, above_cap]) in &top_lists {
            let Some((_, top_list)) = top else { continue };
            let name = name_ids
                .get(top_list)
                .and_then(|id| names.get(id))
                .map_or_else(|| format!("Track {group}"), |name| name.get("String_lang").to_owned());
            let top = rank(*top_list)?;

            self.tracks.insert(
                *group,
                Track {
                    key: slug(&name),
                    name,
                    top,
                    above_cap: above_cap.map_or(Ok(top), |(_, list)| rank(list))?,
                    ascendant: None,
                },
            );
        }

        if self.tracks.is_empty() {
            return Err(laravel::Error::msg(format!(
                "No upgrade tracks use ItemGroupIlvlScalingID {}.",
                self.season.ilvl_scaling_id
            )));
        }

        for (list, group) in ascendant_lists {
            let Some(track) = group.and_then(|group| self.tracks.get_mut(&group)) else {
                return Err(laravel::Error::msg(format!(
                    "Ascendant bonus list {list} isn't on a season upgrade track."
                )));
            };

            track.ascendant = Some(rank(list)?);
        }

        self.tracks
            .sort_by(|_, a, _, b| a.top.item_level.cmp(&b.top.item_level));

        Ok(())
    }

    /// Season upgrade groups a bonus tree can award in any context, each flagged when some context
    /// drops it straight at the group's highest above-cap rank.
    fn reachable_groups(&mut self, tree: i64) -> IndexMap<i64, bool> {
        if let Some(groups) = self.reach_memo.get(&tree) {
            return groups.clone();
        }

        // a tree that leads back to itself reaches nothing more through that path
        self.reach_memo.insert(tree, IndexMap::new());
        let mut groups: IndexMap<i64, bool> = IndexMap::new();
        let mut merge = |reached: IndexMap<i64, bool>| {
            for (group, drops_above_cap) in reached {
                let known = groups.entry(group).or_default();
                *known = *known || drops_above_cap;
            }
        };

        for node in self.tree_nodes.get(&tree).cloned().unwrap_or_default() {
            if self.tracks.contains_key(&node.child_group) {
                let drops_above_cap = self.season.top_rank_points_mod_sets.contains(&node.points_mod_set);
                merge(IndexMap::from([(node.child_group, drops_above_cap)]));
            }

            if node.child_tree != 0 {
                merge(self.reachable_groups(node.child_tree));
            }
        }

        for destination in self.challenge_mode_overrides.get(&tree).cloned().unwrap_or_default() {
            merge(self.reachable_groups(destination));
        }

        self.reach_memo.insert(tree, groups.clone());

        groups
    }

    /// Ranks an item's context-free bonus lists set outright instead of a drop's track, such as
    /// Fabled gear's, by item ID as (season group, rank).
    fn fixed_ranks(
        &self,
        sources: &[Source],
        sparse: &Keyed,
        item_trees: &IndexMap<i64, Vec<Row>>,
    ) -> laravel::Result<HashMap<i64, Vec<(i64, Rank)>>> {
        let item_ids: IndexSet<i64> = sources.iter().map(|source| source.item_id).collect();
        let lists_by_item = self.context_free_lists(item_ids, sparse, item_trees)?;
        let wanted: HashSet<i64> = lists_by_item.iter().flat_map(|(_, lists)| lists).copied().collect();
        let mut groups = HashMap::new();
        let mut scaling_ids = HashMap::new();

        for bonus in self.db2.rows("ItemBonus")? {
            let bonus = bonus?;
            let list = bonus.int("ParentItemBonusListID");

            if !wanted.contains(&list) {
                continue;
            }

            match bonus.int("Type") {
                BONUS_UPGRADE_TRACK if self.tracks.contains_key(&bonus.int("Value_0")) => {
                    _ = groups.insert(list, bonus.int("Value_0"));
                }
                BONUS_ITEM_LEVEL => _ = scaling_ids.insert(list, bonus.int("Value_0")),
                _ => {}
            }
        }

        let config_ids: HashSet<i64> = groups
            .keys()
            .filter_map(|list| scaling_ids.get(list))
            .copied()
            .collect();
        let scaling = self
            .db2
            .keyed("ItemScalingConfig", "ID", |row| config_ids.contains(&row.int("ID")))?;

        Ok(lists_by_item
            .into_iter()
            .filter_map(|(item_id, lists)| {
                let ranks: Vec<(i64, Rank)> = lists
                    .into_iter()
                    .filter_map(|list| {
                        let config = scaling.get(scaling_ids.get(&list)?)?;

                        Some((
                            *groups.get(&list)?,
                            Rank {
                                bonus_list: list,
                                item_level: config.int("ItemLevel"),
                                above_cap: false,
                            },
                        ))
                    })
                    .collect();

                (!ranks.is_empty()).then_some((item_id, ranks))
            })
            .collect())
    }

    fn with_item_levels(
        &mut self,
        mut sources: Vec<Source>,
        item_trees: &IndexMap<i64, Vec<Row>>,
        fixed_ranks: &HashMap<i64, Vec<(i64, Rank)>>,
        is_ascendable: impl Fn(i64) -> bool,
    ) -> laravel::Result<Vec<Source>> {
        let cap = |pool: &season::Pool| {
            pool.max_group
                .and_then(|group| self.tracks.get(&group))
                .map_or(i64::MAX, |track| track.top.item_level)
        };
        let caps = HashMap::from([
            ("delve", cap(&self.expansion.delve)),
            ("world", cap(&self.expansion.world)),
        ]);
        let crafted_tracks = self.crafted_tracks()?;

        for source in &mut sources {
            if source.kind == "crafted" {
                source.tracks.clone_from(&crafted_tracks);
                source.item_level = crafted_tracks.values().map(|rank| rank.item_level).max();

                continue;
            }

            for row in item_trees.get(&source.item_id).into_iter().flatten() {
                for (group, drops_above_cap) in self.reachable_groups(row.int("ItemBonusTreeID")) {
                    let track = &self.tracks[&group];

                    if track.top.item_level > caps.get(source.kind).copied().unwrap_or(i64::MAX) {
                        continue;
                    }

                    let mut rank = if drops_above_cap { track.above_cap } else { track.top };

                    if let Some(ascendant) = track.ascendant
                        && ascendant.item_level > rank.item_level
                        && is_ascendable(source.item_id)
                    {
                        rank = ascendant;
                    }

                    let best = source.tracks.get(&track.key).map_or(0, |rank| rank.item_level);

                    if rank.item_level > best {
                        source.tracks.insert(track.key.clone(), rank);
                    }
                }
            }

            for (group, rank) in fixed_ranks.get(&source.item_id).into_iter().flatten() {
                let key = &self.tracks[group].key;

                if rank.item_level > source.tracks.get(key).map_or(0, |rank| rank.item_level) {
                    source.tracks.insert(key.clone(), *rank);
                }
            }

            source.item_level = source.tracks.values().map(|rank| rank.item_level).max();
        }

        Ok(sources)
    }

    fn crafted_tracks(&self) -> laravel::Result<IndexMap<String, Rank>> {
        let crafted = &self.season.crafted;

        crafted
            .item_levels
            .iter()
            .map(|(key, item_level)| {
                if !self.tracks.values().any(|track| track.key == *key) {
                    return Err(laravel::Error::msg(format!(
                        "Crafted item level track {key} isn't a season upgrade track."
                    )));
                }

                Ok((
                    (*key).to_owned(),
                    Rank {
                        bonus_list: crafted.reagent_bonus_list,
                        item_level: *item_level,
                        above_cap: false,
                    },
                ))
            })
            .collect()
    }

    /// Drops sources without an upgrade track or whose best track is below the configured minimum.
    /// Crafted items are exempt since they reach every track through reagents.
    fn with_minimum_track(&self, mut sources: Vec<Source>) -> laravel::Result<Vec<Source>> {
        let min_group = self.season.min_group;
        let track = self.tracks.get(&min_group).ok_or_else(|| {
            laravel::Error::msg(format!(
                "Minimum upgrade group {min_group} isn't a season upgrade track."
            ))
        })?;
        // Tracks don't overlap at their top rank, so comparing top item levels orders them.
        let min_item_level = track.top.item_level;

        sources.retain(|source| {
            source.kind == "crafted" || source.item_level.is_some_and(|item_level| item_level >= min_item_level)
        });

        Ok(sources)
    }

    fn describe_items(
        &self,
        sources: &[Source],
        items: &Keyed,
        sparse: &Keyed,
        item_trees: &IndexMap<i64, Vec<Row>>,
    ) -> laravel::Result<Vec<Item>> {
        let mut item_levels: IndexMap<i64, Option<i64>> = IndexMap::new();
        let mut item_tracks: HashMap<i64, IndexMap<String, Rank>> = HashMap::new();

        for source in sources {
            let item_level = item_levels.entry(source.item_id).or_default();
            *item_level = (*item_level).max(source.item_level);

            for (key, rank) in &source.tracks {
                let tracks = item_tracks.entry(source.item_id).or_default();

                if rank.item_level > tracks.get(key).map_or(0, |rank| rank.item_level) {
                    tracks.insert(key.clone(), *rank);
                }
            }
        }

        let mut default_bonus_lists: HashMap<i64, Vec<i64>> = item_trees
            .iter()
            .filter(|(item_id, _)| item_levels.contains_key(*item_id))
            .map(|(item_id, trees)| {
                let mut lists = self.default_bonus_lists(trees);
                // a fixed rank's list, like Fabled gear's, comes with its track instead
                let tracks = item_tracks.get(item_id);
                lists.retain(|list| !tracks.is_some_and(|tracks| tracks.values().any(|rank| rank.bonus_list == *list)));

                (*item_id, lists)
            })
            .collect();

        let bonus_stats = self.bonus_stats(&item_levels, sparse, item_trees)?;

        for (item_id, BonusStats { lists, .. }) in &bonus_stats {
            let defaults = default_bonus_lists.entry(*item_id).or_default();
            defaults.extend(lists);
            defaults.sort_unstable();
            defaults.dedup();
        }

        for source in sources.iter().filter(|source| source.kind == "crafted") {
            let lists = default_bonus_lists.entry(source.item_id).or_default();

            if !lists.contains(&self.season.crafted.quality_bonus_list) {
                lists.push(self.season.crafted.quality_bonus_list);
            }
        }

        let effects = self.effects(&item_levels, &default_bonus_lists)?;
        let embellished_categories = self.db2.keyed("ItemLimitCategory", "ID", |row| {
            row.get("Name_lang").ends_with("Embellished")
        })?;
        let spec_overrides = self.db2.grouped("ItemSpecOverride", "ItemID", |row| {
            item_levels.contains_key(&row.int("ItemID"))
        })?;
        let guaranteed_bonuses = self.guaranteed_bonuses(&item_levels, sparse, item_trees)?;
        let set_ids: HashSet<i64> = item_levels
            .keys()
            .map(|id| sparse[id].int("ItemSet"))
            .filter(|set| *set != 0)
            .collect();
        let sets = self
            .db2
            .keyed("ItemSet", "ID", |row| set_ids.contains(&row.int("ID")))?;
        let calculator = StatCalculator::from_directory(self.db2)?;
        let mut bonus_stats: HashMap<i64, Vec<BonusStat>> = bonus_stats
            .into_iter()
            .map(|(item_id, BonusStats { stats, .. })| (item_id, stats))
            .collect();

        item_levels.sort_keys();

        item_levels
            .iter()
            .map(|(id, item_level)| {
                let row = &sparse[id];
                let inventory_type = row.int("InventoryType");
                let subclass_id = items[id].int("SubclassID");
                let mut allocations: IndexMap<i64, i64> = IndexMap::new();

                for index in 0..10 {
                    let stat = row.int(&format!("StatModifier_bonusStat_{index}"));
                    let allocation = row.int(&format!("StatPercentEditor_{index}"));

                    if stat != -1 && allocation != 0 {
                        *allocations.entry(stat).or_default() += allocation;
                    }
                }

                let mut secondaries = IndexMap::new();
                let mut item_primaries: IndexSet<&'static str> = IndexSet::new();
                let mut has_choice_stats = false;

                for (stat, allocation) in &allocations {
                    let key = stat_key(*stat);
                    item_primaries.extend(primaries(*stat));
                    has_choice_stats = has_choice_stats || key == Some("choice");

                    if let Some(key) = key.filter(|key| SECONDARY_KEYS.contains(key)) {
                        secondaries.insert(key, *allocation);
                    }
                }

                secondaries.sort_by(|_, a, _, b| b.cmp(a));
                let native_sockets = ["SocketType_0", "SocketType_1", "SocketType_2"]
                    .iter()
                    .filter(|column| row.get(column) != "0")
                    .count();
                let set_id = row.int("ItemSet");
                let guaranteed = guaranteed_bonuses.get(id);
                let limit_category = guaranteed
                    .and_then(|bonuses| bonuses.limit_category)
                    .unwrap_or_else(|| row.int("LimitCategory"));
                let item_effects = effects.get(id).copied().unwrap_or_default();

                Ok(Item {
                    id: *id,
                    name: row.get("Display_lang").to_owned(),
                    slot: Slot::from_inventory_type(inventory_type)
                        .expect("only gear gets a source")
                        .value(),
                    inventory_type,
                    class_id: items[id].int("ClassID"),
                    subclass_id,
                    quality: row.int("OverallQualityID"),
                    allowable_class: row.int("AllowableClass"),
                    specs: spec_overrides
                        .get(id)
                        .into_iter()
                        .flatten()
                        .map(|row| row.int("SpecID"))
                        .collect(),
                    primaries: item_primaries.into_iter().collect(),
                    secondaries,
                    choice_stats: has_choice_stats,
                    bonus_stats: bonus_stats.remove(id).unwrap_or_default(),
                    item_level: *item_level,
                    tracks: self.ordered_tracks(item_tracks.remove(id).unwrap_or_default()),
                    default_bonus_lists: default_bonus_lists.get(id).cloned().unwrap_or_default(),
                    stats: item_level
                        .map(|item_level| calculator.compute(inventory_type, subclass_id, &allocations, item_level))
                        .transpose()?,
                    sockets: i64::try_from(native_sockets).unwrap_or_default()
                        + guaranteed.map_or(0, |bonuses| bonuses.sockets),
                    on_use: item_effects.on_use,
                    on_equip: item_effects.on_equip,
                    embellished: embellished_categories.contains_key(&limit_category),
                    item_set: (set_id != 0).then(|| ItemSet {
                        id: set_id,
                        name: sets.get(&set_id).map(|set| set.get("Name_lang").to_owned()),
                    }),
                })
            })
            .collect()
    }

    /// An item's tracks in the season's order.
    fn ordered_tracks(&self, mut tracks: IndexMap<String, Rank>) -> IndexMap<String, Rank> {
        self.tracks
            .values()
            .filter_map(|track| {
                let mut rank = tracks.swap_remove(&track.key)?;
                rank.above_cap = track.is_above_cap(rank);

                Some((track.key.clone(), rank))
            })
            .collect()
    }

    /// Bonus lists an item drops with in every context, such as the "Venomcursed" label and its
    /// effect. Trees with several context-free nodes can roll among them (tertiary stats, chance
    /// sockets), so only trees made of a single such node count, plus Fabled trees, whose direct
    /// lists (rank, "Fabled" label) always apply.
    fn default_bonus_lists(&self, trees: &[Row]) -> Vec<i64> {
        let mut lists: Vec<i64> = trees
            .iter()
            .flat_map(|row| {
                let tree = row.int("ItemBonusTreeID");
                let nodes = self.tree_nodes.get(&tree).map_or(&[][..], Vec::as_slice);

                if nodes.len() == 1 || self.season.fabled_bonus_trees.contains(&tree) {
                    nodes
                        .iter()
                        .filter(|node| node.context == 0 && node.child_list != 0)
                        .map(|node| node.child_list)
                        .collect()
                } else {
                    Vec::new()
                }
            })
            .collect();

        lists.sort_unstable();
        lists.dedup();

        lists
    }

    /// Flat stats of ItemBonus type 44, each an amount under an `ItemNameDescription` label, by item
    /// ID along with the bonus lists that give them. Each Fabled subtree gives one pair, and their
    /// `InventoryTypeSlotMask`s pick it by slot, so an item's pair is fixed rather than rolled.
    fn bonus_stats(
        &self,
        item_ids: &IndexMap<i64, Option<i64>>,
        sparse: &Keyed,
        item_trees: &IndexMap<i64, Vec<Row>>,
    ) -> laravel::Result<HashMap<i64, BonusStats>> {
        let lists_by_item = self.context_free_lists(item_ids.keys().copied(), sparse, item_trees)?;
        let wanted: HashSet<i64> = lists_by_item.iter().flat_map(|(_, lists)| lists).copied().collect();
        let mut stat_lists: HashMap<i64, Vec<(i64, i64)>> = HashMap::new();

        for bonus in self.db2.rows("ItemBonus")? {
            let bonus = bonus?;
            let list = bonus.int("ParentItemBonusListID");

            if bonus.int("Type") == BONUS_FLAT_STAT && wanted.contains(&list) {
                stat_lists
                    .entry(list)
                    .or_default()
                    .push((bonus.int("Value_1"), bonus.int("Value_0")));
            }
        }

        if stat_lists.is_empty() {
            return Ok(HashMap::new());
        }

        let name_ids: HashSet<i64> = stat_lists.values().flatten().map(|(name, _)| *name).collect();
        let names = self
            .db2
            .keyed("ItemNameDescription", "ID", |row| name_ids.contains(&row.int("ID")))?;

        Ok(lists_by_item
            .into_iter()
            .filter_map(|(item_id, lists)| {
                let lists: Vec<i64> = lists.into_iter().filter(|list| stat_lists.contains_key(list)).collect();
                let stats = lists
                    .iter()
                    .flat_map(|list| &stat_lists[list])
                    .map(|(name, amount)| BonusStat {
                        name: names
                            .get(name)
                            .map_or_else(String::new, |row| row.get("Description_lang").to_owned()),
                        amount: *amount,
                    })
                    .collect();

                (!lists.is_empty()).then_some((item_id, BonusStats { lists, stats }))
            })
            .collect())
    }

    fn effects(
        &self,
        item_ids: &IndexMap<i64, Option<i64>>,
        default_bonus_lists: &HashMap<i64, Vec<i64>>,
    ) -> laravel::Result<HashMap<i64, Effects>> {
        let mut links: HashMap<i64, Vec<i64>> = HashMap::new();

        for row in self.db2.rows("ItemXItemEffect")? {
            let row = row?;

            if item_ids.contains_key(&row.int("ItemID")) {
                links
                    .entry(row.int("ItemEffectID"))
                    .or_default()
                    .push(row.int("ItemID"));
            }
        }

        let mut items_by_list: HashMap<i64, Vec<i64>> = HashMap::new();

        for (item_id, lists) in default_bonus_lists {
            for list in lists {
                items_by_list.entry(*list).or_default().push(*item_id);
            }
        }

        for bonus in self.db2.rows("ItemBonus")? {
            let bonus = bonus?;

            if bonus.int("Type") == BONUS_ITEM_EFFECT
                && let Some(items) = items_by_list.get(&bonus.int("ParentItemBonusListID"))
            {
                links.entry(bonus.int("Value_0")).or_default().extend(items);
            }
        }

        let effects = self
            .db2
            .keyed("ItemEffect", "ID", |row| links.contains_key(&row.int("ID")))?;
        let spell_ids = ids(effects.values(), "SpellID");
        // Effects whose spell has no description are hidden value holders (e.g. the damage a use
        // effect deals), not tooltip lines.
        let described = self.db2.keyed("Spell", "ID", |row| {
            spell_ids.contains(&row.int("ID")) && !row.get("Description_lang").is_empty()
        })?;
        let mut result: HashMap<i64, Effects> = HashMap::new();

        for effect in effects.values() {
            if !described.contains_key(&effect.int("SpellID")) {
                continue;
            }

            for item_id in &links[&effect.int("ID")] {
                let flags = result.entry(*item_id).or_default();
                flags.on_use = flags.on_use || effect.get("TriggerType") == ITEM_EFFECT_ON_USE;
                flags.on_equip = flags.on_equip || effect.get("TriggerType") == ITEM_EFFECT_ON_EQUIP;
            }
        }

        Ok(result)
    }

    /// Sockets and limit category (e.g. crafted gear made Embellished) set by context-free bonus
    /// lists, limited by each subtree's `InventoryTypeSlotMask`.
    fn guaranteed_bonuses(
        &self,
        item_ids: &IndexMap<i64, Option<i64>>,
        sparse: &Keyed,
        item_trees: &IndexMap<i64, Vec<Row>>,
    ) -> laravel::Result<HashMap<i64, GuaranteedBonuses>> {
        let lists_by_item = self.context_free_lists(item_ids.keys().copied(), sparse, item_trees)?;
        let wanted: HashSet<i64> = lists_by_item.iter().flat_map(|(_, lists)| lists).copied().collect();
        let mut sockets: HashMap<i64, i64> = HashMap::new();
        let mut limit_categories = HashMap::new();
        let mut random_rolls = HashSet::new();

        for bonus in self.db2.rows("ItemBonus")? {
            let bonus = bonus?;
            let list = bonus.int("ParentItemBonusListID");

            if !wanted.contains(&list) {
                continue;
            }

            match bonus.int("Type") {
                BONUS_SOCKET => *sockets.entry(list).or_default() += bonus.int("Value_0"),
                BONUS_LIMIT_CATEGORY => _ = limit_categories.insert(list, bonus.int("Value_0")),
                BONUS_RANDOM_ROLL_TOAST => _ = random_rolls.insert(list),
                _ => {}
            }
        }

        Ok(lists_by_item
            .into_iter()
            .map(|(item_id, lists)| {
                let mut bonuses = GuaranteedBonuses::default();

                for list in lists.iter().filter(|list| !random_rolls.contains(*list)) {
                    bonuses.sockets += sockets.get(list).copied().unwrap_or_default();
                    bonuses.limit_category = limit_categories.get(list).copied().or(bonuses.limit_category);
                }

                (item_id, bonuses)
            })
            .collect())
    }

    /// Bonus lists each item's trees give in every context, limited by each subtree's
    /// `InventoryTypeSlotMask`. Chance rolls such as tertiary stats are among them.
    fn context_free_lists(
        &self,
        item_ids: impl IntoIterator<Item = i64>,
        sparse: &Keyed,
        item_trees: &IndexMap<i64, Vec<Row>>,
    ) -> laravel::Result<Vec<(i64, IndexSet<i64>)>> {
        let mut masks = HashMap::new();

        for tree in self.db2.rows("ItemBonusTree")? {
            let tree = tree?;
            masks.insert(tree.int("ID"), tree.int("InventoryTypeSlotMask"));
        }

        Ok(item_ids
            .into_iter()
            .map(|item_id| {
                let inventory_type = sparse[&item_id].int("InventoryType");
                let mut lists = IndexSet::new();

                for row in item_trees.get(&item_id).into_iter().flatten() {
                    self.collect_context_free_lists(row.int("ItemBonusTreeID"), inventory_type, &masks, &mut lists, 0);
                }

                (item_id, lists)
            })
            .collect())
    }

    fn collect_context_free_lists(
        &self,
        tree: i64,
        inventory_type: i64,
        masks: &HashMap<i64, i64>,
        lists: &mut IndexSet<i64>,
        depth: u32,
    ) {
        let mask = masks.get(&tree).copied().unwrap_or_default();

        if depth > 16 || (mask != 0 && mask & (1 << inventory_type) == 0) {
            return;
        }

        for node in self.tree_nodes.get(&tree).into_iter().flatten() {
            if node.context != 0 {
                continue;
            }

            if node.child_list != 0 {
                lists.insert(node.child_list);
            }

            if node.child_tree != 0 {
                self.collect_context_free_lists(node.child_tree, inventory_type, masks, lists, depth + 1);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Effects {
    on_use: bool,
    on_equip: bool,
}

struct BonusStats {
    lists: Vec<i64>,
    stats: Vec<BonusStat>,
}

#[derive(Debug, Default)]
struct GuaranteedBonuses {
    sockets: i64,
    limit_category: Option<i64>,
}

/// The achievement whose icon stands for each instance: the one named after the instance, else one
/// with the icon most of its achievements share.
fn instance_achievements(
    instances: &IndexMap<i64, InstanceInfo>,
    achievements: &IndexMap<i64, Vec<Row>>,
) -> IndexMap<i64, (String, Option<i64>)> {
    let normalize = |name: &str| name.strip_prefix("The ").unwrap_or(name).to_lowercase();

    instances
        .iter()
        .map(|(id, instance)| {
            let candidates = achievements
                .get(&instance.map_id)
                .map(Vec::as_slice)
                .unwrap_or_default();
            let named = candidates
                .iter()
                .find(|row| normalize(row.get("Title_lang")) == normalize(&instance.name));
            let mut counts: IndexMap<&str, usize> = IndexMap::new();

            for row in candidates {
                *counts.entry(row.get("IconFileID")).or_default() += 1;
            }

            // stable, so the icon seen first wins a tie
            counts.sort_by(|_, a, _, b| b.cmp(a));
            let achievement = named.or_else(|| {
                let icon = counts.keys().next()?;

                candidates.iter().find(|row| row.get("IconFileID") == *icon)
            });

            (*id, (instance.name.clone(), achievement.map(|row| row.int("ID"))))
        })
        .collect()
}

/// Where a set piece drops: wherever a token of its slot for its class does.
fn token_drops(piece: &Row, tier_tokens: &[TierToken]) -> Vec<Drop> {
    let class_mask = piece.int("AllowableClass");
    let slot = Slot::from_inventory_type(piece.int("InventoryType"));

    tier_tokens
        .iter()
        .filter(|token| class_mask > 0 && token.class_mask & class_mask == class_mask && Some(token.slot) == slot)
        .map(|token| token.drop.clone())
        .collect()
}

/// The season's main raid by the rule `GearCatalog::raid_order()` leads with: the one whose bosses
/// drop tier tokens, else the one with the most bosses. Asked only when the season has raid loot.
fn primary_raid(
    journal: &[Source],
    tier_tokens: &[TierToken],
    encounter_order: &IndexMap<i64, Vec<i64>>,
) -> (i64, String) {
    let token_raids: HashSet<i64> = tier_tokens.iter().filter_map(|token| token.drop.instance_id).collect();
    let mut raids: IndexMap<i64, String> = IndexMap::new();

    for source in journal.iter().filter(|source| source.kind == "raid") {
        if let (Some(id), Some(name)) = (source.instance_id, &source.instance) {
            raids.insert(id, name.clone());
        }
    }

    raids.sort_by_cached_key(|id, _| {
        (
            !token_raids.contains(id),
            -i64::try_from(encounter_order.get(id).map_or(0, Vec::len)).unwrap_or_default(),
            *id,
        )
    });

    raids.into_iter().next().expect("raid lieutenants imply a raid")
}

fn is_gear(item: Option<&Row>, sparse: Option<&Row>) -> bool {
    let (Some(item), Some(sparse)) = (item, sparse) else {
        return false;
    };

    if Slot::from_inventory_type(sparse.int("InventoryType")).is_none() {
        return false;
    }

    let class = item.int("ClassID");
    let is_equipment =
        class == ITEM_CLASS_WEAPON || (class == ITEM_CLASS_ARMOR && item.int("SubclassID") != ARMOR_SUBCLASS_COSMETIC);
    // Some journal weapons are transmog-only and carry no stats; trinkets can be effect-only.
    let has_stats = sparse.int("InventoryType") == INVENTORY_TYPE_TRINKET
        || (0..10).any(|index| sparse.int(&format!("StatPercentEditor_{index}")) != 0);

    is_equipment && has_stats
}

/// One source per item, type and drop, ordered by them; a later duplicate wins.
fn sort_sources(sources: Vec<Source>) -> Vec<Source> {
    type Key = (i64, &'static str, Option<i64>, Option<i64>);
    let mut unique: IndexMap<Key, Source> = IndexMap::new();

    for source in sources {
        unique.insert(
            (source.item_id, source.kind, source.instance_id, source.encounter_id),
            source,
        );
    }

    let mut sources: Vec<Source> = unique.into_values().collect();
    sources.sort_by_key(|source| {
        (
            source.item_id,
            source.kind,
            source.instance_id.unwrap_or_default(),
            source.encounter_id.unwrap_or_default(),
        )
    });

    sources
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gear::GameVersion;

    struct Exports(std::path::PathBuf);

    impl Exports {
        fn new() -> Self {
            let unique = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let directory = std::env::temp_dir().join(format!("gear-{unique}-{:?}", std::thread::current().id()));
            std::fs::create_dir_all(&directory).unwrap();

            Self(directory)
        }

        fn csv(&self, table: &str, rows: &[&[&str]]) {
            let mut writer = csv::Writer::from_path(Db2Directory::table_path(&self.0, table)).unwrap();

            for row in rows {
                writer.write_record(*row).unwrap();
            }

            writer.flush().unwrap();
        }
    }

    impl std::ops::Drop for Exports {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn ranks_past_the_tracks_top_are_above_the_cap_unless_ascendant() {
        let rank = |bonus_list, item_level| Rank {
            bonus_list,
            item_level,
            above_cap: false,
        };
        let track = Track {
            key: "myth".into(),
            name: "Myth".into(),
            top: rank(12854, 334),
            above_cap: rank(13848, 344),
            ascendant: Some(rank(12856, 341)),
        };

        assert!(track.is_above_cap(rank(13848, 344)));
        assert!(!track.is_above_cap(rank(12856, 341)));
        assert!(!track.is_above_cap(rank(12854, 334)));
        assert!(!track.is_above_cap(rank(13751, 331)));
    }

    fn node(child_list: i64, child_tree: i64) -> TreeNode {
        TreeNode {
            context: 0,
            child_list,
            child_group: 0,
            child_tree,
            points_mod_set: 0,
        }
    }

    /// Fabled tree 6191 as of 12.2.0.71269, cut down to its label and two of its stat subtrees:
    /// 6367 for cloaks (Protocloak of Thulian Order) and 6368 for heads (Gaze of the Cosmic Watch).
    #[test]
    fn gives_each_fabled_item_the_stats_of_its_slots_subtree() {
        let exports = Exports::new();
        exports.csv(
            "ItemSparse",
            &[&["ID", "InventoryType"], &["288778", "1"], &["288780", "16"]],
        );
        exports.csv(
            "ItemXBonusTree",
            &[
                &["ID", "ItemBonusTreeID", "ItemID"],
                &["1", "6191", "288778"],
                &["2", "6191", "288780"],
            ],
        );
        exports.csv(
            "ItemBonusTree",
            &[
                &["ID", "InventoryTypeSlotMask"],
                &["6191", "0"],
                &["6367", "65536"],
                &["6368", "162"],
            ],
        );
        exports.csv(
            "ItemBonus",
            &[
                &["ID", "Value_0", "Value_1", "ParentItemBonusListID", "Type"],
                &["1", "54", "14536", "13958", "44"],
                &["2", "56", "14539", "13960", "44"],
                &["3", "61", "14543", "13964", "44"],
                &["4", "54", "14538", "13959", "44"],
            ],
        );
        exports.csv(
            "ItemNameDescription",
            &[
                &["ID", "Description_lang"],
                &["14536", "Chronosurge"],
                &["14538", "Spirit"],
                &["14539", "Vigilance"],
                &["14543", "Critical Overpower"],
            ],
        );
        let db2 = Db2Directory::new(&exports.0);
        let mut resolver = SeasonResolver::new(&db2, GameVersion::Ptr.season(), GameVersion::Ptr.expansion());
        resolver.tree_nodes = IndexMap::from([
            (6191, vec![node(14052, 0), node(0, 6367), node(0, 6368)]),
            (6367, vec![node(13958, 0), node(13960, 0)]),
            (6368, vec![node(13964, 0), node(13959, 0)]),
        ]);
        let sparse = db2.keyed("ItemSparse", "ID", |_| true).unwrap();
        let item_trees = db2.grouped("ItemXBonusTree", "ItemID", |_| true).unwrap();
        let item_ids = IndexMap::from([(288778, Some(389)), (288780, Some(389))]);

        let stats = resolver.bonus_stats(&item_ids, &sparse, &item_trees).unwrap();
        let shown = |item_id: i64| {
            let BonusStats { lists, stats } = &stats[&item_id];
            let stats: Vec<(&str, i64)> = stats.iter().map(|stat| (stat.name.as_str(), stat.amount)).collect();

            (lists.clone(), stats)
        };

        assert_eq!(
            shown(288778),
            (vec![13964, 13959], vec![("Critical Overpower", 61), ("Spirit", 54)])
        );
        assert_eq!(
            shown(288780),
            (vec![13958, 13960], vec![("Chronosurge", 54), ("Vigilance", 56)])
        );
    }
}
