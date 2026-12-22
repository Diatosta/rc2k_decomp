//! The blend where a road's pictures change: when a section gives the road, its verge or its
//! sidewalk a different picture from the section before, the faces just before the change can
//! show the new picture over their own, a little more with each cut across the road, so that the
//! change fades in instead of cutting. The game's own way to blend two pictures on one face is a
//! second picture with an opacity at each corner (`road_over`); this works out which picture and
//! how much of it each cut across the road has.
//!
//! The blend runs up to the section's start (the new picture is whole there, and the faces after
//! it have it as their own), over the blend length of that section or the section before,
//! whichever is shorter. A face that already has a picture over its own keeps it.

use serde::{Deserialize, Serialize};

/// The blend lengths a section may ask for, in millimetres.
pub const BLEND_LENGTHS: std::ops::RangeInclusive<i32> = 500..=40_000;
/// The blend length a section's blend starts with, in millimetres.
pub const DEFAULT_BLEND_LENGTH: i32 = 6000;
/// The opacity that shows the picture over whole.
const WHOLE: f64 = 255.0;

/// A road line's setting for the blend where pictures change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PictureBlend {
    /// Whether the pictures blend where a section changes them.
    pub on: bool,
    /// The way along the road over which they blend, in millimetres.
    pub length: i32,
}

impl Default for PictureBlend {
    fn default() -> Self {
        Self {
            on: false,
            length: DEFAULT_BLEND_LENGTH,
        }
    }
}

impl PictureBlend {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The blend length in metres, none when the blend is off.
    pub fn metres(&self) -> f64 {
        if self.on {
            f64::from(self.length) / 1000.0
        } else {
            0.0
        }
    }

    /// Why the length is not one a line may have, if it is not.
    pub fn problem(&self, label: &str) -> Option<String> {
        (!BLEND_LENGTHS.contains(&self.length)).then(|| {
            format!(
                "{label}: the pictures blend over {} mm, it must be {} to {}",
                self.length,
                BLEND_LENGTHS.start(),
                BLEND_LENGTHS.end()
            )
        })
    }
}

/// The pictures a cut across the road blends towards: those of the section that starts ahead, for
/// each strip whose picture it changes (none where it keeps the picture), and how far along the
/// blend the cut is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ahead {
    /// The opacity of the new picture at the cut (0 clear .. 255 whole).
    pub amount: u8,
    pub road: Option<u16>,
    pub verge: Option<u16>,
    /// The sidewalk tops, by the cross-section's sides (`road_sections::Cross`).
    pub sidewalk: [Option<u16>; 2],
}

/// The way along the road where a blend towards a section that starts at `next` begins, when the
/// section in force starts at `now` (none for the road's first section): the blend length back from
/// `next`, no further back than `now`.
pub fn blend_start(length: f64, now: Option<f64>, next: f64) -> f64 {
    let from = next - length;
    now.map_or(from, |now| from.max(now))
}

/// The opacity of the new picture at the way `s`, for a blend from `from` to `to`: none before it.
pub fn amount_at(s: f64, from: f64, to: f64) -> Option<u8> {
    if s < from - 1.0e-9 || s > to + 1.0e-9 {
        return None;
    }
    let share = if to > from {
        ((s - from) / (to - from)).clamp(0.0, 1.0)
    } else {
        1.0
    };
    Some((share * WHOLE).round() as u8)
}

/// The picture a strip changes to, when it is not the one it has.
pub fn changed(now: u16, next: u16) -> Option<u16> {
    (now != next && next != 0).then_some(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blend_runs_up_to_the_section_and_no_further_back_than_the_one_before() {
        assert_eq!(blend_start(6.0, None, 100.0), 94.0);
        assert_eq!(blend_start(6.0, Some(50.0), 100.0), 94.0);
        assert_eq!(blend_start(6.0, Some(97.0), 100.0), 97.0);
    }

    #[test]
    fn the_new_picture_comes_in_from_nothing_to_whole() {
        assert_eq!(amount_at(93.0, 94.0, 100.0), None);
        assert_eq!(amount_at(94.0, 94.0, 100.0), Some(0));
        assert_eq!(amount_at(97.0, 94.0, 100.0), Some(128));
        assert_eq!(amount_at(100.0, 94.0, 100.0), Some(255));
        assert_eq!(amount_at(100.5, 94.0, 100.0), None);
    }

    #[test]
    fn only_a_different_picture_is_blended() {
        assert_eq!(changed(5, 5), None);
        assert_eq!(changed(5, 6), Some(6));
        assert_eq!(changed(5, 0), None);
    }

    #[test]
    fn the_setting_is_checked_and_off_has_no_length() {
        let on = PictureBlend {
            on: true,
            length: 4000,
        };
        assert_eq!(on.metres(), 4.0);
        assert_eq!(PictureBlend::default().metres(), 0.0);
        assert!(on.problem("road").is_none());
        assert!(
            PictureBlend {
                on: true,
                length: 10
            }
            .problem("road")
            .is_some()
        );
    }
}
