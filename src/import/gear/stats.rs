use std::collections::HashMap;

use indexmap::IndexMap;

use crate::import::db2::Db2Directory;
use crate::import::php;

const WEAPON_SUBCLASS_WAND: i64 = 19;

pub const SECONDARY_KEYS: [&str; 4] = ["crit", "haste", "mastery", "vers"];

/// What an `ItemSparse.StatModifier_bonusStat` value adds to an item, by its key: `primary` for the
/// primary stats, which resolve to whichever the wearer's spec uses, and `choice` for the
/// secondaries a crafter picks.
pub fn stat_key(stat: i64) -> Option<&'static str> {
    Some(match stat {
        3 | 4 | 5 | 71..=74 => "primary",
        7 => "sta",
        32 => "crit",
        36 => "haste",
        40 => "vers",
        49 => "mastery",
        24 | 25 => "choice",
        _ => return None,
    })
}

/// The primary stats a stat modifier grants.
pub fn primaries(stat: i64) -> &'static [&'static str] {
    match stat {
        3 => &["agi"],
        4 => &["str"],
        5 => &["int"],
        71 => &["agi", "str", "int"],
        72 => &["agi", "str"],
        73 => &["agi", "int"],
        74 => &["str", "int"],
        _ => &[],
    }
}

type GameTable = HashMap<i64, HashMap<String, f64>>;

/// Item stat formula from docs/dbc-current-season.md: allocations of the same stat are summed,
/// scaled by the slot budget, multiplied by the game table, and rounded once at the end.
pub struct StatCalculator {
    rand_prop_points: HashMap<i64, HashMap<String, f64>>,
    stamina_multipliers: GameTable,
    combat_rating_multipliers: GameTable,
}

impl StatCalculator {
    pub fn from_directory(db2: &Db2Directory) -> laravel::Result<Self> {
        let mut rand_prop_points = HashMap::new();

        for row in db2.rows("RandPropPoints")? {
            let row = row?;
            let budgets = (0..4)
                .map(|column| {
                    let column = format!("EpicF_{column}");
                    let budget = php::float(row.get(&column));

                    (column, budget)
                })
                .collect();

            rand_prop_points.insert(row.int("ID"), budgets);
        }

        Ok(Self {
            rand_prop_points,
            stamina_multipliers: db2.game_table("stamina")?,
            combat_rating_multipliers: db2.game_table("combat_ratings")?,
        })
    }

    /// Stat key => value for `ItemSparse` stat => summed `StatPercentEditor`; primaries collapse
    /// into `primary`.
    pub fn compute(
        &self,
        inventory_type: i64,
        weapon_subclass: i64,
        allocations: &IndexMap<i64, i64>,
        item_level: i64,
    ) -> laravel::Result<IndexMap<&'static str, i64>> {
        let column = format!("EpicF_{}", budget_column(inventory_type, weapon_subclass)?);
        let budget = self
            .rand_prop_points
            .get(&item_level)
            .and_then(|budgets| budgets.get(&column))
            .copied()
            .ok_or_else(|| laravel::Error::msg(format!("No RandPropPoints row for item level {item_level}")))?;
        let multiplier_column = multiplier_column(inventory_type);
        let mut summed: IndexMap<&'static str, i64> = IndexMap::new();

        for (stat, allocation) in allocations {
            if let Some(key) = stat_key(*stat).filter(|key| *key != "choice") {
                *summed.entry(key).or_default() += allocation;
            }
        }

        summed
            .into_iter()
            .map(|(key, allocation)| {
                #[allow(clippy::cast_precision_loss)]
                let raw = budget * allocation as f64 / 10000.0;
                let value = match key {
                    "primary" => raw,
                    "sta" => raw * multiplier(&self.stamina_multipliers, item_level, multiplier_column)?,
                    _ => raw * multiplier(&self.combat_rating_multipliers, item_level, multiplier_column)?,
                };

                #[allow(clippy::cast_possible_truncation)]
                Ok((key, value.round() as i64))
            })
            .collect()
    }
}

pub fn budget_column(inventory_type: i64, weapon_subclass: i64) -> laravel::Result<u8> {
    Ok(match inventory_type {
        1 | 5 | 20 | 7 | 17 | 15 => 0,
        26 => {
            if weapon_subclass == WEAPON_SUBCLASS_WAND {
                3
            } else {
                0
            }
        }
        3 | 10 | 6 | 8 | 12 => 1,
        2 | 11 | 16 | 9 | 14 | 23 => 2,
        13 | 21 | 22 => 3,
        _ => {
            return Err(laravel::Error::msg(format!(
                "No stat budget for inventory type {inventory_type}"
            )));
        }
    })
}

