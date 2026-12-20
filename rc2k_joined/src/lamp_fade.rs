//! The stages' lamp light carried onto the builder's faces at a lamp-lit end.
//!
//! A face lit by a stage's street lamps has the lamp bit of its switches (`LAMP_LIT_BIT`), and
//! each of its corners two lamp bytes, 0 .. 255: how much of the stage's first lamp colour and of
//! its second the corner gets, added to its own light (the bytes at `LAMP_A_AT` and `LAMP_B_AT`,
//! corner by corner; a two-sided face keeps its back's light and fog there instead, so it has no
//! lamp light of its own). The bytes are baked for the place the face stands at, so the builder's
//! faces copied from a stage's leave them off, and a road that leaves a stage's lit end starts
//! black at night against the stage's lit road.
//!
//! Where the stage's faces at a joined end are lamp lit, the builder's faces near the end are
//! given the light the stage has across its line there, fading out along the road over
//! `LAMP_FADE_LENGTH` metres: each corner of a face takes the light read on the stage's line
//! across from it, by its distance from the line. The bytes are per corner, so the light fades
//! smoothly over the faces, with no edge.

use crate::course::{CourseImage, FaceBytes, LAMP_LIT_BIT, UNIT, is_geometry, switches};
use crate::land::smooth;
use crate::maths;
use crate::profile::TWO_SIDED;

/// The metres along the road over which a lit end's lamp light fades out.
pub const LAMP_FADE_LENGTH: f64 = 20.0;
/// The metres back from the end's line, into the stage, where its lamp light is read: on the line
/// itself the stage's faces may end.
const READ_BACK: f64 = 1.0;
/// The metres either side of the route the light across the line is read over (the land beside a
/// road as wide as the stages' own).
const READ_ACROSS: f64 = 60.0;
/// The steps (metres) the light across the line is read at.
const READ_STEP: f64 = 0.5;
/// How far above or below the end's place (metres) a face may lie to give or take the end's light
/// (not a road on a bridge over it, nor one in a cutting under it).
const LEVEL_REACH: f64 = 15.0;

/// Where a face keeps its corners' amounts of the first lamp colour, and of the second.
pub const LAMP_A_AT: usize = 0x28;
pub const LAMP_B_AT: usize = 0x2C;

/// A joined end of a stage: where its route meets the builder's road (metres, as `road::Place`
/// has it), the way into the road from there (radians in the plan: atan2(z, x)) and the stage
/// whose faces lie behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct End {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub into_road: f64,
    pub stage: u32,
}

impl End {
    /// A place's metres along the way into the road from the end's line (below 0 behind it, in the
    /// stage) and across it (positive to the left of that way).
    fn frame(&self, x: f64, z: f64) -> (f64, f64) {
        let (dx, dz) = (x - self.x, z - self.z);
        let (c, s) = (maths::cos(self.into_road), maths::sin(self.into_road));
        (dx * c + dz * s, -dx * s + dz * c)
    }

    /// The place (x, z) `across` metres from the end's middle along its line, `along` metres into
    /// the road.
    fn place(&self, along: f64, across: f64) -> (f64, f64) {
        let (c, s) = (maths::cos(self.into_road), maths::sin(self.into_road));
        (
            self.x + along * c - across * s,
            self.z + along * s + across * c,
        )
    }
}

/// The share of an end's lamp light a place `along` metres into the road keeps: all of it at the
/// line and behind it, none from `LAMP_FADE_LENGTH` on, eased between.
pub fn fade_share(along: f64) -> f64 {
    1.0 - smooth(along / LAMP_FADE_LENGTH)
}

/// The lamp light (the two colours' amounts) across an end's line, read every `READ_STEP` metres
/// from `-READ_ACROSS` to `READ_ACROSS`.
#[derive(Clone, Debug, PartialEq)]
pub struct Across {
    pub amounts: Vec<[f64; 2]>,
}

impl Across {
    /// The light `across` metres from the line's middle: between the two readings either side of
    /// it, none beyond the readings.
    pub fn at(&self, across: f64) -> [f64; 2] {
        let at = (across + READ_ACROSS) / READ_STEP;
        if !(0.0..=(self.amounts.len() - 1) as f64).contains(&at) {
            return [0.0; 2];
        }
        let k = (at.floor() as usize).min(self.amounts.len().saturating_sub(2));
        let t = at - k as f64;
        let (a, b) = (
            self.amounts[k],
            self.amounts[(k + 1).min(self.amounts.len() - 1)],
        );
        [0, 1].map(|c| a[c] + (b[c] - a[c]) * t)
    }

    /// Whether any of it is lit.
    pub fn lit(&self) -> bool {
        self.amounts.iter().any(|a| a.iter().any(|&v| v > 0.0))
    }
}

