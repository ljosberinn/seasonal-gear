//! Port of `app/Gear/ForeverEffectClassifier.php`: sorts item effects into categories such as
//! "When struck: Damage" by what their spells do (`SpellEffect.Effect` and `EffectAura`) and what
//! triggers their procs (`SpellAuraOptions.ProcTypeMask_0`), rather than by tooltip wording.

use std::collections::HashMap;

use indexmap::IndexMap;

use crate::gear::forever::OUTCOMES;
use crate::import::db2::Db2Directory;
use crate::import::php;
use crate::support::round;

/// `ItemEffect.TriggerType`
pub const TRIGGER_USE: i64 = 0;
pub const TRIGGER_EQUIP: i64 = 1;
pub const TRIGGER_HIT: i64 = 2;

const AURA_PROC_TRIGGER_SPELL: i64 = 42;
const AURA_PROC_TRIGGER_DAMAGE: i64 = 43;
const AURA_DAMAGE_SHIELD: i64 = 15;
const AURA_MOD_THREAT: i64 = 10;
const AURA_MOD_DAMAGE_TAKEN_FLAT: i64 = 87;
const EFFECT_THREAT: i64 = 63;

/// ProcFlags: killing a unit that yields experience or honor.
const PROC_KILL: i64 = 0x2;
/// ProcFlags: taking melee, ranged or spell hits.
const PROC_TAKEN: i64 = 0x8 | 0x20 | 0x80 | 0x200 | 0x800 | 0x2000 | 0x8000 | 0x20000 | 0x80000 | 0x0010_0000;
/// ProcFlags: dealing melee or ranged hits.
const PROC_DONE_ATTACK: i64 = 0x4 | 0x10 | 0x40 | 0x100 | 0x0040_0000 | 0x0080_0000;
/// ProcFlags: casting or landing spells.
const PROC_DONE_SPELL: i64 = 0x400 | 0x1000 | 0x4000 | 0x10000 | 0x40000;

/// `SpellEffect.Effect` values that cast another spell, which is what the effect really does.
const TRIGGER_EFFECTS: [i64; 2] = [64, 142];
/// `SpellEffect.EffectAura` values that cast another spell periodically.
const TRIGGER_AURAS: [i64; 1] = [23];
/// `SpellEffect.Effect` values that apply an aura.
const AURA_EFFECTS: [i64; 7] = [6, 35, 65, 119, 128, 129, 143];

fn effect_outcome(effect: i64) -> Option<&'static str> {
    Some(match effect {
        2 => "damage",
        9 => "life-steal",
        10 => "heal",
        19 => "extra-attacks",
        30 => "restore-power",
        5 | 50 | 252 => "teleport",
        28 => "summon",
        38 | 108 => "dispel",
        _ => return None,
    })
}

fn aura_outcome(aura: i64) -> Option<&'static str> {
    Some(match aura {
        3 => "dot",
        15 => "damage",
        53 => "life-steal",
        8 | 20 => "heal",
        69 => "absorb",
        24 | 21 => "restore-power",
        84 | 85 | 161 => "regeneration",
        5 | 6 | 7 | 12 | 25 | 26 | 27 | 56 | 60 | 67 => "crowd-control",
        33 => "slow",
        77 | 39 | 40 => "immunity",
        117 => "cc-resistance",
        31 | 129 => "run-speed",
        58 => "swim-speed",
        32 | 130 | 172 => "mount-speed",
        16 | 154 => "stealth",
        17 => "stealth-detection",
        107 | 108 | 112 => "ability-modifier",
        30 | 98 => "skill",
        155 => "water-breathing",
        144 | 105 => "slow-fall",
        87 | 14 | 113 => "damage-reduction",
        _ => return None,
    })
}

/// Auras that add stats; negative amounts weaken the target instead.
const STAT_AURAS: [i64; 34] = [
    13, 22, 29, 47, 49, 51, 52, 54, 55, 57, 65, 79, 99, 101, 102, 124, 131, 133, 135, 136, 137, 138, 140, 142, 168,
    180, 183, 189, 250, 274, 290, 306, 319, 674,
];
/// Auras whose bonus is a negative amount, like cheaper spells or ignoring resistances.
const REDUCING_STAT_AURAS: [i64; 3] = [72, 73, 123];
/// Auras changing how long crowd control lasts; negative amounts shorten it on the wearer.
const CROWD_CONTROL_DURATION_AURAS: [i64; 2] = [232, 245];
/// `SpellEffect.ImplicitTarget_0` values that aim at an enemy.
const ENEMY_TARGETS: [i64; 6] = [6, 15, 16, 24, 53, 77];

