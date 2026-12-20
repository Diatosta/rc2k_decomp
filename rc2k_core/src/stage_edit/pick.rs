//! Which face a ray meets: the editor's picking. A drawn face is two triangles (corners 0, 1, 2
//! and 3, 2, 1, or one where it is a triangle), met from either side; an object is met on its
//! model as it stands (turned, leant, sized: where the race draws it), every face of it whole, the
//! see-through parts of its pictures too, but only from the side the race draws (a model's face is
//! not drawn from behind: a crowd strip seen from its back is not there); an object whose model is
//! not known is met within a small sphere about its place.

use super::image::{CourseImage, FaceBytes, MARKER, Point, UNIT, is_drawn};
use super::objects::{Facing, Model, Stance};

/// The radius, in units, of the sphere an object marker is met in.
pub const MARKER_RADIUS: f64 = 1.5;

/// A line of sight: where it starts and which way it goes, in the course's units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub origin: [f64; 3],
    /// Not necessarily of length 1.
    pub direction: [f64; 3],
}

/// A face the ray meets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub face: u32,
    /// How many lengths of the ray's direction from its origin.
    pub distance: f64,
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// A point of the course in units.
pub fn units(p: [i32; 3]) -> [f64; 3] {
    p.map(|v| f64::from(v) / f64::from(UNIT))
}

