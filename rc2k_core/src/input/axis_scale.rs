//! How a pad's axis reading is scaled to the range the game asks for: the range, the dead zone
//! and the saturation the game sets on an axis.

/// The axes of a pad: x, y, z, rx, ry, rz.
pub const AXES: usize = 6;

/// The most a dead zone or a saturation is (hundredths of a percent: 10000 is all of the travel).
pub const FULL: u32 = 10000;

/// An axis's range, dead zone and saturation. A new axis reads 0 ..= 65535 with no dead zone
/// and the saturation at the end of the travel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AxisScale {
    pub min: i32,
    pub max: i32,
    /// The part of the travel from the centre that reads the centre, out of `FULL`.
    pub dead_zone: u32,
    /// Where the travel from the centre reads the end of the range, out of `FULL`.
    pub saturation: u32,
}

impl Default for AxisScale {
    fn default() -> Self {
        Self {
            min: 0,
            max: 65535,
            dead_zone: 0,
            saturation: FULL,
        }
    }
}

impl AxisScale {
    /// A reading of -32768 .. 32767 in the axis's range with its dead zone and saturation: within
    /// the dead zone the centre, past the saturation an end, between them in proportion.
    pub fn scaled(&self, raw: i32) -> i32 {
        let n = (f64::from(raw) / 32767.0).clamp(-1.0, 1.0);
        let dead = f64::from(self.dead_zone) / f64::from(FULL);
        let saturation = (f64::from(self.saturation) / f64::from(FULL)).max(dead);
        let magnitude = n.abs();
        let share = if magnitude <= dead {
            0.0
        } else if saturation <= dead || magnitude >= saturation {
            1.0
        } else {
            (magnitude - dead) / (saturation - dead)
        };
        let half = (f64::from(self.max) - f64::from(self.min)) / 2.0;
        let centre = f64::from(self.min) + half;
        (centre + n.signum() * share * half).round() as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new axis reads the whole 16-bit range: the ends at the ends, the middle at rest.
    #[test]
    fn a_new_axis_reads_the_whole_range() {
        let axis = AxisScale::default();
        assert_eq!(axis.scaled(-32768), 0);
        assert_eq!(axis.scaled(32767), 65535);
        assert_eq!(axis.scaled(0), 32768);
    }

    /// The range the game sets reads 0 at rest and +-256 at the ends.
    #[test]
    fn the_games_range_is_centred() {
        let axis = AxisScale {
            min: -256,
            max: 0x100,
            ..AxisScale::default()
        };
        assert_eq!(
            (axis.scaled(-32768), axis.scaled(0), axis.scaled(32767)),
            (-256, 0, 256)
        );
        assert_eq!(axis.scaled(16384), 128);
    }

    /// Within the dead zone the centre, past the saturation an end, between them in proportion.
    #[test]
    fn the_dead_zone_and_the_saturation_shape_the_travel() {
        let axis = AxisScale {
            min: -100,
            max: 100,
            dead_zone: 2000,
            saturation: 8000,
        };
        assert_eq!(axis.scaled(6553), 0);
        assert_eq!(axis.scaled(-32767 * 9 / 10), -100);
        assert_eq!(axis.scaled(32767 / 2), 50);
        assert_eq!(axis.scaled(-32767 / 2), -50);
    }

    /// A saturation below the dead zone is the dead zone: everything past it reads the end.
    #[test]
    fn a_saturation_below_the_dead_zone_reads_the_end() {
        let axis = AxisScale {
            min: -100,
            max: 100,
            dead_zone: 5000,
            saturation: 1000,
        };
        assert_eq!(axis.scaled(0), 0);
        assert_eq!(axis.scaled(20000), 100);
    }
}
