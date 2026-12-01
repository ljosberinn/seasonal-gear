//! Port of `config/classes.php`.
//!
//! `id` is the ChrClasses ID; `ItemSparse.AllowableClass` uses bit (id - 1). Spec `id` is the
//! ChrSpecialization ID that `ItemSpecOverride` lists, and specs keep the in-game order, which
//! rpglogs numbers its spec art by. `color` is the in-game class color; `icon` names a
//! zamimg.com icon file. Armor and weapon values are Item subclass IDs. `shield`/`off_hand` gate
//! off-hand slot items.

#[derive(Debug)]
pub struct Class {
    pub key: &'static str,
    pub id: u32,
    pub name: &'static str,
    pub color: &'static str,
    pub icon: &'static str,
    pub armor: u32,
    pub specs: &'static [Spec],
}

#[derive(Debug)]
pub struct Spec {
    pub key: &'static str,
    pub id: u32,
    pub name: &'static str,
    pub icon: &'static str,
    pub primary: &'static str,
    pub weapons: &'static [u32],
    pub shield: bool,
    pub off_hand: bool,
}

impl Class {
    pub fn find(key: &str) -> Option<&'static Self> {
        CLASSES.iter().find(|class| class.key == key)
    }

    pub fn spec(&self, key: &str) -> Option<&'static Spec> {
        self.specs.iter().find(|spec| spec.key == key)
    }
}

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
const WARGLAIVE: u32 = 9;
const STAFF: u32 = 10;
const FIST: u32 = 13;
const DAGGER: u32 = 15;
const CROSSBOW: u32 = 18;
const WAND: u32 = 19;

const TWO_HANDERS: &[u32] = &[AXE_2H, MACE_2H, SWORD_2H, POLEARM];

const fn spec(
    key: &'static str,
    id: u32,
    name: &'static str,
    icon: &'static str,
    primary: &'static str,
    weapons: &'static [u32],
) -> Spec {
    Spec {
        key,
        id,
        name,
        icon,
        primary,
        weapons,
        shield: false,
        off_hand: false,
    }
}

const fn with_shield(spec: Spec) -> Spec {
    Spec { shield: true, ..spec }
}

const fn with_off_hand(spec: Spec) -> Spec {
    Spec { off_hand: true, ..spec }
}

