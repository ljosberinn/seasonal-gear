//! Fills in the `$` variables of spell descriptions (`Spell.Description_lang`) the way the game's
//! tooltips do, e.g. `$s1`, `$17351d`, `${$h/3}.1` or `$?s2060[Greater Heal][Healing Wave]`.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;

use indexmap::IndexMap;
use regex::{Captures, Regex};

use crate::import::db2::Db2Directory;

/// `$@spelldesc` can nest; Wowhead stops at a few levels too.
const MAX_DEPTH: u32 = 3;

/// `SpellEffect.EffectAura` values for health and power regeneration, whose points are per five
/// seconds without a period of their own, e.g. drinks writing `${($s1/5)*$d}` or `$/5;s1`.
const AURA_MOD_REGEN: i64 = 84;
const AURA_MOD_POWER_REGEN: i64 = 85;
const REGEN_PERIOD: f64 = 5000.0;

fn pattern(regex: &str) -> Regex {
    Regex::new(regex).expect("the pattern is valid")
}

static SPELL_ICON: LazyLock<Regex> = LazyLock::new(|| pattern(r"\$@spellicon[0-9]+"));
static SPELL_DESCRIPTION: LazyLock<Regex> = LazyLock::new(|| pattern(r"\$@spelldesc([0-9]+)"));
static EXPRESSION: LazyLock<Regex> = LazyLock::new(|| pattern(r"\$\{([^{}]*)\}(?:\.([0-9]))?"));
static SCALED: LazyLock<Regex> = LazyLock::new(|| pattern(r"\$([/*])([0-9]+);\$?([0-9]*)([a-zA-Z])([0-9]?)"));
static VARIABLE: LazyLock<Regex> = LazyLock::new(|| pattern(r"\$<([0-9A-Za-z_]+)>"));
/// `$g` and `$l` pick words when a `:` follows before the next `;`, which takes a lookahead the
/// regex crate lacks; [`replace_tokens`] skips those matches instead.
static TOKEN: LazyLock<Regex> = LazyLock::new(|| pattern(r"\$([0-9]*)(proccooldown|[a-zA-Z])([0-9]?)"));
static WORD_CHOICE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[gl][^:;]*:"));
static PRONOUN: LazyLock<Regex> = LazyLock::new(|| pattern(r"\$g([^:;]*):[^;]*;"));
static PLURAL: LazyLock<Regex> = LazyLock::new(|| pattern(r"\$l([^:;]*):([^;]*);"));
static LAST_NUMBER: LazyLock<Regex> = LazyLock::new(|| pattern(r"([0-9]+(?:\.[0-9]+)?)[^0-9]*$"));
static WHITESPACE: LazyLock<Regex> = LazyLock::new(|| pattern(r"\s+"));
static CONDITIONAL: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"\$\?(?:!?\(?[a-zA-Z]+[0-9]+(?:[&|]!?[a-zA-Z]+[0-9]+)*\)?\[[^\[\]]*\]\??)+\[([^\[\]]*)\]")
});
static DEFINITION: LazyLock<Regex> = LazyLock::new(|| pattern(r"\$([0-9A-Za-z_]+)=(.*)"));
static WRAPPED: LazyLock<Regex> = LazyLock::new(|| pattern(r"^\$\{(.*)\}$"));
static BRACED: LazyLock<Regex> = LazyLock::new(|| pattern(r"\$\{([^{}]*)\}"));
static OPERAND: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"\$(?:<([0-9A-Za-z_]+)>|([0-9]*)(proccooldown|[a-zA-Z])([0-9]?))"));

#[derive(Clone, Copy, Debug, Default)]
struct Effect {
    aura: i64,
    points: f64,
    variance: f64,
    period: f64,
    radius: i64,
    chain_targets: i64,
    chain_amplitude: f64,
    points_per_resource: f64,
    amplitude: f64,
}

