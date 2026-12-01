use indexmap::IndexMap;
use serde::Serialize;

use super::classes::{Class, Spec};
use super::filter::{GearFilter, ItemSetFilter, SourceType};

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
        let mut description = format!("{count} {slot}{items}{item_set} available {audience}");

        if !filter.stats.is_empty() {
            let stats: Vec<&str> = filter.stats.iter().map(|stat| short_stat_name(stat)).collect();
            description.push_str(&format!(" using {}", stats.join("/")));
        }

        if filter.encounter.is_none() && SourceType::are_all(&filter.sources) {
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
