//! The models' light records: `light_records`, 34 records of 0x134 bytes, one per model (car) kind:
//! its axle figures, the groups' numbers and the lights' data (`race::copy_lights_data` lays the
//! last in from `ldata`). A plain record (`session::DrawArc`, `Frame::light_records`) written on
//! the game's thread at a stage's load and read there and by the drawing parts, which share the
//! record as it stood when their scope opened (`LightRecordsRef`).

use crate::memory::session::{ArcRead, DrawArc};

/// One model's record.
#[repr(C)]
#[derive(Clone)]
pub struct LightRecord {
    /// Eleven dwords (the camera's and the car's figures, read by `physics::update_camera`,
    /// `race::car_draw` and `drive::share_car_state`).
    pub head: [u32; 11],
    /// The five axle values (`race::car_parts`) followed by the six listener figures
    /// (`drive::set_listener`).
    pub axles: [u32; 11],
    /// The group numbers of the model's parts (`scene::load_object`,
    /// `scene::list_object_face`, `effects::init_mark_step`, `race::car_draw`).
    pub groups: [u32; 19],
    /// 0x90 bytes of the lights' data (`race::copy_lights_data`, `race::frame_draw`).
    pub lights: [u32; 36],
}

const _: () = assert!(core::mem::size_of::<LightRecord>() == 0x134);