impl Effect {
    /// Milliseconds between ticks, for `$t` and `$o`.
    fn tick_period(&self) -> Option<f64> {
        if self.period > 0.0 {
            Some(self.period)
        } else {
            matches!(self.aura, AURA_MOD_REGEN | AURA_MOD_POWER_REGEN).then_some(REGEN_PERIOD)
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct AuraOptions {
    chance: i64,
    charges: i64,
    stacks: i64,
    cooldown: i64,
}

#[derive(Debug, Default)]
pub struct SpellDescriptions {
    descriptions: HashMap<i64, String>,
    /// By spell ID, then effect index.
    effects: HashMap<i64, HashMap<i64, Effect>>,
    /// `SpellDuration` and `SpellRange` IDs by spell ID.
    misc: HashMap<i64, (i64, i64)>,
    aura_options: HashMap<i64, AuraOptions>,
    max_targets: HashMap<i64, i64>,
    /// Milliseconds by `SpellDuration` ID.
    durations: HashMap<i64, i64>,
    /// Yards by `SpellRadius` ID.
    radii: HashMap<i64, f64>,
    /// Yards by `SpellRange` ID.
    ranges: HashMap<i64, f64>,
    /// Variable definitions by spell ID.
    variables: HashMap<i64, IndexMap<String, String>>,
    /// Spells whose description used a variable that couldn't be filled in.
    unresolved: RefCell<BTreeSet<i64>>,
}

impl SpellDescriptions {
    pub fn new(db2: &Db2Directory) -> laravel::Result<Self> {
        let mut spells = Self::default();

        for row in db2.rows("Spell")? {
            let row = row?;

            if !row.get("Description_lang").is_empty() {
                spells
                    .descriptions
                    .insert(row.int("ID"), row.get("Description_lang").to_owned());
            }
        }

        for row in db2.rows("SpellEffect")? {
            let row = row?;

            if row.get("DifficultyID") == "0" {
                let radius = match row.int("EffectRadiusIndex_0") {
                    0 => row.int("EffectRadiusIndex_1"),
                    index => index,
                };

                spells.effects.entry(row.int("SpellID")).or_default().insert(
                    row.int("EffectIndex"),
                    Effect {
                        aura: row.int("EffectAura"),
                        points: row.float("EffectBasePointsF"),
                        variance: row.float("Variance"),
                        period: row.float("EffectAuraPeriod"),
                        radius,
                        chain_targets: row.int("EffectChainTargets"),
                        chain_amplitude: row.float("EffectChainAmplitude"),
                        points_per_resource: row.float("EffectPointsPerResource"),
                        amplitude: row.float("EffectAmplitude"),
                    },
                );
            }
        }

        for row in db2.rows("SpellMisc")? {
            let row = row?;

            if row.get("DifficultyID") == "0" {
                spells
                    .misc
                    .insert(row.int("SpellID"), (row.int("DurationIndex"), row.int("RangeIndex")));
            }
        }

        for row in db2.rows("SpellAuraOptions")? {
            let row = row?;

            if row.get("DifficultyID") == "0" {
                spells.aura_options.insert(
                    row.int("SpellID"),
                    AuraOptions {
                        chance: row.int("ProcChance"),
                        charges: row.int("ProcCharges"),
                        stacks: row.int("CumulativeAura"),
                        cooldown: row.int("ProcCategoryRecovery"),
                    },
                );
            }
        }

        for row in db2.rows("SpellTargetRestrictions")? {
            let row = row?;

            if row.get("DifficultyID") == "0" {
                spells.max_targets.insert(row.int("SpellID"), row.int("MaxTargets"));
            }
        }

        for row in db2.rows("SpellDuration")? {
            let row = row?;
            spells.durations.insert(row.int("ID"), row.int("Duration"));
        }

        for row in db2.rows("SpellRadius")? {
            let row = row?;
            spells.radii.insert(row.int("ID"), row.float("Radius"));
        }

        for row in db2.rows("SpellRange")? {
            let row = row?;
            spells.ranges.insert(row.int("ID"), row.float("RangeMax_0"));
        }

        let mut definitions = HashMap::new();

        for row in db2.rows("SpellDescriptionVariables")? {
            let row = row?;
            definitions.insert(row.int("ID"), row.get("Variables").to_owned());
        }

        for row in db2.rows("SpellXDescriptionVariables")? {
            let row = row?;
            let Some(definition) = definitions.get(&row.int("SpellDescriptionVariablesID")) else {
                continue;
            };

            for line in definition.split('\n') {
                for captures in DEFINITION.captures_iter(line) {
                    spells
                        .variables
                        .entry(row.int("SpellID"))
                        .or_default()
                        .insert(captures[1].to_owned(), captures[2].trim().to_owned());
                }
            }
        }

        Ok(spells)
    }

    /// The description on one line, or `None` when the spell has none.
    pub fn render(&self, spell_id: i64) -> Option<String> {
        self.render_at(spell_id, 0)
    }

    fn render_at(&self, spell_id: i64, depth: u32) -> Option<String> {
        let description = self.descriptions.get(&spell_id)?;

        if depth > MAX_DEPTH {
            return None;
        }

        let text = SPELL_ICON.replace_all(description, "");
        let text = SPELL_DESCRIPTION.replace_all(&text, |captures: &Captures<'_>| {
            self.render_at(captures[1].parse().unwrap_or_default(), depth + 1)
                .unwrap_or_default()
        });
        let text = resolve_conditionals(&text);
        let text = EXPRESSION.replace_all(&text, |captures: &Captures<'_>| {
            match self.evaluate(spell_id, &captures[1]) {
                Some(value) => {
                    let decimals = captures.get(2).map_or(0, |digit| digit.as_str().parse().unwrap_or(0));

                    format!("{value:.decimals$}")
                }
                None => self.unresolved(spell_id),
            }
        });
        let text = SCALED.replace_all(&text, |captures: &Captures<'_>| {
            let id = referenced_spell(&captures[3], spell_id);
            let Some(value) = self.value(id, &captures[4], index(&captures[5])) else {
                return self.unresolved(spell_id);
            };
            let factor: f64 = captures[2].parse().unwrap_or_default();

            format_number(if &captures[1] == "/" {
                value.abs() / factor
            } else {
                value.abs() * factor
            })
        });
        let text = VARIABLE.replace_all(&text, |captures: &Captures<'_>| {
            self.variable(spell_id, &captures[1])
                .map_or_else(|| self.unresolved(spell_id), format_number)
        });
        // `$g` and `$l` pick words rather than numbers, so they're left for below.
        let text = replace_tokens(&text, |captures| {
            let token = &captures[2];
            let id = referenced_spell(&captures[1], spell_id);
            let index = index(&captures[3]);

            match (self.value(id, token, index), token.to_ascii_lowercase().as_str()) {
                (None, _) => self.unresolved(spell_id),
                (Some(value), "d") => format_duration(value),
                (Some(_), "s" | "m") => self.format_points(id, index),
                (Some(value), _) => format_number(value.abs()),
            }
        });
        let text = PRONOUN.replace_all(&text, "$1");
        let text = resolve_plurals(text.into_owned());

