use super::{ForeverClass, ForeverStat};
use crate::gear::{Column, Slot, Sort};

/// Combat ratings convert to percentages at this level, and the required level filter stops here.
pub const MAX_LEVEL: u32 = 60;

#[derive(Debug, Default)]
pub struct ForeverFilter {
    pub class: Option<&'static ForeverClass>,
    pub slot: Option<Slot>,
    pub min_level: Option<u32>,
    pub max_level: Option<u32>,
    pub min_item_level: Option<u32>,
    pub max_item_level: Option<u32>,
    /// Stats the item must all have.
    pub stats: Vec<&'static ForeverStat>,
    pub effect: Option<Threshold>,
    pub bonus: Option<Threshold>,
    /// A source choice such as `rank-12`, which [`super::ForeverCatalog::has_source_option`] knows.
    pub source: Option<String>,
    /// Orders the matches within each slot rather than narrowing them, so counts and resets leave
    /// it out.
    pub sort: Option<Sort<ForeverColumn>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForeverColumn {
    Item,
    Type,
    ItemLevel,
    RequiredLevel,
}

impl Column for ForeverColumn {
    const ALL: &'static [Self] = &[Self::Item, Self::Type, Self::ItemLevel, Self::RequiredLevel];

    fn key(self) -> &'static str {
        match self {
            Self::Item => "item",
            Self::Type => "type",
            Self::ItemLevel => "item_level",
            Self::RequiredLevel => "required_level",
        }
    }
}

/// A picked effect or bonus option: a key such as `equip-swim-speed`, optionally narrowed to the
/// items with at least a value, as in `equip-swim-speed:8`.
#[derive(Debug, Clone, PartialEq)]
pub struct Threshold {
    pub option: String,
    pub key: String,
    pub min: Option<f64>,
}

impl Threshold {
    pub fn parse(option: &str) -> Self {
        let (key, min) = match option.split_once(':') {
            Some((key, min)) => (key, min.parse().ok()),
            None => (option, None),
        };

        Self {
            option: option.to_owned(),
            key: key.to_owned(),
            min,
        }
    }
}

impl ForeverFilter {
    pub fn is_empty(&self) -> bool {
        self.class.is_none()
            && self.slot.is_none()
            && self.stats.is_empty()
            && self.effect.is_none()
            && self.bonus.is_none()
            && self.source.is_none()
            && self.min_level.is_none()
            && self.max_level.is_none()
            && self.min_item_level.is_none()
            && self.max_item_level.is_none()
    }
}
