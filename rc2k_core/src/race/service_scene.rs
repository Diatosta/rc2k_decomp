//! The scene of the service area's picture (`--service-picture`): where the car, its team's van and the
//! eye are in the game's own service scene (a small course among its stages), and the shades painted
//! under the two.
//!
//! The game's 34 pictures (`SERV00` .. `SERV33`) were taken in that scene and finished by hand. The
//! places here were found by drawing the scene until it lay on them pixel for pixel. Places are in
//! world units, x and z along the ground and y up; a heading turns from z towards x.

/// The course the scene is kept as.
pub const STAGE: u32 = 15;
/// The slots of the course's objects that hold the tent and the van.
pub const TENT_SLOT: u8 = 32;
pub const VAN_SLOT: u8 = 24;
/// The picture of the van the course comes with.
pub const COURSE_VAN_PICTURE: u32 = 1214;

/// The picture's width and height.
pub const SIZE: (u32, u32) = (800, 600);

/// The eye the picture is taken with.
pub struct Eye {
    pub place: [f64; 3],
    /// In degrees; the pitch is downwards.
    pub heading: f64,
    pub pitch: f64,
    /// The distance of the picture's plane, in its pixels.
    pub zoom: f32,
}

pub const EYE: Eye = Eye {
    place: [118.0096, 1.5260, 144.4852],
    heading: 138.5877,
    pitch: 9.9100,
    zoom: 426.42,
};

/// Where the car stands (x and z).
pub const CAR_PLACE: [f64; 2] = [120.718, 140.369];
/// Its heading, in degrees: the van's own, the other way round.
pub const CAR_HEADING: f64 = 11.0 / 256.0 * 360.0;
/// How far the pictures' cars stand above where the game's physics settle them.
pub const CAR_RISE: f64 = 0.022;

/// Where the car is let down to settle on its springs: flat ground of the scene, clear of the tent
/// and the van, which would push it.
pub const SETTLING_PLACE: [f64; 3] = [123.0, 0.1, 145.0];
/// The steps of the physics (hundredths of a second) a car is given to come to rest.
pub const SETTLING_STEPS: u32 = 300;

/// The cars' reflections in the pictures, in per cent of a race's.
pub const SHINE_PERCENT: u32 = 68;

/// The ground a car or a van shades, seen from above in its own axes: x to its right and z ahead,
/// from its middle.
pub struct Shade<const POINTS: usize> {
    /// Its edge: a convex outline, clockwise from its left at the front.
    outline: [[f64; 2]; POINTS],
    /// Half the width and the length of the largest the outline is meant for.
    reach: [f64; 2],
}

/// The shade under a car. The game's cars, long or short, all have the same one in the pictures; that of
/// a car larger than any of them grows with it. Its right side is not seen in them.
pub const CAR_SHADE: Shade<19> = Shade {
    outline: [
        [-0.95, 1.30],
        [-0.90, 1.72],
        [-0.80, 1.95],
        [-0.66, 2.10],
        [-0.50, 2.165],
        [-0.30, 2.185],
        [0.10, 2.175],
        [0.55, 2.14],
        [0.75, 2.10],
        [0.90, 2.03],
        [1.05, 1.90],
        [1.13, 1.65],
        [1.05, -1.90],
        [0.88, -2.30],
        [0.60, -2.42],
        [-0.60, -2.42],
        [-0.84, -2.32],
        [-0.98, -2.10],
        [-1.00, -1.80],
    ],
    reach: [1.05, 2.58],
};

/// The shade under a van: the same one under all of them but the lorries, whose is longer.
pub const VAN_SHADE: Shade<9> = Shade {
    outline: [
        [-0.50, 2.70],
        [-0.30, 2.80],
        [0.90, 2.80],
        [1.10, 2.60],
        [1.10, -2.55],
        [-0.92, -2.55],
        [-0.86, 0.00],
        [-0.78, 1.60],
        [-0.66, 2.40],
    ],
    reach: [1.11, 3.23],
};

/// How many polygons a shade is made of: each a little larger than the one before, so that its edge
/// is soft.
pub const RINGS: usize = 12;
/// How far the smallest is inside the shade's edge, and the largest outside it.
const SOFT_EDGE: f64 = 0.12;

impl<const POINTS: usize> Shade<POINTS> {
    /// The polygons of the shade under something that reaches `reach` to the side and ahead of its
    /// middle, the smallest first.
    pub fn rings(&self, reach: [f64; 2]) -> [[[f64; 2]; POINTS]; RINGS] {
        let larger: [f64; 2] = std::array::from_fn(|k| (reach[k] / self.reach[k]).max(1.0));
        let edge = self
            .outline
            .map(|at| std::array::from_fn(|k| at[k] * larger[k]));
        std::array::from_fn(|n| {
            moved_out(&edge, SOFT_EDGE * ((2 * n + 1) as f64 / RINGS as f64 - 1.0))
        })
    }
}