        Some(WHITESPACE.replace_all(&text, " ").trim().to_owned())
    }

    /// Milliseconds before the spell's proc can trigger again.
    pub fn proc_cooldown(&self, spell_id: i64) -> i64 {
        self.aura_options.get(&spell_id).map_or(0, |options| options.cooldown)
    }

    pub fn mentions_proc_cooldown(&self, spell_id: i64) -> bool {
        self.descriptions
            .get(&spell_id)
            .is_some_and(|description| description.contains("$proccooldown"))
    }

    /// Spells whose description had a variable that couldn't be filled in, for the import to report.
    pub fn unresolved_spells(&self) -> Vec<i64> {
        self.unresolved.borrow().iter().copied().collect()
    }

    fn effect(&self, spell_id: i64, index: i64) -> Option<&Effect> {
        let effects = self.effects.get(&spell_id)?;

        // Like Wowhead, an index the spell lacks reads its first effect, e.g. Battleground
        // Gladiator gear's `$s2`.
        effects.get(&(index - 1)).or_else(|| effects.get(&0))
    }

    /// Raw value of a description variable such as `s1` (`$s1`), with durations in seconds.
    #[allow(clippy::cast_precision_loss)]
    fn value(&self, spell_id: i64, token: &str, index: i64) -> Option<f64> {
        let effect = self.effect(spell_id, index);
        let aura_options = self.aura_options.get(&spell_id);

        match token.to_ascii_lowercase().as_str() {
            "s" | "m" | "w" => effect.map(|effect| effect.points),
            "o" => {
                let effect = effect?;

                Some(effect.points * self.duration(spell_id)? * 1000.0 / effect.tick_period()?)
            }
            "t" => effect.and_then(Effect::tick_period).map(|period| period / 1000.0),
            "a" => effect.map(|effect| self.radii.get(&effect.radius).copied().unwrap_or(0.0)),
            "x" => effect.map(|effect| effect.chain_targets as f64),
            "f" => effect.map(|effect| effect.chain_amplitude),
            "b" => effect.map(|effect| effect.points_per_resource),
            "e" => effect.map(|effect| effect.amplitude),
            "d" => self.duration(spell_id),
            "r" => {
                let range = self.misc.get(&spell_id).map_or(0, |(_, range)| *range);

                self.ranges.get(&range).copied()
            }
            "i" => self.max_targets.get(&spell_id).map(|targets| *targets as f64),
            "h" => aura_options.map(|options| options.chance as f64),
            "n" => aura_options.map(|options| options.charges as f64),
            "u" => aura_options.map(|options| options.stacks as f64),
            "proccooldown" => aura_options.map(|options| options.cooldown as f64 / 1000.0),
            _ => None,
        }
    }

    /// Seconds, or `None` for spells without a duration.
    #[allow(clippy::cast_precision_loss)]
    fn duration(&self, spell_id: i64) -> Option<f64> {
        let duration = self.misc.get(&spell_id).map_or(0, |(duration, _)| *duration);
        let milliseconds = *self.durations.get(&duration)?;

        (milliseconds > 0).then(|| milliseconds as f64 / 1000.0)
    }

    fn variable(&self, spell_id: i64, name: &str) -> Option<f64> {
        let variables = self.variables.get(&spell_id)?;
        let definition = variables.get(name).or_else(|| variables.get(&format!("{name}1")))?;
        let definition = resolve_conditionals(definition);
        let expression = WRAPPED.replace(&definition, "$1");

        self.evaluate(spell_id, &BRACED.replace_all(&expression, "($1)"))
    }

    /// Arithmetic over description variables, e.g. `$m1/-1000` or `($s1/5)*$d`.
    fn evaluate(&self, spell_id: i64, expression: &str) -> Option<f64> {
        let mut failed = false;
        let arithmetic = OPERAND.replace_all(expression, |captures: &Captures<'_>| {
            let value = match captures.get(1) {
                Some(name) => self.variable(spell_id, name.as_str()),
                None => self.value(
                    referenced_spell(&captures[2], spell_id),
                    &captures[3],
                    index(&captures[4]),
                ),
            };
            failed = failed || value.is_none();

            format!("({})", value.unwrap_or(0.0))
        });

        if failed {
            return None;
        }

        let tokens = tokenize(&arithmetic);
        let mut position = 0;
        let value = parse_sum(&tokens, &mut position);

        if position == tokens.len() { value } else { None }
    }

    /// Effect points, as a range when the effect rolls between two values (`SpellEffect.Variance`).
    fn format_points(&self, spell_id: i64, index: i64) -> String {
        let effect = self.effect(spell_id, index).copied().unwrap_or_default();
        let points = effect.points.abs();

        if effect.variance <= 0.0 {
            return format_number(points);
        }

        let spread = points * effect.variance / 2.0;
        // Variance is a float32, so e.g. 38.5 ± 18.18% lands just below 31.5; rounding to thousandths
        // first undoes that.
        let round = |value: f64| ((value * 1000.0).round() / 1000.0).round();

        format!("{} to {}", round(points - spread), round(points + spread))
    }

    fn unresolved(&self, spell_id: i64) -> String {
        self.unresolved.borrow_mut().insert(spell_id);

        "?".to_owned()
    }
}