fn multiplier_column(inventory_type: i64) -> &'static str {
    match inventory_type {
        2 | 11 => "Jewelry Multiplier",
        12 => "Trinket Multiplier",
        13 | 15 | 17 | 21 | 22 | 26 => "Weapon Multiplier",
        _ => "Armor Multiplier",
    }
}

fn multiplier(table: &GameTable, item_level: i64, column: &str) -> laravel::Result<f64> {
    table
        .get(&item_level)
        .and_then(|row| row.get(column))
        .copied()
        .ok_or_else(|| laravel::Error::msg(format!("No {column} for item level {item_level}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const STAMINA: i64 = 7;
    const INTELLECT: i64 = 5;
    const CRIT: i64 = 32;
    const HASTE: i64 = 36;
    const MASTERY: i64 = 49;

    fn calculator() -> StatCalculator {
        let budget = |columns: [f64; 4]| -> HashMap<String, f64> {
            columns
                .into_iter()
                .enumerate()
                .map(|(index, value)| (format!("EpicF_{index}"), value))
                .collect()
        };
        let multiplier = |other: f64, jewelry: f64| -> HashMap<String, f64> {
            [
                ("Armor Multiplier", other),
                ("Weapon Multiplier", other),
                ("Trinket Multiplier", other),
                ("Jewelry Multiplier", jewelry),
            ]
            .into_iter()
            .map(|(column, value)| (column.to_owned(), value))
            .collect()
        };

        StatCalculator {
            rand_prop_points: HashMap::from([
                (
                    289,
                    budget([235.75936889648, 176.81953430176, 132.61465454102, 117.87967681885]),
                ),
                (
                    298,
                    budget([256.38208007813, 192.28656005859, 144.21492004395, 128.19104003906]),
                ),
                (
                    331,
                    budget([348.67669677734, 261.5075378418, 196.13064575195, 174.33834838867]),
                ),
                (
                    334,
                    budget([358.560546875, 268.92041015625, 201.69030761719, 179.2802734375]),
                ),
            ]),
            stamina_multipliers: HashMap::from([
                (289, multiplier(12.5072263, 12.5072263)),
                (298, multiplier(12.75308269, 12.75308269)),
                (331, multiplier(13.7292879, 13.7292879)),
                (334, multiplier(13.82240869, 13.82240869)),
            ]),
            combat_rating_multipliers: HashMap::from([
                (289, multiplier(0.996836226, 1.30553802)),
                (298, multiplier(0.95720625, 1.281629817)),
                (331, multiplier(0.8131689, 1.161052495)),
                (334, multiplier(0.800419171, 1.148378783)),
            ]),
        }
    }

    fn compute(
        inventory_type: i64,
        subclass: i64,
        allocations: &[(i64, i64)],
        item_level: i64,
    ) -> Vec<(&'static str, i64)> {
        calculator()
            .compute(
                inventory_type,
                subclass,
                &allocations.iter().copied().collect(),
                item_level,
            )
            .unwrap()
            .into_iter()
            .collect()
    }

    /// Expected values were read from in-game tooltips; inputs are 12.1.5.70961 DB2 rows.
    #[test]
    fn matches_in_game_stats() {
        // Vile Alchemist's Band, Myth 6/6 and 5/6
        let band = [(STAMINA, 7889), (MASTERY, 14350), (CRIT, 3150)];
        assert_eq!(
            compute(11, 0, &band, 334),
            [("sta", 2199), ("mastery", 332), ("crit", 73)]
        );
        assert_eq!(
            compute(11, 0, &band, 331),
            [("sta", 2124), ("mastery", 327), ("crit", 72)]
        );
        // Eye of Midnight, S1 Myth 6/6
        assert_eq!(
            compute(11, 0, &[(STAMINA, 7889), (HASTE, 17500)], 289),
            [("sta", 1309), ("haste", 303)]
        );
        // Litany of Lightblind Wrath
        assert_eq!(compute(12, 0, &[(INTELLECT, 6666)], 298), [("primary", 128)]);
        // Splitshroud Stinger lists Intellect twice (5259 + 25370); rounding them apart would give 392.
        assert_eq!(
            compute(
                13,
                15,
                &[(INTELLECT, 30629), (STAMINA, 7889), (CRIT, 4550), (HASTE, 2450)],
                298
            ),
            [("primary", 393), ("sta", 1290), ("crit", 56), ("haste", 30)]
        );
    }

    #[test]
    fn ignores_crafted_choice_stats() {
        assert_eq!(
            compute(11, 0, &[(STAMINA, 7889), (24, 3500), (25, 3500)], 334),
            [("sta", 2199)]
        );
    }

    #[test]
    fn wands_use_the_one_hand_budget() {
        assert_eq!(budget_column(26, 19).unwrap(), 3);
        assert_eq!(budget_column(26, 3).unwrap(), 0);
    }
}
