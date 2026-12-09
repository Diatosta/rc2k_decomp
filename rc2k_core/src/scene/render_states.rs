//! The device's render states the scene and the HUD set as groups. The numbers are Direct3D's
//! `D3DRENDERSTATETYPE`; each group is set in the order given, one state at a time.

/// A render state and the value it is set to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setting {
    pub state: u32,
    pub value: u32,
}

const fn set(state: u32, value: u32) -> Setting {
    Setting { state, value }
}

pub const TEXTURE_ADDRESS: u32 = 3;
pub const Z_ENABLE: u32 = 7;
pub const Z_WRITE_ENABLE: u32 = 0xE;
pub const ALPHA_TEST_ENABLE: u32 = 0xF;
pub const TEXTURE_MAG: u32 = 0x11;
pub const TEXTURE_MIN: u32 = 0x12;
pub const SRC_BLEND: u32 = 0x13;
pub const DEST_BLEND: u32 = 0x14;
pub const TEXTURE_MAP_BLEND: u32 = 0x15;
pub const CULL_MODE: u32 = 0x16;
pub const Z_FUNC: u32 = 0x17;
pub const ALPHA_REFERENCE: u32 = 0x18;
pub const ALPHA_FUNC: u32 = 0x19;
pub const ALPHA_BLEND_ENABLE: u32 = 0x1B;
pub const FOG_ENABLE: u32 = 0x1C;
pub const FOG_COLOUR: u32 = 0x22;
pub const ANISOTROPY: u32 = 0x31;
/// The four states a face whose picture has a place of its own sets for its draw (our own: the
/// device has no such states): the place's least u, least v and the first u and v past it, as the
/// bits of floats in the vertices' coordinates (`faces::Window`). All 0 is no place: the whole
/// texture repeats, as it does for everything the game itself draws.
pub const TEXTURE_WINDOW: [u32; 4] = [0x3C, 0x3D, 0x3E, 0x3F];

/// What is drawn glowing (the sky's sun, the views' backdrop): depth test and depth writing
/// on, the comparison "always" (8).
pub const GLOW: [Setting; 3] = [set(Z_ENABLE, 1), set(Z_WRITE_ENABLE, 1), set(Z_FUNC, 8)];

/// The 2D overlay's states.
pub const OVERLAY: [Setting; 5] = [
    set(TEXTURE_MAP_BLEND, 4),
    set(ALPHA_BLEND_ENABLE, 1),
    set(SRC_BLEND, 5),
    set(DEST_BLEND, 6),
    set(FOG_ENABLE, 0),
];

/// How a picture laid in the scene meets the depth buffer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PictureDepth {
    /// Over what is drawn so far whatever its depth, and the depth buffer written with the picture's
    /// (a picture laid behind what is drawn next).
    Writes,
    /// Only where nothing nearer is drawn, and no depth written.
    Tested,
    /// Over everything whatever its depth, no depth written.
    Over,
}

/// What a picture laid in the scene (the stage editor's reference pictures) is drawn with: the
/// texel times the colour, alpha too, blended by its alpha, no fog, no alpha test, both faces, the
/// edges clamped and the picture smoothed; its way with the depth buffer as given.
pub fn scene_picture(depth: PictureDepth) -> [Setting; 13] {
    [
        set(TEXTURE_ADDRESS, 3),
        set(Z_ENABLE, (depth == PictureDepth::Tested) as u32),
        set(Z_WRITE_ENABLE, (depth == PictureDepth::Writes) as u32),
        set(ALPHA_TEST_ENABLE, 0),
        set(TEXTURE_MAG, 2),
        set(TEXTURE_MIN, 6),
        set(SRC_BLEND, 5),
        set(DEST_BLEND, 6),
        set(TEXTURE_MAP_BLEND, 4),
        set(CULL_MODE, 1),
        set(Z_FUNC, 4),
        set(ALPHA_BLEND_ENABLE, 1),
        set(FOG_ENABLE, 0),
    ]
}

/// The textures' filters by the setting: made larger 2; made smaller 2 with the setting 0,
/// else 6; then 0x31 1.
pub fn filters(setting: u32) -> [Setting; 3] {
    let smaller = if setting == 0 { 2 } else { 6 };
    [
        set(TEXTURE_MAG, 2),
        set(TEXTURE_MIN, smaller),
        set(ANISOTROPY, 1),
    ]
}

/// The fog colour's state: the colour with its top byte set.
pub fn fog_colour(colour: u32) -> Setting {
    set(FOG_COLOUR, colour | 0xFF00_0000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups() {
        assert_eq!(filters(0)[1].value, 2);
        assert_eq!(filters(7)[1].value, 6);
        assert_eq!(
            fog_colour(0x12_3456),
            Setting {
                state: 0x22,
                value: 0xFF12_3456
            }
        );
        assert_eq!(GLOW[2], set(0x17, 8));
        assert_eq!(OVERLAY[4], set(0x1C, 0));
        // A picture in the scene tests the depth only when asked, and writes it only when laid
        // behind what is drawn next.
        let value = |depth, state| {
            scene_picture(depth)
                .iter()
                .find(|s| s.state == state)
                .map(|s| s.value)
        };
        assert_eq!(value(PictureDepth::Tested, Z_ENABLE), Some(1));
        assert_eq!(value(PictureDepth::Writes, Z_ENABLE), Some(0));
        assert_eq!(value(PictureDepth::Over, Z_ENABLE), Some(0));
        assert_eq!(value(PictureDepth::Writes, Z_WRITE_ENABLE), Some(1));
        assert_eq!(value(PictureDepth::Tested, Z_WRITE_ENABLE), Some(0));
        assert_eq!(value(PictureDepth::Over, Z_WRITE_ENABLE), Some(0));
    }
}
