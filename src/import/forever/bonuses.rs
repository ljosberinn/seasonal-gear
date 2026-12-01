//! Port of `app/Gear/ForeverBonusParser.php`: reads conditional multipliers such as "Deals 4 times
//! as much damage to Murlocs" or "This effect is doubled in Strongholds and Cities" from tooltip
//! text. Unlike effect categories, this goes by wording: the conditions are handled server-side, so
//! the client data only ever has them in the description.

use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

/// Higher multipliers are tooltip bugs, like Fist of Stone's `$s2` falling back to its mana.
const MAX_MULTIPLIER: f64 = 10.0;

/// Conditions spelled differently on different items.
const CONDITION_ALIASES: [(&str, &str); 4] = [
    ("Beast", "Beasts"),
    ("Earth Elemental", "Earth Elementals"),
    ("Golem", "Golems"),
    ("Swamps", "Marsh and Swamp"),
];

fn pattern(regex: &str) -> Regex {
    Regex::new(regex).expect("the pattern is valid")
}

static MULTIPLIER: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?i)(?-u:\b)([0-9]+) times as (?:much|often)(?-u:\b)|(?-u:\b)(doubled|tripled|twice)(?-u:\b)")
});
static ATTACKING: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?-u:\b)if attacking an? (.+)$"));
static AGAINST: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?-u:\b)(?:to|against) (.+)$"));
static AREA: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?-u:\b)in (.+)$"));
static SITUATION: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?-u:\b)if (.+)$"));
static TAKE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(.+) take $"));
static TARGET_NOUN: LazyLock<Regex> = LazyLock::new(|| pattern(r" (?:enemies|enemy|enermy|targets|units)$"));
static TARGET_SEPARATOR: LazyLock<Regex> = LazyLock::new(|| pattern(r",? (?:and|or) |, "));
static AREAS: LazyLock<Regex> = LazyLock::new(|| pattern(r" areas$"));

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Bonus {
    pub kind: &'static str,
    pub condition: String,
    #[serde(serialize_with = "crate::import::php::float_or_int")]
    pub multiplier: Option<f64>,
}

pub fn parse(text: &str) -> Vec<Bonus> {
    let mut bonuses = Vec::new();

    for sentence in sentences(text) {
        let Some(captures) = MULTIPLIER.captures(sentence) else {
            continue;
        };
        let whole = captures.get(0).expect("a match has a whole");
        let multiplier: f64 = match captures.get(1) {
            Some(times) => times.as_str().parse().unwrap_or_default(),
            None => match captures[2].to_ascii_lowercase().as_str() {
                "tripled" => 3.0,
                _ => 2.0,
            },
        };
        let before = &sentence[..whole.start()];
        let after = sentence[whole.end()..].trim_end_matches('.');

        for (kind, condition) in conditions(before, after) {
            bonuses.push(Bonus {
                kind,
                condition,
                multiplier: (multiplier <= MAX_MULTIPLIER).then_some(multiplier),
            });
        }
    }

    bonuses
}

/// `preg_split('/(?<=\.)\s+/', $text)`: sentences end at a full stop followed by whitespace.
fn sentences(text: &str) -> Vec<&str> {
    let is_space = |char: char| matches!(char, ' ' | '\t' | '\n' | '\x0B' | '\x0C' | '\r');
    let mut sentences = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();

    while let Some((index, char)) = chars.next() {
        if char == '.' && chars.peek().is_some_and(|(_, next)| is_space(*next)) {
            sentences.push(&text[start..=index]);

            while chars.peek().is_some_and(|(_, next)| is_space(*next)) {
                chars.next();
            }

            start = chars.peek().map_or(text.len(), |(next, _)| *next);
        }
    }

    sentences.push(&text[start..]);

    sentences
}

fn conditions(before: &str, after: &str) -> Vec<(&'static str, String)> {
    let capture = |regex: &Regex, text: &str| regex.captures(text).map(|captures| captures[1].to_owned());

    if let Some(phrase) = capture(&ATTACKING, after).or_else(|| capture(&AGAINST, after)) {
        return targets(&phrase);
    }

    if let Some(phrase) = capture(&AREA, after) {
        return vec![("area", normalize(&AREAS.replace(&phrase, "")))];
    }

    if let Some(phrase) = capture(&SITUATION, after) {
        return vec![("situation", format!("If {phrase}"))];
    }

    // "Trolls and Orcs take 2 times as much damage"
    capture(&TAKE, before).map_or_else(Vec::new, |phrase| targets(&phrase))
}

fn targets(phrase: &str) -> Vec<(&'static str, String)> {
    TARGET_SEPARATOR
        .split(&TARGET_NOUN.replace(phrase, ""))
        .map(|target| ("target", normalize(target)))
        .collect()
}

