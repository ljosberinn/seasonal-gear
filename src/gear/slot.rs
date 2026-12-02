use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Slot {
    Head,
    Neck,
    Shoulder,
    Back,
    Chest,
    Wrist,
    Hands,
    Waist,
    Legs,
    Feet,
    Finger,
    Trinket,
    OneHand,
    TwoHand,
    MainHand,
    OffHand,
    Ranged,
}

impl Slot {
    pub const ALL: [Self; 17] = [
        Self::Head,
        Self::Neck,
        Self::Shoulder,
        Self::Back,
        Self::Chest,
        Self::Wrist,
        Self::Hands,
        Self::Waist,
        Self::Legs,
        Self::Feet,
        Self::Finger,
        Self::Trinket,
        Self::OneHand,
        Self::TwoHand,
        Self::MainHand,
        Self::OffHand,
        Self::Ranged,
    ];

    pub fn from_value(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|slot| slot.value() == value)
    }

    pub const fn from_inventory_type(inventory_type: i64) -> Option<Self> {
        Some(match inventory_type {
            1 => Self::Head,
            2 => Self::Neck,
            3 => Self::Shoulder,
            5 | 20 => Self::Chest,
            6 => Self::Waist,
            7 => Self::Legs,
            8 => Self::Feet,
            9 => Self::Wrist,
            10 => Self::Hands,
            11 => Self::Finger,
            12 => Self::Trinket,
            13 => Self::OneHand,
            14 | 22 | 23 => Self::OffHand,
            15 | 25 | 26 => Self::Ranged,
            16 => Self::Back,
            17 => Self::TwoHand,
            21 => Self::MainHand,
            _ => return None,
        })
    }

    /// The slot a tier token makes a set piece for, read from its use spell, e.g. "Create a
    /// soulbound set head item appropriate for your class." Matches `/\bset (\w+) item\b/i`.
    pub fn from_set_token_description(description: &str) -> Option<Self> {
        let text = description.to_ascii_lowercase();
        let bytes = text.as_bytes();
        let is_word = |index: usize| {
            bytes
                .get(index)
                .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
        };

        for (start, _) in text.match_indices("set ") {
            if start > 0 && is_word(start - 1) {
                continue;
            }

            let word_start = start + 4;
            let word_end = (word_start..=bytes.len())
                .find(|index| !is_word(*index))
                .unwrap_or(bytes.len());
            let item_end = word_end + " item".len();

            if word_end > word_start && text[word_end..].starts_with(" item") && !is_word(item_end) {
                let word = &text[word_start..word_end];

                return Self::from_value(word).or_else(|| Self::from_value(&format!("{word}s")));
            }
        }

        None
    }

    pub const fn value(self) -> &'static str {
        match self {
            Self::Head => "head",
            Self::Neck => "neck",
            Self::Shoulder => "shoulder",
            Self::Back => "back",
            Self::Chest => "chest",
            Self::Wrist => "wrist",
            Self::Hands => "hands",
            Self::Waist => "waist",
            Self::Legs => "legs",
            Self::Feet => "feet",
            Self::Finger => "finger",
            Self::Trinket => "trinket",
            Self::OneHand => "one-hand",
            Self::TwoHand => "two-hand",
            Self::MainHand => "main-hand",
            Self::OffHand => "off-hand",
            Self::Ranged => "ranged",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Head => "Head",
            Self::Neck => "Neck",
            Self::Shoulder => "Shoulder",
            Self::Back => "Back",
            Self::Chest => "Chest",
            Self::Wrist => "Wrist",
            Self::Hands => "Hands",
            Self::Waist => "Waist",
            Self::Legs => "Legs",
            Self::Feet => "Feet",
            Self::Finger => "Finger",
            Self::Trinket => "Trinket",
            Self::OneHand => "One-Hand",
            Self::TwoHand => "Two-Hand",
            Self::MainHand => "Main Hand",
            Self::OffHand => "Off Hand",
            Self::Ranged => "Ranged",
        }
    }

    /// Equipment slot names used by exports, where every weapon that isn't held in the off hand goes in the main hand.
    pub const fn export_key(self) -> &'static str {
        match self {
            Self::OneHand | Self::TwoHand | Self::MainHand | Self::Ranged => "main_hand",
            Self::OffHand => "off_hand",
            _ => self.value(),
        }
    }

    pub const fn is_armor(self) -> bool {
        matches!(
            self,
            Self::Head
                | Self::Shoulder
                | Self::Chest
                | Self::Wrist
                | Self::Hands
                | Self::Waist
                | Self::Legs
                | Self::Feet
        )
    }
}

#[cfg(test)]
mod tests {
    use super::Slot;

    #[test]
    fn reads_the_slot_a_tier_token_makes_from_its_use_spell() {
        let descriptions = [
            (
                "Create a soulbound set head item appropriate for your class.",
                Some(Slot::Head),
            ),
            (
                "Create a soulbound set hand item appropriate for your class.",
                Some(Slot::Hands),
            ),
            (
                "Synthesize a soulbound set leg item appropriate for your class.",
                Some(Slot::Legs),
            ),
            (
                "Create a soulbound set Shoulder item appropriate for your class.",
                Some(Slot::Shoulder),
            ),
            (
                "Returns you to $z. Speak to an Innkeeper in a different place to change your home location.",
                None,
            ),
            ("Create a soulbound set relic item appropriate for your class.", None),
        ];

        for (description, expected) in descriptions {
            assert_eq!(Slot::from_set_token_description(description), expected, "{description}");
        }
    }
}
