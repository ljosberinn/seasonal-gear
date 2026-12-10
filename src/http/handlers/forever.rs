use std::collections::BTreeMap;

use laravel::container::Inject;
use laravel::prelude::*;
use laravel::view::View;
use serde::Serialize;

use super::gear::unique;
use crate::gear::forever::{
    FOREVER_CLASSES, ForeverCatalog, ForeverClass, ForeverCounts, ForeverFilter, ForeverStat, GROUPS, Item, MAX_LEVEL,
    OptionGroup, PRIMARY_GROUPS, Threshold, source_label,
};
use crate::gear::{Preview, Slot, plural};
use crate::http::query::Query;
use crate::http::sort::{self, SortHeader};

const PER_PAGE: usize = 100;

pub async fn index(catalog: Inject<ForeverCatalog>, request: Request) -> laravel::Result<View> {
    let query = Query::parse(request.uri().query());
    let filter = filter(&catalog, &query);
    let items = catalog.search(&filter);
    let page = query
        .value("page")
        .and_then(|page| page.parse().ok())
        .filter(|page| *page >= 1)
        .unwrap_or(1);

    Ok(view(
        "forever.index",
        Page::new(&catalog, &filter, &items, page, &query, request.path()),
    ))
}

/// Unknown and out-of-range values are left out, like on the gear page.
fn filter(catalog: &ForeverCatalog, query: &Query) -> ForeverFilter {
    let number = |name: &str| query.value(name).and_then(|value| value.parse::<u32>().ok());
    let level = |name: &str| number(name).filter(|level| (1..=MAX_LEVEL).contains(level));
    let item_level = |name: &str| number(name).filter(|level| *level >= 1);
    let (min_level, max_level) = range(level("min_level"), level("max_level"));
    let (min_item_level, max_item_level) = range(item_level("min_item_level"), item_level("max_item_level"));

    ForeverFilter {
        class: query.value("class").and_then(ForeverClass::find),
        slot: query.value("slot").and_then(Slot::from_value),
        min_level,
        max_level,
        min_item_level,
        max_item_level,
        stats: unique(
            query
                .list("stats")
                .unwrap_or_default()
                .into_iter()
                .filter_map(ForeverStat::find),
        ),
        effect: query
            .value("effect")
            .filter(|option| catalog.has_effect_option(option))
            .map(Threshold::parse),
        bonus: query
            .value("bonus")
            .filter(|option| catalog.has_bonus_option(option))
            .map(Threshold::parse),
        source: query
            .value("source")
            .filter(|option| catalog.has_source_option(option))
            .map(str::to_owned),
        sort: sort::parse(query),
    }
}

/// Bounds typed the wrong way round still mean a range.
fn range(low: Option<u32>, high: Option<u32>) -> (Option<u32>, Option<u32>) {
    match (low, high) {
        (Some(low), Some(high)) if low > high => (Some(high), Some(low)),
        bounds => bounds,
    }
}

/// Text and dot colors of the main stats, as full class strings so Tailwind picks them up.
/// Stamina stays uncolored.
fn stat_color(key: &str) -> Option<(&'static str, &'static str)> {
    match key {
        "agi" => Some(("text-yellow-700 dark:text-yellow-400", "bg-yellow-500")),
        "int" => Some(("text-blue-600 dark:text-blue-400", "bg-blue-500")),
        "spi" => Some(("text-sky-700 dark:text-sky-300", "bg-sky-300")),
        "str" => Some(("text-amber-800 dark:text-amber-600", "bg-amber-800")),
        _ => None,
    }
}

#[derive(Serialize)]
struct Page {
    title: &'static str,
    build: String,
    preview: Preview,
    class_options: Vec<ClassOption>,
    form_action: String,
    class: Option<&'static str>,
    any_slot_count: u32,
    slot_active: bool,
    slots: Vec<SelectOption>,
    any_source_count: u32,
    source_active: bool,
    source_groups: Vec<SelectGroup>,
    any_effect_count: u32,
    effect_active: bool,
    effect_groups: Vec<SelectGroup>,
    any_bonus_count: u32,
    bonus_active: bool,
    bonus_groups: Vec<SelectGroup>,
    ranges: [Range; 2],
    reset_href: Option<String>,
    any_stats: Chip,
    stat_rows: Vec<StatRow>,
    more_stat_rows: Vec<StatRow>,
    shows_more_stats: bool,
    total: String,
    showing: Option<String>,
    sort: Option<String>,
    /// Every slot table shares them, as the order applies within each slot.
    sort_headers: BTreeMap<&'static str, SortHeader>,
    sections: Vec<Section>,
    pagination: Option<Pagination>,
}

#[derive(Serialize)]
struct ClassOption {
    href: String,
    label: &'static str,
    active: bool,
    icon: &'static str,
    color: Option<&'static str>,
}

#[derive(Serialize)]
struct SelectOption {
    value: String,
    label: String,
    count: u32,
    selected: bool,
    /// Thresholds sit indented under their category.
    indented: bool,
}

#[derive(Serialize)]
struct SelectGroup {
    label: String,
    options: Vec<SelectOption>,
}

