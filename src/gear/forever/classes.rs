//! Port of `config/forever.php`'s classes. Names, colors and icons come from the retail class under
//! the same key; armor and weapon values are Item subclass IDs.

use crate::gear::classes::Class;

const CLOTH: u32 = 1;
const LEATHER: u32 = 2;
const MAIL: u32 = 3;
const PLATE: u32 = 4;

const AXE: u32 = 0;
const AXE_2H: u32 = 1;
const BOW: u32 = 2;
const GUN: u32 = 3;
const MACE: u32 = 4;
const MACE_2H: u32 = 5;
const POLEARM: u32 = 6;
const SWORD: u32 = 7;
const SWORD_2H: u32 = 8;
const STAFF: u32 = 10;
const FIST: u32 = 13;
const DAGGER: u32 = 15;
const THROWN: u32 = 16;
const CROSSBOW: u32 = 18;
const WAND: u32 = 19;

/// What a class can wear and train before level-ups, which is what "equippable" means here.
#[derive(Debug)]
pub struct ForeverClass {
    pub key: &'static str,
    pub armor: u32,
    pub shield: bool,
    pub weapons: &'static [u32],
}

pub static FOREVER_CLASSES: [ForeverClass; 9] = [
    ForeverClass {
        key: "warrior",
        armor: PLATE,
        shield: true,
        weapons: &[
            AXE, AXE_2H, BOW, GUN, MACE, MACE_2H, POLEARM, SWORD, SWORD_2H, STAFF, FIST, DAGGER, THROWN, CROSSBOW,
        ],
    },
    ForeverClass {
        key: "paladin",
        armor: PLATE,
        shield: true,
        weapons: &[AXE, AXE_2H, MACE, MACE_2H, POLEARM, SWORD, SWORD_2H],
    },
    ForeverClass {
        key: "hunter",
        armor: MAIL,
        shield: false,
        weapons: &[
            AXE, AXE_2H, BOW, GUN, POLEARM, SWORD, SWORD_2H, STAFF, FIST, DAGGER, THROWN, CROSSBOW,
        ],
    },
    ForeverClass {
        key: "rogue",
        armor: LEATHER,
        shield: false,
        weapons: &[BOW, GUN, MACE, SWORD, FIST, DAGGER, THROWN, CROSSBOW],
    },
    ForeverClass {
        key: "priest",
        armor: CLOTH,
        shield: false,
        weapons: &[MACE, STAFF, DAGGER, WAND],
    },
    ForeverClass {
        key: "shaman",
        armor: MAIL,
        shield: true,
        weapons: &[AXE, AXE_2H, MACE, MACE_2H, STAFF, FIST, DAGGER],
    },
    ForeverClass {
        key: "mage",
        armor: CLOTH,
        shield: false,
        weapons: &[SWORD, STAFF, DAGGER, WAND],
    },
    ForeverClass {
        key: "warlock",
        armor: CLOTH,
        shield: false,
        weapons: &[SWORD, STAFF, DAGGER, WAND],
    },
    ForeverClass {
        key: "druid",
        armor: LEATHER,
        shield: false,
        weapons: &[MACE, MACE_2H, STAFF, FIST, DAGGER],
    },
];

impl ForeverClass {
    pub fn find(key: &str) -> Option<&'static Self> {
        FOREVER_CLASSES.iter().find(|class| class.key == key)
    }

    pub fn class(&self) -> &'static Class {
        Class::find(self.key).expect("every Forever class is a retail class")
    }

    /// The `ItemSparse.AllowableClass` bit.
    pub fn mask(&self) -> i64 {
        1 << (self.class().id - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_class_exists_in_retail() {
        for class in &FOREVER_CLASSES {
            assert_eq!(class.class().key, class.key);
        }

        assert_eq!(ForeverClass::find("mage").unwrap().mask(), 128);
    }
}