/// Replaces [`TOKEN`] matches, except a `$g` or `$l` followed by a `:` before the next `;`. Nothing
/// in a skipped match can start another one.
fn replace_tokens(text: &str, mut replace: impl FnMut(&Captures<'_>) -> String) -> String {
    let mut result = String::with_capacity(text.len());
    let mut last = 0;

    for captures in TOKEN.captures_iter(text) {
        let whole = captures.get(0).expect("a match has a whole");
        let token = captures.get(2).expect("the token always takes part");

        if token.len() == 1 && WORD_CHOICE.is_match(&text[token.start()..]) {
            continue;
        }

        result.push_str(&text[last..whole.start()]);
        result.push_str(&replace(&captures));
        last = whole.end();
    }

    result.push_str(&text[last..]);

    result
}

fn index(digit: &str) -> i64 {
    digit.parse().unwrap_or(1)
}

/// The spell a variable such as `$17351d` reads, or the described spell for `$d`.
fn referenced_spell(digits: &str, spell_id: i64) -> i64 {
    if digits.is_empty() {
        spell_id
    } else {
        digits.parse().unwrap_or_default()
    }
}

/// Conditions such as `$?s2060` test the reader's spells and auras, so the fallback branch is the
/// one that applies to everyone.
fn resolve_conditionals(text: &str) -> String {
    CONDITIONAL.replace_all(text, "$1").into_owned()
}

/// `$lsingular:plural;` follows the number written before it.
fn resolve_plurals(mut text: String) -> String {
    while let Some(captures) = PLURAL.captures(&text) {
        let whole = captures.get(0).expect("a match has a whole");
        let is_singular = LAST_NUMBER
            .captures(&text[..whole.start()])
            .is_some_and(|number| number[1].parse() == Ok(1.0));
        let word = if is_singular { &captures[1] } else { &captures[2] };
        text = format!("{}{word}{}", &text[..whole.start()], &text[whole.end()..]);
    }

    text
}

/// Numbers and operators, without the whitespace around them.
fn tokenize(arithmetic: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut piece = String::new();
    let flush = |piece: &mut String, tokens: &mut Vec<String>| {
        let trimmed = piece.trim();

        if !trimmed.is_empty() {
            tokens.push(trimmed.to_owned());
        }

        piece.clear();
    };

    for char in arithmetic.chars() {
        if matches!(char, '-' | '+' | '*' | '/' | '(' | ')') {
            flush(&mut piece, &mut tokens);
            tokens.push(char.to_string());
        } else {
            piece.push(char);
        }
    }

    flush(&mut piece, &mut tokens);

    tokens
}

fn parse_sum(tokens: &[String], position: &mut usize) -> Option<f64> {
    let mut value = parse_product(tokens, position)?;

    while let Some(operator @ ("+" | "-")) = tokens.get(*position).map(String::as_str) {
        *position += 1;
        let operand = parse_product(tokens, position)?;
        value = if operator == "+" {
            value + operand
        } else {
            value - operand
        };
    }

    Some(value)
}

fn parse_product(tokens: &[String], position: &mut usize) -> Option<f64> {
    let mut value = parse_factor(tokens, position)?;

    while let Some(operator @ ("*" | "/")) = tokens.get(*position).map(String::as_str) {
        *position += 1;
        let operand = parse_factor(tokens, position)?;

        value = match operator {
            "*" => value * operand,
            _ if operand == 0.0 => return None,
            _ => value / operand,
        };
    }

    Some(value)
}

fn parse_factor(tokens: &[String], position: &mut usize) -> Option<f64> {
    let token = tokens.get(*position)?;
    *position += 1;

    match token.as_str() {
        "-" => parse_factor(tokens, position).map(|value| -value),
        "(" => {
            let value = parse_sum(tokens, position);
            let closed = tokens.get(*position).is_some_and(|token| token == ")");
            *position += 1;

            if closed { value } else { None }
        }
        number => number.parse().ok().filter(|value: &f64| value.is_finite()),
    }
}

fn format_number(value: f64) -> String {
    let formatted = format!("{value:.2}");

    formatted.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn format_duration(seconds: f64) -> String {
    let whole = seconds as i64;

    match whole {
        _ if whole as f64 != seconds => format!("{} sec", format_number(seconds)),
        86400 => "1 day".to_owned(),
        _ if whole >= 86400 && whole % 86400 == 0 => format!("{} days", whole / 86400),
        3600 => "1 hour".to_owned(),
        _ if whole >= 3600 && whole % 3600 == 0 => format!("{} hrs", whole / 3600),
        _ if whole >= 60 && whole % 60 == 0 => format!("{} min", whole / 60),
        _ => format!("{whole} sec"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_splits_into_numbers_and_operators() {
        assert_eq!(tokenize("(5) / -1000"), ["(", "5", ")", "/", "-", "1000"]);
        assert_eq!(
            tokenize("( 249/5 )*(27)"),
            ["(", "249", "/", "5", ")", "*", "(", "27", ")"]
        );
    }

    #[test]
    fn durations_read_like_the_game() {
        assert_eq!(format_duration(10.0), "10 sec");
        assert_eq!(format_duration(1.5), "1.5 sec");
        assert_eq!(format_duration(120.0), "2 min");
        assert_eq!(format_duration(3600.0), "1 hour");
        assert_eq!(format_duration(7200.0), "2 hrs");
        assert_eq!(format_duration(172_800.0), "2 days");
    }
}
