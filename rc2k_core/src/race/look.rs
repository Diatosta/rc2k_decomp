//! The look of a course at a place: the light, fog, sun, lamps, rain or snow and sky a stage's
//! preferences hold, and how one look turns into another between two places.
//!
//! A look is a stage's preferences file (`race::stage_files`). `overlay` writes the look that is
//! `t` of the way from one to another into a race's own preferences, field by field with the
//! rule of each; what is not a number to mix is mixed by drawing both (the sky, `mix_skies`: the
//! old fades out as the new fades in) or switches half way (the flags that only say on or off).
//! At `t` 0 and 1 the result is the look's own, to the byte. The fog is drawn from the two looks'
//! own fogs mixed (`fog_between`), not from the mixed figures.

use crate::race::stage_files::PREFS_SIZE;
use crate::race::view::{
    Fog, FogSettings, draw_distance_level, fog_colour, fog_table, grid_reach, sky_level,
};

/// The dword at `at` of a preferences file.
pub fn dword(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// Writes the dword at `at` of a preferences file.
pub fn set_dword(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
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

/// How a run of dwords changes from one look's to the next's.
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
/// race: a race's scene is always lit with the stage's own colours, whatever the switch says.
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

/// A look's sky: the object it is drawn from (a slot of the race's object table), and its turn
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
    /// The fall a look's preferences hold.
    pub fn of(prefs: &[u8]) -> Self {
        Self::read(prefs)
    }

    /// The same `amount` of rain (or of snow) all along the course: 0 none, up to `MOST_FALL`
    /// (the heaviest the engine tells apart).
    pub fn even(amount: u8, snow: bool) -> Self {
        Self {
            range: [u32::from(amount); 2],
            snow,
        }
    }

    /// Writes the fall into a look's preferences, in place of the one they hold.
    pub fn put(self, prefs: &mut [u8]) {
        self.write(prefs);
    }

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

/// A fall `t` of the way from one look's to the next's. Amounts are held to the byte the engine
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

/// The preferences `own` with the look of the file `file` (a stage's settings file) laid over
/// them: the fields `overlay` mixes come from the file, the rest stay. Refused: either is not the
/// size of a stage's preferences.
pub fn laid_over(own: &[u8], file: &[u8]) -> Result<Vec<u8>, String> {
    for (what, bytes) in [("the stage's own settings", own), ("the look's file", file)] {
        if bytes.len() != PREFS_SIZE {
            return Err(format!(
                "{what} are {} bytes, not the {PREFS_SIZE} of a stage's settings",
                bytes.len()
            ));
        }
    }
    let mut laid = own.to_vec();
    overlay(&mut laid, file, file, 0.0);
    Ok(laid)
}

// The fog's own figures in a look's preferences: the near and far parts, and the tables the draw
// distance level picks the fog's end, start, low and high from (five levels each).
const FOG_NEAR_AT: usize = 0x65C;
const FOG_FAR_AT: usize = 0x6AC;
const FOG_END_BY_LEVEL_AT: usize = 0x1FE8;
const FOG_START_BY_LEVEL_AT: usize = 0x1FFC;
const FOG_LOW_BY_LEVEL_AT: usize = 0x2010;
const FOG_HIGH_BY_LEVEL_AT: usize = 0x2024;
const REACH_BY_LEVEL_AT: usize = 0x1FD4;
// The fog's colour: red, green and blue, a dword each.
const FOG_COLOUR_AT: usize = 0x618;

/// A look's grid reach at the draw distance's `level` (the in-force reach it gives).
pub fn reach_of(prefs: &[u8], level: u32) -> u32 {
    grid_reach(dword(
        prefs,
        REACH_BY_LEVEL_AT + 4 * draw_distance_level(level) as usize,
    ))
}

/// A look's fog colour, as the view's fog takes it.
pub fn fog_colour_of(prefs: &[u8]) -> u32 {
    let channel = |n: usize| dword(prefs, FOG_COLOUR_AT + 4 * n);
    fog_colour(channel(0), channel(1), channel(2))
}

/// What one of two skies drawn over one another between two looks is drawn under: its own look's
/// sky level of the fog (`Fog::next`) and its own look's fog colour, so that each sky is seen as
/// in its own look and the change between them is the skies' cross-fade alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnSky {
    pub level: u32,
    pub colour: u32,
}

/// The fog settings of a look's preferences `prefs` at the draw distance `level` (held to the
/// levels there are), with the view's own parts (the scale and the table's length) of `view`.
pub fn fog_settings(prefs: &[u8], level: u32, view: &FogSettings) -> FogSettings {
    let at = |table: usize| table + 4 * draw_distance_level(level) as usize;
    FogSettings {
        low: dword(prefs, at(FOG_LOW_BY_LEVEL_AT)),
        high: dword(prefs, at(FOG_HIGH_BY_LEVEL_AT)),
        near: dword(prefs, FOG_NEAR_AT),
        far: dword(prefs, FOG_FAR_AT),
        start: dword(prefs, at(FOG_START_BY_LEVEL_AT)),
        end: dword(prefs, at(FOG_END_BY_LEVEL_AT)),
        ..*view
    }
}

/// The fog of a place between two looks: the fog drawn there, and each look's own sky level
/// (`Fog::next`, the fog every face of a sky gets), the old look's first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FogBetween {
    pub fog: Fog,
    pub skies: [u32; 2],
}

