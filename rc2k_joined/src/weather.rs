//! The weather and the time of day along a connected rally's route: the look of each stage (its
//! light, fog, sun, lamps and rain or snow) changes gradually, from three quarters of the way
//! through a stage to the next stage's first checkpoint, instead of all at once at the bank's
//! switch.
//!
//! Which look is in force is a pure function of the player's checkpoint (`mix_at`), as the bank
//! is (`banks::bank_at`): the same drive always reads the same numbers. What is not a number
//! to mix is mixed by drawing both (the sky, `mix_skies`: the old fades out as the new fades in),
//! or switches half way through the mix (the cars' lights flags, which only say on or off, and the
//! shown and flat-depth switches).

use super::course::{dword, set_dword};

/// The part of a stage, from its first checkpoint, after which its look begins to change.
pub const MIX_FROM: f64 = 0.75;

/// A look in force: stage `from`'s own (`to == from`, `t == 0`), or between stage `from`'s and
/// stage `to`'s, `t` of the way (0 < `t` < 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mix {
    pub from: usize,
    pub to: usize,
    pub t: f64,
}

impl Mix {
    fn stage(stage: usize) -> Self {
        Self {
            from: stage,
            to: stage,
            t: 0.0,
        }
    }
}

/// The look at a checkpoint. `stages` are the stages' first and last checkpoints along the route,
/// in order. A stage's look holds up to `MIX_FROM` of its checkpoints and changes into the next
/// stage's linearly, by checkpoints (8 m each), arriving at the next stage's first checkpoint; the
/// last stage's look holds to the end.
pub fn mix_at(stages: &[(u32, u32)], checkpoint: u32) -> Mix {
    let stage = stages
        .partition_point(|&(first, _)| first <= checkpoint)
        .saturating_sub(1);
    let (Some(&(first, last)), Some(&(next, _))) = (stages.get(stage), stages.get(stage + 1))
    else {
        return Mix::stage(stage);
    };
    let begins = first + (f64::from(last.saturating_sub(first)) * MIX_FROM).ceil() as u32;
    if checkpoint <= begins || next <= begins {
        return Mix::stage(stage);
    }
    Mix {
        from: stage,
        to: stage + 1,
        t: f64::from(checkpoint - begins) / f64::from(next - begins),
    }
}

// The places in a stage's preferences of what is mixed.
const SKY_HEIGHT_AT: usize = 0x664;
const SKY_TURN_AT: usize = 0x680;
const PRECIPITATION_AT: usize = 0x690;
const NOISE_PICK_AT: usize = 0x698;
const LAMP_TABLES_AT: usize = 0x1898;
const GLARE_END: usize = 0x18C8;
/// A face's see-through value of full opacity (a byte).
const OPAQUE: u32 = 0xFF;
/// The most rain or snow the engine tells apart: an amount is held to a byte.
const MOST_FALL: u32 = 0xFF;
/// A turn's whole circle: the sun's turn is a byte.
const TURN: i32 = 256;

/// How a run of dwords changes from one stage's to the next's.
#[derive(Clone, Copy)]
enum Rule {
    /// Each dword, as a signed number, moves in proportion.
    Linear,
    /// A turn (a byte), moving the short way round.
    Turn,
    /// The first stage's until half way, then the next's.
    Switch,
}

/// A run of `words` dwords from `at`, with its rule.
struct Field {
    at: usize,
    words: usize,
    rule: Rule,
}

const fn field(at: usize, words: usize, rule: Rule) -> Field {
    Field { at, words, rule }
}

/// What changes with the weather and the time of day, by the places in the preferences. Not here:
/// the rain and snow (their own rule, `Fall`). The stage's lighting switch (0x668) is left to the
/// bank: a race's scene is always lit with the stage's own colours, whatever the switch says.
const FIELDS: [Field; 12] = [
    // The dark, lit and fog colours.
    field(0x600, 9, Rule::Linear),
    // The light's level and strength.
    field(0x630, 2, Rule::Linear),
    // The fog's low, end and near figures.
    field(0x654, 3, Rule::Linear),
    // The sky's height (each sky is drawn at its own; the mixed one only turns the sun's glare).
    field(0x664, 1, Rule::Linear),
    // The fog's high figure, the shine and the shadow.
    field(0x66C, 3, Rule::Linear),
    // The flat-depth and shown switches.
    field(0x678, 2, Rule::Switch),
    // The sky's turn (the sun's glare is drawn at the sun's turn and the sky's together, turned by
    // the sky's own turn, so the mixed figure keeps it from stepping), the sun's turn and height.
    field(0x680, 2, Rule::Turn),
    field(0x688, 1, Rule::Linear),
    // The flags of the cars' lights, marks and lamps.
    field(0x69C, 2, Rule::Switch),
    // The fog's start, the objects' light strength and the fog's far figure.
    field(0x6A4, 3, Rule::Linear),
    // The lamps', the car's light and the glare's colours.
    field(
        LAMP_TABLES_AT,
        (GLARE_END - LAMP_TABLES_AT) / 4,
        Rule::Linear,
    ),
    // The tables the draw distance picks its figures from: the reach, the fog's end, start, low
    // and high figures and the nearer figure, five levels each.
    field(0x1FD4, 30, Rule::Linear),
];

