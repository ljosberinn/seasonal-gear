use std::collections::BTreeMap;

use laravel::OrAbort;
use laravel::axum::Extension;
use laravel::container::Inject;
use laravel::prelude::*;
use laravel::view::View;
use serde::Serialize;

use crate::gear::classes::{CLASSES, Class, Spec};
use crate::gear::{
    Counts, Found, GameVersion, GearCatalog, GearCatalogs, GearColumn, GearFilter, ItemSetFilter, Preview,
    SECONDARY_STATS, Slot, SourceType,
};
use crate::http::query::Query;
use crate::http::sort::{self, SortHeader};

pub async fn index(
    Extension(version): Extension<GameVersion>,
    catalogs: Inject<GearCatalogs>,
    Params((class, spec)): Params<(Option<String>, Option<String>)>,
    request: Request,
) -> laravel::Result<View> {
    let catalog = catalogs.get(version).or_abort(404)?;
    let class = class.map(|key| Class::find(&key).or_abort(404)).transpose()?;
    let spec = spec
        .map(|key| class.and_then(|class| class.spec(&key)).or_abort(404))
        .transpose()?;
    let query = Query::parse(request.uri().query());
    let filter = filter(catalog, &query, class, spec);
    let items = catalog.search(&filter);

    Ok(view(
        "gear.index",
        Page::new(catalog, &filter, spec, &items, &query, version, request.path()),
    ))
}

/// Unknown values are left out, so shared links keep working after a dataset update drops an option.
fn filter(
    catalog: &GearCatalog,
    query: &Query,
    class: Option<&'static Class>,
    spec: Option<&'static Spec>,
) -> GearFilter {
    let requested_sources: Option<Vec<SourceType>> = query
        .list("sources")
        .map(|sources| unique(sources.into_iter().filter_map(SourceType::from_key)));

    let slot = query.value("slot").and_then(Slot::from_value);

    GearFilter {
        stats: unique(
            query
                .list("stats")
                .unwrap_or_default()
                .into_iter()
                .filter_map(|stat| SECONDARY_STATS.into_iter().find(|known| *known == stat)),
        ),
        class,
        specs: spec.into_iter().collect(),
        track: query
            .value("track")
            .filter(|track| catalog.tracks().contains_key(*track))
            .map(str::to_owned),
        item_set: match query.value("set") {
            Some("any") => Some(ItemSetFilter::Any),
            set => set
                .and_then(|set| set.parse().ok())
                .filter(|id| catalog.item_sets().contains_key(id))
                .map(ItemSetFilter::Id),
        },
        // only with an explicit raid source: unticking Raid leaves the boss in the form, and unticking
        // every source falls back to the defaults
        encounter: query
            .value("encounter")
            .and_then(|encounter| encounter.parse().ok())
            .filter(|encounter| catalog.raid_encounters().contains_key(encounter))
            .filter(|_| {
                requested_sources
                    .as_ref()
                    .is_some_and(|sources| sources.contains(&SourceType::Raid))
            }),
        sources: requested_sources
            .filter(|sources| !sources.is_empty())
            .unwrap_or_else(|| SourceType::DEFAULTS.to_vec()),
        above_cap: query.value("above_cap") == Some("1"),
        // a picked slot hides the slot and type columns, which would leave no header to undo the order
        sort: sort::parse(query).filter(|sort| slot.is_none() || sort.column == GearColumn::Item),
        slot,
    }
}

pub(super) fn unique<T: PartialEq>(values: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut unique = Vec::new();

    for value in values {
        if !unique.contains(&value) {
            unique.push(value);
        }
    }

    unique
}

#[derive(Serialize)]
struct Page {
    title: Option<String>,
    build: String,
    preview: Preview,
    season: String,
    class_options: Vec<NavOption>,
    spec_options: Vec<NavOption>,
    form_action: String,
    all_sources: Card,
    source_cards: Vec<SourceCard>,
    slots: Vec<SelectOption>,
    any_slot_count: u32,
    slot_active: bool,
    any_stats: Card,
    stats: Vec<StatChip>,
    reset_href: Option<String>,
    tracks: Vec<SelectOption>,
    track_active: bool,
    item_set_active: bool,
    any_item_set_count: u32,
    has_item_set_count: u32,
    has_item_set_selected: bool,
    item_set_groups: Vec<ItemSetGroup>,
    above_cap: Chip,
    archon: Option<Archon>,
    export_name: String,
    export_rows: Vec<ExportRow>,
    sort: Option<String>,
    sort_headers: BTreeMap<&'static str, SortHeader>,
    shows_slot: bool,
    shows_type: bool,
    rows: Vec<Row>,
}

