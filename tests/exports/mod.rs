//! Writes the DB2 exports `forever:import` reads into a temporary directory, removed on drop.

use std::path::{Path, PathBuf};

use app::import::db2::Db2Directory;

/// An item: ID, name, class, subclass, quality, item level, required level, inventory type,
/// allowable class, and (stat type, allocation) pairs.
pub type Item<'a> = (i64, &'a str, i64, i64, i64, i64, i64, i64, i64, &'a [(i64, i64)]);

/// An item effect: item ID, trigger type, spell ID and cooldown in milliseconds.
pub type ItemEffect = (i64, i64, i64, i64);

/// What the import reads an item's source from.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sources<'a> {
    /// Item ID, `RequiredPVPRank`, `MinFactionID` and `MinReputation`.
    pub requirements: &'a [(i64, i64, i64, i64)],
    /// ID, name and parent faction ID.
    pub factions: &'a [(i64, &'a str, i64)],
    /// ID, display name and category ID.
    pub skill_lines: &'a [(i64, &'a str, i64)],
    /// Spell ID and skill line ID.
    pub recipes: &'a [(i64, i64)],
}

#[derive(Clone, Debug, Default)]
pub struct Spell {
    pub id: i64,
    pub description: Option<&'static str>,
    pub effects: Vec<SpellEffect>,
    /// Milliseconds.
    pub duration: Option<i64>,
    pub proc_chance: Option<i64>,
    pub proc_cooldown: Option<i64>,
    pub proc_flags: Option<i64>,
}

/// Applies an aura (`effect` 6) with no `aura` unless given.
#[derive(Clone, Copy, Debug)]
pub struct SpellEffect {
    pub points: f64,
    pub variance: f64,
    /// Milliseconds.
    pub period: i64,
    pub effect: i64,
    pub aura: i64,
    pub trigger_spell: i64,
    pub targets: (i64, i64),
    /// The item a create item effect (24) makes.
    pub item_type: i64,
}

pub fn points(points: f64) -> SpellEffect {
    SpellEffect {
        points,
        variance: 0.0,
        period: 0,
        effect: 6,
        aura: 0,
        trigger_spell: 0,
        targets: (1, 0),
        item_type: 0,
    }
}

pub fn aura(points: f64, aura: i64) -> SpellEffect {
    SpellEffect {
        aura,
        ..self::points(points)
    }
}

pub struct Exports {
    pub directory: PathBuf,
}

impl Exports {
    pub fn new() -> Self {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!("forever-{unique}-{:?}", std::thread::current().id()));
        std::fs::create_dir_all(&directory).unwrap();

