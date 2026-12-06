use indexmap::IndexMap;
use serde::Serialize;

use super::classes::{Class, Spec};
use super::filter::{GearFilter, ItemSetFilter, SourceType};
use super::forever::ForeverFilter;
use super::statistics::{Profile, stat_name};

/// Link preview text and image for chat and social embeds, describing what the shared page shows.
#[derive(Debug, Serialize)]
pub struct Preview {
    pub description: String,
    pub image: String,
}

impl Preview {
    /// e.g. "74 items available for Blood Death Knight using Crit/Vers."
    pub fn gear(
        filter: &GearFilter,
        count: usize,
        spec: Option<&Spec>,
        season: &str,
        item_sets: &IndexMap<u32, &str>,
        encounters: &IndexMap<i64, String>,
        shown_sources: &[SourceType],
    ) -> Self {
        let class = filter.class;
        let audience = match (class, spec) {
            (Some(class), Some(spec)) => format!("for {} {}", spec.name, class.name),
            (Some(class), None) => format!("for {}s", class.name),
            (None, _) => format!("in {season}"),
        };
        let item_set = match filter.item_set {
            None => String::new(),
            Some(ItemSetFilter::Any) => " with a set bonus".to_owned(),
            Some(ItemSetFilter::Id(id)) => format!(" of {}", item_sets.get(&id).copied().unwrap_or_default()),
        };
        let slot = filter.slot.map(|slot| format!("{} ", slot.label())).unwrap_or_default();
        let items = if count == 1 { "item" } else { "items" };
        let above_cap = if filter.above_cap { " above the upgrade cap" } else { "" };
        let mut description = format!("{count} {slot}{items}{item_set}{above_cap} available {audience}");

        if !filter.stats.is_empty() {
            let stats: Vec<&str> = filter.stats.iter().map(|stat| short_stat_name(stat)).collect();
            description.push_str(&format!(" using {}", stats.join("/")));
        }

        if filter.encounter.is_none() && SourceType::are_all(&filter.sources, shown_sources) {
            description.push_str(" from all sources");
        } else if filter.encounter.is_some() || !SourceType::are_defaults(&filter.sources) {
            let names: Vec<&str> = SourceType::ALL
                .into_iter()
                .filter(|source| filter.sources.contains(source))
                .filter_map(|source| match (source, filter.encounter) {
                    // the boss stands for its tier pieces too
                    (SourceType::Tier, Some(_)) => None,
                    (SourceType::Raid, Some(encounter)) => encounters.get(&encounter).map(String::as_str),
                    _ => Some(source.label()),
                })
                .collect();
            description.push_str(&format!(" from {}", join_with_and(&names)));
        }

        description.push('.');

        Self {
            description,
            image: icon(spec.map(|spec| spec.icon).or(class.map(|class: &Class| class.icon))),
        }
    }
}

impl Preview {
    /// e.g. "12 Legs items available for Warriors using Hit/Block Value."
    pub fn forever(filter: &ForeverFilter, count: usize) -> Self {
        let class = filter.class.map(|class| class.class());
        let audience = class.map_or_else(|| "in WoW Forever".to_owned(), |class| format!("for {}s", class.name));
        let slot = filter.slot.map(|slot| format!("{} ", slot.label())).unwrap_or_default();
        let items = if count == 1 { "item" } else { "items" };
        let mut description = format!("{count} {slot}{items} available {audience}");

        if !filter.stats.is_empty() {
            let stats: Vec<&str> = filter.stats.iter().map(|stat| stat.label).collect();
            description.push_str(&format!(" using {}", stats.join("/")));
        }

        description.push('.');

        Self {
            description,
            image: icon(class.map(|class| class.icon)),
        }
    }

    pub fn statistics(overall: &Profile, spec_count: usize, season: &str) -> Self {
        Self {
            description: format!(
                "How {season} raid, tier set and dungeon loot is spread across {spec_count} specs, slots and secondary stats. {}",
                secondary_spread(overall)
            )
            .trim()
            .to_owned(),
            image: icon(None),
        }
    }

    pub fn spec_statistics(profile: &Profile, class: &Class, spec: &Spec) -> Self {
        Self {
            description: format!(
                "{} raid, tier set and dungeon {} for {} {}. {}",
                profile.items,
                plural("item", profile.items),
                spec.name,
                class.name,
                secondary_spread(profile)
            )
            .trim()
            .to_owned(),
            image: icon(Some(spec.icon)),
        }
    }

    pub fn instance_statistics(profile: &Profile, name: &str, instance_icon: Option<&str>) -> Self {
        Self {
            description: format!(
                "{} {} from {name}. {}",
                profile.items,
                plural("item", profile.items),
                secondary_spread(profile)
            )
            .trim()
            .to_owned(),
            image: icon(instance_icon),
        }
    }
}

fn secondary_spread(profile: &Profile) -> String {
    if profile.rated == 0 {
        return String::new();
    }

    let shares = profile.by_share();
    let (rarest, rarest_share) = shares[0];
    let (commonest, commonest_share) = shares[shares.len() - 1];

    format!(
        "{} is the most common secondary at {}%, {} the rarest at {}%.",
        stat_name(commonest),
        (commonest_share * 100.0).round(),
        stat_name(rarest),
        (rarest_share * 100.0).round()
    )
}

pub fn plural(word: &str, count: u32) -> String {
    if count == 1 {
        word.to_owned()
    } else {
        format!("{word}s")
    }
}

fn short_stat_name(stat: &str) -> &str {
    match stat {
        "crit" => "Crit",
        "haste" => "Haste",
        "mastery" => "Mastery",
        "vers" => "Vers",
        _ => stat,
    }
}

/// e.g. "Raid, Dungeon and World".
fn join_with_and(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [name] => (*name).to_owned(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

/// Crawlers can't fall back on a missing image, so the zamimg URL must be one that exists.
fn icon(icon: Option<&str>) -> String {
    icon.map_or_else(
        || laravel::url::to("/logo.jpg"),
        |icon| format!("https://wow.zamimg.com/images/wow/icons/large/{icon}.jpg"),
    )
}