#[derive(Serialize)]
struct NavOption {
    href: String,
    label: &'static str,
    /// Without a spec row on wider screens, the active class card names the picked spec.
    card_label: &'static str,
    active: bool,
    icon: &'static str,
    card_icon: &'static str,
    color: Option<&'static str>,
    specs: Vec<NavOption>,
}

#[derive(Serialize)]
struct Card {
    href: String,
    label: String,
    active: bool,
    count: u32,
    icon: Option<String>,
}

#[derive(Serialize)]
struct SourceCard {
    key: &'static str,
    label: String,
    active: bool,
    count: u32,
    icon: Option<String>,
    /// The raid card's boss flyout.
    encounters: Option<EncounterFlyout>,
}

#[derive(Serialize)]
struct EncounterFlyout {
    selected: Option<i64>,
    all: Card,
    raids: Vec<RaidGroup>,
}

#[derive(Serialize)]
struct RaidGroup {
    id: i64,
    name: String,
    encounters: Vec<Card>,
}

#[derive(Serialize)]
struct SelectOption {
    value: String,
    label: String,
    selected: bool,
}

#[derive(Serialize)]
struct Chip {
    active: bool,
    count: u32,
}

#[derive(Serialize)]
struct StatChip {
    key: &'static str,
    active: bool,
    count: u32,
}

#[derive(Serialize)]
struct ItemSetGroup {
    label: &'static str,
    options: Vec<SelectOption>,
}

#[derive(Serialize)]
struct Archon {
    href: String,
    art: String,
    spec_name: String,
    color: &'static str,
}

#[derive(Serialize)]
struct ExportRow {
    id: u32,
    name: String,
    slot: &'static str,
    /// The upgrade rank's item level, which the Wowhead tooltip links render at.
    max_itemlevel: Option<u32>,
}

#[derive(Serialize)]
pub(super) struct Row {
    href: String,
    wowhead: Option<String>,
    name: String,
    quality: u32,
    embellished: bool,
    item_set: Option<ItemSetLink>,
    slot: &'static str,
    #[serde(rename = "type")]
    type_label: &'static str,
    choice: Option<&'static str>,
    secondaries: Vec<RankedStat>,
    /// Such as "+54 Chronosurge, +56 Vigilance".
    bonus_stats: String,
    extras: String,
    sources: Vec<SourceCell>,
    collect: Collect,
}

/// What resources/js/collection.js stores for a collected row.
#[derive(Serialize)]
pub(super) struct Collect {
    /// One per upgrade rank, so an item's Hero and Myth versions are collected apart. Crafted items
    /// use one reagent bonus list on every track, so the item level tells them apart.
    key: String,
    slot: &'static str,
    /// A simc item line without its slot, such as `,id=1,bonus_id=2/3,ilevel=334`.
    simc: String,
}

#[derive(Serialize)]
pub(super) struct ItemSetLink {
    name: String,
    href: String,
}

#[derive(Serialize)]
pub(super) struct RankedStat {
    stat: String,
    relation: Option<&'static str>,
    highlighted: bool,
}

#[derive(Serialize)]
pub(super) struct SourceCell {
    icon: Option<String>,
    label: String,
    instance: Option<String>,
}

