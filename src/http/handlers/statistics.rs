use laravel::OrAbort;
use laravel::axum::Extension;
use laravel::container::Inject;
use laravel::prelude::*;
use laravel::view::View;
use serde::Serialize;

use super::gear::{Row, row};
use crate::gear::classes::{Class, Spec};
use crate::gear::statistics::{
    BREAKDOWN_SOURCES, GearStatistics, InstanceRow, PAIRS, Profile, SpecRow, highlights, stat_name,
};
use crate::gear::{GameVersion, GearCatalogs, Preview, SECONDARY_STATS, Slot, SourceType, plural};
use crate::http::query::Query;

/// A share this many points off the overall one gets the full diverging color.
const FULL_DEVIATION: f64 = 0.2;

const ARMOR_TYPES: [&str; 4] = ["Cloth", "Leather", "Mail", "Plate"];

pub async fn index(
    Extension(version): Extension<GameVersion>,
    catalogs: Inject<GearCatalogs>,
) -> laravel::Result<View> {
    let catalog = catalogs.get(version).or_abort(404)?;
    let links = Links(version);
    let statistics = GearStatistics::new(catalog);
    let (overall, specs, instances) = (statistics.overall(), statistics.specs(), statistics.instances());
    let highlights = highlights(&overall, &specs, &instances);
    let profile = &overall.profile;
    let max_items = specs.iter().map(|spec| spec.profile.items).max().unwrap_or(0).max(1);
    let slots: Vec<Slot> = Slot::ALL
        .into_iter()
        .filter(|slot| specs.iter().any(|spec| spec.coverage(*slot).is_some()))
        .collect();

    Ok(view(
        "statistics.index",
        IndexPage {
            title: "Statistics",
            build: catalog.build.clone(),
            preview: Preview::statistics(profile, specs.len(), &catalog.season.name),
            season: catalog.season.name.clone(),
            highlights: HighlightsView {
                items: highlights.items.map(|(fewest, most)| ItemsHighlight {
                    fewest: links.spec_chip(fewest.class, fewest.spec),
                    fewest_items: fewest.profile.items,
                    most: links.spec_chip(most.class, most.spec),
                    most_items: most.profile.items,
                }),
                stats: highlights.stats.map(|stats| StatsHighlight {
                    rarest: stats.rarest,
                    rarest_percent: percent(stats.rarest_share),
                    commonest: stats.commonest,
                    commonest_percent: percent(stats.commonest_share),
                }),
                gaps: highlights.gaps.map(|gaps| GapsHighlight {
                    specs: gaps.specs,
                    of: count_of("spec", gaps.of as u32),
                    slot: gaps.slot.value(),
                    slot_label: gaps.slot.label(),
                    slot_specs: count_of("spec", gaps.slot_specs),
                }),
                lean: highlights.lean.map(|lean| LeanHighlight {
                    instance: links.instance_chip(lean.instance),
                    direction: if lean.share > lean.overall {
                        "toward"
                    } else {
                        "away from"
                    },
                    stat: lean.stat,
                    percent: percent(lean.share),
                    overall_percent: percent(lean.overall),
                }),
            },
            stat_bars: bars(
                SECONDARY_STATS.map(|stat| (stat, profile.count(stat), profile.share(stat), 0.5)),
                "Even split",
            ),
            pair_bars: bars(
                PAIRS.map(|pair| (pair, profile.count(pair), profile.share(pair), 1.0 / 6.0)),
                "Even split",
            ),
            breakdown_labels: BREAKDOWN_SOURCES.map(SourceType::label),
            spec_rows: specs
                .iter()
                .map(|spec| SpecTableRow {
                    chip: links.spec_chip(spec.class, spec.spec),
                    items: spec.profile.items,
                    items_width: number(f64::from(spec.profile.items) / f64::from(max_items) * 100.0),
                    by_source: BREAKDOWN_SOURCES.map(|kind| spec.by_source.get(kind)),
                    cells: share_cells(&spec.profile, profile),
                })
                .collect(),
            coverage_slots: slots
                .iter()
                .map(|slot| SlotHeader {
                    value: slot.value(),
                    label: slot.label(),
                })
                .collect(),
            coverage_rows: specs
                .iter()
                .map(|spec| coverage_row(&links, &specs, &slots, spec))
                .collect(),
            instance_rows: instances
                .iter()
                .map(|instance| InstanceTableRow {
                    chip: links.instance_chip(instance),
                    kind: instance.kind.label(),
                    items: instance.profile.items,
                    cells: share_cells(&instance.profile, profile),
                })
                .collect(),
        },
    ))
}