#[derive(Serialize)]
struct Range {
    legend: &'static str,
    /// The inputs submit as `min_{name}` and `max_{name}`.
    name: &'static str,
    id: &'static str,
    min: u32,
    /// `None` leaves the range open-ended.
    max: Option<u32>,
    low: Option<u32>,
    high: Option<u32>,
}

#[derive(Serialize)]
struct Chip {
    href: String,
    active: bool,
    count: u32,
}

#[derive(Serialize)]
struct StatRow {
    label: &'static str,
    chips: Vec<StatChip>,
}

#[derive(Serialize)]
struct StatChip {
    key: &'static str,
    label: &'static str,
    active: bool,
    count: u32,
    dot: Option<&'static str>,
    class: &'static str,
}

#[derive(Serialize)]
struct Section {
    label: &'static str,
    shows_type: bool,
    shows_source: bool,
    rows: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    id: u32,
    name: String,
    name_class: String,
    type_label: &'static str,
    source: Option<String>,
    item_level: u32,
    required_level: String,
    stats: Vec<StatText>,
    effects: Vec<String>,
    effects_class: &'static str,
}

#[derive(Serialize)]
struct StatText {
    text: String,
    class: String,
}

#[derive(Serialize)]
struct Pagination {
    previous: Option<String>,
    next: Option<String>,
    current: usize,
    last: usize,
}

impl Page {
    fn new(
        catalog: &ForeverCatalog,
        filter: &ForeverFilter,
        items: &[&Item],
        page: usize,
        query: &Query,
        path: &str,
    ) -> Self {
        let counts = catalog.counts(filter);
        // Laravel leaves empty parameters out of the links it builds from the query
        let query = query.without_empty();
        let total = items.len();
        let last_page = total.div_ceil(PER_PAGE).max(1);
        let has_pages = page != 1 || page < last_page;
        let shown: Vec<&Item> = items
            .iter()
            .skip((page - 1) * PER_PAGE)
            .take(PER_PAGE)
            .copied()
            .collect();
        let first_item = (!shown.is_empty()).then(|| (page - 1) * PER_PAGE + 1);
        let page_url = |page: usize| query.clone().with("page", page).url(path);
        let shows_more_stats = filter.stats.iter().any(|stat| !PRIMARY_GROUPS.contains(&stat.group));
        let stat_rows = |primary: bool| -> Vec<StatRow> {
            GROUPS
                .into_iter()
                .filter(|(group, _)| PRIMARY_GROUPS.contains(group) == primary)
                .map(|(group, label)| stat_row(group, label, filter, &counts))
                .collect()
        };

        Self {
            title: "WoW Forever",
            build: catalog.build.clone(),
            preview: Preview::forever(filter, total),
            class_options: class_options(filter, &query, path),
            form_action: laravel::url::to("/forever"),
            class: filter.class.map(|class| class.key),
            any_slot_count: counts.any_slot,
            slot_active: filter.slot.is_some(),
            slots: Slot::ALL
                .into_iter()
                .map(|slot| SelectOption {
                    value: slot.value().to_owned(),
                    label: slot.label().to_owned(),
                    count: counts.slots.get(&slot).copied().unwrap_or_default(),
                    selected: filter.slot == Some(slot),
                    indented: false,
                })
                .collect(),
            any_source_count: counts.any_source,
            source_active: filter.source.is_some(),
            source_groups: select_groups(catalog.source_options(), &counts.sources, filter.source.as_deref()),
            any_effect_count: counts.any_effect,
            effect_active: filter.effect.is_some(),
            effect_groups: select_groups(
                catalog.effect_options(),
                &counts.effects,
                filter.effect.as_ref().map(|picked| picked.option.as_str()),
            ),
            any_bonus_count: counts.any_bonus,
            bonus_active: filter.bonus.is_some(),
            bonus_groups: select_groups(
                catalog.bonus_options(),
                &counts.bonuses,
                filter.bonus.as_ref().map(|picked| picked.option.as_str()),
            ),
            ranges: [
                Range {
                    legend: "Required Level",
                    name: "level",
                    id: "level",
                    min: 1,
                    max: Some(MAX_LEVEL),
                    low: filter.min_level,
                    high: filter.max_level,
                },
                Range {
                    legend: "Item Level",
                    name: "item_level",
                    id: "item-level",
                    min: 1,
                    max: None,
                    low: filter.min_item_level,
                    high: filter.max_item_level,
                },
            ],
            reset_href: (!filter.is_empty()).then(|| laravel::url::to("/forever")),
            any_stats: Chip {
                href: query.without(&["stats", "page"]).url(path),
                active: filter.stats.is_empty(),
                count: counts.any_stat,
            },
            stat_rows: stat_rows(true),
            more_stat_rows: stat_rows(false),
            shows_more_stats,
            total: format!("{total} {}", plural("item", u32::try_from(total).unwrap_or(u32::MAX))),
            showing: has_pages.then(|| {
                let (first, last) = first_item.map_or_else(Default::default, |first| {
                    (first.to_string(), (first + shown.len() - 1).to_string())
                });
                format!("{first}–{last}")
            }),
            sort: filter.sort.map(|sort| sort.value()),
            sort_headers: sort::headers(filter.sort, &query, path),
            sections: sections(&shown, filter, catalog),
            pagination: has_pages.then(|| Pagination {
                previous: (page > 1).then(|| page_url(page - 1)),
                next: (page < last_page).then(|| page_url(page + 1)),
                current: page,
                last: last_page,
            }),
        }
    }
}

