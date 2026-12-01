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