pub static CLASSES: [Class; 13] = [
    Class {
        key: "warrior",
        id: 1,
        name: "Warrior",
        color: "#C69B6D",
        icon: "classicon_warrior",
        armor: PLATE,
        specs: &[
            spec("arms", 71, "Arms", "ability_warrior_savageblow", "str", TWO_HANDERS),
            spec(
                "fury",
                72,
                "Fury",
                "ability_warrior_innerrage",
                "str",
                &[AXE, MACE, SWORD, FIST, DAGGER, AXE_2H, MACE_2H, SWORD_2H, POLEARM],
            ),
            with_shield(spec(
                "protection",
                73,
                "Protection",
                "ability_warrior_defensivestance",
                "str",
                &[AXE, MACE, SWORD, FIST, DAGGER],
            )),
        ],
    },
    Class {
        key: "paladin",
        id: 2,
        name: "Paladin",
        color: "#F48CBA",
        icon: "classicon_paladin",
        armor: PLATE,
        specs: &[
            with_off_hand(with_shield(spec(
                "holy",
                65,
                "Holy",
                "spell_holy_holybolt",
                "int",
                &[AXE, MACE, SWORD],
            ))),
            with_shield(spec(
                "protection",
                66,
                "Protection",
                "ability_paladin_shieldofthetemplar",
                "str",
                &[AXE, MACE, SWORD],
            )),
            spec(
                "retribution",
                70,
                "Retribution",
                "spell_holy_auraoflight",
                "str",
                TWO_HANDERS,
            ),
        ],
    },
    Class {
        key: "hunter",
        id: 3,
        name: "Hunter",
        color: "#AAD372",
        icon: "classicon_hunter",
        armor: MAIL,
        specs: &[
            spec(
                "beast-mastery",
                253,
                "Beast Mastery",
                "ability_hunter_bestialdiscipline",
                "agi",
                &[BOW, GUN, CROSSBOW],
            ),
            spec(
                "marksmanship",
                254,
                "Marksmanship",
                "ability_hunter_focusedaim",
                "agi",
                &[BOW, GUN, CROSSBOW],
            ),
            spec(
                "survival",
                255,
                "Survival",
                "ability_hunter_camouflage",
                "agi",
                &[AXE_2H, SWORD_2H, POLEARM, STAFF],
            ),
        ],
    },
    Class {
        key: "rogue",
        id: 4,
        name: "Rogue",
        color: "#FFF468",
        icon: "classicon_rogue",
        armor: LEATHER,
        specs: &[
            spec(
                "assassination",
                259,
                "Assassination",
                "ability_rogue_deadlybrew",
                "agi",
                &[AXE, MACE, SWORD, FIST, DAGGER],
            ),
            spec(
                "outlaw",
                260,
                "Outlaw",
                "ability_rogue_waylay",
                "agi",
                &[AXE, MACE, SWORD, FIST, DAGGER],
            ),
            spec(
                "subtlety",
                261,
                "Subtlety",
                "ability_stealth",
                "agi",
                &[AXE, MACE, SWORD, FIST, DAGGER],
            ),
        ],
    },
    Class {
        key: "priest",
        id: 5,
        name: "Priest",
        color: "#FFFFFF",
        icon: "classicon_priest",
        armor: CLOTH,
        specs: &[
            with_off_hand(spec(
                "discipline",
                256,
                "Discipline",
                "spell_holy_powerwordshield",
                "int",
                &[MACE, DAGGER, STAFF, WAND],
            )),
            with_off_hand(spec(
                "holy",
                257,
                "Holy",
                "spell_holy_guardianspirit",
                "int",
                &[MACE, DAGGER, STAFF, WAND],
            )),
            with_off_hand(spec(
                "shadow",
                258,
                "Shadow",
                "spell_shadow_shadowwordpain",
                "int",
                &[MACE, DAGGER, STAFF, WAND],
            )),
        ],
    },
    Class {
        key: "death-knight",
        id: 6,
        name: "Death Knight",
        color: "#C41E3A",
        icon: "spell_deathknight_classicon",
        armor: PLATE,
        specs: &[
            spec(
                "blood",
                250,
                "Blood",
                "spell_deathknight_bloodpresence",
                "str",
                TWO_HANDERS,
            ),
            spec(
                "frost",
                251,
                "Frost",
                "spell_deathknight_frostpresence",
                "str",
                &[AXE, MACE, SWORD, AXE_2H, MACE_2H, SWORD_2H, POLEARM],
            ),
            spec(
                "unholy",
                252,
                "Unholy",
                "spell_deathknight_unholypresence",
                "str",
                TWO_HANDERS,
            ),
        ],
    },
    Class {
        key: "shaman",
        id: 7,
        name: "Shaman",
        color: "#0070DD",
        icon: "classicon_shaman",
        armor: MAIL,
        specs: &[
            with_off_hand(with_shield(spec(
                "elemental",
                262,
                "Elemental",
                "spell_nature_lightning",
                "int",
                &[AXE, MACE, FIST, DAGGER, STAFF, AXE_2H, MACE_2H],
            ))),
            spec(
                "enhancement",
                263,
                "Enhancement",
                "spell_shaman_improvedstormstrike",
                "agi",
                &[AXE, MACE, FIST],
            ),
            with_off_hand(with_shield(spec(
                "restoration",
                264,
                "Restoration",
                "spell_nature_magicimmunity",
                "int",
                &[AXE, MACE, FIST, DAGGER, STAFF, AXE_2H, MACE_2H],
            ))),
        ],
    },
    Class {
        key: "mage",
        id: 8,
        name: "Mage",
        color: "#3FC7EB",
        icon: "classicon_mage",
        armor: CLOTH,
        specs: &[
            with_off_hand(spec(
                "arcane",
                62,
                "Arcane",
                "spell_holy_magicalsentry",
                "int",
                &[SWORD, DAGGER, STAFF, WAND],
            )),
            with_off_hand(spec(
                "fire",
                63,
                "Fire",
                "spell_fire_firebolt02",
                "int",
                &[SWORD, DAGGER, STAFF, WAND],
            )),
            with_off_hand(spec(
                "frost",
                64,
                "Frost",
                "spell_frost_frostbolt02",
                "int",
                &[SWORD, DAGGER, STAFF, WAND],
            )),
        ],
    },
    Class {
        key: "warlock",
        id: 9,
        name: "Warlock",
        color: "#8788EE",
        icon: "classicon_warlock",
        armor: CLOTH,
        specs: &[
            with_off_hand(spec(
                "affliction",
                265,
                "Affliction",
                "spell_shadow_deathcoil",
                "int",
                &[SWORD, DAGGER, STAFF, WAND],
            )),
            with_off_hand(spec(
                "demonology",
                266,
                "Demonology",
                "spell_shadow_metamorphosis",
                "int",
                &[SWORD, DAGGER, STAFF, WAND],
            )),
            with_off_hand(spec(
                "destruction",
                267,
                "Destruction",
                "spell_shadow_rainoffire",
                "int",
                &[SWORD, DAGGER, STAFF, WAND],
            )),
        ],
    },
    Class {
        key: "monk",
        id: 10,
        name: "Monk",
        color: "#00FF98",
        icon: "classicon_monk",
        armor: LEATHER,
        specs: &[
            spec(
                "brewmaster",
                268,
                "Brewmaster",
                "spell_monk_brewmaster_spec",
                "agi",
                &[AXE, MACE, SWORD, FIST, POLEARM, STAFF],
            ),
            with_off_hand(spec(
                "mistweaver",
                270,
                "Mistweaver",
                "spell_monk_mistweaver_spec",
                "int",
                &[AXE, MACE, SWORD, FIST, POLEARM, STAFF],
            )),
            spec(
                "windwalker",
                269,
                "Windwalker",
                "spell_monk_windwalker_spec",
                "agi",
                &[AXE, MACE, SWORD, FIST, POLEARM, STAFF],
            ),
        ],
    },
    Class {
        key: "druid",
        id: 11,
        name: "Druid",
        color: "#FF7C0A",
        icon: "classicon_druid",
        armor: LEATHER,
        specs: &[
            with_off_hand(spec(
                "balance",
                102,
                "Balance",
                "spell_nature_starfall",
                "int",
                &[MACE, FIST, DAGGER, MACE_2H, POLEARM, STAFF],
            )),
            spec(
                "feral",
                103,
                "Feral",
                "ability_druid_catform",
                "agi",
                &[MACE, FIST, DAGGER, MACE_2H, POLEARM, STAFF],
            ),
            spec(
                "guardian",
                104,
                "Guardian",
                "ability_racial_bearform",
                "agi",
                &[MACE, FIST, DAGGER, MACE_2H, POLEARM, STAFF],
            ),
            with_off_hand(spec(
                "restoration",
                105,
                "Restoration",
                "spell_nature_healingtouch",
                "int",
                &[MACE, FIST, DAGGER, MACE_2H, POLEARM, STAFF],
            )),
        ],
    },
    Class {
        key: "demon-hunter",
        id: 12,
        name: "Demon Hunter",
        color: "#A330C9",
        icon: "classicon_demonhunter",
        armor: LEATHER,
        specs: &[
            spec(
                "havoc",
                577,
                "Havoc",
                "ability_demonhunter_specdps",
                "agi",
                &[WARGLAIVE, AXE, SWORD, FIST],
            ),
            spec(
                "vengeance",
                581,
                "Vengeance",
                "ability_demonhunter_spectank",
                "agi",
                &[WARGLAIVE, AXE, SWORD, FIST],
            ),
            spec(
                "devourer",
                1480,
                "Devourer",
                "classicon_demonhunter_void",
                "int",
                &[WARGLAIVE, AXE, SWORD, FIST],
            ),
        ],
    },
    Class {
        key: "evoker",
        id: 13,
        name: "Evoker",
        color: "#33937F",
        icon: "classicon_evoker",
        armor: MAIL,
        specs: &[
            with_off_hand(spec(
                "devastation",
                1467,
                "Devastation",
                "classicon_evoker_devastation",
                "int",
                &[AXE, MACE, SWORD, FIST, DAGGER, AXE_2H, MACE_2H, SWORD_2H, STAFF],
            )),
            with_off_hand(spec(
                "preservation",
                1468,
                "Preservation",
                "classicon_evoker_preservation",
                "int",
                &[AXE, MACE, SWORD, FIST, DAGGER, AXE_2H, MACE_2H, SWORD_2H, STAFF],
            )),
            with_off_hand(spec(
                "augmentation",
                1473,
                "Augmentation",
                "classicon_evoker_augmentation",
                "int",
                &[AXE, MACE, SWORD, FIST, DAGGER, AXE_2H, MACE_2H, SWORD_2H, STAFF],
            )),
        ],
    },
];
