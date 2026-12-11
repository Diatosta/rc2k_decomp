//! The picture over a road's strips and how it fades: a road line's road, verge, sidewalk top and
//! ground may each have a picture laid over their own (it is the look's second picture), shown by
//! an opacity at each corner of the strip's faces. A strip fades across its width: `Fade` is the
//! opacity at the strip's edge nearer the road and at the edge farther from it, so a sidewalk
//! that is clear at the kerb and full at its outer edge blends the picture in as it goes.
//!
//! The kerb's slope lives here too: `kerb_run` is how far out from the road's edge the kerb's top
//! lies for an angle between the road and the kerb's face.

use super::over::{OPAQUE, WAY_BITS};
use super::road_looks::Strip;
use crate::math::portable;
use serde::{Deserialize, Serialize};

/// The angle, in degrees, between the road's surface and the kerb's face: 90 is an upright step,
/// 180 a face lying flat.
pub const KERB_ANGLES: std::ops::RangeInclusive<i32> = 90..=180;
/// The angle Port Soderick's kerbs have (their faces are 53 degrees from flat).
pub const DEFAULT_KERB_ANGLE: i32 = 127;
/// The fades of the pictures over Port Soderick's town's sidewalks (the faces beside the road
/// there, measured: the grass is clear at the kerb and shows 144 of 255 at the sidewalk's outer
/// edge) and over its verges (full beside the sidewalk, clear at the verge's outer edge).
pub const SIDEWALK_FADE: Fade = Fade {
    inner: 0,
    outer: 144,
};
pub const VERGE_FADE: Fade = Fade {
    inner: OPAQUE,
    outer: 0,
};

/// The opacity of the picture over a strip at its two long edges (0 clear .. 255 full): across
/// the strip it goes from one to the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fade {
    /// At the edge nearer the road.
    pub inner: u8,
    /// At the edge farther from the road.
    pub outer: u8,
}

impl Default for Fade {
    /// The picture shows whole.
    fn default() -> Self {
        Self {
            inner: OPAQUE,
            outer: OPAQUE,
        }
    }
}

impl Fade {
    /// The opacity at the corner of a strip's face that lies on the edge nearer the road
    /// (`outer` false) or farther from it.
    pub fn at(self, outer: bool) -> u8 {
        if outer { self.outer } else { self.inner }
    }

    /// The opacity half way across the strip: what a face that has no sides to fade between (a
    /// junction's) takes.
    pub fn middle(self) -> u8 {
        (u16::from(self.inner) + u16::from(self.outer)).div_ceil(2) as u8
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The fades of a road's strips.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fades {
    #[serde(default, skip_serializing_if = "Fade::is_default")]
    pub road: Fade,
    #[serde(default, skip_serializing_if = "Fade::is_default")]
    pub verge: Fade,
    #[serde(default, skip_serializing_if = "Fade::is_default")]
    pub sidewalk: Fade,
    #[serde(default, skip_serializing_if = "Fade::is_default")]
    pub ground: Fade,
}

impl Fades {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The fade of `band`'s picture over.
    pub fn of(&self, band: Band) -> Fade {
        match band {
            Band::Road => self.road,
            Band::Verge => self.verge,
            Band::Ground => self.ground,
        }
    }

    /// These fades with `band`'s given `fade`.
    pub fn with(mut self, band: Band, fade: Fade) -> Self {
        match band {
            Band::Road => self.road = fade,
            Band::Verge => self.verge = fade,
            Band::Ground => self.ground = fade,
        }
        self
    }
}

/// The bands of looks a road line and a section both set by texture, picture over and fade (the
/// sidewalk's looks belong to the sidewalks of a section and are kept apart).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    Road,
    Verge,
    Ground,
}

impl Band {
    /// The bands in the order a panel shows them.
    pub const ALL: [Band; 3] = [Band::Road, Band::Verge, Band::Ground];

    /// The band's header.
    pub fn title(self) -> &'static str {
        match self {
            Band::Road => "Road",
            Band::Verge => "Verge",
            Band::Ground => "Ground",
        }
    }

    /// The strip whose picture turns by itself in this band (the road's picture does not turn).
    pub fn strip(self) -> Option<Strip> {
        match self {
            Band::Road => None,
            Band::Verge => Some(Strip::Verge),
            Band::Ground => Some(Strip::Ground),
        }
    }
}

/// How far out from the road's edge the top of a kerb `height` high lies when its face makes
/// `angle` degrees with the road's surface (90 upright, so none; 180 flat, so as far as `most`).
pub fn kerb_run(height: f64, angle: i32, most: f64) -> f64 {
    let lean = f64::from(angle.clamp(*KERB_ANGLES.start(), *KERB_ANGLES.end())) - 90.0;
    // The face leans out by `lean` degrees past upright: its run is the height's times the tangent.
    let (sin, cos) = portable::sin_cos(lean.to_radians());
    if cos <= 1.0e-9 {
        return most;
    }
    (height * sin / cos).min(most)
}

/// The opacity bytes of a face's four corners as a new face keeps them (the last one's way bits are
/// the face's own, not opacity).
pub fn face_bytes(opacity: [u8; 4]) -> [u8; 4] {
    [opacity[0], opacity[1], opacity[2], opacity[3] & !WAY_BITS]
}

