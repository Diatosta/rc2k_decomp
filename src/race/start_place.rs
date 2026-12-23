//! Race init's first step (`race::start_cars` -> `race::start_car`): sets the current car (the
//! work copy `car`) at its start on the best line. The steps here are the place on the line
//! between two checkpoints (`race::place_car_on_line`), the nearest checkpoint to the car
//! (`race::nearest_checkpoint` and its two helpers), and the car's matrix undone
//! (`race::invert_car_matrix`).

use crate::errors::{BadInput, Refused};
use crate::math::x87;
use crate::memory::plain_floats::FloatRowMut;
use crate::physics::car_store::Car;
use crate::physics::figures::GROUND_DROP;
use crate::race::best_line::MOST_CHECKS;
use crate::race::owner_course::Course;
use crate::race::owner_physics::Physics;
use crate::race::owner_shared::RaceShared;
use crate::race::vars_store::RaceVars;

fn count(shared: &RaceShared) -> Result<u32, Refused> {
    let n: u32 = shared.vars().checkpoint_count;
    if n > MOST_CHECKS {
        return Err(BadInput("more checkpoints than the lists hold").into());
    }
    Ok(n)
}

/// Checkpoint `n`'s face and its first point (their numbers).
fn check_point(
    checkpoints: crate::race::checkpoints_store::CheckpointsRef,
    course: &Course,
    n: u32,
) -> Result<(u32, u32), BadInput> {
    let face: u32 = crate::race::checkpoints_store::face(checkpoints, n as usize);
    let point: u32 = crate::race::course_places::face_field(course.reads(), face, 4)?;
    Ok((face, point))
}

/// Coordinate `k` of scene point `n`.
fn get(course: &Course, n: u32, k: u32) -> Result<u32, BadInput> {
    crate::race::scene_points::point_word(
        course.reads(),
        &crate::race::scene_points::no_own(),
        n,
        k,
    )
}

/// The places on the plan (x, z, raw 16.16 units) of every checkpoint's first point, in order;
/// refused for a line without checkpoints or with more than the lists hold.
#[cfg_attr(
    not(debug_ui),
    allow(dead_code, reason = "only the debug window's Teleport tab reads them")
)]
pub fn checkpoint_places(shared: &RaceShared, course: &Course) -> Result<Vec<(i32, i32)>, Refused> {
    (0..count(shared)?)
        .map(|n| {
            let (_, point) = check_point(shared.checkpoints(), course, n)?;
            Ok((get(course, point, 0)? as i32, get(course, point, 2)? as i32))
        })
        .collect()
}

/// `race::place_car_on_line`: blends the first points of checkpoint `line_place` (held below
/// `checkpoint_count`) and the next one (held so too) and their headings
/// (`Buffers.checkpoints.angles`) by `line_fraction` / 65536. The result goes into `place_x`,
/// `place_y` (plus `ground_drop`), `place_z` and `place_heading`, then into the work car's place
/// and heading; refuses no checkpoints or more
/// than the lists.
pub fn place_car_on_line(shared: &RaceShared, course: &Course) -> Result<(), Refused> {
    use rc2k_core::race::checkpoints::{lerp, line_neighbours};
    let count = count(shared)?;
    {
        let (line_place, t) = {
            let line = shared.line_and_shake();
            (line.line_place, line.line_fraction)
        };
        let (c, n) = line_neighbours(line_place, count)?;
        let (_, a) = check_point(shared.checkpoints(), course, c)?;
        let (_, b) = check_point(shared.checkpoints(), course, n)?;
        let (x, _) = lerp(get(course, a, 0)?, get(course, b, 0)?, t);
        let (y, _) = lerp(get(course, a, 1)?, get(course, b, 1)?, t);
        let y = y.wrapping_add(GROUND_DROP);
        let (z, _) = lerp(get(course, a, 2)?, get(course, b, 2)?, t);
        let heading_of = |k: u32| -> u32 {
            crate::race::checkpoints_store::angle(shared.checkpoints(), k as usize)
        };
        let (heading, _) = lerp(heading_of(c), heading_of(n), t);
        {
            let mut place = course.course.borrow_mut();
            place.place_x = x;
            place.place_y = y;
            place.place_z = z;
            place.place_heading = heading;
        }
        shared.car_mut().position.set_bits_at(0, x);
        shared.car_mut().position.set_bits_at(2, z);
        shared.car_mut().car_heading = heading;
        shared.car_mut().position.set_bits_at(1, y);
        Ok(())
    }
}

