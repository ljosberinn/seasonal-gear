use std::collections::HashMap;

use super::decimal;

/// Stats on WoW Forever items, keyed as the dataset keys them, in filter order. Port of
/// `app/Gear/ForeverStat.php`.
#[derive(Debug, PartialEq, Eq)]
pub struct ForeverStat {
    /// `ItemSparse.StatModifier_bonusStat` value (ItemModType).
    pub id: i64,
    pub key: &'static str,
    pub label: &'static str,
    /// Shorter name for the filter chips, where the group already gives the context.
    pub chip_label: &'static str,
    pub group: &'static str,
}

/// Group key => label, in filter order.
pub const GROUPS: [(&str, &str); 8] = [
    ("attributes", "Attributes"),
    ("defense", "Defense"),
    ("physical", "Physical"),
    ("spell", "Spell"),
    ("resistances", "Resistances"),
    ("weapon-skills", "Weapon Skills"),
    ("slaying", "Slaying"),
    ("professions", "Professions"),
];

/// Groups shown without expanding "More Stats".
pub const PRIMARY_GROUPS: [&str; 4] = ["attributes", "defense", "physical", "spell"];

const fn stat(id: i64, key: &'static str, label: &'static str, group: &'static str) -> ForeverStat {
    ForeverStat {
        id,
        key,
        label,
        chip_label: label,
        group,
    }
}

const fn chip(
    id: i64,
    key: &'static str,
    label: &'static str,
    chip_label: &'static str,
    group: &'static str,
) -> ForeverStat {
    ForeverStat {
        id,
        key,
        label,
        chip_label,
        group,
    }
}

pub static STATS: [ForeverStat; 63] = [
    stat(3, "agi", "Agility", "attributes"),
    stat(4, "str", "Strength", "attributes"),
    stat(5, "int", "Intellect", "attributes"),
    stat(6, "spi", "Spirit", "attributes"),
    stat(7, "sta", "Stamina", "attributes"),
    stat(12, "defense", "Defense", "defense"),
    stat(13, "dodge", "Dodge", "defense"),
    stat(14, "parry", "Parry", "defense"),
    stat(15, "block", "Block", "defense"),
    stat(48, "block-value", "Block Value", "defense"),
    stat(50, "armor", "Armor", "defense"),
    stat(31, "hit", "Hit", "physical"),
    stat(32, "crit", "Critical Strike", "physical"),
    stat(36, "haste", "Haste", "physical"),
    stat(37, "expertise", "Expertise", "physical"),
    stat(38, "ap", "Attack Power", "physical"),
    stat(39, "rap", "Ranged Attack Power", "physical"),
    stat(83, "weapon-damage", "Weapon Damage", "physical"),
    stat(45, "spell-power", "Spell Power", "spell"),
    stat(41, "healing", "Healing", "spell"),
    stat(42, "spell-damage", "Spell Damage", "spell"),
    chip(84, "holy-damage", "Holy Damage", "Holy", "spell"),
    chip(85, "fire-damage", "Fire Damage", "Fire", "spell"),
    chip(86, "nature-damage", "Nature Damage", "Nature", "spell"),
    chip(87, "frost-damage", "Frost Damage", "Frost", "spell"),
    chip(88, "shadow-damage", "Shadow Damage", "Shadow", "spell"),
    chip(89, "arcane-damage", "Arcane Damage", "Arcane", "spell"),
    stat(47, "spell-penetration", "Spell Penetration", "spell"),
    chip(43, "mp5", "Mana per 5 sec.", "MP5", "spell"),
    chip(46, "hp5", "Health per 5 sec.", "HP5", "spell"),
    chip(51, "fire-resistance", "Fire Resistance", "Fire", "resistances"),
    chip(52, "frost-resistance", "Frost Resistance", "Frost", "resistances"),
    chip(54, "shadow-resistance", "Shadow Resistance", "Shadow", "resistances"),
    chip(55, "nature-resistance", "Nature Resistance", "Nature", "resistances"),
    chip(56, "arcane-resistance", "Arcane Resistance", "Arcane", "resistances"),
    chip(124, "all-resistances", "All Resistances", "All", "resistances"),
    stat(90, "two-handed-axes", "Two-Handed Axes", "weapon-skills"),
    stat(91, "two-handed-maces", "Two-Handed Maces", "weapon-skills"),
    stat(92, "two-handed-swords", "Two-Handed Swords", "weapon-skills"),
    stat(93, "axes", "Axes", "weapon-skills"),
    stat(94, "bows", "Bows", "weapon-skills"),
    stat(96, "daggers", "Daggers", "weapon-skills"),
    stat(98, "fist-weapons", "Fist Weapons", "weapon-skills"),
    stat(101, "polearms", "Polearms", "weapon-skills"),
    stat(103, "swords", "Swords", "weapon-skills"),
    chip(
        125,
        "attack-power-versus-humanoids",
        "Attack Power vs. Humanoids",
        "AP: Humanoids",
        "slaying",
    ),
    chip(
        126,
        "attack-power-versus-elementals",
        "Attack Power vs. Elementals",
        "AP: Elementals",
        "slaying",
    ),
    chip(
        127,
        "attack-power-versus-demons",
        "Attack Power vs. Demons",
        "AP: Demons",
        "slaying",
    ),
    chip(
        128,
        "attack-power-versus-undead",
        "Attack Power vs. Undead",
        "AP: Undead",
        "slaying",
    ),
    chip(
        129,
        "attack-power-versus-dragonkin",
        "Attack Power vs. Dragonkin",
        "AP: Dragonkin",
        "slaying",
    ),
    chip(
        131,
        "attack-power-versus-beasts",
        "Attack Power vs. Beasts",
        "AP: Beasts",
        "slaying",
    ),
    chip(
        132,
        "attack-power-versus-mechanicals",
        "Attack Power vs. Mechanicals",
        "AP: Mechanicals",
        "slaying",
    ),
    chip(
        133,
        "spell-damage-versus-humanoids",
        "Spell Damage vs. Humanoids",
        "Spell: Humanoids",
        "slaying",
    ),
    chip(
        134,
        "spell-damage-versus-elementals",
        "Spell Damage vs. Elementals",
        "Spell: Elementals",
        "slaying",
    ),
    chip(
        135,
        "spell-damage-versus-demons",
        "Spell Damage vs. Demons",
        "Spell: Demons",
        "slaying",
    ),
    chip(
        136,
        "spell-damage-versus-undead",
        "Spell Damage vs. Undead",
        "Spell: Undead",
        "slaying",
    ),
    chip(
        137,
        "spell-damage-versus-dragonkin",
        "Spell Damage vs. Dragonkin",
        "Spell: Dragonkin",
        "slaying",
    ),
    chip(
        139,
        "spell-damage-versus-beasts",
        "Spell Damage vs. Beasts",
        "Spell: Beasts",
        "slaying",
    ),
    stat(112, "herbalism", "Herbalism", "professions"),
    stat(113, "mining", "Mining", "professions"),
    stat(114, "skinning", "Skinning", "professions"),
    stat(115, "cooking", "Cooking", "professions"),
    stat(117, "fishing", "Fishing", "professions"),
];

