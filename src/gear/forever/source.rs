//! Where an item comes from, as far as `forever:import` can tell: the honor rank or reputation it
//! requires, or the profession that crafts it. Each choice also takes the items a lower rank or
//! standing gets, since that's what a character at that rank or standing can use.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde::Deserialize;

use super::catalog::{FilterOption, Item, OptionGroup};
use super::slug;

const HIGHEST_RANK: u8 = 14;
const EXALTED: u8 = 7;

/// Alliance and Horde titles by honor rank, from 1.
const HONOR_RANKS: [(&str, &str); HIGHEST_RANK as usize] = [
    ("Private", "Scout"),
    ("Corporal", "Grunt"),
    ("Sergeant", "Sergeant"),
    ("Master Sergeant", "Senior Sergeant"),
    ("Sergeant Major", "First Sergeant"),
    ("Knight", "Stone Guard"),
    ("Knight-Lieutenant", "Blood Guard"),
    ("Knight-Captain", "Legionnaire"),
    ("Knight-Champion", "Centurion"),
    ("Lieutenant Commander", "Champion"),
    ("Commander", "Lieutenant General"),
    ("Marshal", "General"),
    ("Field Marshal", "Warlord"),
    ("Grand Marshal", "High Warlord"),
];

/// Reputation standings by ID.
const STANDINGS: [&str; EXALTED as usize + 1] = [
    "Hated",
    "Hostile",
    "Unfriendly",
    "Neutral",
    "Friendly",
    "Honored",
    "Revered",
    "Exalted",
];

const CRAFTED: &str = "crafted";
/// Items with none of the sources above, which come from drops, quests, vendors and the like.
const UNKNOWN: &str = "unknown";

#[derive(Debug, Deserialize)]
pub struct Reputation {
    pub faction: String,
    pub standing: u8,
    /// A battleground faction.
    pub pvp: bool,
}

/// e.g. "Rank 12 - Marshal / General", or "Rank 3 - Sergeant" where both factions agree.
pub fn honor_rank_label(rank: u8) -> String {
    let titles = HONOR_RANKS
        .get(usize::from(rank).wrapping_sub(1))
        .map(|(alliance, horde)| {
            if alliance == horde {
                (*alliance).to_owned()
            } else {
                format!("{alliance} / {horde}")
            }
        });

    titles.map_or_else(|| format!("Rank {rank}"), |titles| format!("Rank {rank} - {titles}"))
}

/// e.g. "The League of Arathor - Honored".
pub fn reputation_label(faction: &str, standing: u8) -> String {
    format!("{faction} - {}", standing_name(standing))
}

fn standing_name(standing: u8) -> &'static str {
    STANDINGS.get(usize::from(standing)).copied().unwrap_or_default()
}

/// What the item's source column shows; ranks leave out their titles to keep the column narrow.
pub fn label(item: &Item) -> Option<String> {
    item.honor_rank
        .map(|rank| format!("PvP - Rank {rank}"))
        .or_else(|| {
            item.reputation
                .as_ref()
                .map(|reputation| reputation_label(&reputation.faction, reputation.standing))
        })
        .or_else(|| item.profession.clone())
}

fn rank_key(rank: u8) -> String {
    format!("rank-{rank}")
}

fn faction_key(faction: &str) -> String {
    format!("faction-{}", slug(faction))
}

fn standing_key(faction: &str, standing: u8) -> String {
    format!("{}:{}", faction_key(faction), slug(standing_name(standing)))
}

/// PvP choices are the honor ranks, then the battleground factions; Reputation, Crafted and the
/// items without a known source follow. A faction or "Any profession" choice heads the indented
/// choices it narrows down to.
pub fn options(items: &[Item]) -> Vec<OptionGroup> {
    let mut ranks = BTreeSet::new();
    let mut pvp_factions: BTreeMap<&str, BTreeSet<u8>> = BTreeMap::new();
    let mut factions: BTreeMap<&str, BTreeSet<u8>> = BTreeMap::new();
    let mut professions = BTreeSet::new();
    let mut has_unknown = false;

    for item in items {
        has_unknown |= label(item).is_none();
        ranks.extend(item.honor_rank);

        if let Some(reputation) = &item.reputation {
            let factions = if reputation.pvp {
                &mut pvp_factions
            } else {
                &mut factions
            };
            factions
                .entry(&reputation.faction)
                .or_default()
                .insert(reputation.standing);
        }

        professions.extend(item.profession.as_deref());
    }

    let pvp: Vec<FilterOption> = ranks
        .into_iter()
        .map(|rank| FilterOption {
            value: rank_key(rank),
            label: honor_rank_label(rank),
        })
        .chain(faction_options(pvp_factions))
        .collect();
    let reputation = faction_options(factions);
    let crafted: Vec<FilterOption> = if professions.is_empty() {
        Vec::new()
    } else {
        let any = FilterOption {
            value: CRAFTED.to_owned(),
            label: "Any profession".to_owned(),
        };

        std::iter::once(any)
            .chain(professions.into_iter().map(|profession| FilterOption {
                value: format!("{CRAFTED}:{}", slug(profession)),
                label: profession.to_owned(),
            }))
            .collect()
    };

    let unknown: Vec<FilterOption> = has_unknown
        .then(|| FilterOption {
            value: UNKNOWN.to_owned(),
            label: "No known source".to_owned(),
        })
        .into_iter()
        .collect();

    [
        ("PvP", pvp),
        ("Reputation", reputation),
        ("Crafted", crafted),
        ("Other", unknown),
    ]
    .into_iter()
    .filter(|(_, options)| !options.is_empty())
    .map(|(label, options)| OptionGroup {
        label: label.to_owned(),
        options,
    })
    .collect()
}

fn faction_options(factions: BTreeMap<&str, BTreeSet<u8>>) -> Vec<FilterOption> {
    let mut options = Vec::new();

    for (faction, standings) in factions {
        options.push(FilterOption {
            value: faction_key(faction),
            label: faction.to_owned(),
        });
        options.extend(standings.into_iter().map(|standing| FilterOption {
            value: standing_key(faction, standing),
            label: reputation_label(faction, standing),
        }));
    }

    options
}

/// The source choices the item matches, including ones [`options`] doesn't offer.
pub fn keys(item: &Item) -> HashSet<String> {
    let mut keys = HashSet::new();

    if let Some(rank) = item.honor_rank {
        keys.extend((rank..=HIGHEST_RANK).map(rank_key));
    }

    if let Some(reputation) = &item.reputation {
        keys.insert(faction_key(&reputation.faction));
        keys.extend((reputation.standing..=EXALTED).map(|standing| standing_key(&reputation.faction, standing)));
    }

    if let Some(profession) = &item.profession {
        keys.insert(CRAFTED.to_owned());
        keys.insert(format!("{CRAFTED}:{}", slug(profession)));
    }

    if keys.is_empty() {
        keys.insert(UNKNOWN.to_owned());
    }

    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_name_both_titles_unless_they_agree() {
        assert_eq!(honor_rank_label(12), "Rank 12 - Marshal / General");
        assert_eq!(honor_rank_label(3), "Rank 3 - Sergeant");
        assert_eq!(honor_rank_label(15), "Rank 15");
    }
}