/// `race::distance_to_checkpoint`: for `c` a checkpoint (0 .. count - 1, a signed test), the
/// distance in x and z (`x87::int_hypot`) from (`ground_x`, `ground_z`) to its face's first
/// point; else -1. Refuses a checkpoint past the list.
fn distance_to_checkpoint(
    physics: &Physics,
    course: &Course,
    checkpoints: crate::race::checkpoints_store::CheckpointsRef,
    vars: &RaceVars,
    c: u32,
) -> Result<u32, Refused> {
    // The distance is the x87's.
    let count: u32 = vars.checkpoint_count;
    if !rc2k_core::race::checkpoints::on_line(c, count) {
        return Ok(u32::MAX);
    }
    if c >= MOST_CHECKS {
        return Err(BadInput("a checkpoint past the list").into());
    }
    let (_, point) = check_point(checkpoints, course, c)?;
    let (x, z) = {
        let search = physics.ground_search().borrow();
        (search.x, search.z)
    };
    let dx = get(course, point, 0)?.wrapping_sub(x) as i32;
    let dz = get(course, point, 2)?.wrapping_sub(z) as i32;
    Ok(x87::int_hypot(dx, dz) as u32)
}

/// The nearest of a stretch of checkpoints and its distance.
pub struct Nearest {
    pub checkpoint: u32,
    pub distance: u32,
}

/// `race::nearest_checkpoint_in`: measures checkpoints `from` up to `to` (once at least, whatever
/// `to`) with `distance_to_checkpoint` and returns the nearest (unsigned, the later of equals)
/// and its distance (-1 and 0 for none). Refuses more than `MOST_CHECKS` measures or checkpoints, before
/// anything.
pub fn nearest_checkpoint_in(
    physics: &Physics,
    course: &Course,
    shared: &RaceShared,
    from: u32,
    to: u32,
) -> Result<Nearest, Refused> {
    count(shared)?;
    let steps = if from < to { to - from } else { 1 };
    if steps > MOST_CHECKS {
        return Err(BadInput("more measures than checkpoints").into());
    }
    let mut nearest = rc2k_core::race::checkpoints::Nearest::default();
    let mut c = from;
    loop {
        // Every checkpoint, every physics tick: read straight from the stores while nothing
        // needs looking at more closely, by `distance_to_checkpoint` otherwise.
        let measured = measure_held(
            {
                let search = physics.ground_search().borrow();
                (search.x, search.z)
            },
            course,
            shared,
            &mut c,
            to,
            &mut nearest,
        );
        if measured.is_err() || c < to {
            let distance =
                distance_to_checkpoint(physics, course, shared.checkpoints(), &shared.vars(), c)?;
            nearest.consider(c, distance);
            c = c.wrapping_add(1);
        }
        if c >= to {
            return Ok(Nearest {
                checkpoint: nearest.checkpoint,
                distance: nearest.distance,
            });
        }
    }
}

/// The checkpoints' places as last read: for each, its face and its first point's x and z.
/// Kept while the faces' first points and the course's scene points are unchanged
/// (`course_places::first_points_changes`) and the scene point count is the same; each
/// entry is used only for the face it was read for, and only points below the count are
/// kept (the ones past it change while drawing).
struct Places {
    changes: u64,
    point_count: u32,
    places: Vec<Option<(u32, u32, u32)>>,
}

thread_local! {
    #[cfg_attr(
        target_os = "android",
        allow(
            clippy::missing_const_for_thread_local,
            reason = "clippy reports an initializer that is already const when building for Android"
        )
    )]
    static PLACES: std::cell::RefCell<Places> = const {
        std::cell::RefCell::new(Places { changes: u64::MAX, point_count: 0, places: Vec::new() })
    };
}