/// The bytes a corner gets of `light` (the line's light across from it) at `along` metres into
/// the road.
pub fn carried(light: [f64; 2], along: f64) -> [u8; 2] {
    let share = fade_share(along);
    light.map(|v| (v * share).round().clamp(0.0, 255.0) as u8)
}

/// Whether a face's corners have the stage's lamp light (not a two-sided face, whose lamp bytes
/// are its back's light).
pub fn is_lamp_lit(face: &FaceBytes) -> bool {
    switches(face) & LAMP_LIT_BIT != 0 && face[0] & TWO_SIDED == 0
}

/// A stage's face that may give its light: its corners in the plan (x, y, z in metres) and their
/// lamp amounts (none where the face is not lamp lit).
struct Source {
    corners: [[f64; 3]; 4],
    amounts: [[f64; 2]; 4],
}

impl Source {
    /// The face's height and lamp light at a place (x, z) of the plan, where one of its two
    /// triangles (corners 0, 1, 2 and 3, 2, 1) lies over it.
    fn at(&self, x: f64, z: f64) -> Option<(f64, [f64; 2])> {
        [[0, 1, 2], [3, 2, 1]].into_iter().find_map(|tri| {
            let w = barycentric(
                tri.map(|k| [self.corners[k][0], self.corners[k][2]]),
                [x, z],
            )?;
            let y = (0..3).map(|i| w[i] * self.corners[tri[i]][1]).sum();
            let light = [0, 1].map(|c| (0..3).map(|i| w[i] * self.amounts[tri[i]][c]).sum());
            Some((y, light))
        })
    }
}

/// The least area (square metres, twice over) of a triangle in the plan that is read: an upright
/// face lies on a line there.
const LEAST_AREA: f64 = 1e-4;
/// How far outside a triangle's edges (in shares of it) a place is still on it: a place on the
/// edge between two faces is on both.
const EDGE_SLACK: f64 = 1e-9;

