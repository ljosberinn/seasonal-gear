//! The pinned season and expansion. See docs/dbc-current-season.md for how each value was derived.

use crate::gear::GameVersion;

/// DB2 can't tell which season is live, so the season is pinned here.
#[derive(Debug)]
pub struct Season {
    pub slug: &'static str,
    pub name: &'static str,
    pub expansion_id: i64,
    /// The TimeEvent whose passing opens the season's journal condition.
    pub start_time_event: i64,
    pub ilvl_scaling_id: i64,
    /// IblGroupPointsModSet IDs that drop at the track's highest above-cap rank (Mythic Coiled
    /// Altar and Ula'tek at Myth 344). The points table isn't in client DB2, so they're listed by
    /// hand.
    pub top_rank_points_mod_sets: &'static [i64],
    /// Ascendant Venomstones lift fully upgraded Hero and Myth necks, trinkets and weapons to these
    /// ranks (Hero 328, Myth 341). The upgrade is server-side, so DB2 doesn't tie the lists to items.
    pub ascendant_bonus_lists: &'static [i64],
    /// Hero track, which keystones +6 and up drop; sources that can't reach it are dropped.
    pub min_group: i64,
    /// Bonus tree shared by tier pieces and catalyst-only pieces.
    pub catalyst_bonus_trees: &'static [i64],
    /// Bonus tree of the Fabled gear the Catalyst makes from Fabled Embers, which happens
    /// server-side, so DB2 doesn't tie the embers to the gear.
    pub fabled_bonus_trees: &'static [i64],
    pub crafted: Crafted,
}

/// Reagents set crafted item levels server-side, so DB2 doesn't tie them to items. Links carry the
/// top crafting quality for its icon and a reagent list for the required level, while Wowhead's
/// ilvl parameter picks the step.
#[derive(Debug)]
pub struct Crafted {
    pub quality_bonus_list: i64,
    pub reagent_bonus_list: i64,
    /// Upgrade track key => item level.
    pub item_levels: &'static [(&'static str, i64)],
}

/// Loot pools that stay valid for the whole expansion. Their bonus trees can't be tied to a season
/// through DB2, so they're listed by hand.
#[derive(Debug)]
pub struct Expansion {
    pub delve: Pool,
    pub world: Pool,
    pub crafted: Pool,
}

#[derive(Debug)]
pub struct Pool {
    pub bonus_trees: &'static [i64],
    /// Caps the upgrade track.
    pub max_group: Option<i64>,
}

static SEASON: Season = Season {
    slug: "midnight-season-2",
    name: "Midnight Season 2",
    expansion_id: 11,
    start_time_event: 1552,
    ilvl_scaling_id: 12,
    top_rank_points_mod_sets: &[2970],
    ascendant_bonus_lists: &[12848, 12856],
    min_group: 617,
    catalyst_bonus_trees: &[5997],
    fabled_bonus_trees: &[],
    crafted: Crafted {
        quality_bonus_list: 12497,
        reagent_bonus_list: 13751,
        item_levels: &[
            ("adventurer", 279),
            ("veteran", 292),
            ("champion", 305),
            ("hero", 318),
            ("myth", 331),
        ],
    },
};

static EXPANSION: Expansion = Expansion {
    delve: Pool {
        bonus_trees: &[5846, 5888, 6019, 6060],
        max_group: Some(617),
    },
    world: Pool {
        bonus_trees: &[5853, 5877, 5884, 5886, 6065, 6066, 6099],
        max_group: Some(617),
    },
    crafted: Pool {
        bonus_trees: &[5274],
        max_group: None,
    },
};

/// Replace Retail's while the PTR runs the next season or expansion; once that goes live, it moves
/// into Retail's and these go back to `None`.
static PTR_SEASON: Option<Season> = Some(Season {
    slug: "midnight-season-3",
    name: "Midnight Season 3",
    expansion_id: 11,
    // Season 2's end; Season 3's end, 1886, is only named by its upgrade tracks
    start_time_event: 2771,
    ilvl_scaling_id: 13,
    top_rank_points_mod_sets: &[2970],
    ascendant_bonus_lists: &[],
    min_group: 629,
    catalyst_bonus_trees: &[6144],
    fabled_bonus_trees: &[6191],
    crafted: Crafted {
        quality_bonus_list: 12497,
        reagent_bonus_list: 14087,
        item_levels: &[
            ("adventurer", 324),
            ("veteran", 337),
            ("champion", 350),
            ("hero", 363),
            ("myth", 376),
        ],
    },
});

/// Season 3 moves world and delve drops onto new trees through `ChallengeModeItemBonusOverride`.
static PTR_EXPANSION: Option<Expansion> = Some(Expansion {
    delve: Pool {
        bonus_trees: &[5846, 5888, 6019, 6060, 6333],
        max_group: Some(629),
    },
    world: Pool {
        bonus_trees: &[5853, 5877, 5884, 5886, 6065, 6066, 6099, 6124, 6242, 6356],
        max_group: Some(629),
    },
    crafted: Pool {
        bonus_trees: &[5274],
        max_group: None,
    },
});

/// wago.tools PTR products, with the Wowhead path of their tooltips.
pub const PTR_PRODUCTS: [(&str, &str); 2] = [("wowt", "ptr"), ("wowxptr", "ptr-2")];

impl GameVersion {
    pub fn season(self) -> &'static Season {
        match self {
            Self::Retail => &SEASON,
            Self::Ptr => PTR_SEASON.as_ref().unwrap_or(&SEASON),
        }
    }

    pub fn expansion(self) -> &'static Expansion {
        match self {
            Self::Retail => &EXPANSION,
            Self::Ptr => PTR_EXPANSION.as_ref().unwrap_or(&EXPANSION),
        }
    }
}
