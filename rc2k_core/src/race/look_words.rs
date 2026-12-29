//! What a look shows, in words: the light (day, dusk or night), thick fog, and the rain or snow
//! with how much of it falls. The stage page says it of a stage run in a look and a fall given in
//! place of its own (`programs::race_setup::Conditions`), so that the player knows before the
//! start what the race will look like.
//!
//! The words are read from the look's own figures, never from a list of stages: any look reads,
//! a stage's of the game or a mod's, or a look file.
//!
//! - **Night**: the lit colour (what full light paints a face with) is dark.
//! - **Dusk**: not night, but the cars drive with their lights on.
//! - **Thick fog**: the fog is a light colour and covers half of what lies two cells of the course
//!   grid away (the fog of a dark look is its darkness, not a fog).
//! - **Rain / snow**: the fall given, or else the look's own (the most it holds); light below
//!   `LIGHT_FALL`, heavy from `HEAVY_FALL`.

use crate::race::look::{Fall, dword};
use crate::strings::own::id;

/// The brightest a channel of the lit colour is in a look said to be night.
const NIGHT_LIT: u32 = 64;
/// The darkest the brightest channel of a fog colour is for the fog to be said to be fog.
const FOG_LIGHT: u32 = 96;
/// The fog's level at which it is said to cover what lies behind it (of 255, full).
const FOG_HALF: i32 = 128;
/// Thick fog covers half of what lies nearer than this many cells of the course grid.
const THICK_FOG_CELLS: i32 = 2;
/// Less than this falls as light rain or snow; this much and more as heavy.
pub const LIGHT_FALL: u32 = 80;
pub const HEAVY_FALL: u32 = 170;
/// The most rain or snow the engine tells apart (a look's own may hold more; it falls as this).
const MOST_FALL: u32 = 0xFF;

// The places in a look's preferences that are read.
const LIT_COLOUR_AT: usize = 0x60C;
const FOG_COLOUR_AT: usize = 0x618;
const DRAW_LEVEL_AT: usize = 0x1FD0;
const FOG_START_BY_LEVEL_AT: usize = 0x1FFC;
const FOG_LOW_BY_LEVEL_AT: usize = 0x2010;
/// The draw distance's levels (each table above has one figure for each).
const DRAW_LEVELS: u32 = 5;

/// How light it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    Day,
    Dusk,
    Night,
}

/// How much falls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Amount {
    Light,
    Steady,
    Heavy,
}

/// The rain or snow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Falling {
    Dry,
    Rain(Amount),
    Snow(Amount),
}

/// What a look shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LookWords {
    pub light: Light,
    pub fog: bool,
    pub falling: Falling,
}

impl LookWords {
    /// What the look `prefs` (a stage's preferences) shows with the fall `fall` laid over it (none:
    /// the look's own).
    pub fn of(prefs: &[u8], fall: Option<Fall>) -> LookWords {
        let colour = |at: usize| (0..3).map(|k| dword(prefs, at + 4 * k)).max().unwrap_or(0);
        let light = if colour(LIT_COLOUR_AT) < NIGHT_LIT {
            Light::Night
        } else if crate::stage_edit::sections::cars_lights(prefs) {
            Light::Dusk
        } else {
            Light::Day
        };
        let fog = colour(FOG_COLOUR_AT) >= FOG_LIGHT && thick_fog(prefs);
        let fall = fall.unwrap_or_else(|| Fall::of(prefs));
        let most = fall.range[0].max(fall.range[1]).min(MOST_FALL);
        let amount = if most < LIGHT_FALL {
            Amount::Light
        } else if most < HEAVY_FALL {
            Amount::Steady
        } else {
            Amount::Heavy
        };
        let falling = match (most, fall.snow) {
            (0, _) => Falling::Dry,
            (_, false) => Falling::Rain(amount),
            (_, true) => Falling::Snow(amount),
        };
        LookWords {
            light,
            fog,
            falling,
        }
    }

    /// The own texts that say it, in the order they are read: the light, the fog if there is any,
    /// the rain or snow (or a dry road). Each is a short sentence of its own ("Night."), so the
    /// line is the texts with a space between them in any language.
    pub fn text_ids(&self) -> Vec<u32> {
        let mut ids = vec![match self.light {
            Light::Day => id::CONDITIONS_DAY,
            Light::Dusk => id::CONDITIONS_DUSK,
            Light::Night => id::CONDITIONS_NIGHT,
        }];
        if self.fog {
            ids.push(id::CONDITIONS_FOG);
        }
        ids.push(match self.falling {
            Falling::Dry => id::CONDITIONS_DRY,
            Falling::Rain(Amount::Light) => id::CONDITIONS_LIGHT_RAIN,
            Falling::Rain(Amount::Steady) => id::CONDITIONS_RAIN,
            Falling::Rain(Amount::Heavy) => id::CONDITIONS_HEAVY_RAIN,
            Falling::Snow(Amount::Light) => id::CONDITIONS_LIGHT_SNOW,
            Falling::Snow(Amount::Steady) => id::CONDITIONS_SNOW,
            Falling::Snow(Amount::Heavy) => id::CONDITIONS_HEAVY_SNOW,
        });
        ids
    }
}

