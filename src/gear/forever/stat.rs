use std::collections::HashMap;

use super::decimal;

/// Stats on WoW Forever items, keyed as the dataset keys them, in filter order. Port of the page side
/// of `app/Gear/ForeverStat.php`; the ItemModType IDs only matter to the import.
#[derive(Debug, PartialEq, Eq)]
pub struct ForeverStat {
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

const fn stat(key: &'static str, label: &'static str, group: &'static str) -> ForeverStat {
    ForeverStat {
        key,
        label,
        chip_label: label,
        group,
    }
}

const fn chip(key: &'static str, label: &'static str, chip_label: &'static str, group: &'static str) -> ForeverStat {
    ForeverStat {
        key,
        label,
        chip_label,
        group,
    }
}

pub static STATS: [ForeverStat; 63] = [
    stat("agi", "Agility", "attributes"),
    stat("str", "Strength", "attributes"),
    stat("int", "Intellect", "attributes"),
    stat("spi", "Spirit", "attributes"),
    stat("sta", "Stamina", "attributes"),
    stat("defense", "Defense", "defense"),
    stat("dodge", "Dodge", "defense"),
    stat("parry", "Parry", "defense"),
    stat("block", "Block", "defense"),
    stat("block-value", "Block Value", "defense"),
    stat("armor", "Armor", "defense"),
    stat("hit", "Hit", "physical"),
    stat("crit", "Critical Strike", "physical"),
    stat("haste", "Haste", "physical"),
    stat("expertise", "Expertise", "physical"),
    stat("ap", "Attack Power", "physical"),
    stat("rap", "Ranged Attack Power", "physical"),
    stat("weapon-damage", "Weapon Damage", "physical"),
    stat("spell-power", "Spell Power", "spell"),
    stat("healing", "Healing", "spell"),
    stat("spell-damage", "Spell Damage", "spell"),
    chip("holy-damage", "Holy Damage", "Holy", "spell"),
    chip("fire-damage", "Fire Damage", "Fire", "spell"),
    chip("nature-damage", "Nature Damage", "Nature", "spell"),
    chip("frost-damage", "Frost Damage", "Frost", "spell"),
    chip("shadow-damage", "Shadow Damage", "Shadow", "spell"),
    chip("arcane-damage", "Arcane Damage", "Arcane", "spell"),
    stat("spell-penetration", "Spell Penetration", "spell"),
    chip("mp5", "Mana per 5 sec.", "MP5", "spell"),
    chip("hp5", "Health per 5 sec.", "HP5", "spell"),
    chip("fire-resistance", "Fire Resistance", "Fire", "resistances"),
    chip("frost-resistance", "Frost Resistance", "Frost", "resistances"),
    chip("shadow-resistance", "Shadow Resistance", "Shadow", "resistances"),
    chip("nature-resistance", "Nature Resistance", "Nature", "resistances"),
    chip("arcane-resistance", "Arcane Resistance", "Arcane", "resistances"),
    chip("all-resistances", "All Resistances", "All", "resistances"),
    stat("two-handed-axes", "Two-Handed Axes", "weapon-skills"),
    stat("two-handed-maces", "Two-Handed Maces", "weapon-skills"),
    stat("two-handed-swords", "Two-Handed Swords", "weapon-skills"),
    stat("axes", "Axes", "weapon-skills"),
    stat("bows", "Bows", "weapon-skills"),
    stat("daggers", "Daggers", "weapon-skills"),
    stat("fist-weapons", "Fist Weapons", "weapon-skills"),
    stat("polearms", "Polearms", "weapon-skills"),
    stat("swords", "Swords", "weapon-skills"),
    chip(
        "attack-power-versus-humanoids",
        "Attack Power vs. Humanoids",
        "AP: Humanoids",
        "slaying",
    ),
    chip(
        "attack-power-versus-elementals",
        "Attack Power vs. Elementals",
        "AP: Elementals",
        "slaying",
    ),
    chip(
        "attack-power-versus-demons",
        "Attack Power vs. Demons",
        "AP: Demons",
        "slaying",
    ),
    chip(
        "attack-power-versus-undead",
        "Attack Power vs. Undead",
        "AP: Undead",
        "slaying",
    ),
    chip(
        "attack-power-versus-dragonkin",
        "Attack Power vs. Dragonkin",
        "AP: Dragonkin",
        "slaying",
    ),
    chip(
        "attack-power-versus-beasts",
        "Attack Power vs. Beasts",
        "AP: Beasts",
        "slaying",
    ),
    chip(
        "attack-power-versus-mechanicals",
        "Attack Power vs. Mechanicals",
        "AP: Mechanicals",
        "slaying",
    ),
    chip(
        "spell-damage-versus-humanoids",
        "Spell Damage vs. Humanoids",
        "Spell: Humanoids",
        "slaying",
    ),
    chip(
        "spell-damage-versus-elementals",
        "Spell Damage vs. Elementals",
        "Spell: Elementals",
        "slaying",
    ),
    chip(
        "spell-damage-versus-demons",
        "Spell Damage vs. Demons",
        "Spell: Demons",
        "slaying",
    ),
    chip(
        "spell-damage-versus-undead",
        "Spell Damage vs. Undead",
        "Spell: Undead",
        "slaying",
    ),
    chip(
        "spell-damage-versus-dragonkin",
        "Spell Damage vs. Dragonkin",
        "Spell: Dragonkin",
        "slaying",
    ),
    chip(
        "spell-damage-versus-beasts",
        "Spell Damage vs. Beasts",
        "Spell: Beasts",
        "slaying",
    ),
    stat("herbalism", "Herbalism", "professions"),
    stat("mining", "Mining", "professions"),
    stat("skinning", "Skinning", "professions"),
    stat("cooking", "Cooking", "professions"),
    stat("fishing", "Fishing", "professions"),
];

impl ForeverStat {
    pub fn find(key: &str) -> Option<&'static Self> {
        Self::all().find(|stat| stat.key == key)
    }

    pub fn all() -> impl Iterator<Item = &'static Self> {
        STATS.iter()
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
