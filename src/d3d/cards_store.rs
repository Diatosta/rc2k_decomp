//! The Direct3D device's state (`d3d::device`): plain cells only the game's thread reaches
//! (`D3d::cards`). The 3D switches of `var\ral.cfg` (`forcedx5`, `agpmode`, `force3dtrans`,
//! `force3dalpha`, `force3dshadow`, `force3dfogging`) are read and skipped (`settings::read_settings`).

use std::cell::Cell;

/// The Direct3D device's render states and its scene.
pub struct Cards3d {
    /// The 3D scene is begun.
    pub in_scene: Cell<bool>,
    /// Render state 0x1A's value.
    pub fog_state: Cell<u32>,
    /// The texture figure (`gfx::screen_mode_choices`).
    pub mips: Cell<u32>,
}

impl Cards3d {
    pub const fn new() -> Self {
        Cards3d {
            in_scene: Cell::new(false),
            fog_state: Cell::new(0),
            mips: Cell::new(0),
        }
    }
}