/// The convex outline `edge` (clockwise) with each of its sides moved out by `by` (in, below 0).
fn moved_out<const POINTS: usize>(edge: &[[f64; 2]; POINTS], by: f64) -> [[f64; 2]; POINTS] {
    // The unit normal of the side from point `n` to the next, pointing out.
    let normal = |n: usize| {
        let ([x0, z0], [x1, z1]) = (edge[n % POINTS], edge[(n + 1) % POINTS]);
        let long = ((x1 - x0) * (x1 - x0) + (z1 - z0) * (z1 - z0)).sqrt();
        [(z0 - z1) / long, (x1 - x0) / long]
    };
    std::array::from_fn(|n| {
        let (a, b) = (normal(n + POINTS - 1), normal(n));
        // Where the two moved sides meet.
        let part = by / (1.0 + a[0] * b[0] + a[1] * b[1]);
        std::array::from_fn(|k| edge[n][k] + part * (a[k] + b[k]))
    })
}

/// The place `at` as something standing at `place`, turned by `turn` 256ths of a circle, has it in its
/// own axes.
pub fn in_axes_of(place: [f64; 3], turn: u8, at: [f64; 3]) -> [f64; 3] {
    let (sin, cos) =
        crate::math::portable::sin_cos(f64::from(turn) / 256.0 * std::f64::consts::TAU);
    let [x, y, z] = std::array::from_fn(|k| at[k] - place[k]);
    [x * cos + z * sin, y, z * cos - x * sin]
}

/// The point `foot` of the tent drawn on the ground, for an eye at `eye` (both in the tent's axes, the
/// ground at y 0): the tent's poles go into the ground, and the pictures show them over it down to
/// their ends. A foot below the ground is moved towards the eye until it is on it, so that it is seen
/// at the same place of the picture; any other point is left alone.
pub fn foot_on_ground(eye: [f64; 3], foot: [f64; 3]) -> [f64; 3] {
    if foot[1] >= 0.0 || eye[1] <= 0.0 {
        return foot;
    }
    let part = eye[1] / (eye[1] - foot[1]);
    std::array::from_fn(|k| eye[k] + (foot[k] - eye[k]) * part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_foot_is_moved_along_the_line_it_is_seen_on() {
        let (eye, foot) = ([1.0, 1.5, -4.0], [2.0, -0.5, 4.0]);
        let moved = foot_on_ground(eye, foot);
        assert!(moved[1].abs() < 1e-12);
        let ways: [f64; 3] = std::array::from_fn(|k| (moved[k] - eye[k]) / (foot[k] - eye[k]));
        assert!(ways.iter().all(|w| (w - 0.75).abs() < 1e-12), "{ways:?}");
        for above in [[2.0, 0.0, 4.0], [2.0, 1.0, 4.0]] {
            assert_eq!(foot_on_ground(eye, above), above);
        }
    }

    #[test]
    fn a_place_is_turned_into_the_axes_of_what_stands_there() {
        let at = in_axes_of([1.0, 0.0, 1.0], 64, [1.0, 2.0, 3.0]);
        assert!((at[0] - 2.0).abs() < 1e-12 && at[1] == 2.0 && at[2].abs() < 1e-12);
        assert_eq!(
            in_axes_of([1.0, 1.0, 1.0], 0, [2.0, 3.0, 4.0]),
            [1.0, 2.0, 3.0]
        );
    }

    /// The area of an outline, clockwise.
    fn area<const POINTS: usize>(edge: &[[f64; 2]; POINTS]) -> f64 {
        (0..POINTS)
            .map(|n| {
                let ([x0, z0], [x1, z1]) = (edge[n], edge[(n + 1) % POINTS]);
                (x1 - x0) * (z1 + z0) / 2.0
            })
            .sum()
    }

    #[test]
    fn a_square_moved_out_keeps_its_shape() {
        let square = [[-1.0, 1.0], [1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]];
        let out = moved_out(&square, 0.5);
        for (a, b) in out.iter().flatten().zip(square.iter().flatten()) {
            assert!((a - b * 1.5).abs() < 1e-12);
        }
    }

    #[test]
    fn a_shade_is_convex_and_grows_ring_by_ring() {
        fn check<const POINTS: usize>(shade: &Shade<POINTS>) {
            let rings = shade.rings(shade.reach);
            for ring in &rings {
                for n in 0..POINTS {
                    let [a, b, c] = [0, 1, 2].map(|k| ring[(n + k) % POINTS]);
                    let turn = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
                    assert!(turn < 0.0, "the outline bends in at point {n}");
                }
            }
            let areas = rings.each_ref().map(area);
            assert!(areas.is_sorted_by(|a, b| a < b), "{areas:?}");
            let edge = area(&shade.outline);
            assert!(areas[0] < edge && edge < areas[RINGS - 1]);
        }
        check(&CAR_SHADE);
        check(&VAN_SHADE);
    }

    #[test]
    fn a_shade_grows_with_what_is_larger_than_its_own_alone() {
        let own = CAR_SHADE.rings(CAR_SHADE.reach);
        assert_eq!(CAR_SHADE.rings([0.5, 1.0]), own);
        let [wide, long] = CAR_SHADE.reach;
        let longer = CAR_SHADE.rings([wide, 2.0 * long]);
        assert!((area(&longer[0]) / area(&own[0]) - 2.0).abs() < 0.2);
    }
}