/// Measures checkpoints from `c` up to `to` as `distance_to_checkpoint` does, until one is off the
/// line or its reads leave the stores (`c` is then that one).
fn measure_held(
    place: (u32, u32),
    course: &Course,
    shared: &RaceShared,
    c: &mut u32,
    to: u32,
    nearest: &mut rc2k_core::race::checkpoints::Nearest,
) -> Result<(), BadInput> {
    use crate::race::course_places::with_faces_and_points;
    let data = &course.stage.course;
    if !crate::race::course_places::held(data) || !crate::race::scene_points::held(data) {
        return Ok(());
    }
    let checkpoints = shared.checkpoints();
    let count: u32 = shared.vars().checkpoint_count;
    let (x, z) = place;
    // With rounding to nearest the distance is `round(sqrt(dx^2 + dz^2))` in plain doubles,
    // rising with the sum: a checkpoint whose sum is at least (nearest + 1)^2 cannot be kept,
    // and its root is not taken (the bound is exact while the nearest is below 2^26).
    let plain = crate::math::x87::rounds_to_nearest();
    let point_count = course.course.borrow().scene_point_count;
    let changes = crate::race::course_places::first_points_changes(data);
    PLACES.with_borrow_mut(|kept| {
        if kept.changes != changes || kept.point_count != point_count {
            kept.changes = changes;
            kept.point_count = point_count;
            kept.places.clear();
        }
        with_faces_and_points(data, |faces, points| {
            while *c < to && *c < MOST_CHECKS && rc2k_core::race::checkpoints::on_line(*c, count) {
                let face = crate::race::checkpoints_store::face(checkpoints, *c as usize);
                let slot = *c as usize;
                let (px, pz) = match kept.places.get(slot).copied().flatten() {
                    Some((f, px, pz)) if f == face => (px, pz),
                    _ => {
                        // The place arithmetic wraps as u32.
                        let Some(point) = faces((face << 6).wrapping_add(4) as usize) else {
                            return;
                        };
                        let at = point.wrapping_mul(12);
                        let (Some(px), Some(pz)) =
                            (points(at as usize), points(at.wrapping_add(8) as usize))
                        else {
                            return;
                        };
                        if point < point_count {
                            if kept.places.len() <= slot {
                                kept.places.resize(slot + 1, None);
                            }
                            kept.places[slot] = Some((face, px, pz));
                        }
                        (px, pz)
                    }
                };
                let dx = px.wrapping_sub(x) as i32;
                let dz = pz.wrapping_sub(z) as i32;
                let (a, b) = (f64::from(dx), f64::from(dz));
                let beyond = plain && nearest.distance < 1 << 26 && {
                    let bound = f64::from(nearest.distance + 1);
                    a * a + b * b >= bound * bound
                };
                if !beyond {
                    nearest.consider(*c, x87::int_hypot(dx, dz) as u32);
                }
                *c += 1;
            }
        })
    })
}

/// `race::nearest_checkpoint`: copies the work car's x and z into `ground_x` / `ground_z`. With
/// checkpoints it returns the nearest of them all (`nearest_checkpoint_in` 0 .. count), its
/// distance / 65536 going into `nearest_checkpoint_distance`; else 0. Refuses
/// more checkpoints than the lists, before anything.
pub fn nearest_checkpoint(
    physics: &Physics,
    course: &Course,
    shared: &RaceShared,
) -> Result<u32, Refused> {
    let (x, z) = {
        let car = shared.car();
        (car.position[0].to_bits(), car.position[2].to_bits())
    };
    nearest_checkpoint_at(physics, course, shared, (x, z))
}

/// `nearest_checkpoint` for a car at `(x, z)` (as bits), for the callers that hold the work car.
pub fn nearest_checkpoint_at(
    physics: &Physics,
    course: &Course,
    shared: &RaceShared,
    (x, z): (u32, u32),
) -> Result<u32, Refused> {
    let count = count(shared)?;
    {
        {
            let mut search = physics.ground_search().borrow_mut();
            search.x = x;
            search.z = z;
        }
        if count == 0 {
            return Ok(0);
        }
        let near = nearest_checkpoint_in(physics, course, shared, 0, count)?;
        let units = rc2k_core::race::checkpoints::distance_units(
            near.distance,
            course.numbers.k65536.get(),
        );
        shared.physics_tables_mut().nearest_checkpoint_distance = units;
        Ok(near.checkpoint)
    }
}

/// `race::invert_car_matrix`: the car's inverse matrix from its crash matrix.
pub fn invert_car_matrix(course: &Course, car: &mut Car) {
    let crash = car.crash_matrix;
    // The matrix's last length it works out is of no use here.
    let _ =
        crate::scene::view_matrix::invert_turn(course.reads(), &crash, &mut car.car_inverse_matrix);
}