pub async fn spec(
    Extension(version): Extension<GameVersion>,
    catalogs: Inject<GearCatalogs>,
    Params((class, spec)): Params<(String, String)>,
) -> laravel::Result<View> {
    let catalog = catalogs.get(version).or_abort(404)?;
    let class = Class::find(&class).or_abort(404)?;
    let spec = class.spec(&spec).or_abort(404)?;
    let links = Links(version);
    let statistics = GearStatistics::new(catalog);
    let overall = statistics.overall();
    let spec_statistics = statistics.spec(class, spec);
    let profile = &spec_statistics.profile;

    Ok(view(
        "statistics.spec",
        SpecPage {
            title: format!("{} {} Statistics", spec.name, class.name),
            build: catalog.build.clone(),
            preview: Preview::spec_statistics(profile, class, spec),
            spec_icon: spec.icon,
            name: format!("{} {}", spec.name, class.name),
            browse_href: links.gear(class, spec, &Query::default()),
            stat_bars: compared_bars(&SECONDARY_STATS, profile, &overall.profile),
            pair_bars: compared_bars(&PAIRS, profile, &overall.profile),
            breakdown_labels: BREAKDOWN_SOURCES.map(SourceType::label),
            pairs: PAIRS.map(|pair| pair.split('-').collect()),
            slot_rows: spec_statistics
                .slots
                .iter()
                .map(|row| {
                    let query = Query::default().push("slot", row.slot.value());
                    // season content has nothing for an empty slot, so its link opens every source instead
                    let query = if row.items == 0 { with_all_sources(query) } else { query };

                    SpecSlotRow {
                        href: links.gear(class, spec, &query),
                        slot: row.slot.value(),
                        label: row.slot.label(),
                        items: row.items,
                        gap: (row.items == 0).then(|| HeatCell::gap(format!("No season {}", row.slot.label()), None)),
                        by_source: BREAKDOWN_SOURCES.map(|kind| row.by_source.get(kind)),
                        cells: row
                            .pairs
                            .iter()
                            .chain([&row.other])
                            .map(|count| count_cell(*count, row.items))
                            .collect(),
                    }
                })
                .collect(),
        },
    ))
}

pub async fn instance(
    Extension(version): Extension<GameVersion>,
    catalogs: Inject<GearCatalogs>,
    Params(instance): Params<i64>,
) -> laravel::Result<View> {
    let catalog = catalogs.get(version).or_abort(404)?;
    let statistics = GearStatistics::new(catalog);
    let overall = statistics.overall();
    let instance = statistics.instance(instance).or_abort(404)?;
    let profile = &instance.profile;
    let armor_max = instance
        .armor
        .values()
        .flat_map(|types| types.values().copied())
        .max()
        .unwrap_or(0)
        .max(1);
    let has_encounter_icons = instance.encounters.iter().any(|encounter| encounter.icon.is_some());
    let set_url = |id: u32| with_all_sources(Query::default().push("set", id)).url(&format!("/{}", version.value()));

    Ok(view(
        "statistics.instance",
        InstancePage {
            title: format!("{} Statistics", instance.name),
            build: catalog.build.clone(),
            preview: Preview::instance_statistics(profile, &instance.name, instance.icon.as_deref()),
            instance_icon: instance.icon.clone(),
            name: instance.name.clone(),
            kind: instance.kind.label(),
            stat_bars: compared_bars(&SECONDARY_STATS, profile, &overall.profile),
            pair_bars: compared_bars(&PAIRS, profile, &overall.profile),
            encounters: instance
                .encounters
                .iter()
                .map(|encounter| EncounterTableRow {
                    icon: encounter.icon.clone(),
                    placeholder: has_encounter_icons,
                    name: encounter.name.clone(),
                    items: encounter.profile.items,
                    cells: SECONDARY_STATS
                        .iter()
                        .map(|stat| count_cell(encounter.profile.count(stat), encounter.profile.rated))
                        .collect(),
                })
                .collect(),
            armor_types: ARMOR_TYPES,
            armor: (!instance.armor.is_empty()).then(|| {
                Slot::ALL
                    .into_iter()
                    .filter(|slot| slot.is_armor())
                    .map(|slot| ArmorRow {
                        slot: slot.value(),
                        label: slot.label(),
                        cells: ARMOR_TYPES
                            .iter()
                            .map(|armor_type| {
                                let count = instance
                                    .armor
                                    .get(&slot)
                                    .and_then(|types| types.get(armor_type))
                                    .copied()
                                    .unwrap_or(0);

                                if count == 0 {
                                    HeatCell::gap(format!("No {armor_type} {}", slot.label()), None)
                                } else {
                                    HeatCell::scale(
                                        count.to_string(),
                                        f64::from(count) / f64::from(armor_max),
                                        None,
                                        None,
                                    )
                                }
                            })
                            .collect(),
                    })
                    .collect()
            }),
            loot: instance
                .loot
                .iter()
                .map(|group| LootGroupView {
                    icon: group.icon.clone(),
                    name: group.name.clone(),
                    count: count_of("item", group.items.len() as u32),
                    rows: group
                        .items
                        .iter()
                        .map(|found| row(found, catalog.wowhead_path.as_deref(), &[], set_url, &|_| None))
                        .collect(),
                })
                .collect(),
        },
    ))
}

