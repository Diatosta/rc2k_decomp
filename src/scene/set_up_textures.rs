//! `scene::set_up_textures`: the texture memory for everything that is needed, and one texture
//! more for the game's own use.
//!
//! `scene::build_texture_catalogue`; the mirror picture = 0; then one system texture of size code 3
//! and pixel kind 4 without mip levels from `gfx::allocate_textures`, whose number goes to the
//! mirror picture. If that one is refused: fatal error 0x80600943.

use crate::errors::Refused;
use crate::race::owner_shared::RaceShared;
use crate::scene::build_texture_catalogue::build_texture_catalogue_logged;

// ---- game data ----

/// The catalogue built, then one system texture of the scene's own (sizes 3, pixel kind 4, no
/// mips; `gfx::allocate_textures`) kept in `SceneDraw.mirror_picture`. The allocation cannot
/// come back refused (a failure raises its own fatal error), so fatal error 0x80600943 ("cant
/// alloc sys video texture") is never reached.
pub fn set_up_textures(
    shared: &RaceShared,
    scene: &crate::scene::owner::Scene,
    gfx: &crate::gfx::owner::Gfx,
    draw_calls: &crate::draw_calls::owner::DrawCalls,
) -> Result<(), Refused> {
    let drawing = &scene.drawing;
    crate::logfile::load_times::mark("build_texture_catalogue");
    build_texture_catalogue_logged(shared, scene, gfx, draw_calls)?;
    drawing.scene.borrow_mut().mirror_picture = 0;
    crate::logfile::load_times::mark("allocate_textures_for");
    let (_, system) = crate::draw_calls::texture_store::allocate::allocate_textures_for(
        0, 1, 3, 4, 0, gfx, draw_calls,
    );
    drawing.scene.borrow_mut().mirror_picture = system;
    Ok(())
}