/// The fog `t` of the way from one look's fog to the next's (`from` and `to` their settings, each
/// with the length of its own look's fog table; `noise` the noise at the view's car; `length` the
/// length of the table drawn): each look's own fog (`view::fog_table`) over `length`, the two mixed
/// level by level, the far level too; and each look's own sky level (`view::sky_level`, over its
/// own length), under which each of the two skies drawn over one another is drawn (a sky is as
/// dark as its own look's fog makes it: a night stage's sky seen through a lighter look's fog shows
/// bright), the sky level of the fog drawn their mix. At `t` 0 and 1 the fog is the look's own.
///
/// The fog is not made from the mixed figures, as the rest of the look is: its levels are the low
/// figure times the table's length plus the end figure, so a mixed low figure, a whole number,
/// moves them a long way at each of its few steps while the end figure moves a little at a time,
/// and the fog (the sky's above all) went from light to dark and back over a change of look. The
/// table's length is the grid's reach in force, a mixed whole number too: so each look's sky
/// level is taken over its own look's length, not the length drawn.
pub fn fog_between(
    noise: u32,
    from: &FogSettings,
    to: &FogSettings,
    t: f64,
    length: u32,
) -> FogBetween {
    let drawn = |s: &FogSettings| fog_table(noise, &FogSettings { length, ..*s });
    let skies = [sky_level(noise, from), sky_level(noise, to)];
    let fog = if t <= 0.0 {
        Fog {
            next: skies[0],
            ..drawn(from)
        }
    } else if t >= 1.0 {
        Fog {
            next: skies[1],
            ..drawn(to)
        }
    } else {
        let (a, b) = (drawn(from), drawn(to));
        let mix = |x: u32, y: u32| {
            let (x, y) = (f64::from(x as i32), f64::from(y as i32));
            (x + (y - x) * t).round() as i32 as u32
        };
        Fog {
            step: mix(a.step, b.step),
            share: mix(a.share, b.share),
            near: mix(a.near, b.near),
            far: mix(a.far, b.far),
            table: a
                .table
                .iter()
                .zip(&b.table)
                .map(|(&x, &y)| mix(u32::from(x), u32::from(y)) as u8)
                .collect(),
            sum: mix(a.sum, b.sum),
            next: mix(skies[0], skies[1]),
        }
    };
    FogBetween { fog, skies }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::view::fog_length_of_reach;

    fn prefs(level: u32) -> Vec<u8> {
        let mut p = vec![0u8; PREFS_SIZE];
        set_dword(&mut p, 0x630, level);
        p
    }

    fn at(p: &[u8], at: usize) -> u32 {
        dword(p, at)
    }

    #[test]
    fn a_looks_fog_colour_is_its_three_channels() {
        let mut p = prefs(0);
        set_dword(&mut p, FOG_COLOUR_AT, 0x12);
        set_dword(&mut p, FOG_COLOUR_AT + 4, 0x34);
        set_dword(&mut p, FOG_COLOUR_AT + 8, 0x56);
        assert_eq!(fog_colour_of(&p), 0x12_3456);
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
    fn a_look_file_is_laid_over_the_stages_own_settings() {
        let mut own = prefs(100);
        set_dword(&mut own, 0x100, 77);
        let mut file = prefs(200);
        set_dword(&mut file, 0x100, 88);
        set_dword(&mut file, SKY_TURN_AT, 9);
        let laid = laid_over(&own, &file).unwrap();
        assert_eq!(at(&laid, 0x630), 200);
        assert_eq!(at(&laid, SKY_TURN_AT), 9);
        // What is not a look stays the stage's.
        assert_eq!(at(&laid, 0x100), 77);
        assert!(laid_over(&own, &file[1..]).is_err());
        assert!(laid_over(&own[1..], &file).is_err());
    }

    #[test]
    fn the_fields_are_ordered_apart_inside_the_preferences() {
        let mut end = 0;
        for field in &FIELDS {
            assert!(field.at >= end && field.words > 0);
            end = field.at + 4 * field.words;
            assert!(end <= PREFS_SIZE);
        }
        // Nothing of the texture table, nor the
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

    /// Preferences whose fog has the figures `low`, `start` and `end` at every draw distance level.
    fn fogged(low: i32, start: i32, end: i32) -> Vec<u8> {
        let mut p = vec![0u8; PREFS_SIZE];
        for level in 0..5 {
            set_dword(&mut p, FOG_LOW_BY_LEVEL_AT + 4 * level, low as u32);
            set_dword(&mut p, FOG_HIGH_BY_LEVEL_AT + 4 * level, low as u32);
            set_dword(&mut p, FOG_START_BY_LEVEL_AT + 4 * level, start as u32);
            set_dword(&mut p, FOG_END_BY_LEVEL_AT + 4 * level, end as u32);
            set_dword(&mut p, REACH_BY_LEVEL_AT + 4 * level, 8);
        }
        p
    }

    /// `prefs` with the grid's reach `reach` at every draw distance level.
    fn reaching(mut prefs: Vec<u8>, reach: u32) -> Vec<u8> {
        for level in 0..5 {
            set_dword(&mut prefs, REACH_BY_LEVEL_AT + 4 * level, reach);
        }
        prefs
    }

    /// A look's fog settings with its own table's length (its own reach's).
    fn own(prefs: &[u8], level: u32) -> FogSettings {
        let length = fog_length_of_reach(reach_of(prefs, level));
        fog_settings(prefs, level, &view(length))
    }

    /// The fogs over a change of look from `a` into `b` as a view draws them: the reach in force
    /// mixed as the rest of the look is (a whole number, so the table drawn changes its length in
    /// steps), and each look's own fog.
    fn fogs_drawn(a: &[u8], b: &[u8], level: u32, noise: u32) -> Vec<FogBetween> {
        let mut live = vec![0u8; PREFS_SIZE];
        ts().map(|t| {
            overlay(&mut live, a, b, t);
            let drawn = fog_length_of_reach(reach_of(&live, level));
            fog_between(noise, &own(a, level), &own(b, level), t, drawn)
        })
        .collect()
    }

    /// The view's own parts of the fog: a sun and a table of `length` levels.
    fn view(length: u32) -> FogSettings {
        FogSettings {
            low: 0,
            high: 0,
            scale: [0x40, 0x100],
            near: 0,
            far: 0,
            start: 0,
            end: 0,
            length,
        }
    }

    /// Whether a run of values never turns back (it may stand still).
    fn one_way(values: &[i64]) -> bool {
        let rises = values.windows(2).any(|w| w[1] > w[0]);
        let falls = values.windows(2).any(|w| w[1] < w[0]);
        !(rises && falls)
    }

    /// The places of a change of look the tests look at: 0 to 1 in 512 steps.
    fn ts() -> impl Iterator<Item = f64> {
        (0..=512).map(|n| f64::from(n) / 512.0)
    }

    /// Whether the fog between two looks goes one way at the sky and at every level of its table
    /// (as far as the shortest table drawn).
    fn goes_one_way(fogs: &[Fog]) -> bool {
        let sky: Vec<i64> = fogs.iter().map(|f| i64::from(f.next)).collect();
        let shortest = fogs.iter().map(|f| f.table.len()).min().unwrap_or(0);
        one_way(&sky)
            && (0..shortest).all(|n| {
                let level: Vec<i64> = fogs.iter().map(|f| i64::from(f.table[n])).collect();
                one_way(&level)
            })
    }

    #[test]
    fn a_looks_fog_settings_are_its_levels_figures() {
        let mut p = fogged(10, 21, -169);
        set_dword(&mut p, FOG_LOW_BY_LEVEL_AT + 8, 7);
        set_dword(&mut p, FOG_NEAR_AT, 3);
        set_dword(&mut p, FOG_FAR_AT, 4);
        let s = fog_settings(&p, 2, &view(0x800));
        assert_eq!((s.low, s.high, s.start, s.end as i32), (7, 10, 21, -169));
        assert_eq!(
            (s.near, s.far, s.length, s.scale),
            (3, 4, 0x800, [0x40, 0x100])
        );
        // A level past the last is the last one's.
        assert_eq!(fog_settings(&p, 9, &view(0x800)).low, 10);
    }

    #[test]
    fn the_fog_between_two_looks_is_each_looks_own_at_the_ends() {
        let (a, b) = (fogged(10, 21, -169), fogged(6, 0, 9));
        let v = view(0x800);
        let (sa, sb) = (fog_settings(&a, 0, &v), fog_settings(&b, 0, &v));
        assert_eq!(
            fog_between(77, &sa, &sb, 0.0, 0x800).fog,
            fog_table(77, &sa)
        );
        assert_eq!(
            fog_between(77, &sa, &sb, 1.0, 0x800).fog,
            fog_table(77, &sb)
        );
        // Each sky's own level, all along.
        let own = [fog_table(77, &sa).next, fog_table(77, &sb).next];
        assert_ne!(own[0], own[1]);
        assert!(ts().all(|t| fog_between(77, &sa, &sb, t, 0x800).skies == own));
    }

    #[test]
    fn the_fog_goes_one_way_over_a_change_of_look() {
        // A night stage into a dusk one, as the connected Jim Clark rally has them: a smaller low
        // figure and a later end.
        let (a, b) = (fogged(10, 21, -169), fogged(6, 0, 9));
        for length in [0x100, 0x800, 0x1000] {
            let v = view(length);
            let (sa, sb) = (fog_settings(&a, 0, &v), fog_settings(&b, 0, &v));
            let fogs: Vec<Fog> = ts()
                .map(|t| fog_between(0, &sa, &sb, t, length).fog)
                .collect();
            assert!(goes_one_way(&fogs), "length {length}");
        }
    }

    #[test]
    fn each_sky_keeps_its_own_level_while_the_reach_in_force_steps() {
        // The night look sees 8 cells, the dusk one 12: the table drawn grows in four steps.
        let a = reaching(fogged(10, 21, -169), 8);
        let b = reaching(fogged(6, 0, 9), 12);
        let between = fogs_drawn(&a, &b, 0, 0);
        let lengths: std::collections::BTreeSet<usize> =
            between.iter().map(|f| f.fog.table.len()).collect();
        assert_eq!(lengths.len(), 5);
        let own = [own(&a, 0), own(&b, 0)].map(|s| fog_table(0, &s).next);
        assert!(between.iter().all(|f| f.skies == own));
        let fogs: Vec<Fog> = between.into_iter().map(|f| f.fog).collect();
        assert!(goes_one_way(&fogs));
        assert_eq!((fogs[0].next, fogs[fogs.len() - 1].next), (own[0], own[1]));
    }

    /// The sky seen `t` of the way through a change of look: the old look's sky under its level,
    /// the new one's over it as see-through as the change has still to go (a level of 0 the sky
    /// clear, 0xFF all fog), in thousandths.
    fn sky_seen(levels: [u32; 2], t: f64) -> i64 {
        let clear = |level: u32| f64::from(0xFF - level);
        ((clear(levels[0]) * (1.0 - t) + clear(levels[1]) * t) * 1000.0).round() as i64
    }

    #[test]
    fn a_skys_level_over_the_length_drawn_would_turn_back() {
        // Each look's sky level taken over the table drawn (the reach in force, which steps), not
        // over its own look's. As in the connected Jim Clark rally: the new look sees less far and
        // is foggier, so its sky darkens the view while each step of the shrinking reach clears
        // the old sky's fog by a jump; the sky seen goes darker, lighter by a jump, darker again.
        let a = reaching(fogged(10, 21, -100), 12);
        let b = reaching(fogged(6, 0, 60), 8);
        let mut live = vec![0u8; PREFS_SIZE];
        let old: Vec<i64> = ts()
            .map(|t| {
                overlay(&mut live, &a, &b, t);
                let drawn = view(fog_length_of_reach(reach_of(&live, 0)));
                let levels = [&a, &b].map(|p| sky_level(0, &fog_settings(p, 0, &drawn)));
                sky_seen(levels, t)
            })
            .collect();
        assert!(!one_way(&old));
        let new: Vec<i64> = ts()
            .zip(fogs_drawn(&a, &b, 0, 0))
            .map(|(t, f)| sky_seen(f.skies, t))
            .collect();
        assert!(one_way(&new));
    }

    #[test]
    fn the_mixed_figures_would_not_make_a_fog_between_the_two() {
        // The fog made from the looks' figures mixed as the rest of the look is: the sky's fog
        // goes back and forth (why `fog_between` mixes the two fogs instead).
        let (a, b) = (fogged(10, 21, -169), fogged(6, 0, 9));
        let v = view(0x800);
        let mut live = vec![0u8; PREFS_SIZE];
        let fogs: Vec<Fog> = ts()
            .map(|t| {
                overlay(&mut live, &a, &b, t);
                fog_table(0, &fog_settings(&live, 0, &v))
            })
            .collect();
        assert!(!goes_one_way(&fogs));
    }

    /// Every pair of the game's stages (the stages any course of joined stages goes between, both
    /// ways), at every draw distance level: the fog over a change of look goes one way. Needs a
    /// game install (`RC2K_GOLDEN_INSTALL`, its `files/levels/LEVELnn/LOCALDAT`).
    #[test]
    #[ignore]
    fn every_pair_of_the_games_stages_fogs_one_way() {
        let install = std::env::var("RC2K_GOLDEN_INSTALL").expect("RC2K_GOLDEN_INSTALL");
        let levels = std::path::Path::new(&install).join("files/levels");
        let mut looks = Vec::new();
        for n in 1..=99 {
            if let Ok(bytes) = std::fs::read(levels.join(format!("LEVEL{n:02}/LOCALDAT"))) {
                // A file is laid over the preferences held (some are shorter than them, all hold
                // the fog's tables).
                assert!(bytes.len() >= FOG_HIGH_BY_LEVEL_AT + 20, "stage {n}");
                let mut look = vec![0u8; PREFS_SIZE];
                let held = bytes.len().min(PREFS_SIZE);
                look[..held].copy_from_slice(&bytes[..held]);
                looks.push((n, look));
            }
        }
        assert!(looks.len() >= 36, "the game's stages: {}", looks.len());
        let mut pairs = 0;
        for (n, a) in &looks {
            for (m, b) in &looks {
                if n == m {
                    continue;
                }
                for level in 0..5 {
                    let between = fogs_drawn(a, b, level, 0);
                    let own = [own(a, level), own(b, level)].map(|s| sky_level(0, &s));
                    assert!(between.iter().all(|f| f.skies == own));
                    let fogs: Vec<Fog> = between.into_iter().map(|f| f.fog).collect();
                    assert!(
                        goes_one_way(&fogs),
                        "stage {n} into stage {m}, level {level}"
                    );
                }
                pairs += 1;
            }
        }
        eprintln!("{pairs} pairs of stages fog one way");
    }
}
