//! WoW Forever (wago.tools product `wowf`), which has its own catalog rather than being a game
//! version of the season gear dataset.

mod catalog;
mod classes;
mod effect;
mod filter;
mod stat;

use std::cmp::Ordering;

pub use catalog::{ANY_BONUS, FilterOption, ForeverCatalog, ForeverCounts, Item, OptionGroup};
pub use classes::{FOREVER_CLASSES, ForeverClass};
pub use filter::{ForeverFilter, MAX_LEVEL, Threshold};
pub use stat::{ForeverStat, GROUPS, PRIMARY_GROUPS};

/// PHP's `number_format($value, 1)`, which rounds halves away from zero.
pub fn decimal(value: f64) -> String {
    format!("{:.1}", (value * 10.0).round() / 10.0)
}

/// An effect value or multiplier as the filter options name it, e.g. `8` or `2.5`.
pub fn format_value(value: f64) -> String {
    decimal(value).trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Laravel's `Str::slug`, short of its transliteration: the dataset's conditions are ASCII.
fn slug(text: &str) -> String {
    let text = text.replace('_', "-").replace('@', "-at-").to_lowercase();
    let kept: String = text
        .chars()
        .filter(|char| *char == '-' || char.is_alphanumeric() || char.is_whitespace())
        .collect();

    kept.split(|char: char| char == '-' || char.is_whitespace())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// PHP's `strnatcasecmp`: case-insensitive, with digit runs compared by their number.
fn natural_case_cmp(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());

    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let number = |chars: &mut std::iter::Peekable<std::str::Chars<'_>>| {
                    let mut digits = String::new();

                    while let Some(digit) = chars.next_if(char::is_ascii_digit) {
                        digits.push(digit);
                    }

                    digits.trim_start_matches('0').to_owned()
                };
                let (x, y) = (number(&mut a), number(&mut b));
                let ordering = x.len().cmp(&y.len()).then_with(|| x.cmp(&y));

                if ordering != Ordering::Equal {
                    return ordering;
                }
            }
            (Some(x), Some(y)) => {
                let ordering = x.to_lowercase().cmp(y.to_lowercase());

                if ordering != Ordering::Equal {
                    return ordering;
                }

                a.next();
                b.next();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_drop_a_trailing_zero_decimal() {
        assert_eq!(format_value(8.0), "8");
        assert_eq!(format_value(2.5), "2.5");
        assert_eq!(format_value(100.0), "100");
        assert_eq!(decimal(0.25), "0.3");
    }

    #[test]
    fn slugs_match_laravel() {
        assert_eq!(slug("Marsh and Swamp"), "marsh-and-swamp");
        assert_eq!(slug("Titan-forged"), "titan-forged");
        assert_eq!(
            slug("If applied while behind the target"),
            "if-applied-while-behind-the-target"
        );
        assert_eq!(slug("Ragnaros's  Minions_x"), "ragnaross-minions-x");
    }

    #[test]
    fn natural_order_ignores_case_and_reads_numbers() {
        let mut words = vec!["plants", "Marsh 10", "Marsh 9", "Murlocs"];
        words.sort_by(|a, b| natural_case_cmp(a, b));

        assert_eq!(words, ["Marsh 9", "Marsh 10", "Murlocs", "plants"]);
    }
}
