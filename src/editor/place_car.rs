//! The place mode: a click on the scene puts the first car there, standing on the ground under the
//! click and facing the course's way at the nearest road point. The car is never driven; its place
//! is not saved in any document, and the next race starts on the start line as always.
//!
//! The click is read by the panel (which face it hits, and whether a car can stand on it); the
//! frame, which holds the race, does the placing.

use super::state::Editor;
use crate::errors::Refused;
use crate::memory::plain_floats::FloatRowMut;
use crate::race::owner::Race;
use rc2k_core::stage_edit::describe::classify;
use rc2k_core::stage_edit::image::{Point, UNIT, is_drawn};
use rc2k_core::stage_edit::pick::pick;
use rc2k_core::stage_edit::place;
use rc2k_core::stage_edit::view::Projection;

/// The car the editors show: the first.
const CAR: u32 = 0;

/// What the place mode's status line says when it is entered.
pub(super) const ENTERED: &str = "place the car: click the ground or the road (P or Escape leaves)";

/// Place mode entered or left, with the line the status bar says.
pub(super) fn toggle(editor: &mut Editor) {
    editor.placing = !editor.placing;
    editor.message = if editor.placing {
        ENTERED.to_owned()
    } else {
        "place mode left".to_owned()
    };
    editor.refusal = None;
}

/// A click in place mode, at a place of the game's screen: the face under it is found and, when a
/// car can stand on it, the place is asked for (the frame puts the car there). A click that cannot
/// be used is refused with the reason.
pub(super) fn click(editor: &mut Editor, projection: &Projection, game: [f64; 2]) {
    let Some(ray) = projection.ray(game) else {
        editor.refuse("not placed: the view cannot be turned back into a place on the ground");
        return;
    };
    let hits = pick(&editor.image, &ray, |f| {
        !editor.session.is_removed(f)
            && !editor.view_hidden.contains(&f)
            && editor.image.faces.get(f as usize).is_some_and(is_drawn)
    });
    let Some(hit) = hits.first() else {
        editor.refuse("not placed: no face there, click the ground or the road");
        return;
    };
    let Some(face) = editor.image.faces.get(hit.face as usize) else {
        editor.refuse("not placed: no face there, click the ground or the road");
        return;
    };
    if let Some(why) = place::refusal(classify(&editor.image, face, None)) {
        editor.refuse(format!("not placed: {why}"));
        return;
    }
    editor.place_request = Some(super::panel::along(&ray, hit.distance));
}

/// What the placing did.
pub(super) enum Placed {
    /// The car stands there.
    Done,
    /// The car was left where it was, for this reason.
    Refused(&'static str),
}

/// The first car put on the ground at `at` (the place a click hit, in the points' fixed point):
/// facing along the course at its nearest checkpoint, its wheels settled on the ground the way the
/// race settles a car put on the line. A place the game finds no ground of the clicked face's
/// height at leaves the car where it was.
pub(super) fn put(race: &Race, at: Point) -> Result<Placed, Refused> {
    let shared = &race.shared;
    if shared.vars().checkpoint_count == 0 {
        return Ok(Placed::Refused("the course has no route to face along"));
    }
    shared.work_mut().current_car = CAR;
    crate::drive::load_car::load_car(shared)?;
    {
        let mut car = shared.car_mut();
        car.position.set_bits_at(0, at[0] as u32);
        car.position.set_bits_at(
            1,
            (at[1] as u32).wrapping_add(crate::physics::figures::GROUND_DROP),
        );
        car.position.set_bits_at(2, at[2] as u32);
    }
    let inputs = crate::physics::step_inputs::StepInputs::of(race).reset();
    let nearest = crate::race::start_place::nearest_checkpoint_at(
        inputs.physics,
        inputs.course,
        shared,
        (at[0] as u32, at[2] as u32),
    )?;
    let heading = crate::race::checkpoints_store::angle(shared.checkpoints(), nearest as usize);
    shared.car_mut().car_heading = heading;
    crate::race::car_starts::reset_car_motion(&inputs)?;
    let settled = f64::from(shared.car().position[1].to_bits() as i32) / f64::from(UNIT);
    if !place::stands_on(f64::from(at[1]) / f64::from(UNIT), settled) {
        // The block store still has the car as it was: it is not stored.
        return Ok(Placed::Refused(
            "the game finds no ground of that face there (past the stage's limits?)",
        ));
    }
    crate::drive::store_car::store_car(shared)?;
    Ok(Placed::Done)
}

/// How far the camera goes (metres, on the ground plane) before the route's nearest checkpoint is
/// looked for again.
const ROUTE_STEP: f64 = 3.0;

/// The first car's checkpoint made the one nearest the free camera: the game draws the course as
/// the car's checkpoint says (how far, and with which section's look), so a camera far from the
/// car's would see the course cut short or looked at wrongly. The car stands where it is; only
/// its checkpoint follows.
pub(super) fn follow_camera(
    race: &Race,
    scene: &crate::scene::owner::Scene,
    editor: &mut Editor,
) -> Result<(), Refused> {
    let focus = editor.views.focus(&editor.camera);
    let at = [focus[0], focus[2]];
    if editor.route_at.is_some_and(|last| {
        let (dx, dz) = (last[0] - at[0], last[1] - at[1]);
        dx * dx + dz * dz < ROUTE_STEP * ROUTE_STEP
    }) {
        return Ok(());
    }
    let shared = &race.shared;
    if shared.vars().checkpoint_count == 0 {
        return Ok(());
    }
    let inputs = crate::physics::step_inputs::StepInputs::of(race).reset();
    let nearest = crate::race::start_place::nearest_checkpoint_at(
        inputs.physics,
        inputs.course,
        shared,
        (
            (at[0] * f64::from(UNIT)).round() as i32 as u32,
            (at[1] * f64::from(UNIT)).round() as i32 as u32,
        ),
    )?;
    race.car_blocks_mut().cars[usize::try_from(CAR).unwrap_or(0)].checkpoint = nearest;
    editor.route_at = Some(at);
    editor.sections.here = Some(nearest);
    // The look of the section the checkpoint is in (its draw distance, fog and sky) is the one the
    // course is drawn with, as a race puts it on before each tick.
    crate::race::sections::apply_look(race, scene)?;
    Ok(())
}

/// The first car's rain or snow made again from the look in force, as the race's step makes it under
/// the car (`physics::surface_noise`): the editor's race takes no steps, so without this the scene
/// would keep the fall of the look the stage was loaded with. The car stands where it is; only the
/// amounts its view's rain and snow are drawn from change.
pub(super) fn feel_weather(race: &Race) -> Result<(), Refused> {
    let shared = &race.shared;
    shared.work_mut().current_car = CAR;
    crate::drive::load_car::load_car(shared)?;
    crate::physics::surface_noise::surface_noise(
        crate::race::prefs_store::StagePrefsRef::Store(&race.course.stage_prefs),
        &race.course.numbers,
        shared,
    )?;
    crate::drive::store_car::store_car(shared)?;
    Ok(())
}