impl ForeverStat {
    pub fn find(key: &str) -> Option<&'static Self> {
        Self::all().find(|stat| stat.key == key)
    }

    pub fn all() -> impl Iterator<Item = &'static Self> {
        STATS.iter()
    }

    /// Column of the combat ratings game table that converts this stat to a percentage, if it's a
    /// rating.
    pub fn rating_column(&self) -> Option<&'static str> {
        Some(match self.key {
            "dodge" => "Dodge",
            "parry" => "Parry",
            "block" => "Block",
            "hit" => "Hit - Melee",
            "crit" => "Crit - Melee",
            "haste" => "Haste - Melee",
            "expertise" => "Expertise",
            _ => return None,
        })
    }

    /// e.g. "+0.5% Hit": ratings read as a percentage at the level cap.
    pub fn format(&self, value: i32, ratings_per_percent: &HashMap<String, f64>) -> String {
        let sign = if value < 0 { '-' } else { '+' };
        let amount = match ratings_per_percent.get(self.key) {
            Some(per_percent) => format!("{}%", decimal(f64::from(value.unsigned_abs()) / per_percent)),
            None => value.unsigned_abs().to_string(),
        };

        format!("{sign}{amount} {}", self.label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ratings_read_as_percentages() {
        let ratings = HashMap::from([
            ("hit".to_owned(), 10.0),
            ("parry".to_owned(), 15.0),
            ("block".to_owned(), 12.0),
        ]);

        assert_eq!(ForeverStat::find("hit").unwrap().format(5, &ratings), "+0.5% Hit");
        assert_eq!(ForeverStat::find("parry").unwrap().format(-15, &ratings), "-1.0% Parry");
        // PHP's number_format rounds halves away from zero
        assert_eq!(ForeverStat::find("block").unwrap().format(3, &ratings), "+0.3% Block");
        assert_eq!(
            ForeverStat::find("block-value").unwrap().format(11, &ratings),
            "+11 Block Value"
        );
    }

    #[test]
    fn every_group_has_stats() {
        for (group, _) in GROUPS {
            assert!(ForeverStat::all().any(|stat| stat.group == group), "{group}");
        }
    }
}
