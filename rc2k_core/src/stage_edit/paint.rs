//! Paint mode's rules: which faces a brush covers and what a stroke of the brush collects. The
//! brush is a sphere about the place of the course the mouse points at; a face is covered when
//! some part of it lies within the sphere. The brush of radius 0 is not a sphere: it covers the
//! face under the mouse alone, whatever its size (a kerb strip of a few centimetres, a sliver),
//! where a sphere would always take the faces that lie within its radius of the same place too.
//! A stroke covers faces of one kind only, that of the first face it touched (a sweep along the
//! ground does not paint the wall it passes), each face once however often the brush passes over
//! it.

use super::describe::flatness;
use super::image::{CourseImage, FaceBytes, is_drawn};
use super::look::corner_points;
use super::pick::units;
use std::collections::HashSet;

/// A face is ground, not wall, when this share of its normal points up.
pub const GROUND_SHARE: f64 = 0.5;

/// The brush's least and greatest radius, in metres, and the radius it starts with.
pub const RADIUS: std::ops::RangeInclusive<f32> = 0.0..=100.0;
pub const FIRST_RADIUS: f32 = 6.0;
/// The radius of the brush that covers the face under it alone.
pub const FACE_ONLY: f32 = 0.0;
/// The least radius of a sphere (1 cm): the wheel goes from it to the face-only brush and back.
pub const LEAST_SPHERE: f32 = 0.01;
/// How far from a place of a sweep a face still counts as under the face-only brush there, in
/// metres (a place between two the mouse was seen at is on the face it lies on, to the
/// millimetre or so).
pub const POINT_REACH: f64 = 0.002;
/// The gap between the places the face-only brush is put down at along a sweep, in metres, and
/// the most places it is put down at between two the mouse was seen at.
pub const POINT_STEP: f64 = 0.25;
pub const MOST_POINTS: usize = 400;

/// Whether `radius` is the brush that covers the face under it alone.
pub fn is_face_only(radius: f32) -> bool {
    radius <= FACE_ONLY
}

/// The brush's radius after `notches` of the wheel (up when positive), each a share `step` of it
/// (a number over one). A sphere does not shrink below `LEAST_SPHERE`: the notch after it is the
/// face-only brush, and the notch up from that is the least sphere again.
pub fn wheel_radius(radius: f32, notches: i32, step: f32) -> f32 {
    let mut radius = radius.clamp(*RADIUS.start(), *RADIUS.end());
    for _ in 0..notches.unsigned_abs() {
        radius = if notches > 0 {
            if is_face_only(radius) {
                LEAST_SPHERE
            } else {
                radius * step
            }
        } else if radius <= LEAST_SPHERE {
            FACE_ONLY
        } else {
            (radius / step).max(LEAST_SPHERE)
        };
    }
    radius.clamp(*RADIUS.start(), *RADIUS.end())
}

/// The radius as the window and the messages say it: in millimetres under 10 cm, then in metres.
pub fn radius_text(radius: f32) -> String {
    if is_face_only(radius) {
        "face under the brush only".to_owned()
    } else if radius < 0.1 {
        format!("{:.0} mm", radius * 1000.0)
    } else if radius < 1.0 {
        format!("{radius:.2} m")
    } else {
        format!("{radius:.1} m")
    }
}

/// The kind of a face a stroke keeps to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Ground,
    Wall,
}