/// The records at the start: the head, the axle values and the part groups of each model (the
/// lights' data, which the stage loads, starts at zero).
const FIRST_RECORDS: [([u32; 11], [u32; 11], [u32; 19]); 34] = [
    (
        [
            0xFFFFA200, 0x11400, 0xFFFFCD00, 0, 0, 0x11600, 0xFFFF8200, 0x200, 0x5B00, 0x3F35C28F,
            0,
        ],
        [
            0x4CA, 0x58C, 0x26B, 0x12C, 0x1F4, 0x206, 0x4F9, 0xE4, 0x290, 0x373, 0x329,
        ],
        [
            9, 7, 8, 0x1F, 6, 1, 0x10, 0x11, 0x1D, 0x1E, 0xA, 0xF, 0xE, 0xD, 0xB, 0xC, 0x8000FFE6,
            0xE3F8C01C, 0x404,
        ],
    ),
    (
        [
            0xFFFFA600, 0x12500, 0xFFFFE800, 0, 0, 0x12900, 0xFFFFB200, 0x200, 0x5B00, 0x3F35C28F,
            0,
        ],
        [
            0x4F0, 0x566, 0x28F, 0x12C, 0x1F4, 0x218, 0x4EA, 0xCF, 0x28F, 0x380, 0x363,
        ],
        [
            0x10, 0xE, 0xF, 0xD, 9, 3, 0x1A, 0x17, 0x1E, 0x1D, 0xB, 6, 5, 0xC, 4, 0xA, 0xE481FF7F,
            0xFFFFFFFF, 0x800,
        ],
    ),
    (
        [
            0xFFFFA700, 0x11200, 0xFFFFBF00, 0, 0, 0x11000, 0xFFFF7A00, 0x200, 0x2400, 0x3F35C28F,
            0,
        ],
        [
            0x48D, 0x4F6, 0x26F, 0x12C, 0x1F4, 0x1D9, 0x4EA, 0x50, 0x2A8, 0x34C, 0x2CD,
        ],
        [
            0x17, 0x15, 0x16, 0x14, 0xB, 0x19, 6, 7, 0x1E, 0x1D, 0x12, 5, 4, 1, 0x11, 0x13,
            0x62FE0DFF, 0xFE05B334, 0x40404,
        ],
    ),
    (
        [
            0xFFFFA900, 0x10A00, 0xFFFFE800, 0, 0, 0x10300, 0xFFFF9A00, 0x200, 0x2900, 0x3F35C28F,
            0,
        ],
        [
            0x4C6, 0x4E2, 0x26F, 0x12C, 0x1F4, 0x1D5, 0x49F, 0xAC, 0x262, 0x329, 0x2D2,
        ],
        [
            0xF, 0xD, 0xE, 0xC, 0xA, 0x18, 0x15, 0x16, 0x1D, 0x1E, 0xB, 5, 4, 3, 6, 8, 0xE160FF7F,
            0x6F860AB6, 0x80E,
        ],
    ),
    (
        [
            0xFFFFA300, 0x11800, 0xFFFFEE00, 0, 0, 0x10E00, 0xFFFF8100, 0x200, 0x6A00, 0x3F35C28F,
            0,
        ],
        [
            0x4C4, 0x514, 0x26F, 0x12C, 0x1F4, 0x20E, 0x4E6, 0xA5, 0x2CC, 0x373, 0x2EC,
        ],
        [
            0xF, 0xD, 0xE, 0xC, 0x10, 0x18, 0x11, 0x12, 0x1D, 0x1E, 5, 2, 3, 7, 4, 8, 0x6707F1FF,
            0xF9380A6E, 0x1000022,
        ],
    ),
    (
        [
            0xFFFFA600, 0x12600, 0xFFFFDC00, 0, 0, 0x12500, 0xFFFF9700, 0x200, 0x3300, 0x3F35C28F,
            0,
        ],
        [
            0x4C6, 0x50F, 0x28E, 0x12C, 0x1F4, 0x1F9, 0x530, 0xC4, 0x2B2, 0x38A, 0x308,
        ],
        [
            0xE, 0xC, 0xD, 0xB, 2, 0x1A, 0x16, 0x17, 0x1D, 0x1E, 1, 7, 6, 5, 4, 0xF, 0xE4C0FEFF,
            0x772807C2, 2,
        ],
    ),
    (
        [
            0xFFFFAA00, 0x11F00, 0xFFFFCF00, 0, 0, 0x12200, 0xFFFF9100, 0x200, 0x3000, 0x3F35C28F,
            0,
        ],
        [
            0x4C6, 0x50F, 0x28E, 0x12C, 0x1F4, 0x1F9, 0x530, 0xC4, 0x2B2, 0x38A, 0x308,
        ],
        [
            0xD, 0xB, 0xC, 0xA, 0x16, 0x18, 0x15, 0x14, 0x1D, 0x1E, 6, 4, 1, 3, 7, 5, 0xFFFFFFFF,
            0xFFFFFFFF, 0xFFFFFFFF,
        ],
    ),
    (
        [
            0xFFFF9F00, 0x11A00, 0xFFFFB800, 0, 0, 0x12800, 0xFFFF7900, 0x200, 0x7600, 0x3F35C28F,
            0,
        ],
        [
            0x4D3, 0x51A, 0x26F, 0x12C, 0x1F4, 0x1F7, 0x53F, 0x94, 0x2A7, 0x389, 0x2E3,
        ],
        [
            0xE, 0xC, 0xD, 0xB, 0xF, 0x18, 0x16, 0x17, 0x1D, 0x1E, 7, 5, 4, 1, 6, 9, 0x67C0FBF7,
            0xF92501BC, 0x84,
        ],
    ),
    (
        [
            0xFFFF9B00, 0x11900, 0xFFFFC700, 0, 0, 0x11400, 0xFFFF7A00, 0x200, 0x1F00, 0x3F35C28F,
            0,
        ],
        [
            0x48D, 0x55C, 0x292, 0x12C, 0x1F4, 0x1FA, 0x4FA, 0x94, 0x2B9, 0x387, 0x29D,
        ],
        [
            0x11, 0xF, 0x10, 0xE, 0xC, 0x1A, 2, 1, 0x1D, 0x1E, 0xD, 0x16, 0x15, 0x12, 0x14, 0x13,
            0xE47FFD07, 0x67E02E10, 0x2000,
        ],
    ),
    (
        [
            0xFFFFA000, 0x10300, 0xFFFFCB00, 0, 0, 0x10D00, 0xFFFF7600, 0x200, 0x4900, 0x3F35C28F,
            0,
        ],
        [
            0x4AF, 0x538, 0x283, 0x12C, 0x1F4, 0x205, 0x4CA, 0xA5, 0x2D3, 0x36C, 0x2DA,
        ],
        [
            0xD, 0xC, 0xE, 0xB, 4, 0x18, 0x10, 0xF, 0x1D, 0x1E, 6, 8, 9, 5, 0xA, 0x12, 0xE105FF7F,
            0x7F7803CA, 0x44,
        ],
    ),
    (
        [
            0x6100, 0x12700, 0xFFFFD700, 0, 0, 0x12200, 0xFFFF8400, 0x200, 0x8100, 0x3F35C28F, 0,
        ],
        [
            0x4B2, 0x51A, 0x26F, 0x12C, 0x1F4, 0x20B, 0x542, 0xBB, 0x2EF, 0x395, 0x2ED,
        ],
        [
            0xF, 0xD, 0xE, 0xC, 4, 0x17, 0x15, 0x16, 0x1D, 0x1E, 5, 0xA, 9, 3, 8, 0xB, 0xF0E0FFFB,
            0x639F0FA6, 0x20,
        ],
    ),
    (
        [
            0xFFFFAA00, 0x11F00, 0xFFFFCF00, 0, 0, 0x12200, 0xFFFF9100, 0x200, 0x3000, 0x3F35C28F,
            0,
        ],
        [
            0x4C6, 0x50F, 0x28E, 0x12C, 0x1F4, 0x1F9, 0x530, 0xC4, 0x2B2, 0x38A, 0x308,
        ],
        [
            0xD, 0xB, 0xC, 0xA, 0x16, 0x18, 0x15, 0x14, 0x1D, 0x1E, 6, 4, 1, 3, 7, 5, 0xE1F03EFF,
            0x6E8A4352, 0x2C4,
        ],
    ),
    (
        [
            0x5700, 0x12600, 0xFFFFDF00, 0, 0, 0x12300, 0xFFFF9800, 0x200, 0x7A00, 0x3F35C28F, 0,
        ],
        [
            0x55F, 0x552, 0x262, 0x12C, 0x1F4, 0x243, 0x530, 0xD4, 0x2DE, 0x38B, 0x342,
        ],
        [
            0x11, 0xF, 0x10, 0xE, 7, 0x18, 9, 0xA, 0x1D, 0x1E, 5, 0xD, 0xD, 2, 3, 0x12, 0xE187E7BF,
            0x7F482970, 0x20,
        ],
    ),
    (
        [
            0xFFFFAF00, 0x10D00, 0xA00, 0, 0, 0x11C00, 0xFFFFD400, 0x200, 0x2E00, 0x3F35C28F, 0,
        ],
        [
            0x4C6, 0x480, 0x230, 0x12C, 0x1F4, 0x1F7, 0x4E0, 0x1A1, 0x25A, 0x35F, 0x331,
        ],
        [
            0x10, 0xE, 0xF, 0xD, 9, 0x1A, 0xC, 0xB, 0x1D, 0x1E, 3, 6, 5, 2, 4, 0x16, 0x4741FAFF,
            0x7C8601EA, 0x8A,
        ],
    ),
    (
        [
            0xFFFFA600, 0x11B00, 0xFFFFE600, 0, 0, 0x12400, 0xFFFFAA00, 0x200, 0x5800, 0x3F35C28F,
            0,
        ],
        [
            0x4C6, 0x4D0, 0x28E, 0x12C, 0x1F4, 0x1EC, 0x4F3, 0xBF, 0x2BC, 0x386, 0x318,
        ],
        [
            0xD, 0xB, 0xC, 0xA, 9, 0x1C, 0xF, 0x10, 0x1D, 0x1E, 0xE, 7, 8, 2, 4, 0x17, 0xFFFFFFFF,
            0xFFFFFFFF, 0xFFFFFFFF,
        ],
    ),
    (
        [
            0xFFFFAA00, 0x11A00, 0xFFFFD300, 0, 0, 0x11D00, 0xFFFF8D00, 0x200, 0x3900, 0x3F35C28F,
            0,
        ],
        [
            0x4ED, 0x52F, 0x24F, 0x12C, 0x1F4, 0x204, 0x50B, 0xAC, 0x297, 0x37D, 0x2F6,
        ],
        [
            0xF, 0xD, 0xE, 0xC, 0xB, 4, 0x11, 0x12, 0x1D, 0x1E, 0x10, 3, 3, 5, 6, 0xA, 0xF007FFF9,
            0x6F31031E, 0x10080,
        ],
    ),
    (
        [
            0xFFFFA600, 0x12300, 0xFFFFE500, 0, 0, 0x12700, 0xFFFF9900, 0x200, 0x7300, 0x3F35C28F,
            0,
        ],
        [
            0x4E8, 0x4EE, 0x25B, 0x12C, 0x1F4, 0x1FC, 0x53F, 0x100, 0x290, 0x386, 0x345,
        ],
        [
            0x10, 0xE, 0xF, 0xD, 4, 0x18, 0x17, 0x16, 0x1D, 0x1E, 8, 6, 7, 2, 5, 0xC, 0xE1C1F3FF,
            0x7F0A0FC2, 0x100,
        ],
    ),
    (
        [
            0xFFFFA700, 0x11200, 0xFFFFBF00, 0, 0, 0x11500, 0xFFFF9A00, 0x200, 0x1600, 0x3F35C28F,
            0,
        ],
        [
            0x48D, 0x4F6, 0x26F, 0x12C, 0x1F4, 0x1D9, 0x4DE, 0x50, 0x2A8, 0x34C, 0x2CD,
        ],
        [
            0x17, 0x19, 0x16, 0x18, 6, 5, 8, 7, 0x1D, 0x1E, 0x15, 3, 4, 0xD, 0xC, 9, 0x6BE03FFB,
            0x783E483C, 0x200400,
        ],
    ),
    (
        [
            0xFFFFA700, 0x13600, 0xFFFFE600, 0, 0, 0x13500, 0xFFFF9B00, 0x200, 0x5F00, 0x3F35C28F,
            0,
        ],
        [
            0x49A, 0x509, 0x24E, 0x12C, 0x1F4, 0x215, 0x57B, 0x104, 0x2C5, 0x3C6, 0x2BB,
        ],
        [
            0x16, 0x14, 0x10, 0x15, 0x17, 1, 0x13, 0x12, 0x1D, 0x1E, 0x19, 7, 6, 8, 3, 0x18,
            0xE3FD03FB, 0x7E00E6F4, 0x2000000,
        ],
    ),
    (
        [
            0xFFFFA500, 0x12B00, 0xFFFFDA00, 0, 0, 0x12B00, 0xFFFF9800, 0x200, 0x6A00, 0x3F35C28F,
            0,
        ],
        [
            0x4C6, 0x4BE, 0x246, 0x12C, 0x1F4, 0x216, 0x53B, 0x8E, 0x2ED, 0x393, 0x2E5,
        ],
        [
            0x14, 0x16, 0x13, 0x15, 9, 3, 0x18, 0x17, 0x1D, 0x1E, 6, 0x12, 0x12, 5, 1, 4,
            0xF1FC03FF, 0x6604CDC8, 0x40,
        ],
    ),
    (
        [
            0xFFFFAA00, 0x11A00, 0xFFFFD300, 0, 0, 0x11D00, 0xFFFF8D00, 0x200, 0x4500, 0x3F35C28F,
            0,
        ],
        [
            0x4ED, 0x527, 0x2A1, 0x12C, 0x1F4, 0x204, 0x50B, 0xAC, 0x297, 0x37D, 0x2F6,
        ],
        [
            0x1C, 0x1A, 0x1B, 0x19, 9, 1, 0xD, 0xE, 0x1D, 0x1E, 0x18, 0xC, 0xA, 2, 5, 6,
            0xFF00377F, 0x61F31D92, 0x1000018,
        ],
    ),
    (
        [
            0xFFFFAA00, 0x11A00, 0xFFFFD300, 0, 0, 0x11D00, 0xFFFF8D00, 0x200, 0x2D00, 0x3F35C28F,
            0,
        ],
        [
            0x4F3, 0x4A7, 0x279, 0x12C, 0x1F4, 0x1CE, 0x4AF, 0xC4, 0x29F, 0x35B, 0x31E,
        ],
        [
            0xB, 9, 0xA, 8, 0xE, 2, 0x13, 0x14, 0x1E, 0x10, 5, 0x11, 1, 3, 4, 0x1D, 0xE01B7F7F,
            0x564390E6, 0x2020,
        ],
    ),
    (
        [
            0x6100, 0x11A00, 0xFFFFB800, 0, 0, 0x12800, 0xFFFF7900, 0x200, 0x7600, 0x3F35C28F, 0,
        ],
        [
            0x4D3, 0x51A, 0x26F, 0x12C, 0x1F4, 0x1F7, 0x53F, 0x94, 0x2A7, 0x389, 0x2E3,
        ],
        [
            0xE, 0xC, 0xD, 0xB, 0xF, 0x18, 0x16, 0x17, 0x1D, 0x1E, 7, 5, 4, 1, 6, 9, 0x67C0FBF7,
            0xF92501BC, 0x84,
        ],
    ),
    (
        [
            0xFFFFA600, 0x11B00, 0xFFFFC600, 0, 0, 0x12400, 0xFFFF7A00, 0x200, 0x7800, 0x3EDC28F6,
            0x3F400000,
        ],
        [
            0x486, 0x4B0, 0x29E, 0x12C, 0x1F4, 0x1F0, 0x51D, 0x70, 0x2A7, 0x37D, 0x2CD,
        ],
        [
            0xC, 0xA, 0xB, 9, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF,
            0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF,
            0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF,
        ],
    ),
    (
        [
            0xFFFFA600, 0x11B00, 0xFFFFC600, 0, 0, 0x12400, 0xFFFF7A00, 0x200, 0x7800, 0x3F35C28F,
            0x3EF0A3D7,
        ],
        [
            0x4CF, 0x51D, 0x274, 0x12C, 0x1F4, 0x1F0, 0x51D, 0x70, 0x2A7, 0x37D, 0x2CD,
        ],
        [
            0xC, 0xD, 0xB, 0xE, 4, 0xFFFFFFFF, 0x17, 0x18, 0x1D, 0x1E, 0xFFFFFFFF, 0xFFFFFFFF,
            0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0x6E658642, 0x40,
        ],
    ),
    (
        [
            0xFFFFA600, 0x11B00, 0xFFFFC600, 0, 0, 0x12400, 0xFFFF7A00, 0x200, 0x7800, 0x3F35C28F,
            0x3EF0A3D7,
        ],
        [
            0x4A1, 0x507, 0x274, 0x12C, 0x1F4, 0x1F0, 0x51D, 0x70, 0x2A7, 0x37D, 0x2CD,
        ],
        [
            8, 6, 7, 5, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF,
            0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF,
            0xFFFFFFFF, 0xFFFFFFFF,
        ],
    ),
    (
        [
            0xFFFFA600, 0x11B00, 0xFFFFC600, 0, 0, 0x12400, 0xFFFF7A00, 0x200, 0x7800, 0x3F9D70A4,
            0x3F266666,
        ],
        [
            0x2F7, 0x2E0, 0x222, 0x12C, 0x1F4, 0x1F0, 0x51D, 0x70, 0x2A7, 0x37D, 0x2CD,
        ],
        [
            4, 2, 3, 1, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF,
            0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF,
            0xFFFFFFFF, 0xFFFFFFFF,
        ],
    ),
    (
        [
            0xFFFFA600, 0x11B00, 0xFFFFC600, 0, 0, 0x12400, 0xFFFF7A00, 0x200, 0x7800, 0x3F947AE1,
            0xBE2E147B,
        ],
        [
            0x2D7, 0x2BF, 0x274, 0x12C, 0x1F4, 0x1F0, 0x51D, 0x70, 0x2A7, 0x37D, 0x2CD,
        ],
        [
            4, 2, 3, 1, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF,
            0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF,
            0xFFFFFFFF, 0xFFFFFFFF,
        ],
    ),
    (
        [
            0xFFFFA600, 0x11B00, 0xFFFFC600, 0, 0, 0x12400, 0xFFFF7A00, 0x200, 0x7800, 0x3F947AE1,
            0x3EC7AE14,
        ],
        [
            0x219, 0x262, 0x174, 0x12C, 0x1F4, 0x1F0, 0x51D, 0x70, 0x2A7, 0x37D, 0x2CD,
        ],
        [
            6, 4, 5, 3, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF,
            0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF,
            0xFFFFFFFF, 0xFFFFFFFF,
        ],
    ),
    (
        [
            0xFFFFA600, 0x11B00, 0xFFFFC600, 0, 0, 0x12400, 0xFFFF7A00, 0x200, 0x7800, 0x3F19999A,
            0xBE6B851F,
        ],
        [
            0x1B7, 0x16F, 0x174, 0x12C, 0x1F4, 0x1F0, 0x51D, 0x70, 0x2A7, 0x37D, 0x2CD,
        ],
        [
            6, 4, 5, 3, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF,
            0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF,
            0xFFFFFFFF, 0xFFFFFFFF,
        ],
    ),
    (
        [
            0xFFFFA600, 0x11B00, 0xFFFFC600, 0, 0, 0x12400, 0xFFFF7A00, 0x200, 0x7800, 0x3F0A3D71,
            0x3FC28F5C,
        ],
        [
            0x646, 0x5CE, 0x2EC, 0x12C, 0x1F4, 0x1F0, 0x51D, 0x70, 0x2A7, 0x37D, 0x2CD,
        ],
        [
            5, 7, 4, 6, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF,
            0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF,
            0xFFFFFFFF, 0xFFFFFFFF,
        ],
    ),
    (
        [
            0xFFFFA600, 0x11B00, 0xFFFFC600, 0, 0, 0x12400, 0xFFFF7A00, 0x200, 0x7800, 0x3F0A3D71,
            0x3FC28F5C,
        ],
        [
            0x646, 0x5CE, 0x2EC, 0x12C, 0x1F4, 0x1F0, 0x51D, 0x70, 0x2A7, 0x37D, 0x2CD,
        ],
        [
            5, 7, 4, 6, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF,
            0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF,
            0xFFFFFFFF, 0xFFFFFFFF,
        ],
    ),
    (
        [
            0xFFFFA600, 0x11B00, 0xFFFFC600, 0, 0, 0x12400, 0xFFFF7A00, 0x200, 0x7800, 0x3FECCCCD,
            0x3F19999A,
        ],
        [
            0x4DE, 0x592, 0x277, 0x12C, 0x1F4, 0x1F0, 0x51D, 0x70, 0x2A7, 0x37D, 0x2CD,
        ],
        [
            4, 2, 3, 1, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF,
            0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF, 0xFFFFFFFF,
            0xFFFFFFFF, 0xFFFFFFFF,
        ],
    ),
    (
        [
            0xFFFFA200, 0x11400, 0xFFFFCD00, 0, 0, 0x11600, 0xFFFF8200, 0x200, 0x5B00, 0x3F35C28F,
            0,
        ],
        [
            0x4B1, 0x56E, 0x26B, 0x12C, 0x1F4, 0x21C, 0x534, 0xB4, 0x292, 0x3B1, 0x2F5,
        ],
        [
            9, 7, 8, 0x1F, 6, 1, 0x10, 0x11, 0x1D, 0x1E, 0xA, 0xF, 0xE, 0xD, 0xB, 0xC, 0x8000FFE6,
            0xE3F8C01C, 0x404,
        ],
    ),
];

