//! A car's marks: the textures of its number, digits, plates and decals that its faces' kinds
//! pick (`scene::list_object_face`), set for each car as it is drawn
//! (`race::car_number_textures`) and carried in the drawing's context.
//!
//! A car's own marks apply while it is drawn, none between cars, and the menus' outside a race.
//! Entries 0x40 .. 0xFF are always 0. In a race, what is drawn before its first car's marks
//! are set sees none: a face of the kinds that read the menus' 999 in entries 6, 7 and 9 is kept
//! if its byte is 0 (a face's byte cannot be 999).

/// The marks a car's faces can pick.
pub const MARKS: usize = 0x40;

pub struct CarMarks([u32; MARKS]);

impl CarMarks {
    pub const fn new() -> Self {
        Self([0; MARKS])
    }

    /// The menus' (`rc2k_core::scene::shown::kind_bytes`, `scene::clear_kind_bytes`): 0 but
    /// the seventh, eighth and tenth, 999.
    const fn of_menus() -> Self {
        let mut marks = [0; MARKS];
        marks[6] = 999;
        marks[7] = 999;
        marks[9] = 999;
        Self(marks)
    }

    /// Mark `n` (below `MARKS`) set to `value`.
    pub fn set(&mut self, n: usize, value: u32) {
        self.0[n] = value;
    }

    /// What a face of kind `kind` compares its byte with: its mark, 0 past them.
    pub fn kind_byte(&self, kind: u32) -> u32 {
        self.0.get(kind as usize).copied().unwrap_or(0)
    }
}

/// Between cars in a race.
pub static NONE: CarMarks = CarMarks::new();

/// Outside a race.
pub static MENUS: CarMarks = CarMarks::of_menus();