/// How far along the ray the triangle is met (Moller-Trumbore, both sides), if it is.
fn triangle(ray: &Ray, a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> Option<f64> {
    const EPSILON: f64 = 1e-12;
    let (e1, e2) = (sub(b, a), sub(c, a));
    let p = cross(ray.direction, e2);
    let det = dot(e1, p);
    if det.abs() < EPSILON {
        return None;
    }
    let inverse = 1.0 / det;
    let t = sub(ray.origin, a);
    let u = dot(t, p) * inverse;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = cross(t, e1);
    let v = dot(ray.direction, q) * inverse;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let distance = dot(e2, q) * inverse;
    (distance > 0.0).then_some(distance)
}

/// How far along the ray a sphere is met.
fn sphere(ray: &Ray, centre: [f64; 3], radius: f64) -> Option<f64> {
    let to = sub(centre, ray.origin);
    let length_squared = dot(ray.direction, ray.direction);
    if length_squared == 0.0 {
        return None;
    }
    let along = dot(to, ray.direction) / length_squared;
    if along <= 0.0 {
        return None;
    }
    let off = sub(to, ray.direction.map(|d| d * along));
    let miss = dot(off, off);
    if miss > radius * radius {
        return None;
    }
    // Met at its near side, so that a marker standing on the ground is reached before the ground.
    let depth = (radius * radius - miss).sqrt() / length_squared.sqrt();
    Some((along - depth).max(f64::MIN_POSITIVE))
}

/// How far along the ray a face is met.
pub fn hit_face(image: &CourseImage, face: &FaceBytes, ray: &Ray) -> Option<f64> {
    if is_drawn(face) {
        let c: Vec<[f64; 3]> = image.corners(face).into_iter().map(units).collect();
        let first = (c.len() >= 3)
            .then(|| triangle(ray, c[0], c[1], c[2]))
            .flatten();
        let second = (c.len() == 4)
            .then(|| triangle(ray, c[3], c[2], c[1]))
            .flatten();
        match (first, second) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    } else if is_object_marker(face) {
        sphere(ray, units(image.corner(face, 0)?), MARKER_RADIUS)
    } else {
        None
    }
}

/// Whether a face is the marker of an object standing on the course.
fn is_object_marker(face: &FaceBytes) -> bool {
    face[0] == MARKER && (super::image::FIRST_OBJECT..=super::image::LAST_OBJECT).contains(&face[1])
}

/// Whether the ray sees the drawn side of the triangle: a model's face is drawn only where its
/// corners turn one way on the screen, which is the side its corners' turn (by the right hand)
/// points away from.
fn sees_drawn_side(ray: &Ray, a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> bool {
    dot(ray.direction, cross(sub(b, a), sub(c, a))) < 0.0
}

/// How far along the ray `model` is met, its points placed at `placed` (course units, as
/// `Model::placed` gives them): each face a fan of triangles from its first corner; `sided`: only
/// from the side the race draws it.
pub fn hit_model(model: &Model, placed: &[Point], ray: &Ray, sided: bool) -> Option<f64> {
    model
        .faces
        .iter()
        .filter_map(|face| {
            let corners: Option<Vec<[f64; 3]>> = face
                .corners
                .iter()
                .map(|&(point, _)| placed.get(point).copied().map(units))
                .collect();
            let corners = corners?;
            (2..corners.len())
                .filter(|&k| !sided || sees_drawn_side(ray, corners[0], corners[k - 1], corners[k]))
                .filter_map(|k| triangle(ray, corners[0], corners[k - 1], corners[k]))
                .min_by(f64::total_cmp)
        })
        .min_by(f64::total_cmp)
}

/// How far along the ray the object `face` (a marker) standing at `at` is met on `model`, which a
/// race turns as `facing` says (one turned to the view is turned to the ray).
pub fn hit_object(
    model: &Model,
    facing: Facing,
    at: Point,
    face: &FaceBytes,
    ray: &Ray,
) -> Option<f64> {
    let placed = model.placed_facing(at, &Stance::of(face), facing, ray.direction);
    hit_model(model, &placed, ray, facing.as_it_stands())
}

/// Whether a click, a box or a row pick may take a face: not one taken away (it is seen as an
/// outline only, and is put back from the list of the faces taken away), not one hidden from the view.
pub fn pickable(taken_away: bool, hidden_from_view: bool) -> bool {
    !taken_away && !hidden_from_view
}

/// The faces taken away that are listed to be put back, in order: those the course still has (a
/// number past its last face belongs to a face a rebuild has dropped, and shows nothing).
pub fn taken_away_listed(taken_away: impl IntoIterator<Item = u32>, face_count: usize) -> Vec<u32> {
    let mut listed: Vec<u32> = taken_away
        .into_iter()
        .filter(|&f| (f as usize) < face_count)
        .collect();
    listed.sort_unstable();
    listed.dedup();
    listed
}

/// The faces the ray meets and `wanted` is true of, nearest first (objects by their markers' spheres:
/// `pick_models` meets them on their models).
pub fn pick(image: &CourseImage, ray: &Ray, wanted: impl Fn(u32) -> bool) -> Vec<Hit> {
    pick_models(image, ray, wanted, |_| None)
}

/// The faces the ray meets and `wanted` is true of, nearest first: an object on the model
/// `model_of` gives for its marker, as it stands; one it gives none for by its marker's sphere.
pub fn pick_models<'m>(
    image: &CourseImage,
    ray: &Ray,
    wanted: impl Fn(u32) -> bool,
    model_of: impl Fn(&FaceBytes) -> Option<(&'m Model, Facing)>,
) -> Vec<Hit> {
    let mut hits: Vec<Hit> = image
        .faces
        .iter()
        .enumerate()
        .filter(|(n, _)| wanted(*n as u32))
        .filter_map(|(n, face)| {
            let model = is_object_marker(face).then(|| model_of(face)).flatten();
            let distance = match model {
                Some((model, facing)) => {
                    hit_object(model, facing, image.corner(face, 0)?, face, ray)
                }
                None => hit_face(image, face, ray),
            };
            distance.map(|distance| Hit {
                face: n as u32,
                distance,
            })
        })
        .collect();
    hits.sort_by(|a, b| a.distance.total_cmp(&b.distance).then(a.face.cmp(&b.face)));
    hits
}

/// Whether a drawn face `wanted` says yes to lies between `eye` and `target` (places in metres),
/// more than `slack` metres short of the target: the target is hidden behind the scene from the
/// eye. A face the target lies on (within the slack) does not hide it.
pub fn sight_blocked(
    image: &CourseImage,
    eye: [f64; 3],
    target: [f64; 3],
    slack: f64,
    wanted: impl Fn(u32) -> bool,
) -> bool {
    let direction = sub(target, eye);
    let length = dot(direction, direction).sqrt();
    if length <= slack {
        return false;
    }
    // The ray's own distance is in lengths of its direction.
    let shortest = 1.0 - slack / length;
    let ray = Ray {
        origin: eye,
        direction,
    };
    let (low, high): ([f64; 3], [f64; 3]) = (
        std::array::from_fn(|k| eye[k].min(target[k])),
        std::array::from_fn(|k| eye[k].max(target[k])),
    );
    image.faces.iter().enumerate().any(|(n, face)| {
        if !is_drawn(face) || !wanted(n as u32) {
            return false;
        }
        let mut corners = [[0.0; 3]; 4];
        let mut count = 0;
        for p in image.corner_numbers_iter(face) {
            let Some(&at) = image.points.get(p as usize) else {
                return false;
            };
            corners[count] = units(at);
            count += 1;
        }
        // A face wholly to one side of the sight's box cannot be met by it.
        let apart = (0..3).any(|k| {
            corners[..count].iter().all(|c| c[k] < low[k])
                || corners[..count].iter().all(|c| c[k] > high[k])
        });
        if apart || count < 3 {
            return false;
        }
        let first = triangle(&ray, corners[0], corners[1], corners[2]);
        let second = (count == 4)
            .then(|| triangle(&ray, corners[3], corners[2], corners[1]))
            .flatten();
        first.into_iter().chain(second).any(|d| d < shortest)
    })
}

#[cfg(test)]
mod tests {
    use super::super::image::tests::straight;
    use super::*;

    #[test]
    fn a_face_taken_away_or_hidden_is_not_pickable() {
        assert!(pickable(false, false));
        assert!(!pickable(true, false));
        assert!(!pickable(false, true));
        assert!(!pickable(true, true));
    }

    #[test]
    fn the_faces_taken_away_are_listed_in_order_without_those_the_course_lost() {
        assert_eq!(taken_away_listed([9, 2, 5, 2, 4], 6), vec![2, 4, 5]);
        assert!(taken_away_listed([7], 7).is_empty());
    }

    fn down_at(x: f64, z: f64) -> Ray {
        Ray {
            origin: [x, 80.0, z],
            direction: [0.0, -1.0, 0.0],
        }
    }

    #[test]
    fn a_ray_down_meets_the_quad_under_it() {
        let image = straight(6, 0, 0);
        // The quads cover x 0 .. 48 and z -4 .. 4 at height 50.
        let hits = pick(&image, &down_at(20.0, 1.0), |_| true);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].face, 2);
        assert!((hits[0].distance - 30.0).abs() < 1e-9);
        assert!(pick(&image, &down_at(20.0, 9.0), |_| true).is_empty());
        assert!(pick(&image, &down_at(-1.0, 0.0), |_| true).is_empty());
    }

    #[test]
    fn a_target_under_the_ground_is_hidden_and_one_on_it_is_not() {
        let image = straight(6, 0, 0);
        let eye = [20.0, 80.0, 1.0];
        // The quads lie at height 50.
        assert!(sight_blocked(&image, eye, [20.0, 10.0, 1.0], 1.0, |_| true));
        assert!(!sight_blocked(&image, eye, [20.0, 50.0, 1.0], 1.0, |_| {
            true
        }));
        assert!(!sight_blocked(&image, eye, [20.0, 60.0, 1.0], 1.0, |_| {
            true
        }));
        // Faces not wanted do not hide, and a target off the ground is in the clear.
        assert!(!sight_blocked(&image, eye, [20.0, 10.0, 1.0], 1.0, |_| {
            false
        }));
        assert!(!sight_blocked(&image, eye, [20.0, 10.0, 30.0], 1.0, |_| {
            true
        }));
    }

    #[test]
    fn a_ray_up_from_below_meets_it_too_and_one_behind_does_not() {
        let image = straight(6, 0, 0);
        let up = Ray {
            origin: [20.0, 10.0, 1.0],
            direction: [0.0, 1.0, 0.0],
        };
        assert_eq!(pick(&image, &up, |_| true)[0].face, 2);
        let away = Ray {
            origin: [20.0, 80.0, 1.0],
            direction: [0.0, 1.0, 0.0],
        };
        assert!(pick(&image, &away, |_| true).is_empty());
    }

    #[test]
    fn the_nearest_comes_first_and_the_filter_is_asked() {
        let mut image = straight(6, 0, 0);
        // A second quad over the third, a copy 5 units higher.
        let mut quad = image.faces[2];
        let base = image.points.len() as u32;
        for k in 0..4 {
            let p = image.corner(&image.faces[2], k).unwrap();
            image.points.push([p[0], p[1] + 5 * UNIT, p[2]]);
            quad[4 + 4 * k..8 + 4 * k].copy_from_slice(&(base + k as u32).to_le_bytes());
        }
        image.faces.push(quad);
        let top = image.faces.len() as u32 - 1;
        let hits = pick(&image, &down_at(20.0, 1.0), |_| true);
        assert_eq!(hits.iter().map(|h| h.face).collect::<Vec<_>>(), [top, 2]);
        let hits = pick(&image, &down_at(20.0, 1.0), |n| n != top);
        assert_eq!(hits.len(), 1);
    }

    #[test]
    fn an_object_is_met_in_its_sphere_and_a_checkpoint_not_at_all() {
        let image = straight(2, 0, 0);
        let tree = image.faces.len() as u32 - 1;
        // The tree stands at (3, 50, 2).
        let near = down_at(3.5, 2.0);
        assert!(
            pick(&image, &near, |n| n == tree)
                .iter()
                .any(|h| h.face == tree)
        );
        let far = down_at(10.0, 2.0);
        assert!(!pick(&image, &far, |_| true).iter().any(|h| h.face == tree));
        // No checkpoint marker is ever a hit.
        let chain = image
            .faces
            .iter()
            .position(|f| f[0] == MARKER && f[1] == 0x3E)
            .unwrap() as u32;
        assert!(
            !pick(&image, &down_at(0.0, 0.0), |_| true)
                .iter()
                .any(|h| h.face == chain)
        );
    }

    /// A long, flat strip 10 m along x, 1 m high, standing on the ground at its first end.
    fn strip() -> Model {
        Model {
            points: vec![
                [0.0, 0.0, 0.0],
                [10.0, 0.0, 0.0],
                [10.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            faces: vec![super::super::objects::ModelFace {
                texture: 0,
                corners: (0..4).map(|k| (k, [0.0, 0.0])).collect(),
            }],
        }
    }

    #[test]
    fn an_object_is_met_on_its_model_as_it_stands() {
        let mut image = straight(2, 0, 0);
        let tree = image.faces.len() as u32 - 1;
        // Drawn as large as its model, facing the course's x.
        image.faces[tree as usize][super::super::look::OBJECT_SIZE] = 16;
        image.faces[tree as usize][super::super::look::OBJECT_YAW] = 0;
        let at = image.corner(&image.faces[tree as usize], 0).unwrap();
        let model = strip();
        // Looking back along z at the side the strip is drawn on.
        let along = |x: f64, z: f64| Ray {
            origin: [
                units(at)[0] + x,
                units(at)[1] + 0.5,
                units(at)[2] + z + 20.0,
            ],
            direction: [0.0, 0.0, -1.0],
        };
        let models = |_: &FaceBytes| Some((&model, Facing::Stance));
        // Far along the strip, away from its point: met on the model, not by the point's sphere.
        let far_end = along(8.0, 0.0);
        assert!(pick(&image, &far_end, |n| n == tree).is_empty());
        let hits = pick_models(&image, &far_end, |n| n == tree, models);
        assert_eq!(hits.len(), 1);
        assert!((hits[0].distance - 20.0).abs() < 1e-6);
        // Turned a quarter, the strip runs along z: the same ray misses it, one along it meets it.
        let mut turned = image.clone();
        turned.faces[tree as usize][super::super::look::OBJECT_YAW] = 64;
        assert!(pick_models(&turned, &far_end, |n| n == tree, models).is_empty());
        let side = Ray {
            origin: [units(at)[0] - 20.0, units(at)[1] + 0.5, units(at)[2] + 8.0],
            direction: [1.0, 0.0, 0.0],
        };
        let sized = |size: u8| {
            let mut i = turned.clone();
            i.faces[tree as usize][super::super::look::OBJECT_SIZE] = size;
            pick_models(&i, &side, |n| n == tree, models).len()
        };
        // Turned a quarter the strip runs 10 m along z; half as large it reaches 5 m only.
        assert_eq!(sized(16), 1);
        assert_eq!(sized(8), 0);
        // An object with no model known is met by its sphere as before.
        assert!(!pick_models(&image, &down_at(3.5, 2.0), |n| n == tree, |_| None).is_empty());
    }

    #[test]
    fn a_model_is_met_from_its_drawn_side_unless_it_turns_to_the_view() {
        let model = strip();
        let placed: Vec<Point> = model
            .points
            .iter()
            .map(|p| p.map(|v| (v * UNIT as f32) as i32))
            .collect();
        let towards = Ray {
            origin: [5.0, 0.5, -3.0],
            direction: [0.0, 0.0, 1.0],
        };
        let back = Ray {
            origin: [5.0, 0.5, 3.0],
            direction: [0.0, 0.0, -1.0],
        };
        // Its corners turn about +z: it is drawn seen from +z only.
        assert_eq!(hit_model(&model, &placed, &towards, true), None);
        assert_eq!(hit_model(&model, &placed, &back, true), Some(3.0));
        assert_eq!(hit_model(&model, &placed, &towards, false), Some(3.0));
        let over = Ray {
            origin: [5.0, 2.0, 3.0],
            direction: [0.0, 0.0, -1.0],
        };
        assert_eq!(hit_model(&model, &placed, &over, true), None);
    }

    #[test]
    fn a_model_turned_to_the_view_is_met_face_on_from_any_way() {
        let mut image = straight(2, 0, 0);
        let tree = image.faces.len() as u32 - 1;
        let record = &mut image.faces[tree as usize];
        record[super::super::look::OBJECT_SIZE] = 16;
        record[super::super::look::OBJECT_YAW] = 0;
        let at = image.corner(&image.faces[tree as usize], 0).unwrap();
        let model = strip();
        // Looking along +x, a little down: the strip as it stands runs along x, edge on.
        let across = Ray {
            origin: [units(at)[0] - 20.0, units(at)[1] + 2.5, units(at)[2] - 5.0],
            direction: [1.0, -0.1, 0.0],
        };
        let met = |facing: Facing| {
            pick_models(&image, &across, |n| n == tree, |_| Some((&model, facing))).len()
        };
        assert_eq!(met(Facing::Stance), 0);
        // Turned to the view its 10 m run across the view, to the left of its point (-z).
        assert_eq!(met(Facing::View), 1);
        assert_eq!(met(Facing::UprightToView), 1);
        assert_eq!(Facing::of_material(1), Facing::View);
        assert_eq!(Facing::of_material(2), Facing::View);
        assert_eq!(Facing::of_material(5), Facing::UprightToView);
        assert_eq!(Facing::of_material(0), Facing::Stance);
    }
}