fn normalize(condition: &str) -> String {
    let mut chars = condition.chars();
    let condition = chars.next().map_or_else(String::new, |first| {
        first.to_ascii_uppercase().to_string() + chars.as_str()
    });

    CONDITION_ALIASES
        .iter()
        .find(|(alias, _)| *alias == condition)
        .map_or(condition, |(_, canonical)| (*canonical).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bonuses(text: &str) -> Vec<(&'static str, String, Option<f64>)> {
        parse(text)
            .into_iter()
            .map(|bonus| (bonus.kind, bonus.condition, bonus.multiplier))
            .collect()
    }

    fn expect(bonuses: &[(&'static str, &str, Option<f64>)]) -> Vec<(&'static str, String, Option<f64>)> {
        bonuses
            .iter()
            .map(|(kind, condition, multiplier)| (*kind, (*condition).to_owned(), *multiplier))
            .collect()
    }

    /// Texts are 1.60.1.71139 item effect tooltips.
    #[test]
    fn reads_conditional_multipliers() {
        type Expected<'a> = &'a [(&'static str, &'a str, Option<f64>)];
        let texts: [(&str, Expected<'_>); 14] = [
            // Cursed Murloc Eye
            (
                "Spells and attacks deal 2 Shadow damage. Deals 4 times as much damage to Murlocs.",
                &[("target", "Murlocs", Some(4.0))],
            ),
            // Unearthed Barrier
            (
                "Deals 6 to 39 Nature damage every time you block. Damage is doubled in swamps.",
                &[("area", "Marsh and Swamp", Some(2.0))],
            ),
            // Gloves of Holy Might
            (
                "Has a 15% chance when landing a harmful spell or attack to Smite the target for 101 to 123 Holy damage. Damage is tripled against Undead. (20s cooldown)",
                &[("target", "Undead", Some(3.0))],
            ),
            // Hammer of Expertise
            (
                "Deal 112 Fire damage. Deals 3 times as much damage to Earth Elementals, Fire Elementals, and Mountain Giants.",
                &[
                    ("target", "Earth Elementals", Some(3.0)),
                    ("target", "Fire Elementals", Some(3.0)),
                    ("target", "Mountain Giants", Some(3.0)),
                ],
            ),
            // Serpentbane Crown
            (
                "Inflict 89 to 112 Fire damage to your current target. Inflicts 2 times as much damage to Beast and Serpentine targets.",
                &[("target", "Beasts", Some(2.0)), ("target", "Serpentine", Some(2.0))],
            ),
            // Fist of Stone (chance on hit)
            (
                "Chance on hit to restore 32 mana. Restores 3 times as much if attacking an Earth Elemental, Golem, or Titan-forged enemy.",
                &[
                    ("target", "Earth Elementals", Some(3.0)),
                    ("target", "Golems", Some(3.0)),
                    ("target", "Titan-forged", Some(3.0)),
                ],
            ),
            // Fist of Stone (broken multiplier)
            (
                "Restores 32 mana. Restore 32 times as much if attacking an Earth Elementals, Golems, or Titan-forged enermy.",
                &[
                    ("target", "Earth Elementals", None),
                    ("target", "Golems", None),
                    ("target", "Titan-forged", None),
                ],
            ),
            // Angerforge's Battle Axe
            (
                "Deal 109 Physical damage. Trolls and Orcs take 2 times as much damage and are horrified for 4 sec.",
                &[("target", "Trolls", Some(2.0)), ("target", "Orcs", Some(2.0))],
            ),
            // Graverobber's Shovel
            (
                "+12 Attack Power, doubled against Undead targets.",
                &[("target", "Undead", Some(2.0))],
            ),
            // Rune of the Guard Captain
            (
                "+14 Attack Power. This effect is tripled in Forest and Grassland areas.",
                &[("area", "Forest and Grassland", Some(3.0))],
            ),
            // Darkmoon Card: Heroism
            (
                "Sometimes heals bearer of 158 to 238 damage when damaging an enemy in melee. This effect occurs twice as often in Strongholds and Cities.",
                &[("area", "Strongholds and Cities", Some(2.0))],
            ),
            // Barman Shanker
            (
                "Wounds the target causing them to bleed for 98 damage over 7 sec. Deals 2 times as much damage if applied while behind the target.",
                &[("situation", "If applied while behind the target", Some(2.0))],
            ),
            // Devilsaur Eye
            (
                "Your next melee or ranged attack within 10 sec will Root the target for 2.5 sec. The duration of this effect is doubled if the target was moving.",
                &[("situation", "If the target was moving", Some(2.0))],
            ),
            // an unconditional bonus
            (
                "Grants the wielder 13 Defense and 36 additional Attack Power against Dragonkin for 10 sec.",
                &[],
            ),
        ];

        for (text, expected) in texts {
            assert_eq!(bonuses(text), expect(expected), "{text}");
        }
    }
}