fn class_options(filter: &ForeverFilter, query: &Query, path: &str) -> Vec<ClassOption> {
    let query = query.without(&["page"]);
    let mut classes: Vec<_> = FOREVER_CLASSES.iter().collect();
    classes.sort_by_key(|class| class.class().name);

    let all = ClassOption {
        href: query.without(&["class"]).url(path),
        label: "All",
        active: filter.class.is_none(),
        icon: "inv_misc_questionmark",
        color: None,
    };

    std::iter::once(all)
        .chain(classes.into_iter().map(|forever_class| {
            let class = forever_class.class();

            ClassOption {
                href: query.clone().with("class", class.key).url(path),
                label: class.name,
                active: filter.class.is_some_and(|picked| picked.key == class.key),
                icon: class.icon,
                color: Some(class.color),
            }
        }))
        .collect()
}

fn select_groups(
    groups: &[OptionGroup],
    counts: &std::collections::HashMap<String, u32>,
    picked: Option<&str>,
) -> Vec<SelectGroup> {
    groups
        .iter()
        .map(|group| SelectGroup {
            label: group.label.clone(),
            options: group
                .options
                .iter()
                .map(|option| SelectOption {
                    value: option.value.clone(),
                    label: option.label.clone(),
                    count: counts.get(&option.value).copied().unwrap_or_default(),
                    selected: picked == Some(option.value.as_str()),
                    indented: option.value.contains(':'),
                })
                .collect(),
        })
        .collect()
}

fn stat_row(group: &str, label: &'static str, filter: &ForeverFilter, counts: &ForeverCounts) -> StatRow {
    StatRow {
        label,
        chips: ForeverStat::all()
            .filter(|stat| stat.group == group)
            .map(|stat| {
                let active = filter.stats.contains(&stat);
                let count = counts.stats.get(stat.key).copied().unwrap_or_default();

                StatChip {
                    key: stat.key,
                    label: stat.chip_label,
                    active,
                    count,
                    dot: stat_color(stat.key).map(|(_, dot)| dot),
                    class: if !active && count == 0 { "border-dashed" } else { "" },
                }
            })
            .collect(),
    }
}

fn sections(items: &[&Item], filter: &ForeverFilter, catalog: &ForeverCatalog) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();

    for item in items {
        let row = row(item, filter, catalog);

        match sections.last_mut() {
            Some(section) if section.label == item.slot.label() => section.rows.push(row),
            _ => sections.push(Section {
                label: item.slot.label(),
                shows_type: false,
                shows_source: false,
                rows: vec![row],
            }),
        }
    }

    for section in &mut sections {
        section.shows_type = section.rows.iter().any(|row| !row.type_label.is_empty());
        section.shows_source = section.rows.iter().any(|row| row.source.is_some());
    }

    sections
}

fn row(item: &Item, filter: &ForeverFilter, catalog: &ForeverCatalog) -> Row {
    let quality = match item.quality {
        5 => " text-orange-600 dark:text-orange-400",
        4 => " text-purple-700 dark:text-purple-400",
        3 => " text-blue-700 dark:text-blue-400",
        2 => " text-green-700 dark:text-green-400",
        _ => "",
    };

    Row {
        id: item.id,
        name: item.name.clone(),
        name_class: format!("font-medium group-hover:underline{quality}"),
        type_label: item.type_label(),
        source: source_label(item),
        item_level: item.item_level,
        required_level: match item.required_level {
            0 => "—".to_owned(),
            level => level.to_string(),
        },
        stats: item
            .stats
            .iter()
            .filter_map(|(key, value)| {
                let stat = ForeverStat::find(key)?;
                let picked = filter.stats.contains(&stat);
                let color = stat_color(key).map(|(text, _)| text);
                let mut classes = vec!["whitespace-nowrap"];

                if picked {
                    classes.push("font-semibold");
                }

                if *value < 0 {
                    classes.push("text-red-600 dark:text-red-400");
                }

                if *value > 0 {
                    match color {
                        Some(color) => classes.push(color),
                        None if picked => classes.push("text-teal-700 dark:text-teal-400"),
                        None => {}
                    }
                }

                Some(StatText {
                    text: stat.format(*value, &catalog.ratings_per_percent),
                    class: classes.join(" "),
                })
            })
            .collect(),
        effects: item
            .effects
            .iter()
            .map(|effect| {
                let trigger = match effect.trigger.as_str() {
                    "use" => "Use",
                    "equip" => "Equip",
                    "hit" => "Chance on hit",
                    trigger => trigger,
                };
                format!("{trigger}: {}", effect.text)
            })
            .collect(),
        effects_class: if item.stats.is_empty() {
            "text-green-700 dark:text-green-400"
        } else {
            "text-green-700 dark:text-green-400 mt-1"
        },
    }
}
