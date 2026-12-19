//! The editors' work light: what is drawn lit brighter and its fog thinned, so that the work on a
//! dark stage can be seen. It changes the picture only: the stage's look and the light it is raced
//! in stay as they are.
//!
//! The brightness is a percentage. The light tables are lifted two ways together: each corner's
//! own light is raised towards full (a corner made dark by its light comes up as well), and the
//! stage's colours are mixed towards the plain light (a night look's dark tint gives way). The fog
//! is thinned by the same share, and is gone at full brightness.

use super::light::ENTRIES;

/// The least brightness the slider gives, in percent (above 0, which is the light off).
pub const LEAST_PERCENT: u8 = 10;
/// The most brightness, in percent: the stage drawn in the plain light, without fog.
pub const MOST_PERCENT: u8 = 100;
/// The brightness the work light starts at, in percent.
pub const DEFAULT_PERCENT: u8 = 50;

/// How far a corner's light is raised towards full at the most brightness, as a fraction
/// (numerator, denominator): a half, so the darkest corner is drawn at half light and the
/// shading between corners is kept.
const RAISE_AT_MOST: (u32, u32) = (1, 2);

/// The highest light of a corner (and the last entry of a table).
const FULL: u32 = (ENTRIES - 1) as u32;

/// A work light of a brightness from `LEAST_PERCENT` to `MOST_PERCENT`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkLight {
    percent: u8,
}

impl WorkLight {
    /// A work light of `percent` brightness, held to `LEAST_PERCENT ..= MOST_PERCENT`.
    pub fn new(percent: u8) -> Self {
        Self {
            percent: percent.clamp(LEAST_PERCENT, MOST_PERCENT),
        }
    }

    /// Its brightness in percent.
    pub fn percent(self) -> u8 {
        self.percent
    }

    /// The light table drawn under the work light. `stage` is the table the stage's look gives
    /// (entry n the colour of a corner of light n), `plain` the plain light's: entry n is taken at
    /// n raised towards full, and the stage's colour there mixed towards the plain one by the
    /// brightness.
    pub fn light_table(self, stage: &[u32; ENTRIES], plain: &[u32; ENTRIES]) -> [u32; ENTRIES] {
        let percent = u32::from(self.percent);
        let most = u32::from(MOST_PERCENT);
        let (num, den) = RAISE_AT_MOST;
        std::array::from_fn(|n| {
            let n = n as u32;
            let raised = n + (FULL - n) * percent * num / (most * den);
            let at = raised.min(FULL) as usize;
            mix(stage[at], plain[at], percent, most)
        })
    }

    /// A fog level drawn under the work light (0 no fog .. 255 the fog's colour only): thinned by
    /// the brightness.
    pub fn fog_level(self, level: u8) -> u8 {
        let left = u32::from(MOST_PERCENT - self.percent);
        (u32::from(level) * left / u32::from(MOST_PERCENT)) as u8
    }
}

/// Each byte of `from` taken `part` over `whole` of the way to `to`'s.
fn mix(from: u32, to: u32, part: u32, whole: u32) -> u32 {
    (0..4).fold(0, |packed, k| {
        let shift = k * 8;
        let a = (from >> shift & 0xFF) as i32;
        let b = (to >> shift & 0xFF) as i32;
        let byte = a + (b - a) * part as i32 / whole as i32;
        packed | (byte as u32 & 0xFF) << shift
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::light::ramp;

    /// A night look's table: from black to a dim blue.
    fn night() -> [u32; ENTRIES] {
        ramp([0, 0, 0], [0x20, 0x20, 0x40])
    }

    fn plain() -> [u32; ENTRIES] {
        ramp([0, 0, 0], [0xFF, 0xFF, 0xFF])
    }

    fn red(c: u32) -> u32 {
        c >> 16 & 0xFF
    }

    #[test]
    fn brightness_is_held_to_its_range() {
        assert_eq!(WorkLight::new(0).percent(), LEAST_PERCENT);
        assert_eq!(WorkLight::new(200).percent(), MOST_PERCENT);
        assert_eq!(WorkLight::new(DEFAULT_PERCENT).percent(), DEFAULT_PERCENT);
    }

    #[test]
    fn every_entry_is_brighter_and_keeps_its_order() {
        let (stage, plain) = (night(), plain());
        for percent in [LEAST_PERCENT, DEFAULT_PERCENT, MOST_PERCENT] {
            let lit = WorkLight::new(percent).light_table(&stage, &plain);
            for n in 0..ENTRIES {
                assert!(red(lit[n]) >= red(stage[n]), "{percent}% entry {n}");
                assert_eq!(lit[n] >> 24, 0xFF, "the alpha stays full");
                if n > 0 {
                    assert!(red(lit[n]) >= red(lit[n - 1]), "{percent}% entry {n}");
                }
            }
        }
    }

    #[test]
    fn a_corner_dark_by_its_own_light_comes_up() {
        // A corner of light 0 is black in any look: the work light raises it all the same.
        let (stage, plain) = (night(), plain());
        let half = WorkLight::new(DEFAULT_PERCENT).light_table(&stage, &plain);
        let full = WorkLight::new(MOST_PERCENT).light_table(&stage, &plain);
        assert_eq!(red(stage[0]), 0);
        assert!(red(half[0]) > 0x10);
        // At the most brightness the darkest corner is at half light, the brightest at full.
        assert_eq!(full[0], plain[0x7F]);
        assert_eq!(full[0xFF], plain[0xFF]);
    }

    #[test]
    fn brighter_is_brighter() {
        let (stage, plain) = (night(), plain());
        let lower = WorkLight::new(30).light_table(&stage, &plain);
        let higher = WorkLight::new(80).light_table(&stage, &plain);
        for n in 0..ENTRIES {
            assert!(red(higher[n]) >= red(lower[n]), "entry {n}");
        }
        assert!(red(higher[0x40]) > red(lower[0x40]));
    }

    #[test]
    fn fog_thins_and_is_gone_at_full() {
        assert_eq!(WorkLight::new(MOST_PERCENT).fog_level(0xFF), 0);
        assert_eq!(WorkLight::new(DEFAULT_PERCENT).fog_level(200), 100);
        assert_eq!(WorkLight::new(LEAST_PERCENT).fog_level(0), 0);
        assert!(WorkLight::new(LEAST_PERCENT).fog_level(0xFF) < 0xFF);
    }
}
