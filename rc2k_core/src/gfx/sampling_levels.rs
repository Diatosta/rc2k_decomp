//! The two picture-quality choices of the graphics page that only the GPU renderers can carry out:
//! anisotropic filtering of the textures (how many samples along a slanted surface) and
//! multisample anti-aliasing of the 3D's edges (how many samples a pixel's coverage is tested
//! at). Each is a number of samples, 1 being off; the choices are the powers of two up to what
//! the hardware has ever offered, and what a device takes is its own limit, which the choice is
//! capped by wherever it is used.

/// The numbers a choice can be, smallest (off) first.
#[derive(Clone, Copy, Debug)]
pub struct Levels {
    choices: &'static [u32],
    /// The name of the options file's field, for the message of a value refused.
    field: &'static str,
}

/// Anisotropic filtering: off, 2x, 4x, 8x, 16x.
pub const ANISOTROPY: Levels = Levels {
    choices: &[1, 2, 4, 8, 16],
    field: "anisotropic_filtering",
};

/// Multisample anti-aliasing: off, 2x, 4x, 8x.
pub const MULTISAMPLING: Levels = Levels {
    choices: &[1, 2, 4, 8],
    field: "multisampling",
};

/// The choice when nothing was chosen: off.
pub const OFF: u32 = 1;

impl Levels {
    /// The nearest choice at or below `value` (a number from a hand-edited file); off when it
    /// is below them all.
    pub fn nearest(self, value: u32) -> u32 {
        self.choices
            .iter()
            .rev()
            .copied()
            .find(|&choice| choice <= value)
            .unwrap_or(OFF)
    }

    /// The largest choice that does not pass `value` or `limit`: what a choice comes to on a
    /// device that takes at most `limit`.
    pub fn capped(self, value: u32, limit: u32) -> u32 {
        self.nearest(value.min(limit))
    }

    /// The next choice (`up`) or the one before, among those up to `limit`; the ends stay where
    /// they are, and a value above the limit steps down from the limit's choice.
    pub fn step(self, value: u32, up: bool, limit: u32) -> u32 {
        let here = self.capped(value, limit);
        let at = self.choices.iter().position(|&c| c == here).unwrap_or(0);
        let to = if up {
            match self.choices.get(at + 1) {
                Some(&next) if next <= limit => at + 1,
                _ => at,
            }
        } else {
            at.saturating_sub(1)
        };
        self.choices[to]
    }

    /// Whether `value` is off (left out of the options file).
    pub fn is_off(value: &u32) -> bool {
        *value == OFF
    }

    /// The options file's field read: a number among the choices, or one between them (which
    /// goes down to one); zero or none past the largest is refused.
    pub fn read<'de, D: serde::Deserializer<'de>>(self, from: D) -> Result<u32, D::Error> {
        use serde::Deserialize;
        let value = u32::deserialize(from)?;
        let largest = self.choices[self.choices.len() - 1];
        if !(1..=largest).contains(&value) {
            return Err(serde::de::Error::custom(format!(
                "{} is one of {:?} (1 is off)",
                self.field, self.choices
            )));
        }
        Ok(self.nearest(value))
    }
}

/// The text of a choice on the page, after "off": `4x`.
pub fn times(value: u32) -> String {
    format!("{value}x")
}

/// The anisotropy's field in the options file.
pub mod anisotropy_option {
    pub fn serialize<S: serde::Serializer>(value: &u32, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_u32(*value)
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(from: D) -> Result<u32, D::Error> {
        super::ANISOTROPY.read(from)
    }

    pub fn default_value() -> u32 {
        super::OFF
    }
}

/// The multisampling's field in the options file.
pub mod multisampling_option {
    pub fn serialize<S: serde::Serializer>(value: &u32, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_u32(*value)
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(from: D) -> Result<u32, D::Error> {
        super::MULTISAMPLING.read(from)
    }

    pub fn default_value() -> u32 {
        super::OFF
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::model::Display;

    #[test]
    fn steps_stay_among_the_choices_and_the_limit() {
        assert_eq!(ANISOTROPY.step(1, true, 16), 2);
        assert_eq!(ANISOTROPY.step(16, true, 16), 16);
        assert_eq!(ANISOTROPY.step(2, false, 16), 1);
        assert_eq!(ANISOTROPY.step(1, false, 16), 1);
        // A device that takes 4x: the steps stop there, and a choice above it steps down from it.
        assert_eq!(ANISOTROPY.step(4, true, 4), 4);
        assert_eq!(ANISOTROPY.step(16, false, 4), 2);
        assert_eq!(MULTISAMPLING.step(4, true, 8), 8);
        assert_eq!(MULTISAMPLING.step(8, true, 8), 8);
        // No device that takes more than one sample: stays off.
        assert_eq!(MULTISAMPLING.step(1, true, 1), 1);
    }

    #[test]
    fn nearest_goes_down_and_the_cap_binds() {
        assert_eq!(ANISOTROPY.nearest(0), 1);
        assert_eq!(ANISOTROPY.nearest(7), 4);
        assert_eq!(ANISOTROPY.nearest(16), 16);
        assert_eq!(MULTISAMPLING.nearest(100), 8);
        assert_eq!(ANISOTROPY.capped(16, 8), 8);
        assert_eq!(ANISOTROPY.capped(16, 6), 4);
        assert_eq!(MULTISAMPLING.capped(8, 1), 1);
    }

    #[test]
    fn the_file_values_round_trip_and_are_left_out_when_off() {
        let base = toml::to_string(&Display::default()).unwrap();
        assert!(!base.contains("anisotropic_filtering"));
        assert!(!base.contains("multisampling"));
        for (aniso, samples) in [(2, 1), (16, 4), (1, 8)] {
            let display = Display {
                anisotropic_filtering: aniso,
                multisampling: samples,
                ..Display::default()
            };
            let text = toml::to_string(&display).unwrap();
            assert_eq!(toml::from_str::<Display>(&text).unwrap(), display);
        }
        // An old file has neither; a number between the choices goes down to one; nonsense is
        // refused.
        assert_eq!(toml::from_str::<Display>(&base).unwrap().multisampling, 1);
        let with = |line: &str| toml::from_str::<Display>(&format!("{base}\n{line}"));
        assert_eq!(with("multisampling = 6").unwrap().multisampling, 4);
        assert!(with("multisampling = 0").is_err());
        assert!(with("multisampling = 16").is_err());
        assert!(with("anisotropic_filtering = 17").is_err());
    }

    #[test]
    fn the_page_texts() {
        assert_eq!(times(4), "4x");
    }
}
