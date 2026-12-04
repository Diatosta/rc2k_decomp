//! `menu::inspection_screen`: the inspection's screen shown: two scene work cells set to 0 and
//! 0x100, the menu scene prepared (`scene::prepare_menu_scene`), the clip's screen edges 0 and
//! 0x320 (as scene work cells and, as floats, the clip screen left / right), the background
//! loaded (`menu::service_area::load_background`; its result not read), copied to the surface and the
//! frame shown.

use crate::errors::Refused;

/// Whether the copy and the showing worked is not looked at.
pub(super) fn inspection_screen(o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    let data = o.data;
    let scene = o.scene;
    let front_end = o.scene.scratch.front_end_polygon();
    front_end.window.borrow_mut().view_offset[0] = 0;
    front_end.window.borrow_mut().view_offset[1] = 0;
    front_end.window.borrow_mut().view_zoom = 0x100;
    crate::scene::prepare_menu_scene::prepare_menu_scene(
        o.race,
        scene,
        o.system,
        o.scene.scratch.front_end(),
    );
    front_end.window.borrow_mut().clip_edges[2] = 0;
    front_end.window.borrow_mut().clip_edges[3] = 0x320;
    front_end.window.borrow_mut().clip_screen[2] = 0.0;
    front_end.window.borrow_mut().clip_screen[3] = 800.0;
    crate::menu::service_area::load_background::load_background_in(o.menus, o.gfx, o.system, data)?;
    crate::gfx::copy_picture_to_surface::copy_picture_to_surface(
        &mut crate::gfx::copy_picture_to_surface::GameSurface(o.gfx, o.system),
    )?;
    crate::shell::frame::show_frame_now(o);
    Ok(())
}
