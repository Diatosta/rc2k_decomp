//! The car table: the carousel's last index, the table of the 34 car descriptions' handles, the
//! descriptions (`CarDescription`, 0x78 bytes each) and the texts they point at. One static.

use crate::errors::BadInput;
use crate::memory::session::GameThread;
use rc2k_core::race::car_class::Group;
use rc2k_core::screens::car_pages::CarDescription;
use std::cell::{Ref, RefCell, RefMut};

/// The car table.
pub struct CarTables {
    /// The carousel entries' last index (0xE at start; `menu::start_event` sets 0xF for the repair
    /// set).
    pub last_car: u32,
    /// The 34 car descriptions by car number (handles, `car_handle`).
    pub cars: [u32; 34],
    /// The car descriptions (the last is the Clio of the update disc).
    pub descriptions: [CarDescription; 34],
    /// The 24 texts of 0xB0 bytes the descriptions point at.
    pub description_texts: [u8; 4224],
}

/// The car table, behind one `RefCell`: the game's thread alone reads and writes it, each
/// borrow lasting one statement.
pub struct CarTable(GameThread<RefCell<CarTables>>);

impl CarTable {
    pub const fn new() -> Self {
        let mut cars = [0u32; 34];
        let mut descriptions = [CarDescription::from_le_bytes([0; 120]); 34];
        let mut n = 0;
        while n < 34 {
            cars[n] = car_handle(n);
            descriptions[n] = description_of(&DESCRIPTIONS[n]);
            n += 1;
        }
        CarTable(GameThread::new(RefCell::new(CarTables {
            last_car: 0xE,
            cars,
            descriptions,
            description_texts: figure_bytes(),
        })))
    }

    /// The tables, to read.
    pub fn read(&self) -> Ref<'_, CarTables> {
        self.0.get().borrow()
    }

    /// The tables, to write.
    pub fn write(&self) -> RefMut<'_, CarTables> {
        self.0.get().borrow_mut()
    }
}

/// The description whose fields are `words`, in the record's order.
const fn description_of(words: &[u32; 30]) -> CarDescription {
    let mut bytes = [0u8; 120];
    let mut k = 0;
    while k < 30 {
        let word = words[k].to_le_bytes();
        let mut i = 0;
        while i < 4 {
            bytes[4 * k + i] = word[i];
            i += 1;
        }
        k += 1;
    }
    CarDescription::from_le_bytes(bytes)
}

/// The figure blocks as the bytes of `CarTable::description_texts`.
const fn figure_bytes() -> [u8; 4224] {
    let mut bytes = [0u8; 4224];
    let mut block = 0;
    while block < 24 {
        let mut k = 0;
        while k < 44 {
            let word = FIGURES[block][k].to_le_bytes();
            let mut i = 0;
            while i < 4 {
                bytes[block * 176 + 4 * k + i] = word[i];
                i += 1;
            }
            k += 1;
        }
        block += 1;
    }
    bytes
}