/// Whether the look's fog (at the draw distance's level it is drawn at) covers half of what lies
/// `THICK_FOG_CELLS` cells away. The fog at a distance of `d` cells is `start + low * d` (the fog
/// table, `race::view::fog_table`, steps `low` / 256 a unit, 256 units to a cell).
fn thick_fog(prefs: &[u8]) -> bool {
    let level = (dword(prefs, DRAW_LEVEL_AT) as i32).clamp(0, DRAW_LEVELS as i32 - 1) as usize;
    let start = dword(prefs, FOG_START_BY_LEVEL_AT + 4 * level) as i32;
    let low = dword(prefs, FOG_LOW_BY_LEVEL_AT + 4 * level) as i32;
    low > 0 && FOG_HALF.saturating_sub(start) < low.saturating_mul(THICK_FOG_CELLS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::look::set_dword;
    use crate::race::stage_files::PREFS_SIZE;

    /// A day look: white light, a far grey haze, no rain, the cars' lights off.
    fn day() -> Vec<u8> {
        let mut prefs = vec![0; PREFS_SIZE];
        for k in 0..3 {
            set_dword(&mut prefs, LIT_COLOUR_AT + 4 * k, 255);
            set_dword(&mut prefs, FOG_COLOUR_AT + 4 * k, 160);
        }
        set_dword(&mut prefs, FOG_START_BY_LEVEL_AT, -500i32 as u32);
        set_dword(&mut prefs, FOG_LOW_BY_LEVEL_AT, 80);
        prefs
    }

    /// Where a look keeps whether the cars drive with their lights on (its lowest bit).
    const CARS_LIGHTS_AT: usize = 0x6A0;

    fn lights_on(prefs: &mut [u8]) {
        let flags = dword(prefs, CARS_LIGHTS_AT);
        set_dword(prefs, CARS_LIGHTS_AT, flags | 1);
    }

    #[test]
    fn the_light_is_read_from_the_lit_colour_and_the_cars_lights() {
        let mut prefs = day();
        assert_eq!(LookWords::of(&prefs, None).light, Light::Day);
        lights_on(&mut prefs);
        assert_eq!(LookWords::of(&prefs, None).light, Light::Dusk);
        for k in 0..3 {
            set_dword(&mut prefs, LIT_COLOUR_AT + 4 * k, 32);
        }
        assert_eq!(LookWords::of(&prefs, None).light, Light::Night);
        assert_eq!(
            LookWords::of(&prefs, None).text_ids(),
            [id::CONDITIONS_NIGHT, id::CONDITIONS_DRY]
        );
    }

    #[test]
    fn thick_fog_is_a_light_fog_that_covers_what_is_near() {
        let mut prefs = day();
        assert!(!LookWords::of(&prefs, None).fog);
        // Half covered a cell away.
        set_dword(&mut prefs, FOG_START_BY_LEVEL_AT, 90);
        set_dword(&mut prefs, FOG_LOW_BY_LEVEL_AT, 40);
        assert!(LookWords::of(&prefs, None).fog);
        // The same fog in black is the night's dark, not a fog.
        for k in 0..3 {
            set_dword(&mut prefs, FOG_COLOUR_AT + 4 * k, 16);
        }
        assert!(!LookWords::of(&prefs, None).fog);
        // A fog table with no step never thickens.
        let mut flat = day();
        set_dword(&mut flat, FOG_LOW_BY_LEVEL_AT, 0);
        assert!(!LookWords::of(&flat, None).fog);
    }

    #[test]
    fn the_draw_level_picks_the_fog_figures() {
        let mut prefs = day();
        set_dword(&mut prefs, DRAW_LEVEL_AT, 1);
        set_dword(&mut prefs, FOG_START_BY_LEVEL_AT + 4, 100);
        set_dword(&mut prefs, FOG_LOW_BY_LEVEL_AT + 4, 60);
        assert!(LookWords::of(&prefs, None).fog);
        // Past the levels: the last.
        set_dword(&mut prefs, DRAW_LEVEL_AT, 9);
        assert!(!LookWords::of(&prefs, None).fog);
    }

    #[test]
    fn the_fall_given_wins_over_the_looks_own_and_is_said_by_its_amount() {
        let mut prefs = day();
        Fall {
            range: [100, 999],
            snow: false,
        }
        .put(&mut prefs);
        // The look's own, the most it holds (held to what the engine tells apart).
        assert_eq!(
            LookWords::of(&prefs, None).falling,
            Falling::Rain(Amount::Heavy)
        );
        // A fall of 0 dries it.
        assert_eq!(
            LookWords::of(&prefs, Some(Fall::even(0, false))).falling,
            Falling::Dry
        );
        let said = |amount: u8, snow: bool| {
            LookWords::of(&prefs, Some(Fall::even(amount, snow)))
                .text_ids()
                .pop()
        };
        assert_eq!(said(1, false), Some(id::CONDITIONS_LIGHT_RAIN));
        assert_eq!(said(LIGHT_FALL as u8, false), Some(id::CONDITIONS_RAIN));
        assert_eq!(said(HEAVY_FALL as u8 - 1, true), Some(id::CONDITIONS_SNOW));
        assert_eq!(
            said(HEAVY_FALL as u8, true),
            Some(id::CONDITIONS_HEAVY_SNOW)
        );
        assert_eq!(said(30, true), Some(id::CONDITIONS_LIGHT_SNOW));
        assert_eq!(said(255, false), Some(id::CONDITIONS_HEAVY_RAIN));
        // The snow switch of a look with nothing falling is a dry road.
        let mut snowless = day();
        Fall {
            range: [0, 0],
            snow: true,
        }
        .put(&mut snowless);
        assert_eq!(LookWords::of(&snowless, None).falling, Falling::Dry);
    }

    #[test]
    fn the_words_come_in_order_light_fog_fall() {
        let mut prefs = day();
        lights_on(&mut prefs);
        set_dword(&mut prefs, FOG_START_BY_LEVEL_AT, 90);
        set_dword(&mut prefs, FOG_LOW_BY_LEVEL_AT, 40);
        assert_eq!(
            LookWords::of(&prefs, Some(Fall::even(120, false))).text_ids(),
            [id::CONDITIONS_DUSK, id::CONDITIONS_FOG, id::CONDITIONS_RAIN]
        );
    }
}
