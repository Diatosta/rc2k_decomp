//! `draw_calls::texture_store::unlock_texture`: a system texture unlocked: with a surface (`surfaces[0]`) that is locked
//! (`locked` 1), `locked` 0 (the pixels are the level's own: nothing to unlock). Takes the
//! texture.
//!
//! Refuses a texture past the pool's 0x140, before anything.

use crate::draw_calls::texture_store::texture_lock::*;
use crate::errors::{BadInput, Refused};
use crate::gfx::texture_upload::RecordCell;

/// Unlocks texture `texture` if it is locked.
pub fn unlock_texture(gfx: &crate::gfx::owner::Gfx, texture: u32) -> Result<(), Refused> {
    use rc2k_core::draw_calls::textures::{Unlock, unlock};
    // Logic: `rc2k_core::draw_calls::textures::unlock`.
    let r = record(gfx, texture);
    let surface = r.map_or(0, RecordCell::first_surface);
    match unlock(texture, surface, || r.map_or(0, RecordCell::locked)).map_err(BadInput::from)? {
        Unlock::Nothing => {}
        Unlock::Unlock => {
            // Only a texture in the pool gets here.
            r.expect("unlock chose Unlock for a texture in the pool")
                .set_locked(0);
        }
    }
    Ok(())
}
