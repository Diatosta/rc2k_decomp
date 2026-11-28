//! The textures: two pools of records (system textures, into which pictures are put, and video
//! textures, which are drawn with), the memory of their levels, and what the game does with
//! them: allocating, locking, loading, the mirror's copy.
//!
//! A record (`gfx::texture_upload::TextureRecord`) holds its kind (system or video), width,
//! height, its pixel kind's description, its levels, a surface and a texture a level, (system)
//! the alpha from a second picture and whether it is locked, and (video) the system texture it
//! holds, its texture, handle and material. A surface is a number (the level's place in the
//! levels' memory, plus 1), whose lock hands out memory of ours (`levels::lock_surface`): so
//! `gfx::upload_texture_picture` fills it unchanged.

pub(crate) mod allocate;
pub(crate) mod copy_screen_to_texture;
pub(crate) mod copy_to_device_texture;
pub(crate) mod formats;
pub(crate) mod hold;
pub(crate) mod levels;
pub(crate) mod lock_texture;
pub(crate) mod mirror_copy;
mod texture_lock;
mod texture_surface_info;
pub(crate) mod unlock_texture;
pub(crate) mod with_locked_texture;

/// The most textures a pool holds.
pub(crate) const MOST: u32 = 0x140;
/// The most levels a texture has.
const LEVELS: u32 = 9;
/// The texture number that means "none".
pub const NO_TEXTURE: u32 = 0xFFFF_FC43;
/// A `DDERR`, for a surface that is not there.
const NOT_THERE: i32 = 0x8876_0000u32 as i32 | 0x1C2;