/// Links to a game version's pages.
#[derive(Clone, Copy)]
struct Links(GameVersion);

impl Links {
    fn spec_chip(self, class: &Class, spec: &Spec) -> SpecChip {
        SpecChip {
            href: laravel::url::to(&format!("/{}/statistics/{}/{}", self.0.value(), class.key, spec.key)),
            icon: spec.icon,
            spec_name: spec.name,
            class_name: class.name,
        }
    }

    fn instance_chip(self, instance: &InstanceRow) -> InstanceChip {
        InstanceChip {
            href: laravel::url::to(&format!("/{}/statistics/instances/{}", self.0.value(), instance.id)),
            icon: instance.icon.clone(),
            name: instance.name.clone(),
        }
    }

    fn gear(self, class: &Class, spec: &Spec, query: &Query) -> String {
        query.url(&format!("/{}/{}/{}", self.0.value(), class.key, spec.key))
    }
}

fn with_all_sources(query: Query) -> Query {
    query.push_list("sources", SourceType::ALL.map(SourceType::key))
}

fn coverage_row(links: &Links, specs: &[SpecRow], slots: &[Slot], spec: &SpecRow) -> CoverageRow {
    let (class, spec_config) = (spec.class, spec.spec);

    CoverageRow {
        chip: links.spec_chip(class, spec_config),
        cells: slots
            .iter()
            .map(|slot| {
                let slot_max = specs
                    .iter()
                    .filter_map(|spec| spec.coverage(*slot))
                    .max()
                    .unwrap_or(0)
                    .max(1);
                let query = Query::default().push("slot", slot.value());

                match spec.coverage(*slot) {
                    None => HeatCell::none("–", Some(format!("{} can't use {}", spec_config.name, slot.label()))),
                    Some(0) => HeatCell::gap(
                        format!("No season {} for {} {}", slot.label(), spec_config.name, class.name),
                        Some(links.gear(class, spec_config, &with_all_sources(query))),
                    ),
                    Some(count) => HeatCell::scale(
                        count.to_string(),
                        f64::from(count) / f64::from(slot_max),
                        Some(format!("{count} {} options", slot.label())),
                        Some(links.gear(class, spec_config, &query)),
                    ),
                }
            })
            .collect(),
    }
}

/// How often each secondary shows up in `profile` compared to `overall`.
fn share_cells(profile: &Profile, overall: &Profile) -> Vec<HeatCell> {
    SECONDARY_STATS
        .iter()
        .map(|stat| {
            let share = profile.share(stat);

            HeatCell::diverging(
                format!("{}%", percent(share)),
                (share - overall.share(stat)) / FULL_DEVIATION,
                format!(
                    "{}: {} of {} items, {}% overall",
                    stat_name(stat),
                    profile.count(stat),
                    profile.rated,
                    percent(overall.share(stat))
                ),
            )
        })
        .collect()
}