/// Triggered spells can nest; real chains stay well below this.
const MAX_DEPTH: u32 = 4;

#[derive(Clone, Copy, Debug)]
struct Effect {
    effect: i64,
    aura: i64,
    points: f64,
    trigger_spell: i64,
    on_enemy: bool,
}

type Outcome = (&'static str, Option<f64>);

pub struct EffectClassifier {
    effects: HashMap<i64, Vec<Effect>>,
    proc_flags: HashMap<i64, i64>,
}

fn has_unit(outcome: &str) -> bool {
    OUTCOMES
        .iter()
        .any(|known| known.value == outcome && known.unit.is_some())
}

impl EffectClassifier {
    pub fn new(db2: &Db2Directory) -> laravel::Result<Self> {
        let mut effects: HashMap<i64, Vec<Effect>> = HashMap::new();
        let mut proc_flags = HashMap::new();

        for row in db2.rows("SpellEffect")? {
            let row = row?;

            if row.get("DifficultyID") == "0" {
                effects.entry(row.int("SpellID")).or_default().push(Effect {
                    effect: row.int("Effect"),
                    aura: row.int("EffectAura"),
                    points: php::float(row.get("EffectBasePointsF")),
                    trigger_spell: row.int("EffectTriggerSpell"),
                    on_enemy: ENEMY_TARGETS.contains(&row.int("ImplicitTarget_0"))
                        || ENEMY_TARGETS.contains(&row.int("ImplicitTarget_1")),
                });
            }
        }

        for row in db2.rows("SpellAuraOptions")? {
            let row = row?;

            if row.get("DifficultyID") == "0" {
                proc_flags.insert(row.int("SpellID"), row.int("ProcTypeMask_0"));
            }
        }

        Ok(Self { effects, proc_flags })
    }

    /// Category keys such as `struck-damage` with the effect's comparable value, if its outcome has
    /// a unit.
    pub fn classify(&self, trigger_type: i64, spell_id: i64) -> IndexMap<String, Option<f64>> {
        let mut categories: IndexMap<String, Option<f64>> = IndexMap::new();
        let add = |categories: &mut IndexMap<String, Option<f64>>, trigger: &str, outcomes: &[Outcome]| {
            for (outcome, value) in outcomes {
                let key = format!("{trigger}-{outcome}");
                let previous = categories.get(&key).copied().flatten();
                let merged = match value {
                    Some(value) if has_unit(outcome) => Some(previous.map_or(*value, |previous| previous.max(*value))),
                    _ => previous,
                };
                categories.insert(key, merged);
            }
        };

        if trigger_type == TRIGGER_EQUIP {
            for effect in self.effects.get(&spell_id).into_iter().flatten() {
                if effect.aura == AURA_PROC_TRIGGER_SPELL || effect.aura == AURA_PROC_TRIGGER_DAMAGE {
                    let mut outcomes = if effect.aura == AURA_PROC_TRIGGER_DAMAGE {
                        vec![("damage", None)]
                    } else {
                        self.outcomes(effect.trigger_spell, 0)
                    };

                    if outcomes.is_empty() {
                        outcomes.push(("other", None));
                    }

                    for trigger in self.proc_triggers(spell_id) {
                        add(&mut categories, trigger, &outcomes);
                    }
                } else if effect.aura == AURA_DAMAGE_SHIELD {
                    add(&mut categories, "struck", &[("damage", None)]);
                } else {
                    add(&mut categories, "equip", &self.effect_outcomes(effect, 0, true));
                }
            }
        } else {
            let trigger = if trigger_type == TRIGGER_HIT { "hit" } else { "use" };
            add(&mut categories, trigger, &self.outcomes(spell_id, 0));
        }

        if categories.is_empty() {
            let trigger = match trigger_type {
                TRIGGER_USE => "use",
                TRIGGER_HIT => "hit",
                _ => "equip",
            };
            add(&mut categories, trigger, &[("other", None)]);
        }

        categories.sort_keys();

        categories
    }

    fn proc_triggers(&self, spell_id: i64) -> Vec<&'static str> {
        let flags = self.proc_flags.get(&spell_id).copied().unwrap_or_default();
        let triggers: Vec<&'static str> = [
            (PROC_TAKEN, "struck"),
            (PROC_DONE_ATTACK, "hit"),
            (PROC_DONE_SPELL, "cast"),
            (PROC_KILL, "kill"),
        ]
        .into_iter()
        .filter(|(mask, _)| flags & mask != 0)
        .map(|(_, trigger)| trigger)
        .collect();

        if triggers.is_empty() { vec!["equip"] } else { triggers }
    }

    fn outcomes(&self, spell_id: i64, depth: u32) -> Vec<Outcome> {
        if depth > MAX_DEPTH {
            return Vec::new();
        }

        self.effects
            .get(&spell_id)
            .into_iter()
            .flatten()
            .flat_map(|effect| self.effect_outcomes(effect, depth, false))
            .collect()
    }

    /// `is_passive`: part of an equip effect rather than something it triggers.
    fn effect_outcomes(&self, effect: &Effect, depth: u32, is_passive: bool) -> Vec<Outcome> {
        if TRIGGER_EFFECTS.contains(&effect.effect) || TRIGGER_AURAS.contains(&effect.aura) {
            return self.outcomes(effect.trigger_spell, depth + 1);
        }

        if effect.effect == EFFECT_THREAT {
            return if effect.points < 0.0 {
                vec![("threat-reduction", None)]
            } else {
                Vec::new()
            };
        }

        if let Some(outcome) = effect_outcome(effect.effect) {
            return vec![(outcome, None)];
        }

        if !AURA_EFFECTS.contains(&effect.effect) {
            return Vec::new();
        }

        let Effect {
            aura, points, on_enemy, ..
        } = *effect;

        if STAT_AURAS.contains(&aura) || REDUCING_STAT_AURAS.contains(&aura) {
            let is_bonus = if STAT_AURAS.contains(&aura) {
                points >= 0.0
            } else {
                points <= 0.0
            };

            return vec![(if is_bonus && !on_enemy { "stats" } else { "weaken" }, None)];
        }

        if aura == AURA_MOD_THREAT {
            let outcome = if points < 0.0 {
                "threat-reduction"
            } else {
                "threat-increase"
            };

            return vec![(outcome, Some(points.abs()))];
        }

        if CROWD_CONTROL_DURATION_AURAS.contains(&aura) {
            return if points < 0.0 {
                vec![("cc-resistance", Some(-points))]
            } else if on_enemy {
                vec![("weaken", None)]
            } else {
                Vec::new()
            };
        }

        let outcome = aura_outcome(aura);

        if outcome == Some("damage-reduction") && points > 0.0 {
            return if on_enemy { vec![("weaken", None)] } else { Vec::new() };
        }

        // Control and slows on yourself are drawbacks (or shapeshifts), and so are negative speeds
        // and the like.
        let Some(mut outcome) = outcome else {
            return Vec::new();
        };
        let is_penalty = match outcome {
            "crowd-control" | "slow" => !on_enemy,
            "damage-reduction" => false,
            _ => has_unit(outcome) && points < 0.0,
        };

        if is_penalty {
            return Vec::new();
        }

        if is_passive && outcome == "heal" {
            outcome = "regeneration";
        }

        vec![(outcome, value(outcome, aura, points))]
    }
}

fn value(outcome: &str, aura: i64, points: f64) -> Option<f64> {
    if !has_unit(outcome) {
        return None;
    }

    match outcome {
        // Flat damage taken reductions don't compare with the percentage ones.
        "damage-reduction" => (aura == AURA_MOD_DAMAGE_TAKEN_FLAT && points < 0.0).then_some(-points),
        // Stealth levels are stored as five points per level, like the tooltips' `${$s1/5}`.
        "stealth" | "stealth-detection" => Some(round(points / 5.0, 0)),
        _ => Some(points),
    }
}