impl Surface {
    /// What a drawn face is; `None` for a face with no area.
    pub fn of(image: &CourseImage, face: &FaceBytes) -> Option<Self> {
        flatness(image, face).map(|share| {
            if share > GROUND_SHARE {
                Surface::Ground
            } else {
                Surface::Wall
            }
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Surface::Ground => "ground",
            Surface::Wall => "walls",
        }
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn along(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [a[0] + b[0] * t, a[1] + b[1] * t, a[2] + b[2] * t]
}

/// The point of the triangle `a b c` nearest `p`.
fn nearest_on_triangle(p: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [f64; 3] {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return along(a, ab, d1 / (d1 - d3));
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return along(a, ac, d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let bc = sub(c, b);
        return along(b, bc, (d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let denominator = 1.0 / (va + vb + vc);
    let (v, w) = (vb * denominator, vc * denominator);
    [
        a[0] + ab[0] * v + ac[0] * w,
        a[1] + ab[1] * v + ac[1] * w,
        a[2] + ab[2] * v + ac[2] * w,
    ]
}

/// How far a drawn face (its triangles 0 1 2 and 3 2 1, or one for a triangle) is from `p`, in
/// metres.
pub fn distance_to_face(image: &CourseImage, face: &FaceBytes, p: [f64; 3]) -> Option<f64> {
    let c: Vec<[f64; 3]> = image.corners(face).into_iter().map(units).collect();
    if c.len() < 3 {
        return None;
    }
    let mut triangles = vec![[c[0], c[1], c[2]]];
    if c.len() == 4 {
        triangles.push([c[3], c[2], c[1]]);
    }
    triangles
        .into_iter()
        .map(|[a, b, d]| {
            let q = nearest_on_triangle(p, a, b, d);
            dot(sub(p, q), sub(p, q)).sqrt()
        })
        .reduce(f64::min)
}

/// Whether the box about a face's corners reaches the sphere's box: a quick no for the faces far
/// from the brush, before the exact distance is worked out.
fn near_box(image: &CourseImage, face: &FaceBytes, centre: [f64; 3], radius: f64) -> bool {
    let mut low = [f64::MAX; 3];
    let mut high = [f64::MIN; 3];
    for p in corner_points(face) {
        let Some(point) = image.points.get(p as usize) else {
            return true;
        };
        let at = units(*point);
        for k in 0..3 {
            low[k] = low[k].min(at[k]);
            high[k] = high[k].max(at[k]);
        }
    }
    (0..3).all(|k| low[k] - radius <= centre[k] && centre[k] <= high[k] + radius)
}

/// The drawn faces `wanted` accepts that lie within `radius` metres of `centre` (metres), of the
/// `surface` kind when it is given, ascending.
pub fn covered(
    image: &CourseImage,
    centre: [f64; 3],
    radius: f64,
    surface: Option<Surface>,
    wanted: impl Fn(u32) -> bool,
) -> Vec<u32> {
    image
        .faces
        .iter()
        .enumerate()
        .filter(|(n, face)| is_drawn(face) && wanted(*n as u32))
        .filter(|(_, face)| near_box(image, face, centre, radius))
        .filter(|(_, face)| {
            surface.is_none_or(|s| Surface::of(image, face) == Some(s))
                && distance_to_face(image, face, centre).is_some_and(|d| d <= radius)
        })
        .map(|(n, _)| n as u32)
        .collect()
}

/// The drawn faces `wanted` accepts that a brush of `radius` metres put down at `centre`, where
/// the mouse's line of sight met face `under`, covers: the face-only brush (radius 0) covers
/// `under` alone (when it is of the `surface` kind given), a sphere the faces within its radius
/// (`covered`).
pub fn brush_faces(
    image: &CourseImage,
    under: u32,
    centre: [f64; 3],
    radius: f64,
    surface: Option<Surface>,
    wanted: impl Fn(u32) -> bool,
) -> Vec<u32> {
    if radius > f64::from(FACE_ONLY) {
        return covered(image, centre, radius, surface, wanted);
    }
    match image.faces.get(under as usize) {
        Some(face)
            if is_drawn(face)
                && wanted(under)
                && surface.is_none_or(|s| Surface::of(image, face) == Some(s)) =>
        {
            vec![under]
        }
        _ => Vec::new(),
    }
}

/// The faces a stroke has collected, in the order the brush reached them.
#[derive(Clone, Debug, Default)]
pub struct Stroke {
    surface: Option<Surface>,
    faces: Vec<u32>,
    seen: HashSet<u32>,
}

impl Stroke {
    /// The brush put down at `centre` where the mouse's line of sight met face `under`: the first
    /// touch fixes the kind of face the stroke keeps to. Returns how many faces it added.
    pub fn touch(
        &mut self,
        image: &CourseImage,
        under: u32,
        centre: [f64; 3],
        radius: f64,
        wanted: impl Fn(u32) -> bool,
    ) -> usize {
        if self.surface.is_none() {
            self.surface = image
                .faces
                .get(under as usize)
                .and_then(|face| Surface::of(image, face));
        }
        let Some(surface) = self.surface else {
            return 0;
        };
        let before = self.faces.len();
        for face in brush_faces(image, under, centre, radius, Some(surface), wanted) {
            if self.seen.insert(face) {
                self.faces.push(face);
            }
        }
        self.faces.len() - before
    }

    /// The face-only brush passed over `centre`, a place between two the mouse was seen at: the
    /// faces of the stroke's kind that lie on it (within `POINT_REACH`) are collected, so a quick
    /// sweep leaves no face out that it crossed. Returns how many faces it added.
    pub fn pass(
        &mut self,
        image: &CourseImage,
        centre: [f64; 3],
        wanted: impl Fn(u32) -> bool,
    ) -> usize {
        let Some(surface) = self.surface else {
            return 0;
        };
        let before = self.faces.len();
        for face in covered(image, centre, POINT_REACH, Some(surface), wanted) {
            if self.seen.insert(face) {
                self.faces.push(face);
            }
        }
        self.faces.len() - before
    }

    pub fn faces(&self) -> &[u32] {
        &self.faces
    }

    pub fn contains(&self, face: u32) -> bool {
        self.seen.contains(&face)
    }

    pub fn surface(&self) -> Option<Surface> {
        self.surface
    }
}

#[cfg(test)]
mod tests {
    use super::super::image::tests::straight;
    use super::*;

    // `straight(n, x0, z0)`: n flat quads 8 m long and 8 m wide (z -4..4 about z0), side by side
    // from x0 on, at a height of 50 m.

    #[test]
    fn a_brush_covers_the_faces_it_reaches() {
        let image = straight(6, 0, 0);
        // Over the middle of face 2 (x 16..24), radius 2: that face only.
        let got = covered(&image, [20.0, 50.0, 0.0], 2.0, None, |_| true);
        assert_eq!(got, [2]);
        // Over the seam between 2 and 3.
        let got = covered(&image, [24.0, 50.0, 0.0], 1.0, None, |_| true);
        assert_eq!(got, [2, 3]);
        // A brush above the ground reaches by its distance: 3 m up, radius 2, touches nothing.
        assert!(covered(&image, [20.0, 53.0, 0.0], 2.0, None, |_| true).is_empty());
        assert_eq!(covered(&image, [20.0, 53.0, 0.0], 3.5, None, |_| true), [2]);
    }

    #[test]
    fn faces_not_wanted_are_not_covered() {
        let image = straight(6, 0, 0);
        let got = covered(&image, [24.0, 50.0, 0.0], 1.0, None, |f| f != 3);
        assert_eq!(got, [2]);
    }

    #[test]
    fn the_face_only_brush_covers_the_face_under_it_and_no_other() {
        let image = straight(6, 0, 0);
        let seam = [24.0, 50.0, 0.0];
        // A sphere on the seam between faces 2 and 3 takes both; face-only takes the one under it.
        assert_eq!(covered(&image, seam, 0.01, None, |_| true), [2, 3]);
        assert_eq!(brush_faces(&image, 2, seam, 0.0, None, |_| true), [2]);
        assert_eq!(brush_faces(&image, 3, seam, 0.0, None, |_| true), [3]);
        // A sphere is as before.
        assert_eq!(brush_faces(&image, 2, seam, 1.0, None, |_| true), [2, 3]);
        // A face not wanted, or not of the kind asked for, is not covered.
        assert!(brush_faces(&image, 2, seam, 0.0, None, |f| f != 2).is_empty());
        assert!(brush_faces(&image, 2, seam, 0.0, Some(Surface::Wall), |_| true).is_empty());
        assert!(brush_faces(&image, 99, seam, 0.0, None, |_| true).is_empty());
    }

    #[test]
    fn a_face_only_stroke_collects_the_faces_under_the_mouse_and_those_it_crossed() {
        let image = straight(6, 0, 0);
        let mut stroke = Stroke::default();
        assert_eq!(stroke.touch(&image, 0, [8.0, 50.0, 0.0], 0.0, |_| true), 1);
        // The mouse jumped from face 0 to face 4: the places between lie on faces 1 to 3.
        assert_eq!(stroke.pass(&image, [12.0, 50.0, 0.0], |_| true), 1);
        assert_eq!(stroke.pass(&image, [20.0, 50.0, 0.0], |_| true), 1);
        assert_eq!(stroke.pass(&image, [28.0, 50.0, 0.0], |_| true), 1);
        assert_eq!(stroke.touch(&image, 4, [36.0, 50.0, 0.0], 0.0, |_| true), 1);
        assert_eq!(stroke.faces(), [0, 1, 2, 3, 4]);
        // A place above the ground lies on no face; a place passed before a face was touched is
        // of no stroke yet.
        assert_eq!(stroke.pass(&image, [44.0, 60.0, 0.0], |_| true), 0);
        assert_eq!(
            Stroke::default().pass(&image, [4.0, 50.0, 0.0], |_| true),
            0
        );
    }

    #[test]
    fn the_wheel_shrinks_the_brush_to_a_centimetre_then_to_the_face_alone_and_back() {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-6;
        assert!(near(wheel_radius(6.0, 1, 1.15), 6.9));
        assert!(near(wheel_radius(6.0, -2, 2.0), 1.5));
        // Never below the least sphere on the way down, then the face alone, then it stays.
        assert!(near(wheel_radius(0.015, -1, 2.0), LEAST_SPHERE));
        assert_eq!(wheel_radius(LEAST_SPHERE, -1, 2.0), FACE_ONLY);
        assert_eq!(wheel_radius(FACE_ONLY, -3, 2.0), FACE_ONLY);
        assert_eq!(wheel_radius(0.04, -5, 2.0), FACE_ONLY);
        // Up from the face alone: the least sphere, then on by the share.
        assert!(near(wheel_radius(FACE_ONLY, 1, 2.0), LEAST_SPHERE));
        assert!(near(wheel_radius(FACE_ONLY, 3, 2.0), 0.04));
        // Never past the greatest radius.
        assert_eq!(wheel_radius(90.0, 5, 1.5), *RADIUS.end());
        assert!(is_face_only(FACE_ONLY) && !is_face_only(LEAST_SPHERE));
    }

    #[test]
    fn the_radius_is_said_in_the_unit_that_fits_it() {
        assert_eq!(radius_text(0.0), "face under the brush only");
        assert_eq!(radius_text(0.012), "12 mm");
        assert_eq!(radius_text(0.5), "0.50 m");
        assert_eq!(radius_text(6.0), "6.0 m");
    }

    #[test]
    fn the_distance_to_a_face_is_to_its_nearest_point() {
        let image = straight(1, 0, 0);
        let face = &image.faces[0];
        assert_eq!(distance_to_face(&image, face, [4.0, 50.0, 0.0]), Some(0.0));
        let d = distance_to_face(&image, face, [11.0, 50.0, 0.0]).unwrap();
        assert!((d - 3.0).abs() < 1e-9);
        let d = distance_to_face(&image, face, [11.0, 54.0, 4.0]).unwrap();
        assert!((d - 5.0).abs() < 1e-9);
    }

    #[test]
    fn a_stroke_keeps_each_face_once_and_to_one_kind() {
        let image = straight(6, 0, 0);
        let mut stroke = Stroke::default();
        assert_eq!(stroke.touch(&image, 0, [4.0, 50.0, 0.0], 1.0, |_| true), 1);
        // The brush moves along and back over the first face: only new faces count.
        assert_eq!(stroke.touch(&image, 1, [12.0, 50.0, 0.0], 3.0, |_| true), 1);
        assert_eq!(stroke.touch(&image, 0, [4.0, 50.0, 0.0], 1.0, |_| true), 0);
        assert_eq!(stroke.faces(), [0, 1]);
        assert!(stroke.contains(1) && !stroke.contains(5));
        assert_eq!(stroke.surface(), Some(Surface::Ground));
    }

    #[test]
    fn a_stroke_begun_on_a_wall_leaves_the_ground_alone() {
        let mut image = straight(2, 0, 0);
        // Stand face 1 up: raise its far edge's two points.
        let base = 4;
        image.points[base + 2][1] += 20 * super::super::image::UNIT;
        image.points[base + 3][1] += 20 * super::super::image::UNIT;
        let mut stroke = Stroke::default();
        stroke.touch(&image, 1, [12.0, 50.0, 0.0], 30.0, |_| true);
        assert_eq!(stroke.surface(), Some(Surface::Wall));
        assert_eq!(stroke.faces(), [1]);
    }
}