/// A stage's sky: the object it is drawn from (a slot of the race's object table), and its turn
/// and height as the preferences hold them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sky {
    pub slot: u32,
    pub turn: u32,
    pub height: u32,
}

impl Sky {
    /// The sky of a stage's preferences, drawn from `slot`.
    pub fn of(prefs: &[u8], slot: u32) -> Self {
        Self {
            slot,
            turn: dword(prefs, SKY_TURN_AT),
            height: dword(prefs, SKY_HEIGHT_AT),
        }
    }
}

/// The skies drawn at one place of the route: `under` whole, and over it, when the look is
/// between two stages', the next stage's, `amount` of 255 opaque.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Skies {
    pub under: Sky,
    pub over: Option<(Sky, u32)>,
}

/// The skies `t` of the way from one stage's look to the next's: the old sky whole with the new
/// one drawn over it `t` as opaque, which is the old fading out and the new fading in. One sky
/// alone at the ends, and when the two are the same.
pub fn mix_skies(from: Sky, to: Sky, t: f64) -> Skies {
    let amount = (t * f64::from(OPAQUE))
        .round()
        .clamp(0.0, f64::from(OPAQUE)) as u32;
    match amount {
        _ if from == to => Skies {
            under: if t < 0.5 { from } else { to },
            over: None,
        },
        0 => Skies {
            under: from,
            over: None,
        },
        OPAQUE => Skies {
            under: to,
            over: None,
        },
        _ => Skies {
            under: from,
            over: Some((to, amount)),
        },
    }
}

/// A rain or snow fall: the range its amount is scaled into (the amount at a place is a noise map
/// scaled into it) and whether it is snow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fall {
    pub range: [u32; 2],
    pub snow: bool,
}

impl Fall {
    fn read(prefs: &[u8]) -> Self {
        Self {
            range: [
                dword(prefs, PRECIPITATION_AT),
                dword(prefs, PRECIPITATION_AT + 4),
            ],
            snow: dword(prefs, NOISE_PICK_AT) != 0,
        }
    }

    fn write(self, prefs: &mut [u8]) {
        set_dword(prefs, PRECIPITATION_AT, self.range[0]);
        set_dword(prefs, PRECIPITATION_AT + 4, self.range[1]);
        set_dword(prefs, NOISE_PICK_AT, u32::from(self.snow));
    }

    fn none(self) -> bool {
        self.range == [0, 0]
    }

    /// The range with amounts held to what the engine tells apart, each bound `by` as much.
    fn held_by(self, by: f64) -> [u32; 2] {
        self.range.map(|bound| scale(bound.min(MOST_FALL), by))
    }
}

fn scale(value: u32, by: f64) -> u32 {
    (f64::from(value) * by).round() as u32
}

/// A fall `t` of the way from one stage's to the next's. Amounts are held to the byte the engine
/// holds them to, so that a heavy fall (999) does not reach its full amount a quarter of the way
/// in. A stage with no fall takes the other's kind and the fall grows from, or fades to, nothing;
/// rain into snow (or snow into rain) fades the first out by half way and the second in after it.
pub fn mix_fall(from: Fall, to: Fall, t: f64) -> Fall {
    let lerp = |a: [u32; 2], b: [u32; 2]| {
        [0, 1].map(|n| (f64::from(a[n]) + (f64::from(b[n]) - f64::from(a[n])) * t).round() as u32)
    };
    match (from.none(), to.none()) {
        (true, true) => Fall {
            range: [0, 0],
            snow: if t < 0.5 { from.snow } else { to.snow },
        },
        (true, false) => Fall {
            range: lerp([0, 0], to.held_by(1.0)),
            snow: to.snow,
        },
        (false, true) => Fall {
            range: lerp(from.held_by(1.0), [0, 0]),
            snow: from.snow,
        },
        (false, false) if from.snow == to.snow => Fall {
            range: lerp(from.held_by(1.0), to.held_by(1.0)),
            snow: from.snow,
        },
        (false, false) if t < 0.5 => Fall {
            range: from.held_by(1.0 - 2.0 * t),
            snow: from.snow,
        },
        (false, false) => Fall {
            range: to.held_by(2.0 * t - 1.0),
            snow: to.snow,
        },
    }
}

