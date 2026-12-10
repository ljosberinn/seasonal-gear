//! What the client knows about where an item comes from: the honor rank or reputation it requires
//! and the profession that crafts it. Loot tables live on the server, so drops stay unknown.

use std::collections::HashMap;

use serde::Serialize;

use crate::import::db2::{Db2Directory, Row};

/// Rank IDs start with four dishonorable ranks below Private / Scout.
const DISHONORABLE_RANKS: i64 = 4;
/// Battleground factions sit under Alliance Forces and Horde Forces.
const PVP_PARENT_FACTIONS: [i64; 2] = [891, 892];
const EFFECT_CREATE_ITEM: i64 = 24;
const SKILL_CATEGORY_PROFESSION: i64 = 11;

#[derive(Clone, Debug, Serialize)]
pub struct Reputation {
    pub faction: String,
    /// `MinReputation`, 3 for Neutral up to 7 for Exalted.
    pub standing: i64,
    /// A battleground faction.
    pub pvp: bool,
}

pub struct Sources {
    /// Faction ID => name and whether it's a battleground faction.
    factions: HashMap<i64, (String, bool)>,
    /// Item ID => the profession whose recipe creates it.
    professions: HashMap<i64, String>,
}

impl Sources {
    pub fn new(db2: &Db2Directory) -> laravel::Result<Self> {
        let mut factions = HashMap::new();

        for row in db2.rows("Faction")? {
            let row = row?;
            let is_pvp = PVP_PARENT_FACTIONS.contains(&row.int("ParentFactionID"));
            factions.insert(row.int("ID"), (row.get("Name_lang").to_owned(), is_pvp));
        }

        let skill_lines = db2.keyed("SkillLine", "ID", |row| {
            row.int("CategoryID") == SKILL_CATEGORY_PROFESSION
        })?;
        let mut recipes: HashMap<i64, &str> = HashMap::new();

        for row in db2.rows("SkillLineAbility")? {
            let row = row?;

            if let Some(skill_line) = skill_lines.get(&row.int("SkillLine")) {
                recipes.insert(row.int("Spell"), skill_line.get("DisplayName_lang"));
            }
        }

        let mut professions = HashMap::new();

        // Create item spells outside a profession are quest turn-ins and the like, e.g. reforging
        // Benediction.
        for row in db2.rows("SpellEffect")? {
            let row = row?;

            if row.int("Effect") == EFFECT_CREATE_ITEM
                && let Some(profession) = recipes.get(&row.int("SpellID"))
            {
                professions.insert(row.int("EffectItemType"), (*profession).to_owned());
            }
        }

        Ok(Self { factions, professions })
    }

    /// The in-game honor rank an `ItemSparse` row requires, 1 for Private / Scout.
    pub fn honor_rank(row: &Row) -> Option<i64> {
        let rank = row.int("RequiredPVPRank") - DISHONORABLE_RANKS;

        (rank > 0).then_some(rank)
    }

    pub fn reputation(&self, row: &Row) -> Option<Reputation> {
        let (faction, pvp) = self.factions.get(&row.int("MinFactionID"))?;

        Some(Reputation {
            faction: faction.clone(),
            standing: row.int("MinReputation"),
            pvp: *pvp,
        })
    }

    pub fn profession(&self, item_id: i64) -> Option<String> {
        self.professions.get(&item_id).cloned()
    }
}