/// The 34 descriptions as 30 dwords each, in the order of `CarDescription`'s fields.
#[rustfmt::skip]
const DESCRIPTIONS: [[u32; 30]; 34] = [
    [
        0, 0x22d, 1, 0x7cb, 0x262, 0xa28, 0x1db0, 0x76c, 0x170c, 0x397, 0x3d8, 0x298, 0x267, 0x26d,
        0x26e, 0xf2b, 0xada, 0x274, 0x273, 0x27c, 0x27c, 0xa8d6, 0x4e44, 0x378a, 0x6a76, 0x449c,
        0x44b2, 0x52ac, 0x2a2, 0x757608,
    ],
    [
        1, 0x233, 1, 0x7ce, 0x262, 0xabe, 0x203a, 0x780, 0x1964, 0x3ad, 0x3ad, 0x29f, 0x268, 0x26d,
        0x26e, 0xcf2, 0xbf6, 0x275, 0x274, 0x283, 0x284, 0xb00e, 0x4e18, 0x3b62, 0x7071, 0x436a,
        0x4313, 0x52ac, 0x2a9, 0x758318,
    ],
    [
        2, 0x22f, 0, 0x7cb, 0x263, 0xbb8, 0x1388, 0xdd4, 0xdac, 0x38c, 0x3ef, 0x2a0, 0x268, 0x26c,
        0x26e, 0x1010, 0x1010, 0x275, 0x275, 0x27e, 0x27e, 0xb14b, 0x4b9e, 0x4015, 0x685e, 0x40f0,
        0x40f0, 0x69ec, 0x304, 0x758268,
    ],
    [
        3, 0x225, 1, 0x7ce, 0x262, 0xa5a, 0x1d4c, 0x730, 0x14b4, 0x381, 0x3ff, 0x29c, 0x268, 0x26d,
        0x26e, 0xd08, 0x8b7, 0x274, 0x278, 0x287, 0x288, 0xb969, 0x4b9e, 0x3818, 0x69bc, 0x3e96,
        0x3df2, 0x58b3, 0x2c5, 0x7581b8,
    ],
    [
        4, 0x232, 0, 0x7ca, 0x263, 0xbb8, 0x157c, 0xd84, 0xfa0, 0x3ee, 0x334, 0x2a1, 0x268, 0x26c,
        0x26e, 0, 0, 0x274, 0x274, 0x27c, 0x27c, 0xb969, 0x4b9e, 0x3b62, 0x6ba8, 0x4238, 0x4238,
        0x69ec, 0x319, 0x758108,
    ],
    [
        5, 0x229, 2, 0x63c, 0x262, 0x7d0, 0x1d4c, 0, 0, 0, 0, 0x578, 0x269, 0x26d, 0x26e, 0xc9a,
        0xb52, 0x28e, 0x28f, 0x578, 0, 0x9da4, 0x497b, 0, 0x661b, 0x4126, 0x3d0c, 0x4ca5, 0x2e1,
        0x758058,
    ],
    [
        6, 0x23d, 0, 0x7b4, 0x263, 0x7d0, 0x222e, 0x578, 0x186a, 0x35d, 0x381, 0x29b, 0x269, 0x26c,
        0x270, 0xebd, 0xc64, 0x274, 0x277, 0x280, 0x281, 0x9fc7, 0x4a1f, 0x3864, 0x66f5, 0x42dc,
        0x3f71, 0x4bc8, 0x2b0, 0x757c38,
    ],
    [
        7, 0x226, 0, 0x7cd, 0x263, 0xb2b, 0x1770, 0xef6, 0xdac, 0x3a2, 0x3c2, 0x299, 0x268, 0x26c,
        0x26e, 0, 0, 0x275, 0x274, 0x27c, 0x282, 0xb8fc, 0x4833, 0x3c73, 0x6b3b, 0x40ae, 0x4015,
        0x69ec, 0x2cc, 0x757ef8,
    ],
    [
        8, 0x234, 1, 0x7cb, 0x264, 0xa64, 0x203a, 0x708, 0x1964, 0x3d8, 0x397, 0x578, 0x268, 0x26d,
        0x26e, 0xe50, 0xbf6, 0x275, 0x274, 0x289, 0x289, 0xa226, 0x4984, 0x3778, 0x627a, 0x413c,
        0x4010, 0x5990, 0x320, 0x757e48,
    ],
    [
        9, 0x227, 1, 0x7ce, 0x262, 0xaf0, 0x2134, 0x6d6, 0x1ac2, 0x3c2, 0x3ee, 0x29d, 0x268, 0x26d,
        0x26e, 0xfcf, 0xbe0, 0x275, 0x277, 0x285, 0x286, 0xb003, 0x4ee8, 0x3af5, 0x6c4c, 0x4647,
        0x4647, 0x52ac, 0x2d3, 0x757d98,
    ],
    [
        10, 0x22c, 0, 0x7cd, 0x263, 0xbb8, 0x1964, 0xcf8, 0x1194, 0x3a2, 0x3a2, 0x29a, 0x268, 0x26c,
        0x26e, 0xf2b, 0xbf6, 0x276, 0x276, 0x27d, 0x294, 0xb821, 0x486a, 0x3b99, 0x6ace, 0x3df2,
        0x3e5f, 0x6c14, 0x2f6, 0x757ce8,
    ],
    [
        11, 0x222, 2, 0x63c, 0x262, 0x7d0, 0x222e, 0x578, 0x186a, 0x35d, 0x381, 0x29b, 0x269, 0x26d,
        0x270, 0xebd, 0xc64, 0x274, 0x277, 0x280, 0x281, 0x9fc7, 0x4a1f, 0x3864, 0x66f5, 0x42dc,
        0x3f71, 0x4bc8, 0x2b0, 0x757c38,
    ],
    [
        12, 0x224, 2, 0x63e, 0x262, 0x898, 0x2008, 0x578, 0x1b58, 0x376, 0x376, 0x29d, 0x26a, 0x26d,
        0x26e, 0xc9a, 0xada, 0x274, 0x277, 0x290, 0x291, 0xb301, 0x48a0, 0x3af5, 0x75e9, 0x41ca,
        0x3e96, 0x56fa, 0x2be, 0x757b88,
    ],
    [
        13, 0x228, 3, 0x4fb, 0x262, 0, 0, 0, 0, 0, 0, 0x578, 0x26a, 0x26d, 0x578, 0, 0, 0x578, 0,
        0x578, 0, 0x9e7f, 0, 0x3ca0, 0, 0, 0, 0, 0x2da, 0x757ad8,
    ],
    [
        14, 0x22a, 0, 0x7cd, 0x263, 0xbb8, 0x1482, 0xf66, 0xdac, 0x3a2, 0x3a2, 0x578, 0x268, 0x26c,
        0x26e, 0xf2b, 0xcd1, 0x275, 0x274, 0x295, 0x295, 0xab19, 0x4b9e, 0x3cec, 0x6970, 0, 0,
        0x69ec, 0x2e8, 0x757a28,
    ],
    [
        15, 0x223, 1, 0x7ce, 0x262, 0xa28, 0x2134, 0x6c4, 0x1770, 0x3ad, 0x3ad, 0x29d, 0x268, 0x26d,
        0x26e, 0xf2b, 0xb47, 0x275, 0x277, 0x27c, 0x28c, 0xac98, 0x490e, 0x3adf, 0x6c16, 0x41ca,
        0x42bb, 0x52ac, 0x2b7, 0x757978,
    ],
    [
        16, 0x231, 1, 0x7ce, 0x264, 0xa5a, 0x186a, 0x73a, 0x1964, 0x389, 0x3f7, 0x29b, 0x268, 0x26d,
        0x26e, 0xfa3, 0xbf6, 0x276, 0x27a, 0x27e, 0x27e, 0xc0b7, 0x49f3, 0x3ab3, 0x6b51, 0x442f,
        0x42e7, 0x5465, 0x312, 0x7578c8,
    ],
    [
        17, 0x22e, 1, 0x7c0, 0x262, 0xa5a, 0x1e78, 0x656, 0x1964, 0x397, 0x3d3, 0x578, 0x268, 0x26d,
        0x578, 0x1010, 0xbf6, 0x275, 0x27b, 0x28a, 0x28b, 0xa54a, 0x4b51, 0x3a7c, 0x6848, 0x3d17,
        0x3b8e, 0x531a, 0x2fd, 0x757818,
    ],
    [
        18, 0x230, 2, 0x5d2, 0x265, 0x606, 0x1b58, 0x4e5, 0x157c, 0x355, 0x355, 0x29d, 0x269, 0x26d,
        0x26e, 0, 0, 0x276, 0x27a, 0x27c, 0x28d, 0xa4b1, 0x48d7, 0, 0x68ab, 0x4015, 0x3f3a, 0x4933,
        0x30b, 0x757768,
    ],
    [
        19, 0x22b, 2, 0x63d, 0x578, 0x6d6, 0, 0x514, 0, 0, 0, 0x578, 0x26b, 0x26d, 0x26f, 0, 0,
        0x274, 0x279, 0x292, 0x293, 0xaa75, 0x488a, 0x3a1a, 0x683d, 0, 0, 0x4c37, 0x2ef, 0x7576b8,
    ],
    [
        20, 0x235, 1, 0x7ce, 0x262, 0xa28, 0x2134, 0, 0, 0, 0, 0x29d, 0x268, 0x26d, 0x26e, 0xf2b,
        0xb47, 0x275, 0x277, 0x27c, 0x28c, 0, 0, 0, 0, 0, 0, 0x52ac, 0x327, 0x758528,
    ],
    [
        21, 0x236, 3, 0x574, 0x262, 0x5dc, 0, 0, 0, 0x36b, 0x2f7, 0x578, 0x268, 0x26d, 0x26e, 0xe19,
        0xb5d, 0x275, 0x277, 0x27c, 0x28c, 0xaa75, 0x488a, 0x37aa, 0x683d, 0x438b, 0x4222, 0x4408,
        0x32e, 0x758478,
    ],
    [
        22, 0x237, 0, 0x7cd, 0x263, 0xb2b, 0x1770, 0xef6, 0xdac, 0x3a2, 0x3c2, 0x299, 0x268, 0x26c,
        0x26e, 0, 0, 0x275, 0x274, 0x27c, 0x282, 0xb8fc, 0x4833, 0x3c73, 0x6b3b, 0x40ae, 0x4015,
        0x69ec, 0x335, 0x7583c8,
    ],
    [
        23, 0x23a, 0, 0x7cd, 0x263, 0xb2b, 0x1770, 0xef6, 0xdac, 0x3a2, 0x3c2, 0x299, 0x268, 0x26c,
        0x26e, 0, 0, 0x275, 0x274, 0x27c, 0x282, 0xb8fc, 0x4833, 0x3c73, 0x6b3b, 0x40ae, 0x4015,
        0x69ec, 0, 0x7583c8,
    ],
    [
        24, 0x23b, 0, 0x7b4, 0x263, 0xbd6, 0x1644, 0xeaf, 0xfa0, 0x3a6, 0x3ad, 0x29a, 0x268, 0x26c,
        0x26e, 0, 0, 0x276, 0x276, 0x27e, 0x27f, 0xaf28, 0x4b9e, 0x3a51, 0x6a2a, 0x42d1, 0x4279,
        0x6ba5, 0, 0x757fa8,
    ],
    [
        25, 0x23c, 1, 0x7b4, 0x263, 0xbd6, 0x1644, 0xeaf, 0xfa0, 0x3a6, 0x3ad, 0x29a, 0x268, 0x26c,
        0x26e, 0, 0, 0x276, 0x276, 0x27e, 0x27f, 0xaf28, 0x4b9e, 0x3a51, 0x6a2a, 0x42d1, 0x4279,
        0x6ba5, 0, 0x757fa8,
    ],
    [
        26, 0x23e, 3, 0x7b4, 0x263, 0xbd6, 0x1644, 0xeaf, 0xfa0, 0x3a6, 0x3ad, 0x29a, 0x268, 0x26c,
        0x26e, 0, 0, 0x276, 0x276, 0x27e, 0x27f, 0xaf28, 0x4b9e, 0x3a51, 0x6a2a, 0x42d1, 0x4279,
        0x6ba5, 0, 0x757fa8,
    ],
    [
        27, 0x23f, 0, 0x7b4, 0x263, 0xbd6, 0x1644, 0xeaf, 0xfa0, 0x3a6, 0x3ad, 0x29a, 0x268, 0x26c,
        0x26e, 0, 0, 0x276, 0x276, 0x27e, 0x27f, 0xaf28, 0x4b9e, 0x3a51, 0x6a2a, 0x42d1, 0x4279,
        0x6ba5, 0, 0x757fa8,
    ],
    [
        28, 0x240, 0, 0x7b4, 0x263, 0xbd6, 0x1644, 0xeaf, 0xfa0, 0x3a6, 0x3ad, 0x29a, 0x268, 0x26c,
        0x26e, 0, 0, 0x276, 0x276, 0x27e, 0x27f, 0xaf28, 0x4b9e, 0x3a51, 0x6a2a, 0x42d1, 0x4279,
        0x6ba5, 0, 0x757fa8,
    ],
    [
        29, 0x241, 2, 0x7b4, 0x263, 0xbd6, 0x1644, 0xeaf, 0xfa0, 0x3a6, 0x3ad, 0x29a, 0x268, 0x26c,
        0x26e, 0, 0, 0x276, 0x276, 0x27e, 0x27f, 0xaf28, 0x4b9e, 0x3a51, 0x6a2a, 0x42d1, 0x4279,
        0x6ba5, 0, 0x757fa8,
    ],
    [
        29, 0, 2, 0x7b4, 0x263, 0xbd6, 0x1644, 0xeaf, 0xfa0, 0x3a6, 0x3ad, 0x29a, 0x268, 0x26c,
        0x26e, 0, 0, 0x276, 0x276, 0x27e, 0x27f, 0xaf28, 0x4b9e, 0x3a51, 0x6a2a, 0x42d1, 0x4279,
        0x6ba5, 0, 0x757fa8,
    ],
    [
        31, 0x243, 1, 0x7b4, 0x263, 0xbd6, 0x1644, 0xeaf, 0xfa0, 0x3a6, 0x3ad, 0x29a, 0x268, 0x26c,
        0x26e, 0, 0, 0x276, 0x276, 0x27e, 0x27f, 0xaf28, 0x4b9e, 0x3a51, 0x6a2a, 0x42d1, 0x4279,
        0x6ba5, 0, 0x757fa8,
    ],
    [
        32, 0x244, 2, 0x7b4, 0x263, 0xbd6, 0x1644, 0xeaf, 0xfa0, 0x3a6, 0x3ad, 0x29a, 0x268, 0x26c,
        0x26e, 0, 0, 0x276, 0x276, 0x27e, 0x27f, 0xaf28, 0x4b9e, 0x3a51, 0x6a2a, 0x42d1, 0x4279,
        0x6ba5, 0, 0x757fa8,
    ],
    [
        33, 0x1038, 1, 0xb82, 0x1039, 0xb22, 0x1ce8, 0x938, 0x16a8, 0, 0, 0x103b, 0x268, 0x103c,
        0x578, 0xe19, 0xe19, 0x274, 0x274, 0x27c, 0x27c, 0xa10f, 0x4ac2, 0x3c3c, 0, 0, 0, 0x6757,
        0x103e, 0x757558,
    ],
];