/// A count out of `total`, or a dot for none.
fn count_cell(count: u32, total: u32) -> HeatCell {
    if count == 0 {
        HeatCell::none("·", None)
    } else {
        HeatCell::scale(
            count.to_string(),
            f64::from(count) / f64::from(total.max(1)),
            None,
            None,
        )
    }
}

fn compared_bars(keys: &[&'static str], profile: &Profile, overall: &Profile) -> Bars {
    bars(
        keys.iter()
            .map(|key| (*key, profile.count(key), profile.share(key), overall.share(key))),
        "All season items",
    )
}

/// Rows of a stat key, its item count, its share and the share the reference tick marks.
fn bars(rows: impl IntoIterator<Item = (&'static str, u32, f64, f64)>, reference_label: &'static str) -> Bars {
    let rows: Vec<(&'static str, u32, f64, f64)> = rows.into_iter().collect();
    let scale = rows.iter().fold(0.01_f64, |scale, (_, _, share, reference)| {
        scale.max(*share).max(*reference)
    });

    Bars {
        reference_label,
        rows: rows
            .into_iter()
            .map(|(key, count, share, reference)| Bar {
                stats: key.split('-').collect(),
                title: format!(
                    "{}% ({count} items) | {reference_label}: {}%",
                    number(round_to_tenth(share * 100.0)),
                    number(round_to_tenth(reference * 100.0))
                ),
                width: number(share / scale * 100.0),
                reference_left: number(reference / scale * 100.0),
                percent: percent(share),
            })
            .collect(),
    }
}

/// e.g. "17" for a share of 0.1667.
fn percent(share: f64) -> String {
    number((share * 100.0).round())
}

fn round_to_tenth(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

/// As PHP echoes a float: to 14 significant digits, without trailing zeros.
fn number(value: f64) -> String {
    if value == 0.0 || !value.is_finite() {
        return "0".to_owned();
    }

    let integer_digits = value.abs().log10().floor() as i32 + 1;
    let decimals = (14 - integer_digits).max(0) as usize;
    let formatted = format!("{value:.decimals$}");

    if formatted.contains('.') {
        formatted.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        formatted
    }
}

/// e.g. "1 spec" or "40 specs".
fn count_of(word: &str, count: u32) -> String {
    format!("{count} {}", plural(word, count))
}

#[cfg(test)]
mod tests {
    use super::number;

    #[test]
    fn numbers_print_like_php_floats() {
        assert_eq!(number(32.49999999999999), "32.5");
        assert_eq!(number(87.95811518324608), "87.958115183246");
        assert_eq!(number(100.0), "100");
        assert_eq!(number(0.0), "0");
        assert_eq!(number(16.7), "16.7");
    }
}

#[derive(Serialize)]
struct HeatCell {
    value: String,
    color: Option<String>,
    /// A gap: nothing where something could be.
    bold: bool,
    muted: bool,
    title: Option<String>,
    href: Option<String>,
}

impl HeatCell {
    /// A 0..1 magnitude.
    fn scale(value: String, intensity: f64, title: Option<String>, href: Option<String>) -> Self {
        Self {
            value,
            color: Some(mix("--viz-above", strength(intensity))),
            bold: false,
            muted: false,
            title,
            href,
        }
    }

    /// -1..1 below or above a reference.
    fn diverging(value: String, intensity: f64, title: String) -> Self {
        let token = if intensity < 0.0 { "--viz-below" } else { "--viz-above" };

        Self {
            value,
            color: Some(mix(token, strength(intensity))),
            bold: false,
            muted: false,
            title: Some(title),
            href: None,
        }
    }

    fn gap(title: String, href: Option<String>) -> Self {
        Self {
            value: "0".to_owned(),
            color: Some(mix("--viz-gap", 25)),
            bold: true,
            muted: false,
            title: Some(title),
            href,
        }
    }

    fn none(value: &str, title: Option<String>) -> Self {
        Self {
            value: value.to_owned(),
            color: None,
            bold: false,
            muted: true,
            title,
            href: None,
        }
    }
}

fn strength(intensity: f64) -> u32 {
    (intensity.abs().min(1.0) * 55.0).round() as u32
}

fn mix(token: &str, percent: u32) -> String {
    format!("color-mix(in oklab, var({token}) {percent}%, transparent)")
}

#[derive(Serialize)]
struct Bars {
    reference_label: &'static str,
    rows: Vec<Bar>,
}

#[derive(Serialize)]
struct Bar {
    /// A secondary, or the two of a pair.
    stats: Vec<&'static str>,
    title: String,
    width: String,
    reference_left: String,
    percent: String,
}

#[derive(Serialize)]
struct SpecChip {
    href: String,
    icon: &'static str,
    spec_name: &'static str,
    class_name: &'static str,
}

#[derive(Serialize)]
struct InstanceChip {
    href: String,
    icon: Option<String>,
    name: String,
}

#[derive(Serialize)]
struct IndexPage {
    title: &'static str,
    build: String,
    preview: Preview,
    season: String,
    highlights: HighlightsView,
    stat_bars: Bars,
    pair_bars: Bars,
    breakdown_labels: [&'static str; 2],
    spec_rows: Vec<SpecTableRow>,
    coverage_slots: Vec<SlotHeader>,
    coverage_rows: Vec<CoverageRow>,
    instance_rows: Vec<InstanceTableRow>,
}

#[derive(Serialize)]
struct HighlightsView {
    items: Option<ItemsHighlight>,
    stats: Option<StatsHighlight>,
    gaps: Option<GapsHighlight>,
    lean: Option<LeanHighlight>,
}

#[derive(Serialize)]
struct ItemsHighlight {
    fewest: SpecChip,
    fewest_items: u32,
    most: SpecChip,
    most_items: u32,
}

#[derive(Serialize)]
struct StatsHighlight {
    rarest: &'static str,
    rarest_percent: String,
    commonest: &'static str,
    commonest_percent: String,
}

#[derive(Serialize)]
struct GapsHighlight {
    specs: usize,
    of: String,
    slot: &'static str,
    slot_label: &'static str,
    slot_specs: String,
}

#[derive(Serialize)]
struct LeanHighlight {
    instance: InstanceChip,
    direction: &'static str,
    stat: &'static str,
    percent: String,
    overall_percent: String,
}

#[derive(Serialize)]
struct SpecTableRow {
    chip: SpecChip,
    items: u32,
    items_width: String,
    by_source: [u32; 2],
    cells: Vec<HeatCell>,
}

#[derive(Serialize)]
struct SlotHeader {
    value: &'static str,
    label: &'static str,
}

#[derive(Serialize)]
struct CoverageRow {
    chip: SpecChip,
    cells: Vec<HeatCell>,
}

#[derive(Serialize)]
struct InstanceTableRow {
    chip: InstanceChip,
    kind: &'static str,
    items: u32,
    cells: Vec<HeatCell>,
}

#[derive(Serialize)]
struct SpecPage {
    title: String,
    build: String,
    preview: Preview,
    spec_icon: &'static str,
    name: String,
    browse_href: String,
    stat_bars: Bars,
    pair_bars: Bars,
    breakdown_labels: [&'static str; 2],
    /// Each pair's two secondaries.
    pairs: [Vec<&'static str>; 6],
    slot_rows: Vec<SpecSlotRow>,
}

#[derive(Serialize)]
struct SpecSlotRow {
    href: String,
    slot: &'static str,
    label: &'static str,
    items: u32,
    gap: Option<HeatCell>,
    by_source: [u32; 2],
    /// One per pair, then the items with one secondary or none.
    cells: Vec<HeatCell>,
}

#[derive(Serialize)]
struct InstancePage {
    title: String,
    build: String,
    preview: Preview,
    instance_icon: Option<String>,
    name: String,
    kind: &'static str,
    stat_bars: Bars,
    pair_bars: Bars,
    encounters: Vec<EncounterTableRow>,
    armor_types: [&'static str; 4],
    armor: Option<Vec<ArmorRow>>,
    loot: Vec<LootGroupView>,
}

#[derive(Serialize)]
struct EncounterTableRow {
    icon: Option<String>,
    /// Keeps a missing icon's space while other encounters have one, so names line up.
    placeholder: bool,
    name: String,
    items: u32,
    cells: Vec<HeatCell>,
}

#[derive(Serialize)]
struct ArmorRow {
    slot: &'static str,
    label: &'static str,
    cells: Vec<HeatCell>,
}

#[derive(Serialize)]
struct LootGroupView {
    icon: Option<String>,
    name: String,
    count: String,
    rows: Vec<Row>,
}
