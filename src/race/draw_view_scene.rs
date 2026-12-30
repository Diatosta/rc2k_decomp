//! Draws a view's 3D scene. With `view_covered` set (the player of this view is out of a two-player
//! race, `race::drop_absent_player`) only `race::draw_view_tint` runs. Else `view_cleared` and
//! `ObjectWork.view_cleared[1]` are 0 and in turn, with the race's sound tick between the groups:
//! the car lights' modes, the point records cleared, the fog, the camera's view, the sky and the
//! draw batch flushed, the view's light; the lamps reset, `view_lamps` 0, the course's view
//! prepared, its visible faces, the lamps gathered and wanted; the sort
//! entries sorted and drawn, the race's slots; the cars' shadows, the skidmarks, the car lights;
//! the depth entries sorted and drawn, the batch flushed, the view's value stored.

use crate::errors::Refused;
use crate::race::owner::Race;
use crate::race::view_scratch::{DrawCtx, ViewScratch};

/// What a view's drawing hands on, none for a covered view (`draw_view_tint` only, which leaves the
/// last ones): its value for its block
/// (`race::store_view_value`: the block and the sun on the screen) and whether its camera set its
/// view matrices (`race::camera_view`, handed on by `race::hand_on_view_matrices`). Applied by the
/// game's thread once the view is drawn, in the views' order (the drawing parts write none).
#[derive(Clone, Copy, Debug, Default)]
pub struct ViewOutput {
    pub view_value: Option<(usize, u32)>,
    pub view_matrices: bool,
}

impl ViewOutput {
    /// The view's value into its block (`race::store_view_value`).
    pub(super) fn store_view_value(self, race: &Race) -> Result<(), Refused> {
        match self.view_value {
            Some((block, value)) => crate::race::frame_draw::store_view_value(race, block, value),
            None => Ok(()),
        }
    }
}

/// On `view`'s own working state; `filter`, the texture filter's switches it starts from
/// (`race::view_scratch::filter_input`, taken on the game's thread).
#[allow(
    clippy::too_many_arguments,
    reason = "the drawing's owners, its view, scratch and reads, as `DrawCtx::new` takes them"
)]
pub fn draw_view_scene(
    race: &Race,
    scene: &crate::scene::owner::Scene,
    input: &crate::input::owner::Input,
    view: &ViewScratch,
    filter: crate::scene::polygon_work_store::FilterSwitches,
    part: &crate::scene::scratch_store::PartScratch,
    reads: crate::scene::workers::DrawReads<'_>,
    helper: Option<crate::scene::workers::Helper<'_>>,
) -> Result<ViewOutput, Refused> {
    use crate::race::frame_draw::*;
    view.begin();
    let ctx = DrawCtx::new(race, scene, input, view, part, reads);
    let _held = crate::scene::view_matrices::hold(&view.matrices, reads.matrices, part);
    // The shine is the stage's, as the frame's first view has it; each later view used to get the
    // previous one's last car's (fixed: "Each view lit by what the view before it left" in
    // `wiki/playing/Fixed-bugs.md`).
    view.course.borrow_mut().shine = reads.stage_prefs.read(|p| p.shine_from);
    let input = filter;
    view.light.borrow_mut().car_light = view.car.borrow().light_colour;
    view.polygon.scalars.borrow_mut().filter = input;
    let lists = &view.lists;
    if view.car.borrow().view_covered {
        draw_view_tint(&view.polygon, part, &view.face, reads, &reads.screen, view)?;
        return Ok(ViewOutput::default());
    }
    // `view_cleared`, ObjectWork.view_cleared[1].
    view.object.borrow_mut().view_cleared = [0; 2];
    car_light_modes(
        reads.frame_cars,
        &view.cars,
        &reads.work.borrow(),
        reads.vars,
        reads.view,
        view.polygon.scalars.borrow().view_mirrored,
        view.drawn_view(race),
    )?;
    clear_point_records(&scene.scratch, part)?;
    set_up_fog(
        reads.engine_tables,
        reads.stage_prefs,
        &view.fog,
        &view.polygon,
        &view.car.borrow(),
        part,
    )?;
    camera_view(reads, &view.matrices, view)?;
    // A picture of the car alone: nothing of the stage is drawn, only a backdrop.
    let backdrop = crate::race::car_picture::backdrop();
    match backdrop {
        Some(colour) => {
            draw_flat_view(
                &view.polygon,
                part,
                &view.face,
                reads,
                &reads.screen,
                view,
                colour,
            )?;
        }
        None => draw_sky(&ctx)?,
    }
    view_light(&ctx)?;
    reset_lamps(&ctx)?;
    // `view_lamps` is not set to 0 here: nothing reads it.
    prepare_course_view(reads, view, part)?;
    if backdrop.is_none() {
        gather_visible_faces(&ctx)?;
    }
    gather_lamps(&ctx)?;
    lamps_wanted(
        reads.frame_cars,
        &reads.work.borrow(),
        reads.view,
        &view.lamps,
    )?;
    // From here the view's own car can be drawn aside (`race::car_part`): its drawing reads nothing
    // the rest of the view's drawing makes.
    let rest = |car: Option<&crate::race::car_part::CarAside<'_, '_>>| -> Result<(), Refused> {
        sort_entries(&lists.sort_entry_count, lists.sort_entries())?;
        let begun = crate::debug::timing::start();
        crate::race::face_runs::draw_sort_list(&ctx, helper, car.is_some())?;
        crate::debug::timing::stop(crate::debug::timing::Stage::CourseEntries, begun);
        draw_race_slots(&ctx)?;
        if backdrop.is_none() {
            crate::race::car_shadow::cast_car_shadows(&ctx)?;
        }
        crate::race::skidmarks::draw_skidmarks_if_on(&ctx)?;
        car_lights(&ctx)?;
        sort_entries(&lists.depth_entry_count, lists.depth_entries())?;
        let begun = crate::debug::timing::start();
        draw_entries_around(&ctx, &lists.depth_entry_count, |n| lists.depth_from(n), car)?;
        crate::debug::timing::stop(crate::debug::timing::Stage::DepthEntries, begun);
        Ok(())
    };
    let car = match (helper, crate::race::car_part::own_car(&ctx)) {
        (Some(helper), Some(car))
            if crate::race::car_part::filter_cleared(
                &ctx,
                lists.sort_entries(),
                lists.sort_entry_count.get(),
            ) =>
        {
            Some((helper, car))
        }
        _ => None,
    };
    match car {
        Some((helper, car)) => {
            crate::race::car_part::draw_with_car_aside(helper, &ctx, car, |car| rest(Some(car)))?;
        }
        None => rest(None)?,
    }
    let view_value = view_value(reads.view, &view.polygon.sun, view.drawn_view(race))?;
    Ok(ViewOutput {
        view_value: Some(view_value),
        view_matrices: true,
    })
}
