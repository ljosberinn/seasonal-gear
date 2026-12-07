use super::Slot;
use super::classes::{Class, Spec};
use super::sort::{Column, Sort};

pub const SECONDARY_STATS: [&str; 4] = ["crit", "haste", "mastery", "vers"];

/// Source types the site shows. `gear:import` still collects catalyst items, but they're left out
/// until the catalyst is usable this season.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SourceType {
    Raid,
    Tier,
    Dungeon,
    Delve,
    World,
    Crafted,
    Fabled,
}

impl SourceType {
    pub const ALL: [Self; 7] = [
        Self::Raid,
        Self::Tier,
        Self::Dungeon,
        Self::Delve,
        Self::World,
        Self::Crafted,
        Self::Fabled,
    ];

    /// Picked when the request names no sources.
    pub const DEFAULTS: [Self; 3] = [Self::Raid, Self::Tier, Self::Dungeon];

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|source| source.key() == key)
    }

    pub const fn key(self) -> &'static str {
        match self {
            Self::Raid => "raid",
            Self::Tier => "tier",
            Self::Dungeon => "dungeon",
            Self::Delve => "delve",
            Self::World => "world",
            Self::Crafted => "crafted",
            Self::Fabled => "fabled",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Raid => "Raid",
            Self::Tier => "Tier Set",
            Self::Dungeon => "Dungeon",
            Self::Delve => "Delves",
            Self::World => "World",
            Self::Crafted => "Crafted",
            Self::Fabled => "Fabled",
        }
    }

    /// Raid bosses drop both, tier pieces through their tokens, so picking a boss narrows both.
    pub const fn drops_from_bosses(self) -> bool {
        matches!(self, Self::Raid | Self::Tier)
    }

    pub fn are_defaults(sources: &[Self]) -> bool {
        sources.len() == Self::DEFAULTS.len() && Self::DEFAULTS.iter().all(|source| sources.contains(source))
    }

    /// Whether `sources` covers every type in `shown`, the ones the catalog has items for.
    pub fn are_all(sources: &[Self], shown: &[Self]) -> bool {
        shown.iter().all(|source| sources.contains(source))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemSetFilter {
    Any,
    Id(u32),
}

#[derive(Clone, Debug, Default)]
pub struct GearFilter {
    pub slot: Option<Slot>,
    /// Secondary stats the item must all have.
    pub stats: Vec<&'static str>,
    /// Empty means all.
    pub sources: Vec<SourceType>,
    pub class: Option<&'static Class>,
    /// Specs of `class` to match; empty means any.
    pub specs: Vec<&'static Spec>,
    /// The upgrade track whose ranks the item links show; `None` means each item's best.
    pub track: Option<String>,
    pub item_set: Option<ItemSetFilter>,
    /// The journal encounter, or the lieutenants' pseudo-encounter, that raid loot and tier pieces
    /// must drop from. Other source types are unaffected.
    pub encounter: Option<i64>,
    /// Only items with a rank past their track's 6/6.
    pub above_cap: bool,
    /// Orders the matches rather than narrowing them, so counts and resets leave it out.
    pub sort: Option<Sort<GearColumn>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GearColumn {
    Item,
    Slot,
    Type,
}

impl Column for GearColumn {
    const ALL: &'static [Self] = &[Self::Item, Self::Slot, Self::Type];

    fn key(self) -> &'static str {
        match self {
            Self::Item => "item",
            Self::Slot => "slot",
            Self::Type => "type",
        }
    }
}