        Self { directory }
    }

    pub fn db2(&self) -> Db2Directory {
        Db2Directory::new(&self.directory)
    }

    pub fn write(&self, items: &[Item<'_>], effects: &[ItemEffect], spells: &[Spell]) {
        self.write_with_sources(items, effects, spells, Sources::default());
    }

    pub fn write_with_sources(
        &self,
        items: &[Item<'_>],
        effects: &[ItemEffect],
        spells: &[Spell],
        sources: Sources<'_>,
    ) {
        let mut sparse_header: Vec<String> = [
            "ID",
            "Display_lang",
            "OverallQualityID",
            "ItemLevel",
            "RequiredLevel",
            "InventoryType",
            "AllowableClass",
            "RequiredPVPRank",
            "MinFactionID",
            "MinReputation",
        ]
        .map(String::from)
        .to_vec();

        for index in 0..10 {
            sparse_header.push(format!("StatModifier_bonusStat_{index}"));
            sparse_header.push(format!("StatPercentEditor_{index}"));
        }

        let mut item_rows = vec![strings(["ID", "ClassID", "SubclassID"])];
        let mut sparse_rows = vec![sparse_header];

        for (id, name, class, subclass, quality, item_level, required_level, inventory_type, allowable_class, stats) in
            items
        {
            item_rows.push(strings([id, class, subclass]));
            let (_, rank, faction, standing) = sources
                .requirements
                .iter()
                .copied()
                .find(|(item, ..)| item == id)
                .unwrap_or_default();
            let mut row = vec![
                id.to_string(),
                (*name).to_owned(),
                quality.to_string(),
                item_level.to_string(),
                required_level.to_string(),
                inventory_type.to_string(),
                allowable_class.to_string(),
                rank.to_string(),
                faction.to_string(),
                standing.to_string(),
            ];

            for index in 0..10 {
                let (stat, allocation) = stats.get(index).copied().unwrap_or((-1, 0));
                row.push(stat.to_string());
                row.push(allocation.to_string());
            }

            sparse_rows.push(row);
        }

        let mut budget_header = vec!["ID".to_owned()];

        for tier in ["Epic", "Superior", "Good"] {
            for group in 0..5 {
                budget_header.push(format!("{tier}_{group}"));
            }
        }

        self.csv("Item", &item_rows);
        self.csv("ItemSparse", &sparse_rows);
        self.csv(
            "RandPropPoints",
            &[
                budget_header,
                strings([45, 34, 25, 19, 14, 11, 26, 19, 14, 11, 8, 19, 14, 10, 8, 6]),
                strings([47, 35, 26, 20, 15, 11, 27, 20, 15, 11, 8, 20, 15, 11, 8, 6]),
                strings([75, 52, 40, 30, 22, 16, 40, 31, 23, 17, 13, 30, 23, 17, 13, 10]),
                strings([88, 58, 45, 33, 25, 19, 45, 35, 25, 19, 14, 34, 26, 19, 14, 11]),
            ],
        );
        self.write_effects(effects);
        self.write_spells(spells);
        self.write_sources(sources);

        std::fs::write(
            Db2Directory::game_table_path(&self.directory, "combat_ratings_by_level"),
            [
                "Level\tDefense Skill\tDodge\tParry\tBlock\tHit - Melee\tCrit - Melee\tHaste - Melee\tExpertise",
                "59\t1\t12\t15\t5\t10\t14\t10\t10",
                "60\t1\t12\t15\t5\t10\t14\t10\t10",
            ]
            .join("\n"),
        )
        .unwrap();
    }

    fn write_effects(&self, effects: &[ItemEffect]) {
        let mut effect_rows = vec![strings([
            "ID",
            "LegacySlotIndex",
            "TriggerType",
            "CoolDownMSec",
            "CategoryCoolDownMSec",
            "SpellID",
        ])];
        let mut link_rows = vec![strings(["ID", "ItemEffectID", "ItemID"])];

        for (index, (item_id, trigger_type, spell_id, cooldown)) in (0_i64..).zip(effects) {
            effect_rows.push(strings([index + 1, index, *trigger_type, *cooldown, -1, *spell_id]));
            link_rows.push(strings([index + 1, index + 1, *item_id]));
        }

        self.csv("ItemEffect", &effect_rows);
        self.csv("ItemXItemEffect", &link_rows);
    }

    fn write_sources(&self, sources: Sources<'_>) {
        let mut faction_rows = vec![strings(["ID", "Name_lang", "ParentFactionID"])];
        let mut skill_line_rows = vec![strings(["ID", "DisplayName_lang", "CategoryID"])];
        let mut recipe_rows = vec![strings(["ID", "SkillLine", "Spell"])];

        for (id, name, parent) in sources.factions {
            faction_rows.push(vec![id.to_string(), (*name).to_owned(), parent.to_string()]);
        }

        for (id, name, category) in sources.skill_lines {
            skill_line_rows.push(vec![id.to_string(), (*name).to_owned(), category.to_string()]);
        }

        for (index, (spell, skill_line)) in (1_i64..).zip(sources.recipes) {
            recipe_rows.push(strings([index, *skill_line, *spell]));
        }

        self.csv("Faction", &faction_rows);
        self.csv("SkillLine", &skill_line_rows);
        self.csv("SkillLineAbility", &recipe_rows);
    }

    fn write_spells(&self, spells: &[Spell]) {
        let mut spell_rows = vec![strings(["ID", "Description_lang"])];
        let mut effect_rows = vec![strings([
            "ID",
            "DifficultyID",
            "EffectIndex",
            "Effect",
            "EffectAura",
            "EffectTriggerSpell",
            "EffectItemType",
            "EffectAuraPeriod",
            "EffectChainAmplitude",
            "EffectChainTargets",
            "EffectPointsPerResource",
            "EffectAmplitude",
            "Variance",
            "EffectBasePointsF",
            "EffectRadiusIndex_0",
            "EffectRadiusIndex_1",
            "ImplicitTarget_0",
            "ImplicitTarget_1",
            "SpellID",
        ])];
        let mut misc_rows = vec![strings([
            "ID",
            "DifficultyID",
            "DurationIndex",
            "RangeIndex",
            "SpellID",
        ])];
        let mut aura_rows = vec![strings([
            "ID",
            "DifficultyID",
            "CumulativeAura",
            "ProcCategoryRecovery",
            "ProcChance",
            "ProcCharges",
            "ProcTypeMask_0",
            "SpellID",
        ])];
        let mut duration_rows = vec![strings(["ID", "Duration"])];

        for spell in spells {
            spell_rows.push(vec![
                spell.id.to_string(),
                spell.description.unwrap_or_default().to_owned(),
            ]);

            for (index, effect) in spell.effects.iter().enumerate() {
                effect_rows.push(vec![
                    effect_rows.len().to_string(),
                    "0".to_owned(),
                    index.to_string(),
                    effect.effect.to_string(),
                    effect.aura.to_string(),
                    effect.trigger_spell.to_string(),
                    effect.item_type.to_string(),
                    effect.period.to_string(),
                    "1".to_owned(),
                    "0".to_owned(),
                    "0".to_owned(),
                    "0".to_owned(),
                    effect.variance.to_string(),
                    effect.points.to_string(),
                    "0".to_owned(),
                    "0".to_owned(),
                    effect.targets.0.to_string(),
                    effect.targets.1.to_string(),
                    spell.id.to_string(),
                ]);
            }

            if let Some(duration) = spell.duration {
                duration_rows.push(strings([i64::try_from(duration_rows.len()).unwrap(), duration]));
            }

            let duration_index = if spell.duration.is_some() {
                duration_rows.len() - 1
            } else {
                0
            };
            misc_rows.push(strings([
                misc_rows.len(),
                0,
                duration_index,
                0,
                usize::try_from(spell.id).unwrap(),
            ]));

            if spell.proc_chance.is_some() || spell.proc_cooldown.is_some() || spell.proc_flags.is_some() {
                aura_rows.push(strings([
                    i64::try_from(aura_rows.len()).unwrap(),
                    0,
                    0,
                    spell.proc_cooldown.unwrap_or_default(),
                    spell.proc_chance.unwrap_or_default(),
                    0,
                    spell.proc_flags.unwrap_or_default(),
                    spell.id,
                ]));
            }
        }

        self.csv("Spell", &spell_rows);
        self.csv("SpellEffect", &effect_rows);
        self.csv("SpellMisc", &misc_rows);
        self.csv("SpellAuraOptions", &aura_rows);
        self.csv("SpellDuration", &duration_rows);
        self.csv("SpellRadius", &[strings(["ID", "Radius"])]);
        self.csv("SpellRange", &[strings(["ID", "RangeMax_0"])]);
        self.csv(
            "SpellTargetRestrictions",
            &[strings(["ID", "DifficultyID", "MaxTargets", "SpellID"])],
        );
        self.csv("SpellDescriptionVariables", &[strings(["ID", "Variables"])]);
        self.csv(
            "SpellXDescriptionVariables",
            &[strings(["ID", "SpellID", "SpellDescriptionVariablesID"])],
        );
    }

    pub fn csv(&self, table: &str, rows: &[Vec<String>]) {
        let mut writer = csv::Writer::from_path(Db2Directory::table_path(&self.directory, table)).unwrap();

        for row in rows {
            writer.write_record(row).unwrap();
        }

        writer.flush().unwrap();
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.directory.join(name)
    }
}

impl Default for Exports {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Exports {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

fn strings<T: ToString>(values: impl IntoIterator<Item = T>) -> Vec<String> {
    values.into_iter().map(|value| value.to_string()).collect()
}

#[allow(dead_code)]
pub fn read(path: &Path) -> serde_json::Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}