/// The models' records: the game's 34, then (from `FIRST_OWN_RECORD`, after the place a kind that is
/// none of the known ones is read from) the records of the cars with a model of their own.
#[derive(Clone)]
pub struct LightRecords {
    pub records: [LightRecord; 34],
    pub own: [LightRecord; rc2k_core::race::car_model::MOST_OWN_MODELS],
}

impl LightRecords {
    /// The 34 models' records as the game starts.
    pub const fn new() -> Self {
        let mut records = [const {
            LightRecord {
                head: [0; 11],
                axles: [0; 11],
                groups: [0; 19],
                lights: [0; 36],
            }
        }; 34];
        let mut k = 0;
        while k < 34 {
            let (head, axles, groups) = &FIRST_RECORDS[k];
            records[k] = LightRecord {
                head: *head,
                axles: *axles,
                groups: *groups,
                lights: [0; 36],
            };
            k += 1;
        }
        LightRecords {
            records,
            own: [const {
                LightRecord {
                    head: [0; 11],
                    axles: [0; 11],
                    groups: [0; 19],
                    lights: [0; 36],
                }
            }; rc2k_core::race::car_model::MOST_OWN_MODELS],
        }
    }

    /// The record of model `place`: one of the game's 34, or a car's own (`FIRST_OWN_RECORD` on).
    pub fn record(&self, place: u32) -> Option<&LightRecord> {
        match place.checked_sub(rc2k_core::race::car_def::FIRST_OWN_RECORD) {
            None => self.records.get(place as usize),
            Some(own) => self.own.get(own as usize),
        }
    }