/// The 24 cars' figure blocks (0xB0 bytes each, 44 dwords), laid end to end in
/// `CarTable::description_texts`.
#[rustfmt::skip]
const FIGURES: [[u32; 44]; 24] = [
    [
        15, 0x2d0, 0x10e, 0x10e, 0, 0, 0x15e, 0x15e, 0x21c, 0x21c, 0x294, 0x294, 0x261, 0x261, 30,
        0x348, 10, 210, 30, 0x10e, 0x1dd, 0x1dd, 0x15c, 0x15c, 0x190, 0x190, 95, 95, 80, 80, 80, 70,
        100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
    [
        15, 0x2d0, 0x10e, 0x10e, 0, 0, 0x15e, 0x15e, 0x21c, 0x21c, 0x294, 0x294, 0x261, 0x261, 30,
        0x348, 10, 210, 30, 0x10e, 0x1dd, 0x1dd, 0x15c, 0x15c, 0x190, 0x190, 95, 95, 80, 80, 80, 70,
        100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
    [
        40, 0x384, 0x12c, 0x12c, 0, 0, 0x1a4, 0x1a4, 0x297, 0x297, 0x26e, 0x26e, 0x2aa, 0x2aa, 30,
        0x30c, 15, 180, 30, 0x10e, 0x20e, 0x20e, 0x1dd, 0x1dd, 0x190, 0x190, 95, 95, 80, 80, 80, 70,
        100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
    [
        30, 0x366, 0x122, 0x122, 0, 0, 0x1c7, 0x1c7, 0x2ae, 0x2ae, 0x267, 0x267, 0x28b, 0x28b, 25,
        0x2f8, 15, 195, 30, 0x10e, 0x229, 0x229, 0x1d4, 0x1d4, 0x195, 0x195, 95, 95, 80, 80, 80, 70,
        100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
    [
        15, 0x2e4, 0x109, 0x109, 225, 225, 0x172, 0x172, 0x232, 0x232, 0x285, 0x285, 0x26b, 0x26b,
        35, 0x348, 20, 240, 30, 0x10e, 0x1cd, 0x1cd, 0x1bd, 0x1bd, 0x19f, 0x19f, 95, 95, 80, 80, 80,
        70, 100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
    [
        40, 0x30c, 0x127, 0x127, 0, 0, 0x1ae, 0x1ae, 0x26a, 0x26a, 0x2d0, 0x2d0, 0x295, 0x295, 40,
        0x384, 20, 0x11d, 30, 0x10e, 0x22e, 0x22e, 0x1f4, 0x1f4, 0x1cc, 0x1cc, 95, 95, 80, 80, 80,
        70, 100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
    [
        30, 0x2fd, 0x122, 0x122, 0, 0, 0x190, 0x190, 0x26e, 0x26e, 0x2b2, 0x2b2, 0x279, 0x279, 45,
        0x384, 25, 0x12c, 30, 0x10e, 0x225, 0x225, 0x1e6, 0x1e6, 0x1a9, 0x1a9, 95, 95, 80, 80, 80,
        70, 100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
    [
        20, 0x438, 240, 240, 225, 225, 0x159, 0x159, 225, 225, 0x41a, 0x41a, 0x20d, 0x20d, 50,
        0x384, 10, 0x177, 30, 0x10e, 0x252, 0x252, 0x1a9, 0x1a9, 0x186, 0x186, 95, 95, 80, 80, 80,
        70, 100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
    [
        45, 0x3fc, 0x140, 0x140, 0, 0, 0x1ef, 0x1ef, 0x2d0, 0x2d0, 0x294, 0x294, 0x2b5, 0x2b5, 20,
        0x30c, 10, 180, 30, 0x10e, 0x208, 0x208, 0x1ea, 0x1ea, 0x1a4, 0x1a4, 95, 95, 80, 80, 80, 70,
        100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
    [
        40, 0x384, 0x127, 0x127, 0, 0, 0x1cc, 0x1cc, 0x2d0, 0x2d0, 0x276, 0x276, 0x295, 0x295, 20,
        0x2d0, 20, 225, 30, 0x10e, 0x25d, 0x25d, 0x1ea, 0x1ea, 0x1a4, 0x1a4, 95, 95, 80, 80, 80, 70,
        100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
    [
        40, 0x3fc, 0x136, 0x136, 0, 0, 0x1d1, 0x1d1, 0x28c, 0x28c, 0x294, 0x294, 0x2b5, 0x2b5, 40,
        0x348, 15, 240, 30, 0x10e, 0x221, 0x221, 0x1f8, 0x1f8, 0x1b3, 0x1b3, 95, 95, 80, 80, 80, 70,
        100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
    [
        40, 0x4ec, 0x12c, 0x12c, 255, 255, 0x168, 0x168, 0x276, 0x276, 0x474, 0x474, 0x2d0, 0x2d0,
        70, 0x3c0, 15, 0x186, 30, 0x10e, 0x24e, 0x24e, 0x1f4, 0x1f4, 0x1cc, 0x1cc, 95, 95, 80, 80,
        80, 70, 100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
    [
        20, 0x30c, 0x11d, 0x11d, 0, 0, 0x1a4, 0x1a4, 0x2b5, 0x2b5, 0x2ee, 0x2ee, 0x258, 0x258, 30,
        0x384, 10, 240, 30, 0x10e, 0x20d, 0x20d, 0x1f4, 0x1f4, 0x18b, 0x18b, 95, 95, 80, 80, 80, 70,
        100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
    [
        25, 0x2d5, 0x10e, 0x10e, 0, 0, 0x17c, 0x17c, 0x236, 0x236, 0x2a3, 0x2a3, 0x26f, 0x26f, 30,
        0x2d0, 15, 255, 30, 0x10e, 0x205, 0x205, 0x1d8, 0x1d8, 0x195, 0x195, 95, 95, 80, 80, 80, 70,
        100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
    [
        35, 0x3c0, 255, 255, 240, 240, 0x12c, 0x12c, 0x226, 0x226, 0x41a, 0x41a, 0x24c, 0x24c, 30,
        0x3fc, 25, 0x159, 30, 0x10e, 0x24e, 0x24e, 0x1b0, 0x1b0, 0x1b8, 0x1b8, 95, 95, 80, 80, 80,
        70, 100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
    [
        20, 0x384, 240, 240, 225, 225, 0x145, 0x145, 0x1ef, 0x1ef, 0x41a, 0x41a, 0x1f8, 0x1f8, 40,
        0x384, 15, 0x12c, 30, 0x10e, 0x23b, 0x23b, 0x1a3, 0x1a3, 0x19a, 0x19a, 95, 95, 80, 80, 80,
        70, 100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
    [
        30, 0x3c0, 0x131, 0x131, 0, 0, 0x1e0, 0x1e0, 0x2a3, 0x2a3, 0x2d0, 0x2d0, 0x2a0, 0x2a0, 30,
        0x30c, 10, 210, 30, 0x10e, 0x21c, 0x21c, 0x1f8, 0x1f8, 0x1b3, 0x1b3, 95, 95, 80, 80, 80, 70,
        100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
    [
        20, 0x393, 240, 240, 225, 225, 0x154, 0x154, 0x232, 0x232, 0x429, 0x429, 0x202, 0x202, 30,
        0x2d0, 20, 0x14a, 30, 0x10e, 0x244, 0x244, 0x195, 0x195, 0x1a4, 0x1a4, 95, 95, 80, 80, 80,
        70, 100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
    [
        25, 0x2df, 0x10e, 0x10e, 0, 0, 0x186, 0x186, 0x23d, 0x23d, 0x2b2, 0x2b2, 0x284, 0x284, 30,
        0x30c, 25, 0x10e, 30, 0x10e, 0x220, 0x220, 0x1e1, 0x1e1, 0x1bd, 0x1bd, 95, 95, 80, 80, 80,
        70, 100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
    [
        30, 0x3fc, 0x10e, 0x10e, 0x10e, 0x10e, 0x168, 0x168, 0x249, 0x249, 0x438, 0x438, 0x222,
        0x222, 60, 0x438, 30, 0x168, 30, 0x10e, 0x27b, 0x27b, 0x1e6, 0x1e6, 0x195, 0x195, 95, 95,
        80, 80, 80, 70, 100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
    [
        20, 0x2d0, 0x113, 0x113, 0, 0, 0x17c, 0x17c, 0x249, 0x249, 0x2b2, 0x2b2, 0x26c, 0x26c, 30,
        0x2d0, 20, 240, 30, 0x10e, 0x22a, 0x22a, 0x1fe, 0x1fe, 0x1a4, 0x1a4, 95, 95, 80, 80, 80, 70,
        100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
    [
        35, 0x3c0, 255, 255, 240, 240, 0x12c, 0x12c, 0x227, 0x227, 0x41a, 0x41a, 0x24c, 0x24c, 30,
        0x3fc, 25, 0x159, 30, 0x10e, 0x24e, 0x24e, 0x1ae, 0x1ae, 0x1b8, 0x1b8, 95, 95, 80, 80, 80,
        70, 100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
    [
        40, 0x3fc, 0x136, 0x136, 0, 0, 0x1d1, 0x1d1, 0x276, 0x276, 0x294, 0x294, 0x2b5, 0x2b5, 40,
        0x348, 15, 240, 30, 0x10e, 0x252, 0x252, 0x20a, 0x20a, 0x1c2, 0x1c2, 95, 95, 80, 80, 80, 70,
        100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
    [
        35, 0x307, 0x127, 0x127, 0, 0, 0x190, 0x190, 0x26e, 0x26e, 0x2b2, 0x2b2, 0x284, 0x284, 45,
        0x384, 20, 0x11d, 30, 0x10e, 0x21c, 0x21c, 0x1dd, 0x1dd, 0x1a4, 0x1a4, 95, 95, 80, 80, 80,
        70, 100, 75, 101, 50, 80, 70, 70, 70, 95, 75, 65, 90,
    ],
];

/// A car description by handle, as the car table, the car lists and the carousel keep them:
/// `CAR_TAG | n` for description `n`; 0 (none) and -1 (a list's end) stay as they are.
pub const CAR_TAG: u32 = 0xCA00_0000;

/// How many descriptions the car table holds: the game's cars'.
const DESCRIPTION_COUNT: u32 = 34;

/// How many descriptions there are now: the game's and the cars the mods in the menus add.
fn descriptions_now() -> u32 {
    DESCRIPTION_COUNT + crate::mods::menu_new_car_count() as u32
}

/// Description `n`'s handle (one past the descriptions fails to compile).
pub const fn listed_car_handle(n: usize) -> u32 {
    assert!(n < DESCRIPTION_COUNT as usize);
    car_handle(n)
}

/// The handle of description `n`.
pub const fn car_handle(n: usize) -> u32 {
    CAR_TAG | n as u32
}

/// The description a handle names. Refused: 0, -1 and what is no handle.
pub fn car_of(handle: u32) -> Result<usize, BadInput> {
    let n = handle ^ CAR_TAG;
    if n < descriptions_now() {
        Ok(n as usize)
    } else {
        Err(BadInput("a car description's handle that names none"))
    }
}

/// The description a handle names (`car_of`). A car a mod adds has its model's description with
/// its own number, name and, when its file has them, lines and its sheet's figures and words.
pub fn description(table: &CarTable, handle: u32) -> Result<CarDescription, BadInput> {
    let n = car_of(handle)?;
    let held = table.read();
    let Some(added) = n.checked_sub(DESCRIPTION_COUNT as usize) else {
        return Ok(held.descriptions[n]);
    };
    let car = crate::mods::menu_new_car(added)
        .ok_or(BadInput("a new car's description that is not there"))?;
    let mut description = held.descriptions[car.car.model];
    description.car = n as u32;
    description.class = car.car.class(description.class);
    use rc2k_core::strings::own::ModCarText;
    let id = |text| crate::mods::car_text_id(n as u32, text);
    description.name = id(ModCarText::Name);
    // Its own lines when the car has them; else the model's.
    if !car.car.description.is_empty() {
        description.description = id(ModCarText::DescriptionLine(0));
    }
    car.car
        .sheet
        .lay_over(&mut description, id(ModCarText::SheetWord(0)));
    Ok(description)
}

/// The class of the game's car `number` (0 the A8), which a car made from it has too; none past the
/// game's cars.
pub fn class_of(number: usize) -> Option<u32> {
    DESCRIPTIONS.get(number).map(|words| words[2])
}

/// What car `number` of those in force races in: its class, or the category its file gives it; none
/// for a number that is no car's.
pub fn group_of_car(number: u32) -> Option<Group> {
    let class = class_of(crate::race::active_cars::model_of(number) as usize)?;
    Some(match crate::race::active_cars::active().added_car(number) {
        Some(added) => added.car.group(class),
        None => Group::Class(class),
    })
}

/// The class of the game car `number` of those in force counts as wherever only those are known;
/// none for a number that is no car's.
pub fn game_class_of_car(number: u32) -> Option<u32> {
    let class = class_of(crate::race::active_cars::model_of(number) as usize)?;
    let added = crate::race::active_cars::active().added_car(number);
    Some(added.map_or(class, |added| added.car.class(class)))
}

/// `description` set to `value`; only the game's own cars' descriptions are written.
pub fn set_description(
    table: &CarTable,
    handle: u32,
    value: CarDescription,
) -> Result<(), BadInput> {
    let n = car_of(handle)?;
    if n >= DESCRIPTION_COUNT as usize {
        return Err(BadInput("a description of a car a mod adds is not written"));
    }
    table.write().descriptions[n] = value;
    Ok(())
}

/// The table's entry for car `number` (refused past the cars there are).
pub fn car_entry(table: &CarTable, number: u32) -> Result<u32, BadInput> {
    if number < DESCRIPTION_COUNT {
        return Ok(table.read().cars[number as usize]);
    }
    if number < descriptions_now() {
        return Ok(car_handle(number as usize));
    }
    Err(BadInput("a car number past the car table"))
}

/// Where the figures of the description `entry` names are: a name in
/// `CarTable::description_texts` (read by `menu::driver_stats`).
pub fn description_table(
    table: &CarTable,
    entry: u32,
) -> Result<DescriptionTable, crate::errors::BadInput> {
    const TEXTS: usize = 0x757558;
    let table = description(table, entry)?.figures;
    if table == 0 {
        return Err(crate::errors::BadInput("a car without its table"));
    }
    if !(TEXTS..TEXTS + 4224).contains(&(table as usize)) {
        return Err(crate::errors::BadInput(
            "a description's table off the texts",
        ));
    }
    Ok(DescriptionTable(table as usize - TEXTS))
}

/// A car's figures: their start in `CarTable::description_texts`.
#[derive(Clone, Copy, Debug)]
pub struct DescriptionTable(usize);

impl DescriptionTable {
    /// The dword `offset` bytes into the figures; refused past the texts' end.
    pub fn dword(self, table: &CarTable, offset: usize) -> Result<u32, crate::errors::BadInput> {
        let at = self.0 + offset;
        if at + 4 > 4224 {
            return Err(crate::errors::BadInput("a car's figures past the texts"));
        }
        let tables = table.read();
        Ok(u32::from_le_bytes(std::array::from_fn(|k| {
            tables.description_texts[at + k]
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The car that stands for a missing Clio races in its class.
    #[test]
    fn the_clios_stand_in_is_of_its_class() {
        use rc2k_core::race::car_def::{CLIO, CLIO_STAND_IN};
        assert_eq!(class_of(CLIO), class_of(CLIO_STAND_IN));
        assert!(class_of(CLIO).is_some());
    }

    #[test]
    fn the_car_table_finds_its_descriptions() {
        for car in 0..34 {
            let found = description_table(
                &crate::test_support::own::data().cars.table,
                car_entry(&crate::test_support::own::data().cars.table, car).unwrap(),
            )
            .unwrap();
            assert!(
                found
                    .dword(&crate::test_support::own::data().cars.table, 0)
                    .is_ok(),
                "{car}"
            );
        }
        let menu_cars = &crate::test_support::own::data().cars;
        assert_eq!(car_of(menu_cars.table.read().cars[33]), Ok(33));
        assert!(car_of(0x756568).is_err() && car_of(u32::MAX).is_err());
    }

    /// The Blender add-on's forms show a base car's class and its pages' figures from a list of its own.
    #[test]
    fn the_blender_add_ons_list_of_the_cars_pages_is_the_games() {
        let mut list = "# The class (0 A8 to 3 A5) and the pages' figures of the game's 34 cars, in their order, for the car's forms\n\
                        # (rc2k_drive.py). A test of the game (cars_store) writes this file when RC2K_WRITE_CARS is set, and else compares it.\n"
            .to_owned();
        for words in &DESCRIPTIONS {
            let car = description_of(words);
            list += &format!("\n[[car]]\nclass = {}\n", car.class);
            for (key, figure) in rc2k_core::race::car_sheet::Sheet::figures_of(car) {
                list += &format!("{key} = {figure}\n");
            }
        }
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tools/blender/rc2k_car_pages.toml"
        );
        if std::env::var_os("RC2K_WRITE_CARS").is_some() {
            std::fs::write(path, &list).unwrap();
        }
        // A checkout on Windows may have the lines ended its way.
        let kept = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
        assert!(
            kept == list,
            "{path} differs: run this test with RC2K_WRITE_CARS=1"
        );
    }

    /// The table's whole record as bytes.
    fn dump(table: &CarTable) -> Vec<u8> {
        let table = table.read();
        let mut out = table.last_car.to_le_bytes().to_vec();
        for cell in &table.cars {
            out.extend(cell.to_le_bytes());
        }
        for d in &table.descriptions {
            let words = [
                d.car,
                d.name,
                d.class,
                d.capacity,
                d.engine_type,
                d.power,
                d.power_rpm,
                d.torque,
                d.torque_rpm,
                d.bore,
                d.stroke,
                d.compression,
                d.transmission,
                d.drive,
                d.steering,
                d.front_brake_size,
                d.rear_brake_size,
                d.front_brakes,
                d.rear_brakes,
                d.front_suspension,
                d.rear_suspension,
                d.length,
                d.width,
                d.height,
                d.wheelbase,
                d.front_track,
                d.rear_track,
                d.weight,
                d.description,
                d.figures,
            ];
            for word in words {
                out.extend(word.to_le_bytes());
            }
        }
        out.extend(table.description_texts);
        out
    }

    /// The record's whole bytes, as a checksum: a wrong dword in a table shows here.
    #[test]
    fn the_car_table_keeps_the_bytes_of_the_image() {
        let bytes = dump(&CarTable::new());
        let hash = rc2k_core::checksum::fnv1a(&bytes);
        assert_eq!(bytes.len(), 8444);
        assert_eq!(hash, 0x444a2a87df9faea0);
    }
}
