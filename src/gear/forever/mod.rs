//! WoW Forever (wago.tools product `wowf`), which has its own catalog rather than being a game
//! version of the season gear dataset.

mod catalog;
mod classes;
mod effect;
mod filter;
mod source;
mod stat;

use crate::support::slug;

pub use catalog::{ANY_BONUS, FilterOption, ForeverCatalog, ForeverCounts, Item, OptionGroup};
pub use classes::{FOREVER_CLASSES, ForeverClass};
pub use effect::OUTCOMES;
pub use filter::{ForeverColumn, ForeverFilter, MAX_LEVEL, Threshold};
pub use source::label as source_label;
pub use stat::{ForeverStat, GROUPS, PRIMARY_GROUPS};

pub fn decimal(value: f64) -> String {
    format!("{value:.1}")
}

/// An effect value or multiplier as the filter options name it, e.g. `8` or `2.5`.
pub fn format_value(value: f64) -> String {
    decimal(value).trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_drop_a_trailing_zero_decimal() {
        assert_eq!(format_value(8.0), "8");
        assert_eq!(format_value(2.5), "2.5");
        assert_eq!(format_value(100.0), "100");
        assert_eq!(format_value(1.25), "1.2");
    }
}