/// The opacity at the place `at` (x, z) of a face with corners `corners` (a triangle repeats its
/// third) whose corners have `opacity`: the opacity runs linearly over each of the quad's two
/// triangles (the extension of the nearer one where `at` is outside), so a piece cut from a face
/// has the opacities its corners would have had.
pub fn interpolated(corners: [[f64; 2]; 4], opacity: [u8; 4], triangle: bool, at: [f64; 2]) -> u8 {
    let halves: &[[usize; 3]] = if triangle {
        &[[0, 1, 2]]
    } else {
        &[[0, 1, 2], [3, 2, 1]]
    };
    let mut best: Option<(f64, f64)> = None;
    for h in halves {
        let [a, b, c] = h.map(|k| corners[k]);
        let det = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
        if det.abs() < 1.0e-12 {
            continue;
        }
        let u = ((at[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (at[1] - a[1])) / det;
        let v = ((b[0] - a[0]) * (at[1] - a[1]) - (at[0] - a[0]) * (b[1] - a[1])) / det;
        let w = 1.0 - u - v;
        let value = w * f64::from(opacity[h[0]])
            + u * f64::from(opacity[h[1]])
            + v * f64::from(opacity[h[2]]);
        let inside = u.min(v).min(w);
        if best.is_none_or(|(s, _)| inside > s) {
            best = Some((inside, value));
        }
    }
    match best {
        Some((_, value)) => value.round().clamp(0.0, 255.0) as u8,
        None => opacity[0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_band_has_its_own_fade_and_only_the_verge_and_the_ground_turn() {
        let fade = Fade {
            inner: 9,
            outer: 200,
        };
        for band in Band::ALL {
            let fades = Fades::default().with(band, fade);
            for other in Band::ALL {
                let want = if other == band { fade } else { Fade::default() };
                assert_eq!(fades.of(other), want);
            }
        }
        assert_eq!(Band::Road.strip(), None);
        assert_eq!(Band::Verge.strip(), Some(Strip::Verge));
        assert_eq!(Band::Ground.strip(), Some(Strip::Ground));
    }

    #[test]
    fn a_kerb_is_upright_at_90_degrees_flat_at_180_and_leans_by_its_tangent_between() {
        assert_eq!(kerb_run(0.15, 90, 2.0), 0.0);
        assert_eq!(kerb_run(0.15, 180, 2.0), 2.0);
        // 127 degrees: the face is 53 degrees from flat, 37 past upright.
        let run = kerb_run(0.15, 127, 2.0);
        assert!((run - 0.15 * portable::tan(37.0f64.to_radians())).abs() < 1.0e-9);
        assert!((run - 0.113).abs() < 0.001);
        // It never runs past the sidewalk, and the angle is kept to its range.
        assert_eq!(kerb_run(0.15, 175, 0.5), 0.5);
        assert_eq!(kerb_run(0.15, 20, 2.0), 0.0);
    }

    #[test]
    fn the_default_kerb_angle_is_what_port_sodericks_kerb_faces_measure() {
        // Three kerb faces of stage 21's town (top corner and foot corner of a face's edge, in
        // metres: x, up, z): the face leans 52 to 53 degrees from flat.
        let samples: [([f64; 3], [f64; 3]); 3] = [
            ([3297.65, 110.00, 1216.66], [3297.55, 109.78, 1216.79]),
            ([3304.18, 110.00, 1221.96], [3304.08, 109.78, 1222.09]),
            ([3330.89, 109.88, 1242.35], [3330.79, 109.66, 1242.49]),
        ];
        for (top, foot) in samples {
            let reach = ((top[0] - foot[0]).powi(2) + (top[2] - foot[2]).powi(2)).sqrt();
            let from_flat = portable::atan2(top[1] - foot[1], reach).to_degrees();
            let angle = 180.0 - from_flat;
            assert!(
                (angle - f64::from(DEFAULT_KERB_ANGLE)).abs() < 1.5,
                "{angle}"
            );
        }
        assert!(KERB_ANGLES.contains(&DEFAULT_KERB_ANGLE));
    }

    #[test]
    fn a_fade_gives_the_opacity_of_each_edge() {
        assert_eq!((SIDEWALK_FADE.at(false), SIDEWALK_FADE.at(true)), (0, 144));
        assert_eq!((VERGE_FADE.at(false), VERGE_FADE.at(true)), (255, 0));
        assert_eq!(Fade::default().at(false), Fade::default().at(true));
        assert!(Fades::default().is_default());
        assert_eq!(face_bytes([0, 255, 0, 255])[3], 0xF9);
    }

    #[test]
    fn a_piece_of_a_face_has_the_opacity_its_corners_would_have_had() {
        // A strip 2 m wide: corners 0 and 1 on the outer edge (x = 2), 2 and 3 on the inner (x = 0).
        let quad = [[2.0, 0.0], [2.0, 4.0], [0.0, 0.0], [0.0, 4.0]];
        let opacity = [255, 255, 0, 0];
        for (at, want) in [
            ([0.0, 1.0], 0),
            ([2.0, 3.0], 255),
            ([1.0, 2.0], 128),
            ([0.5, 0.5], 64),
            ([1.5, 3.5], 191),
        ] {
            assert_eq!(interpolated(quad, opacity, false, at), want, "{at:?}");
        }
        // The corners themselves keep theirs, and a triangle works the same.
        for k in 0..4 {
            assert_eq!(interpolated(quad, opacity, false, quad[k]), opacity[k]);
        }
        let tri = [[0.0, 0.0], [4.0, 0.0], [0.0, 4.0], [0.0, 4.0]];
        assert_eq!(interpolated(tri, [0, 200, 100, 100], true, [2.0, 0.0]), 100);
    }
}
