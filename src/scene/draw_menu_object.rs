//! `scene::draw_menu_object`: draws the current object the way the menus show theirs.
//!
//! Sets the shine to 0x200, makes the matrix from the angles, place and size the caller set
//! (`scene::make_object_matrix`), sets `LightState.view_kind` = 5 and the light kind = 4, draws
//! (`scene::draw_scene_object`), then sets the shine to 0x100. Used for the carousel's entry
//! and the menus' objects.

use crate::errors::Refused;
use crate::scene::matrix::make_object_matrix;
use rc2k_core::scene::lamps::LightKind;

// ---- game data ----

/// The two calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Matrix,
    Draw,
}

/// `step` stands for the two calls.
pub fn draw_menu_object(
    step: &mut dyn FnMut(Step) -> Result<(), Refused>,
    light: &crate::scene::object_light::ObjectLight,
    mine: &crate::race::view_course::ViewCourse,
) -> Result<(), Refused> {
    {
        mine.borrow_mut().shine = 0x200;
        step(Step::Matrix)?;
        light.borrow_mut().view_kind = 5u32;
        light.borrow_mut().light_kind = LightKind::Lamps;
        step(Step::Draw)?;
        mine.borrow_mut().shine = 0x100;
        Ok(())
    }
}

/// The object's description is read only in the scene's modes 1 and 2; the menus draw in
/// mode 0 (each caller writes it).
pub fn draw_menu_object_with_steps(
    ctx: &crate::race::view_scratch::DrawCtx<'_>,
) -> Result<(), Refused> {
    let race = ctx.race;
    draw_menu_object(
        &mut |step| match step {
            Step::Matrix => {
                let view_turn = race.frame.view_kept.borrow().view_turn_matrix;
                make_object_matrix(
                    ctx.reads.engine_tables,
                    &mut ctx.view.matrices.borrow_mut(),
                    &view_turn,
                    &ctx.view.light,
                    &ctx.view.object,
                );
                Ok(())
            }
            Step::Draw => crate::scene::draw_scene_object::draw_scene_object_with_steps(ctx, None),
        },
        &ctx.view.light,
        &ctx.view.course,
    )
}