/// A turn (a byte) `t` of the way from `a` to `b`, the short way round.
fn mix_turn(a: u32, b: u32, t: f64) -> u32 {
    let (a, b) = ((a & 0xFF) as i32, (b & 0xFF) as i32);
    let short = (b - a + TURN / 2).rem_euclid(TURN) - TURN / 2;
    ((f64::from(a) + f64::from(short) * t).round() as i32).rem_euclid(TURN) as u32
}

/// Writes the look of a stage's preferences `from` that is `t` of the way to the preferences `to`
/// into `into` (a race's own, which keeps the rest). At `t` 0 and 1 it is the stage's own look to
/// the byte.
pub fn overlay(into: &mut [u8], from: &[u8], to: &[u8], t: f64) {
    if t <= 0.0 || t >= 1.0 {
        let stage = if t <= 0.0 { from } else { to };
        for field in &FIELDS {
            let at = field.at;
            into[at..at + 4 * field.words].copy_from_slice(&stage[at..at + 4 * field.words]);
        }
        Fall::read(stage).write(into);
        return;
    }
    for field in &FIELDS {
        for word in 0..field.words {
            let at = field.at + 4 * word;
            let (x, y) = (dword(from, at), dword(to, at));
            let value = match field.rule {
                Rule::Linear => {
                    let (x, y) = (f64::from(x as i32), f64::from(y as i32));
                    (x + (y - x) * t).round() as i32 as u32
                }
                Rule::Turn => mix_turn(x, y, t),
                Rule::Switch => {
                    if t < 0.5 {
                        x
                    } else {
                        y
                    }
                }
            };
            set_dword(into, at, value);
        }
    }
    mix_fall(Fall::read(from), Fall::read(to), t).write(into);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::PREFS_SIZE;

    fn prefs(level: u32) -> Vec<u8> {
        let mut p = vec![0u8; PREFS_SIZE];
        set_dword(&mut p, 0x630, level);
        p
    }

    fn at(p: &[u8], at: usize) -> u32 {
        dword(p, at)
    }

    #[test]
    fn the_look_changes_over_the_last_quarter_and_the_road() {
        // Two stages of 400 checkpoints, the road of 100 between.
        let stages = [(0, 399), (500, 899)];
        // Up to three quarters of the first stage: its own.
        assert_eq!(mix_at(&stages, 0), Mix::stage(0));
        assert_eq!(mix_at(&stages, 299), Mix::stage(0));
        assert_eq!(mix_at(&stages, 299 + 1), Mix::stage(0));
        let begin = mix_at(&stages, 301);
        assert_eq!((begin.from, begin.to), (0, 1));
        assert!(begin.t > 0.0 && begin.t < 0.02);
        // The road's middle is a little over half.
        let middle = mix_at(&stages, 450);
        assert!(middle.t > 0.7 && middle.t < 0.8, "{}", middle.t);
        // The next stage's first checkpoint: its own, and the last stage's holds to the end.
        assert_eq!(mix_at(&stages, 499).to, 1);
        assert_eq!(mix_at(&stages, 500), Mix::stage(1));
        assert_eq!(mix_at(&stages, 100_000), Mix::stage(1));
        assert_eq!(mix_at(&[], 5), Mix::stage(0));
        // Never decreasing, never past 1.
        let mut last = (0, 0.0);
        for cp in 0..1000 {
            let m = mix_at(&stages, cp);
            let progress = (m.from, m.t);
            assert!(progress >= last || m.from == m.to, "{cp}");
            assert!((0.0..1.0).contains(&m.t));
            last = progress;
        }
    }

    #[test]
    fn the_ends_are_the_stages_own_look_to_the_byte() {
        let mut a = prefs(100);
        let mut b = prefs(200);
        set_dword(&mut a, 0x618, 30);
        set_dword(&mut b, 0x618, 90);
        set_dword(&mut b, PRECIPITATION_AT, 5);
        set_dword(&mut b, NOISE_PICK_AT, 1);
        let mut live = prefs(7);
        overlay(&mut live, &a, &b, 0.0);
        assert_eq!(live, a);
        overlay(&mut live, &a, &b, 1.0);
        assert_eq!(live, b);
    }

    #[test]
    fn colours_and_figures_move_in_proportion() {
        let mut a = prefs(100);
        let mut b = prefs(200);
        set_dword(&mut a, 0x618, 30);
        set_dword(&mut b, 0x618, 90);
        // A signed figure (the fog's end is negative).
        set_dword(&mut a, 0x658, (-100i32) as u32);
        set_dword(&mut b, 0x658, (-300i32) as u32);
        let mut live = prefs(0);
        overlay(&mut live, &a, &b, 0.25);
        assert_eq!(at(&live, 0x630), 125);
        assert_eq!(at(&live, 0x618), 45);
        assert_eq!(at(&live, 0x658) as i32, -150);
    }

    #[test]
    fn the_skies_cross_fade_with_the_look() {
        let old = Sky {
            slot: 70,
            turn: 10,
            height: 0,
        };
        let new = Sky {
            slot: 77,
            turn: 200,
            height: 5,
        };
        assert_eq!(mix_skies(old, new, 0.0).over, None);
        assert_eq!(mix_skies(old, new, 0.0).under, old);
        assert_eq!(mix_skies(old, new, 0.001).under, old);
        assert_eq!(mix_skies(old, new, 0.001).over, None);
        let half = mix_skies(old, new, 0.5);
        assert_eq!((half.under, half.over), (old, Some((new, 128))));
        let late = mix_skies(old, new, 0.999);
        assert_eq!((late.under, late.over), (new, None));
        assert_eq!(mix_skies(old, new, 1.0).under, new);
        // The same sky on both sides is drawn once.
        assert_eq!(mix_skies(old, old, 0.5).over, None);
        // The new sky's opacity only grows.
        let mut last = 0;
        for step in 1..100 {
            let amount = mix_skies(old, new, f64::from(step) / 100.0)
                .over
                .map_or(OPAQUE, |(_, a)| a);
            assert!(amount >= last);
            last = amount;
        }
    }

    #[test]
    fn a_sky_is_read_from_the_preferences() {
        let mut p = prefs(0);
        set_dword(&mut p, SKY_TURN_AT, 110);
        set_dword(&mut p, SKY_HEIGHT_AT, (-30i32) as u32);
        let sky = Sky::of(&p, 3);
        assert_eq!((sky.slot, sky.turn, sky.height as i32), (3, 110, -30));
    }

    #[test]
    fn the_sun_turns_the_short_way_and_switches_change_at_half() {
        assert_eq!(mix_turn(250, 10, 0.5), 2);
        assert_eq!(mix_turn(10, 250, 0.5), 2);
        assert_eq!(mix_turn(100, 200, 0.5), 150);
        assert_eq!(mix_turn(0, 0, 0.7), 0);
        let mut a = prefs(0);
        let mut b = prefs(0);
        set_dword(&mut a, 0x6A0, 0);
        set_dword(&mut b, 0x6A0, 1);
        let mut live = prefs(0);
        overlay(&mut live, &a, &b, 0.49);
        assert_eq!(at(&live, 0x6A0), 0);
        overlay(&mut live, &a, &b, 0.5);
        assert_eq!(at(&live, 0x6A0), 1);
    }

    #[test]
    fn snow_grows_from_nothing_over_the_whole_mix() {
        let none = Fall {
            range: [0, 0],
            snow: true,
        };
        let heavy = Fall {
            range: [999, 999],
            snow: true,
        };
        assert_eq!(mix_fall(none, heavy, 0.5).range, [128, 128]);
        assert!(mix_fall(none, heavy, 0.5).snow);
        assert_eq!(mix_fall(heavy, none, 0.25).range, [191, 191]);
        // A stage with no fall takes the other's kind, whatever it has itself.
        let dry = Fall {
            range: [0, 0],
            snow: false,
        };
        assert!(mix_fall(dry, heavy, 0.1).snow);
        assert!(!mix_fall(dry, dry, 0.1).snow);
        // Two falls of one kind move in proportion.
        let light = Fall {
            range: [10, 150],
            snow: true,
        };
        assert_eq!(mix_fall(heavy, light, 0.5).range, [133, 203]);
    }

    #[test]
    fn rain_into_snow_stops_before_the_snow_starts() {
        let rain = Fall {
            range: [100, 200],
            snow: false,
        };
        let snow = Fall {
            range: [50, 100],
            snow: true,
        };
        let early = mix_fall(rain, snow, 0.25);
        assert!(!early.snow);
        assert_eq!(early.range, [50, 100]);
        assert_eq!(mix_fall(rain, snow, 0.5).range, [0, 0]);
        let late = mix_fall(rain, snow, 0.75);
        assert!(late.snow);
        assert_eq!(late.range, [25, 50]);
    }

    #[test]
    fn the_fields_are_ordered_apart_inside_the_preferences() {
        let mut end = 0;
        for field in &FIELDS {
            assert!(field.at >= end && field.words > 0);
            end = field.at + 4 * field.words;
            assert!(end <= PREFS_SIZE);
        }
        // Nothing of a bank's texture table, nor the
        // scene's two sizes, nor the draw distance's own level (0x1FD0).
        for (a, b) in [(0x100, 0x500), (0x6D0, 0x1898), (0x1BCC, 0x1FCC)] {
            assert!(FIELDS.iter().all(|f| f.at + 4 * f.words <= a || f.at >= b));
        }
        for kept in [0x668, 0x64C, 0x650, 0x1FD0] {
            assert!(
                FIELDS
                    .iter()
                    .all(|f| kept < f.at || kept >= f.at + 4 * f.words)
            );
        }
    }
}