impl Page {
    fn new(
        catalog: &GearCatalog,
        filter: &GearFilter,
        spec: Option<&'static Spec>,
        items: &[Found<'_>],
        query: &Query,
        version: GameVersion,
        path: &str,
    ) -> Self {
        let class = filter.class;
        let counts = catalog.counts(filter);
        let shown_sources = catalog.source_types();
        let item_sets = catalog.item_sets();
        let raid_encounters = catalog.raid_encounters();
        let encounter_icons = catalog.encounter_icons();
        let icon_of = |encounter: Option<i64>| {
            encounter
                .and_then(|id| encounter_icons.get(&id))
                .map(|icon| (*icon).to_owned())
        };
        let base = format!("/{}", version.value());
        let form_path = match (class, spec) {
            (Some(class), Some(spec)) => format!("{base}/{}/{}", class.key, spec.key),
            (Some(class), None) => format!("{base}/{}", class.key),
            (None, _) => base.clone(),
        };
        let sources_url = |sources: &[SourceType], encounter: Option<i64>| {
            let leading = Query::default().push_list("sources", sources.iter().map(|source| source.key()));
            let leading = match encounter {
                Some(encounter) => leading.push("encounter", encounter),
                None => leading,
            };

            leading.and(query.without(&["sources", "encounter"])).url(&form_path)
        };
        let sources_active = |source: SourceType| filter.sources.contains(&source);
        let raids = catalog.raids();
        let mut encounter_flyout = (!raids.is_empty()).then(|| EncounterFlyout {
            selected: filter.encounter,
            all: Card {
                href: sources_url(
                    &SourceType::ALL
                        .into_iter()
                        .filter(|source| sources_active(*source) || source.drops_from_bosses())
                        .collect::<Vec<_>>(),
                    None,
                ),
                label: "All Encounters".to_owned(),
                active: filter.encounter.is_none() && sources_active(SourceType::Raid),
                count: counts.any_encounter,
                icon: None,
            },
            raids: raids
                .into_iter()
                .map(|raid| RaidGroup {
                    id: raid.instance_id,
                    name: raid.name,
                    encounters: raid
                        .encounters
                        .into_iter()
                        .map(|(id, name)| Card {
                            href: sources_url(&[SourceType::Raid, SourceType::Tier], Some(id)),
                            label: name,
                            active: filter.encounter == Some(id),
                            count: counts.encounters.get(&id).copied().unwrap_or(0),
                            icon: icon_of(Some(id)),
                        })
                        .collect(),
                })
                .collect(),
        });

        Self {
            title: match (class, spec) {
                (Some(class), Some(spec)) => Some(format!("{} {}", spec.name, class.name)),
                (Some(class), None) => Some(class.name.to_owned()),
                (None, _) => None,
            },
            build: catalog.build.clone(),
            preview: Preview::gear(
                filter,
                items.len(),
                spec,
                &catalog.season.name,
                &item_sets,
                &raid_encounters,
                &shown_sources,
            ),
            season: catalog.season.name.clone(),
            class_options: class_options(&base, query, class, spec),
            spec_options: class
                .map(|class| spec_options(&base, query, class, Some(class), spec))
                .unwrap_or_default(),
            form_action: laravel::url::to(&form_path),
            all_sources: Card {
                href: sources_url(&SourceType::ALL, None),
                label: "All Sources".to_owned(),
                active: filter.encounter.is_none() && SourceType::are_all(&filter.sources, &shown_sources),
                count: counts.any_source,
                icon: None,
            },
            source_cards: shown_sources
                .iter()
                .copied()
                .map(|source| {
                    let encounters = (source == SourceType::Raid).then(|| encounter_flyout.take()).flatten();
                    // picking a boss shows only its loot, tier pieces from its tokens included
                    let picked = filter.encounter.filter(|_| encounters.is_some());

                    SourceCard {
                        key: source.key(),
                        label: picked
                            .and_then(|encounter| raid_encounters.get(&encounter).cloned())
                            .unwrap_or_else(|| source.label().to_owned()),
                        active: sources_active(source),
                        count: counts.sources.get(&source).copied().unwrap_or(0),
                        icon: icon_of(picked),
                        encounters,
                    }
                })
                .collect(),
            slots: Slot::ALL
                .into_iter()
                .map(|slot| SelectOption {
                    value: slot.value().to_owned(),
                    label: format!("{} ({})", slot.label(), counts.slots.get(&slot).copied().unwrap_or(0)),
                    selected: filter.slot == Some(slot),
                })
                .collect(),
            any_slot_count: counts.any_slot,
            slot_active: filter.slot.is_some(),
            any_stats: Card {
                href: query.without(&["stats"]).url(path),
                label: "Any Stats".to_owned(),
                active: filter.stats.is_empty(),
                count: counts.any_stat,
                icon: None,
            },
            stats: SECONDARY_STATS
                .into_iter()
                .map(|stat| StatChip {
                    key: stat,
                    active: filter.stats.contains(&stat),
                    count: counts.stats.get(stat).copied().unwrap_or(0),
                })
                .collect(),
            reset_href: has_filters(filter).then(|| laravel::url::to(&form_path)),
            tracks: catalog
                .tracks()
                .iter()
                .map(|(key, name)| SelectOption {
                    value: key.clone(),
                    label: name.clone(),
                    selected: filter.track.as_ref() == Some(key),
                })
                .collect(),
            track_active: filter.track.is_some(),
            item_set_active: filter.item_set.is_some(),
            any_item_set_count: counts.any_item_set,
            has_item_set_count: counts.has_item_set,
            has_item_set_selected: filter.item_set == Some(ItemSetFilter::Any),
            item_set_groups: item_set_groups(catalog, filter, &counts, &item_sets),
            above_cap: Chip {
                active: filter.above_cap,
                count: counts.above_cap,
            },
            archon: class.zip(spec).map(|(class, spec)| archon(class, spec)),
            export_name: [
                "seasonal-gear",
                class.map_or("", |class| class.key),
                spec.map_or("", |spec| spec.key),
            ]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("-"),
            export_rows: items
                .iter()
                .map(|found| ExportRow {
                    id: found.item.id,
                    name: found.item.name.clone(),
                    slot: found.item.slot.export_key(),
                    max_itemlevel: found.rank.map(|rank| rank.item_level),
                })
                .collect(),
            sort: filter.sort.map(|sort| sort.value()),
            sort_headers: sort::headers(filter.sort, query, path),
            shows_slot: filter.slot.is_none(),
            // a picked slot already implies the type, and slots like neck or back have none
            shows_type: filter.slot.is_none() && items.iter().any(|found| !found.item.type_label().is_empty()),
            rows: items
                .iter()
                .map(|found| {
                    // slot, stats, other sources and a boss would hide pieces of the set
                    let item_set_url = |id: u32| {
                        Query::default()
                            .push("set", id)
                            .push_list("sources", SourceType::ALL.iter().map(|source| source.key()))
                            .and(query.without(&["set", "sources", "slot", "stats", "encounter", "above_cap"]))
                            .url(&form_path)
                    };

                    row(
                        found,
                        catalog.wowhead_path.as_deref(),
                        &filter.stats,
                        item_set_url,
                        &icon_of,
                    )
                })
                .collect(),
        }
    }
}

fn has_filters(filter: &GearFilter) -> bool {
    filter.slot.is_some()
        || filter.track.is_some()
        || filter.item_set.is_some()
        || filter.encounter.is_some()
        || filter.above_cap
        || !filter.stats.is_empty()
        || !SourceType::are_defaults(&filter.sources)
}

fn class_options(base: &str, query: &Query, class: Option<&Class>, spec: Option<&Spec>) -> Vec<NavOption> {
    let mut classes: Vec<&'static Class> = CLASSES.iter().collect();
    classes.sort_by_key(|class| class.name);

    let all = NavOption {
        href: query.url(base),
        label: "All Classes",
        card_label: "All Classes",
        active: class.is_none(),
        icon: "inv_misc_questionmark",
        card_icon: "inv_misc_questionmark",
        color: None,
        specs: Vec::new(),
    };

    std::iter::once(all)
        .chain(classes.into_iter().map(|option| {
            let active = class.is_some_and(|class| class.key == option.key);
            let picked_spec = spec.filter(|_| active);

            NavOption {
                href: query.url(&format!("{base}/{}", option.key)),
                label: option.name,
                card_label: picked_spec.map_or(option.name, |spec| spec.name),
                active,
                icon: option.icon,
                card_icon: picked_spec.map_or(option.icon, |spec| spec.icon),
                color: Some(option.color),
                specs: spec_options(base, query, option, class, spec),
            }
        }))
        .collect()
}

fn spec_options(
    base: &str,
    query: &Query,
    option: &'static Class,
    class: Option<&Class>,
    spec: Option<&Spec>,
) -> Vec<NavOption> {
    let is_class = class.is_some_and(|class| class.key == option.key);
    let link = |href: String, label: &'static str, active: bool, icon: &'static str| NavOption {
        href,
        label,
        card_label: label,
        active,
        icon,
        card_icon: icon,
        color: Some(option.color),
        specs: Vec::new(),
    };

    std::iter::once(link(
        query.url(&format!("{base}/{}", option.key)),
        "All Specs",
        is_class && spec.is_none(),
        option.icon,
    ))
    .chain(option.specs.iter().map(|option_spec| {
        link(
            query.url(&format!("{base}/{}/{}", option.key, option_spec.key)),
            option_spec.name,
            is_class && spec.is_some_and(|spec| spec.key == option_spec.key),
            option_spec.icon,
        )
    }))
    .collect()
}

/// Most sets are another class's tier, which only clutters the list; the rest lead so they stay in view.
fn item_set_groups(
    catalog: &GearCatalog,
    filter: &GearFilter,
    counts: &Counts,
    item_sets: &indexmap::IndexMap<u32, &str>,
) -> Vec<ItemSetGroup> {
    let class_set_ids = catalog.class_set_ids();
    let option = |(id, name): (&u32, &&str)| SelectOption {
        value: id.to_string(),
        label: format!("{name} ({})", counts.item_sets.get(id).copied().unwrap_or(0)),
        selected: filter.item_set == Some(ItemSetFilter::Id(*id)),
    };
    let (class_sets, other_sets): (Vec<_>, Vec<_>) = item_sets
        .iter()
        .filter(|(id, _)| {
            counts.item_sets.get(*id).is_some_and(|count| *count > 0)
                || filter.item_set == Some(ItemSetFilter::Id(**id))
        })
        .partition(|(id, _)| class_set_ids.contains(*id));

    [("Sets", other_sets), ("Class Sets", class_sets)]
        .into_iter()
        .filter(|(_, sets)| !sets.is_empty())
        .map(|(label, sets)| ItemSetGroup {
            label,
            options: sets.into_iter().map(option).collect(),
        })
        .collect()
}

fn archon(class: &Class, spec: &Spec) -> Archon {
    // rpglogs numbers spec art by in-game spec order, which `CLASSES` follows
    let number = class
        .specs
        .iter()
        .position(|option| option.key == spec.key)
        .unwrap_or(0)
        + 1;

    Archon {
        href: format!(
            "https://www.archon.gg/wow/builds/{}/{}/mythic-plus/overview/10/all-dungeons/this-week?utm_source=seasonal-gear",
            spec.key, class.key
        ),
        art: format!(
            "https://assets.rpglogs.com/img/warcraft/builds/specs/{}-{number}.jpg",
            class.key.replace('-', "")
        ),
        spec_name: format!("{} {}", spec.name, class.name),
        color: class.color,
    }
}

pub(super) fn row(
    found: &Found<'_>,
    wowhead_path: Option<&str>,
    highlighted: &[&str],
    item_set_url: impl Fn(u32) -> String,
    icon_of: &impl Fn(Option<i64>) -> Option<String>,
) -> Row {
    let item = found.item;
    let wowhead = item.wowhead_params(found.rank);
    let crafted = found
        .sources
        .iter()
        .any(|source| source.kind == Some(SourceType::Crafted));
    let path = wowhead_path.map(|path| format!("{path}/")).unwrap_or_default();
    let extras: Vec<String> = [
        match item.sockets {
            0 => None,
            1 => Some("1 Socket".to_owned()),
            sockets => Some(format!("{sockets} Sockets")),
        },
        item.on_use.then(|| "On Use".to_owned()),
        item.on_equip.then(|| "On Equip".to_owned()),
    ]
    .into_iter()
    .flatten()
    .collect();

    Row {
        href: format!(
            "https://www.wowhead.com/{path}item={}{}",
            item.id,
            wowhead.as_ref().map(|params| format!("?{params}")).unwrap_or_default()
        ),
        wowhead,
        name: item.name.clone(),
        quality: item.quality,
        embellished: item.embellished,
        item_set: item.item_set.as_ref().map(|set| ItemSetLink {
            name: set.name.clone(),
            href: item_set_url(set.id),
        }),
        slot: item.slot.label(),
        type_label: item.type_label(),
        // crafters pick these secondaries through reagents, while drops roll them
        choice: item
            .choice_stats
            .then_some(if crafted { "Your Choice" } else { "Random" }),
        secondaries: item
            .ranked_secondaries()
            .into_iter()
            .map(|(stat, relation)| RankedStat {
                stat: stat.to_owned(),
                relation: relation.map(|relation| relation.symbol()),
                highlighted: highlighted.contains(&stat),
            })
            .collect(),
        bonus_stats: item
            .bonus_stats
            .iter()
            .map(|stat| format!("+{} {}", stat.amount, stat.name))
            .collect::<Vec<_>>()
            .join(", "),
        extras: extras.join(" | "),
        sources: found
            .sources
            .iter()
            .map(|source| SourceCell {
                icon: icon_of(source.encounter_id),
                // without a boss, the source type (Tier Set, World, Crafted, …) is the most specific source
                label: source
                    .encounter
                    .clone()
                    .unwrap_or_else(|| source.kind.map(SourceType::label).unwrap_or_default().to_owned()),
                instance: source.instance.clone(),
            })
            .collect(),
        collect: collect(found, crafted),
    }
}

fn collect(found: &Found<'_>, crafted: bool) -> Collect {
    let item = found.item;
    let bonus_lists = item.bonus_lists(found.rank);
    let mut simc = format!(",id={}", item.id);

    if !bonus_lists.is_empty() {
        let bonus_ids: Vec<String> = bonus_lists.iter().map(u32::to_string).collect();
        simc.push_str(&format!(",bonus_id={}", bonus_ids.join("/")));
    }

    // crafted reagent lists don't set the item level, so it's always spelled out
    if let Some(rank) = found.rank {
        simc.push_str(&format!(",ilevel={}", rank.item_level));
    }

    if crafted {
        simc.push_str(",crafting_quality=5");
    }

    Collect {
        key: format!("{}:{}", item.id, found.rank.map_or(0, |rank| rank.item_level)),
        slot: item.slot.export_key(),
        simc,
    }
}