    /// The record of each car with a model of its own made from its base car's (the figures the model
    /// does not name, and the lights' places) and the model's figures. The record is not touched
    /// when its place is not one of the own records'.
    pub fn lay_own(&mut self, base: usize, own: &rc2k_core::race::car_model::OwnModel) {
        let Some(at) = own
            .record
            .checked_sub(rc2k_core::race::car_def::FIRST_OWN_RECORD)
        else {
            return;
        };
        let Some(base) = self.records.get(base).cloned() else {
            return;
        };
        let Some(record) = self.own.get_mut(at as usize) else {
            return;
        };
        *record = base;
        record.axles[..5].copy_from_slice(&own.axles);
        record.groups = rc2k_core::race::car_model::group_words();
        for (words, eye) in [(0, own.driver_eye), (4, own.interior_eye)] {
            if let Some(eye) = eye {
                record.head[words..words + 3].copy_from_slice(&eye);
            }
        }
    }
}

/// The records as one reader finds them: the game's thread's own (read through the store when
/// used), or a drawing part's share of them.
#[derive(Clone, Copy)]
pub enum LightRecordsRef<'a> {
    Store(&'a DrawArc<LightRecords>),
    Copy(&'a LightRecords),
}

impl LightRecordsRef<'_> {
    /// `f` on the records as they stand (a short read: nothing in `f` may write the store).
    pub fn read<R>(self, f: impl FnOnce(&LightRecords) -> R) -> R {
        match self {
            Self::Store(store) => f(&store.borrow()),
            Self::Copy(records) => f(records),
        }
    }

    /// `LightRecords::record` of the model `place`, as it stands.
    pub fn of_model<R>(self, place: u32, f: impl FnOnce(&LightRecord) -> R) -> Option<R> {
        self.read(|records| records.record(place).map(f))
    }

    /// `LightRecords::group_at` on the records as they stand.
    pub fn group_at(
        self,
        gear: &crate::physics::gear_store::GearFigures,
        index: u32,
        offset: u32,
    ) -> Result<u32, crate::errors::BadInput> {
        self.read(|records| records.group_at(gear, index, offset))
    }
}