/// The weights of a triangle's three corners at a place of the plan, where the place lies on it.
fn barycentric(t: [[f64; 2]; 3], p: [f64; 2]) -> Option<[f64; 3]> {
    let area =
        (t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[2][0] - t[0][0]) * (t[1][1] - t[0][1]);
    if area.abs() < LEAST_AREA {
        return None;
    }
    let w1 =
        ((p[0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[2][0] - t[0][0]) * (p[1] - t[0][1])) / area;
    let w2 =
        ((t[1][0] - t[0][0]) * (p[1] - t[0][1]) - (p[0] - t[0][0]) * (t[1][1] - t[0][1])) / area;
    let w = [1.0 - w1 - w2, w1, w2];
    w.iter().all(|&v| v >= -EDGE_SLACK).then_some(w)
}

fn metres(p: [i32; 3]) -> [f64; 3] {
    p.map(|v| f64::from(v) / f64::from(UNIT))
}

/// The light across an end's line as the stage's faces there have it (their lamp amounts, none
/// where they are not lamp lit): at each reading, of the stage's faces over the place the one
/// nearest the end's height. None where no face of the stage near the line is lamp lit.
fn read_across(image: &CourseImage, end: &End) -> Option<Across> {
    let reach = READ_ACROSS + READ_BACK + LAMP_FADE_LENGTH;
    let mut sources = Vec::new();
    for (n, face) in image.faces.iter().enumerate() {
        if !is_geometry(face) || face[0] & TWO_SIDED != 0 {
            continue;
        }
        if image.origin.get(n).copied().flatten().map(|o| o.stage) != Some(end.stage) {
            continue;
        }
        let corners: [[f64; 3]; 4] = std::array::from_fn(|k| metres(image.corner(face, k)));
        // The face's box (a large face of land may lie over the line with its corners far off).
        let span = |i: usize| {
            corners.iter().fold((f64::MAX, f64::MIN), |(lo, hi), c| {
                (lo.min(c[i]), hi.max(c[i]))
            })
        };
        let off = |i: usize, at: f64| {
            let (lo, hi) = span(i);
            (lo - at).max(at - hi).max(0.0)
        };
        if maths::hypot(off(0, end.x), off(2, end.z)) > reach || off(1, end.y) > LEVEL_REACH {
            continue;
        }
        let amounts: [[f64; 2]; 4] = if is_lamp_lit(face) {
            std::array::from_fn(|k| [LAMP_A_AT, LAMP_B_AT].map(|at| f64::from(face[at + k])))
        } else {
            [[0.0; 2]; 4]
        };
        sources.push(Source { corners, amounts });
    }
    if !sources
        .iter()
        .any(|s| s.amounts.iter().flatten().any(|&v| v > 0.0))
    {
        return None;
    }
    let steps = (2.0 * READ_ACROSS / READ_STEP).round() as usize;
    let amounts = (0..=steps)
        .map(|i| {
            let across = -READ_ACROSS + i as f64 * READ_STEP;
            let (x, z) = end.place(-READ_BACK, across);
            sources
                .iter()
                .filter_map(|s| s.at(x, z))
                .filter(|(y, _)| (y - end.y).abs() <= LEVEL_REACH)
                .min_by(|a, b| (a.0 - end.y).abs().total_cmp(&(b.0 - end.y).abs()))
                .map_or([0.0; 2], |(_, light)| light)
        })
        .collect();
    Some(Across { amounts }).filter(Across::lit)
}

/// Gives the faces the builder made (`made`) near each lamp-lit end the end's lamp light, fading
/// along the road (see the module's notes); a face near two ends takes the more of each. The
/// faces given any are lamp lit, with their corners' amounts; the others are left as they are.
/// How many faces were lit.
pub fn carry(image: &mut CourseImage, ends: &[End], made: impl Fn(usize) -> bool) -> usize {
    let lit: Vec<(End, Across)> = ends
        .iter()
        .filter_map(|end| read_across(image, end).map(|across| (*end, across)))
        .collect();
    if lit.is_empty() {
        return 0;
    }
    let mut count = 0;
    for n in 0..image.faces.len() {
        let face = image.faces[n];
        if !made(n) || !is_geometry(&face) || face[0] & TWO_SIDED != 0 {
            continue;
        }
        let mut amounts = [[0u8; 2]; 4];
        for (k, amount) in amounts.iter_mut().enumerate() {
            let p = metres(image.corner(&face, k));
            for (end, across) in &lit {
                let (along, side) = end.frame(p[0], p[2]);
                if along >= LAMP_FADE_LENGTH
                    || along < -LAMP_FADE_LENGTH
                    || (p[1] - end.y).abs() > LEVEL_REACH
                {
                    continue;
                }
                let got = carried(across.at(side), along);
                *amount = [0, 1].map(|c| amount[c].max(got[c]));
            }
        }
        if amounts.iter().flatten().all(|&v| v == 0) {
            continue;
        }
        let f = &mut image.faces[n];
        let bits = switches(f) | LAMP_LIT_BIT;
        f[2..4].copy_from_slice(&bits.to_le_bytes());
        for (k, [a, b]) in amounts.into_iter().enumerate() {
            f[LAMP_A_AT + k] = a;
            f[LAMP_B_AT + k] = b;
        }
        count += 1;
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::{FACE, HEADER, Origin, set_dword};

    #[test]
    fn the_light_fades_out_along_the_road_with_no_step() {
        assert_eq!(fade_share(-3.0), 1.0);
        assert_eq!(fade_share(0.0), 1.0);
        assert_eq!(fade_share(LAMP_FADE_LENGTH), 0.0);
        assert_eq!(fade_share(LAMP_FADE_LENGTH * 2.0), 0.0);
        assert!((fade_share(LAMP_FADE_LENGTH / 2.0) - 0.5).abs() < 1e-12);
        let mut last = 1.0;
        for i in 0..=200 {
            let share = fade_share(i as f64 * LAMP_FADE_LENGTH / 200.0);
            assert!(share <= last && last - share < 0.02, "a step at {i}");
            last = share;
        }
        assert_eq!(carried([200.0, 40.0], 0.0), [200, 40]);
        assert_eq!(carried([200.0, 40.0], LAMP_FADE_LENGTH / 2.0), [100, 20]);
        assert_eq!(carried([200.0, 40.0], LAMP_FADE_LENGTH), [0, 0]);
    }

    #[test]
    fn the_light_across_a_line_is_read_between_its_readings() {
        let steps = (2.0 * READ_ACROSS / READ_STEP).round() as usize;
        let mut amounts = vec![[0.0; 2]; steps + 1];
        let middle = steps / 2;
        amounts[middle] = [100.0, 10.0];
        amounts[middle + 1] = [200.0, 30.0];
        let across = Across { amounts };
        assert_eq!(across.at(0.0), [100.0, 10.0]);
        assert_eq!(across.at(READ_STEP / 2.0), [150.0, 20.0]);
        assert_eq!(across.at(-READ_STEP / 2.0), [50.0, 5.0]);
        assert_eq!(across.at(READ_ACROSS + 1.0), [0.0; 2]);
        assert_eq!(across.at(-READ_ACROSS - 1.0), [0.0; 2]);
        assert!(across.lit());
        assert!(
            !Across {
                amounts: vec![[0.0; 2]; 3]
            }
            .lit()
        );
    }

    #[test]
    fn a_place_on_a_triangle_takes_its_corners_by_their_weights() {
        let t = [[0.0, 0.0], [2.0, 0.0], [0.0, 2.0]];
        assert_eq!(barycentric(t, [0.0, 0.0]), Some([1.0, 0.0, 0.0]));
        assert_eq!(barycentric(t, [1.0, 1.0]), Some([0.0, 0.5, 0.5]));
        assert_eq!(barycentric(t, [2.0, 2.0]), None);
        // An upright face lies on a line in the plan.
        assert_eq!(
            barycentric([[0.0, 0.0], [1.0, 0.0], [2.0, 0.0]], [1.0, 0.0]),
            None
        );
    }

    /// A course of one stage's face, a 10 m square of road at z -10 .. 0 lamp lit (its corners
    /// at z 0, the line, lit `line`, those behind it 0), and the builder's faces of 4 m rows
    /// from the line on along +z; the end lies at the origin, into the road along +z.
    fn course(line: u8, lamp_lit: bool) -> (CourseImage, End) {
        let mut image = CourseImage {
            header: [0; HEADER],
            points: Vec::new(),
            faces: Vec::new(),
            origin: Vec::new(),
            pictures: Default::default(),
        };
        let quad = |image: &mut CourseImage, z0: f64, z1: f64| -> FaceBytes {
            let mut f = [0u8; FACE];
            for (k, (x, z)) in [(-5.0, z0), (5.0, z0), (-5.0, z1), (5.0, z1)]
                .into_iter()
                .enumerate()
            {
                image
                    .points
                    .push([x, 0.0, z].map(|v: f64| (v * f64::from(UNIT)) as i32));
                set_dword(&mut f, 4 + 4 * k, (image.points.len() - 1) as u32);
            }
            f
        };
        let mut stage = quad(&mut image, -10.0, 0.0);
        if lamp_lit {
            stage[2] = LAMP_LIT_BIT as u8;
        }
        stage[LAMP_A_AT + 2] = line;
        stage[LAMP_A_AT + 3] = line;
        stage[LAMP_B_AT + 2] = line / 2;
        stage[LAMP_B_AT + 3] = line / 2;
        image.faces.push(stage);
        image.origin.push(Some(Origin {
            stage: 7,
            face: 0,
            kind: 0,
        }));
        for row in 0..8 {
            let f = quad(&mut image, row as f64 * 4.0, (row + 1) as f64 * 4.0);
            image.faces.push(f);
            image.origin.push(None);
        }
        let end = End {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            into_road: std::f64::consts::FRAC_PI_2,
            stage: 7,
        };
        (image, end)
    }

    #[test]
    fn the_builders_faces_take_a_lit_ends_light_fading_along_the_road() {
        let (mut image, end) = course(200, true);
        let lit = carry(&mut image, &[end], |n| n > 0);
        // Rows from 0 m to 20 m are lit (the last at its near corners only), none after.
        assert_eq!(lit, 5);
        for (row, face) in image.faces[1..].iter().enumerate() {
            let near = row as f64 * 4.0;
            let want = carried([REACHED_AT_LINE, REACHED_AT_LINE / 2.0], near);
            if row < 5 {
                assert!(is_lamp_lit(face), "row {row}");
                // The corners at the row's near line and at its far line.
                assert_eq!([face[LAMP_A_AT], face[LAMP_B_AT]], want, "row {row}");
                let far = carried([REACHED_AT_LINE, REACHED_AT_LINE / 2.0], near + 4.0);
                assert_eq!([face[LAMP_A_AT + 2], face[LAMP_B_AT + 2]], far);
            } else {
                assert!(!is_lamp_lit(face), "row {row}");
            }
        }
        // The stage's own face is as it was.
        assert_eq!(image.faces[0][LAMP_A_AT + 2], 200);
    }

    /// The light read a metre behind the line on the stage's face: a tenth of the way from its
    /// lit corners to its dark ones.
    const REACHED_AT_LINE: f64 = 180.0;

    #[test]
    fn an_end_that_is_not_lamp_lit_gives_none() {
        let (mut image, end) = course(200, false);
        let before = image.faces.clone();
        assert_eq!(carry(&mut image, &[end], |n| n > 0), 0);
        assert_eq!(image.faces, before);
        let (mut image, end) = course(0, true);
        assert_eq!(carry(&mut image, &[end], |n| n > 0), 0);
        // Another stage's lit faces give none.
        let (mut image, end) = course(200, true);
        let other = End { stage: 8, ..end };
        assert_eq!(carry(&mut image, &[other], |n| n > 0), 0);
    }

    #[test]
    fn a_two_sided_face_keeps_its_backs_light() {
        let (mut image, end) = course(200, true);
        for face in &mut image.faces[1..] {
            face[0] |= TWO_SIDED;
        }
        let before = image.faces.clone();
        assert_eq!(carry(&mut image, &[end], |n| n > 0), 0);
        assert_eq!(image.faces, before);
    }
}
