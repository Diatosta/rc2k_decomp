//! Draws the stage editor's second view (`editor::inset`): a second scene pass over a rectangle of
//! the screen, after the main view, from a camera of its own. It is the mirror's pass on the
//! mirror's slot (`race::draw_mirror_view`) with the editor's window and camera in place of the
//! mirror's: the rectangle is given as shares of the screen, the field of view is the screen's (the
//! window's zoom is the width's share of the screen's), the camera is the one the editor puts on the
//! slot's car (`editor::aim_inset`), and an orthographic picture has its depth divisor set. Nothing
//! the pass writes is kept beyond the picture: the shared view variables, the view's value and the
//! matrices other readers take (the sounds, the listener, the reference pictures) stay the main
//! view's.

use crate::errors::Refused;
use crate::race::owner::Race;
use crate::race::work_store::RaceWorkReads;
use rc2k_core::stage_edit::image::UNIT;
use rc2k_core::stage_edit::inset::{Pass, zoom_for};

#[allow(
    clippy::too_many_arguments,
    reason = "the drawing's owners, its view, scratch and reads, as `DrawCtx::new` takes them"
)]
pub fn draw_inset_view(
    race: &Race,
    scene: &crate::scene::owner::Scene,
    input: &crate::input::owner::Input,
    view: &crate::race::view_scratch::ViewScratch,
    part: &crate::scene::scratch_store::PartScratch,
    reads: crate::scene::workers::DrawReads<'_>,
    pass: &Pass,
) -> Result<bool, Refused> {
    view.take_vars(reads);
    // (The mirror's "no place" is the finish's, which the editor's frames have: it is not asked.)
    if reads.work.in_credits() || !reads.switches.scene_set_up() {
        return Ok(false);
    }
    crate::editor::aim_inset(&mut view.car.borrow_mut(), pass);
    let [x, y, width, height] = pass
        .shares
        .in_pixels([reads.screen.width, reads.screen.height]);
    let poly = &view.polygon;
    {
        let mut window = poly.window.borrow_mut();
        window.view_offset = [x, y];
        window.view_size = [width, height];
        window.view_zoom = zoom_for(width, reads.screen.width);
        window.ortho_divisor = (pass.ortho_distance * f64::from(UNIT)) as f32;
    }
    {
        let mut scalars = poly.scalars.borrow_mut();
        scalars.cleared_rectangle = [x, y, x + width, y + height];
        scalars.view_mirrored = false;
    }
    // The window's depths are what the fog and the sky are worked out from before the scene's own
    // camera step sets the window again from the same inputs.
    crate::scene::set_view_window::set_view_window(
        reads.course(),
        &reads.scene_draw,
        &reads.screen,
        &poly.window,
        &view.vars.borrow(),
        &crate::race::vars_store::SCALE_FACTOR,
    );
    crate::race::frame_flush::draw_view_backdrop(reads, view, part);
    let drawn = crate::race::draw_view_scene::draw_view_scene(
        race,
        scene,
        input,
        view,
        crate::scene::polygon_work_store::FilterSwitches::default(),
        part,
        reads,
        None,
    );
    // The picture was the only thing it was for.
    view.forget_var_changes();
    drawn.map(|_| true)
}
