/// When an item effect happens, the first half of an effect category such as "When struck: Damage".
#[derive(Debug, PartialEq, Eq)]
pub struct Trigger {
    pub value: &'static str,
    pub label: &'static str,
}

/// What an item effect does, the second half of an effect category.
#[derive(Debug, PartialEq, Eq)]
pub struct Outcome {
    pub value: &'static str,
    pub label: &'static str,
    /// Unit of the comparable value effects of this kind carry, if they have one, since e.g. a
    /// proc's damage means little without its proc rate.
    pub unit: Option<&'static str>,
}

/// What a conditional bonus such as "Deals 3 times as much damage to Undead" depends on.
#[derive(Debug, PartialEq, Eq)]
pub struct BonusKind {
    pub value: &'static str,
    pub label: &'static str,
    pub any_label: &'static str,
}

pub static TRIGGERS: [Trigger; 6] = [
    Trigger {
        value: "use",
        label: "Use",
    },
    Trigger {
        value: "equip",
        label: "Equip",
    },
    Trigger {
        value: "struck",
        label: "When struck",
    },
    Trigger {
        value: "hit",
        label: "Chance on hit",
    },
    Trigger {
        value: "cast",
        label: "On spell cast",
    },
    Trigger {
        value: "kill",
        label: "On kill",
    },
];

const fn outcome(value: &'static str, label: &'static str, unit: Option<&'static str>) -> Outcome {
    Outcome { value, label, unit }
}

pub static OUTCOMES: [Outcome; 30] = [
    outcome("damage", "Damage", None),
    outcome("dot", "Damage over time", None),
    outcome("life-steal", "Life steal", None),
    outcome("heal", "Heal", None),
    outcome("absorb", "Absorb", None),
    outcome("restore-power", "Restore mana, rage or energy", None),
    outcome("regeneration", "Health or mana regeneration", None),
    outcome("extra-attacks", "Extra attacks", None),
    outcome("stats", "Stat bonus", None),
    outcome("damage-reduction", "Damage reduction", Some("%")),
    outcome("weaken", "Weaken target", None),
    outcome("slow", "Slow", None),
    outcome("crowd-control", "Stun, fear or other control", None),
    outcome("immunity", "Immunity", None),
    outcome("cc-resistance", "Crowd control resistance", Some("%")),
    outcome("run-speed", "Run speed", Some("%")),
    outcome("swim-speed", "Swim speed", Some("%")),
    outcome("mount-speed", "Mount speed", Some("%")),
    outcome("stealth", "Stealth", Some(" levels")),
    outcome("stealth-detection", "Stealth detection", Some(" levels")),
    outcome("threat-reduction", "Threat reduction", Some("%")),
    outcome("threat-increase", "Threat increase", Some("%")),
    outcome("ability-modifier", "Class ability modifier", None),
    outcome("skill", "Skill bonus", Some("")),
    outcome("water-breathing", "Water breathing", Some("%")),
    outcome("slow-fall", "Slow fall", None),
    outcome("summon", "Summon", None),
    outcome("teleport", "Teleport", None),
    outcome("dispel", "Remove effects", None),
    outcome("other", "Other", None),
];

pub static BONUS_KINDS: [BonusKind; 3] = [
    BonusKind {
        value: "target",
        label: "Against target",
        any_label: "Any target",
    },
    BonusKind {
        value: "area",
        label: "In area",
        any_label: "Any area",
    },
    BonusKind {
        value: "situation",
        label: "Situational",
        any_label: "Any situation",
    },
];

/// The trigger and outcome an effect category key such as `struck-damage` names, as positions in
/// [`TRIGGERS`] and [`OUTCOMES`].
pub fn parse_key(key: &str) -> Option<(usize, usize)> {
    let (trigger, outcome) = key.split_once('-')?;

    Some((
        TRIGGERS.iter().position(|known| known.value == trigger)?,
        OUTCOMES.iter().position(|known| known.value == outcome)?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_split_at_the_first_dash() {
        assert_eq!(parse_key("equip-swim-speed"), Some((1, 16)));
        assert_eq!(parse_key("struck-damage"), Some((2, 0)));
        assert_eq!(parse_key("equip-flying"), None);
        assert_eq!(parse_key("struck"), None);
    }
}