impl<'a> From<&'a ArcRead<LightRecords>> for LightRecordsRef<'a> {
    fn from(share: &'a ArcRead<LightRecords>) -> Self {
        Self::Copy(share)
    }
}

impl LightRecords {
    /// The group number at byte `offset` (of the groups, a multiple of 4) of the record of model
    /// `index`. The index is not bounded: the place after the 34 records (the one a kind none of
    /// the known ones gets) reads on into the gear figures, where the record's groups fall on the
    /// test drive's speed samples; anything further is refused.
    pub fn group_at(
        &self,
        gear: &crate::physics::gear_store::GearFigures,
        index: u32,
        offset: u32,
    ) -> Result<u32, crate::errors::BadInput> {
        const PAST: &str = "a model's record past the light records";
        let group = (offset / 4) as usize;
        if let Some(record) = index
            .checked_sub(rc2k_core::race::car_def::FIRST_OWN_RECORD)
            .and_then(|own| self.own.get(own as usize))
        {
            return record
                .groups
                .get(group)
                .copied()
                .ok_or(crate::errors::BadInput(PAST));
        }
        match index.checked_sub(self.records.len() as u32) {
            None => self.records[index as usize]
                .groups
                .get(group)
                .copied()
                .ok_or(crate::errors::BadInput(PAST)),
            Some(0) => {
                // The offset counts from the start of the record's groups; the dword that
                // followed the records is skipped, and the figures' samples start 0x38 bytes
                // before the groups.
                let sample = (0x58 + offset - 4)
                    .checked_sub(0x38)
                    .ok_or(crate::errors::BadInput(PAST))?;
                gear.test_speeds
                    .get((sample / 4) as usize)
                    .map(|speed| speed.to_bits())
                    .ok_or(crate::errors::BadInput(PAST))
            }
            Some(_) => Err(crate::errors::BadInput(PAST)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parts that can come off a car are outside it, so each is among the groups drawn from
    /// afar; the Seat Cordoba's rear bumper was once its roll cage, which is not.
    #[test]
    fn the_parts_that_come_off_are_outside_the_car() {
        const CARS_WITH_PARTS: usize = 23;
        const FAR_GROUPS: usize = 16;
        let records = LightRecords::new();
        for (car, record) in records.records[..CARS_WITH_PARTS].iter().enumerate() {
            for part in [5, 10, 11, 12, 13, 14, 15] {
                let group = record.groups[part];
                assert_ne!(
                    record.groups[FAR_GROUPS] >> group & 1,
                    0,
                    "car {car}, part {part}"
                );
            }
        }
        assert_eq!(records.records[2].groups[14], 0x11);
    }

    #[test]
    fn a_record_past_the_last_reads_on_into_the_gear_figures_and_no_further() {
        // The longest read: a group number of the kind past the 34 (`scene::load_object`).
        let gear = &*crate::test_support::own::race().physics.gear();
        let records = LightRecords::new();
        assert!(records.group_at(gear, 34, 0x3C).is_ok());
        assert_eq!(
            records.group_at(gear, 34, 0).ok(),
            Some(gear.test_speeds[7].to_bits())
        );
        assert!(records.group_at(gear, 35, 0).is_ok());
        assert!(records.group_at(gear, 41, 0).is_err());
        assert!(records.group_at(gear, 1, 0x1000).is_err());
    }
}
