//! The small car pictures of the results rows that mods' cars gave themselves: each is a glyph
//! appended to the menus' sprite table when it is built (`gfx::build_menu_sprites`), and a row
//! names it by a car number past `rc2k_core::screens::best_scores::OWN_GLYPH_BASE`.

use rc2k_core::screens::best_scores::OWN_GLYPH_BASE;
use std::sync::Mutex;

/// The cars (by number) and the glyph of the sprite table each one's picture is.
static GLYPHS: Mutex<Vec<(u32, u32)>> = Mutex::new(Vec::new());

fn glyphs() -> std::sync::MutexGuard<'static, Vec<(u32, u32)>> {
    GLYPHS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The glyphs of the table now built: the cars with a results picture and its glyph.
pub fn set(found: Vec<(u32, u32)>) {
    *glyphs() = found;
}

/// What a results row names car `number` by: the number of its model, or, for a car with a picture of
/// its own in the sprite table, the glyph past `OWN_GLYPH_BASE`.
pub fn row_car(number: u32) -> u32 {
    match glyphs().iter().find(|(car, _)| *car == number) {
        Some((_, glyph)) => OWN_GLYPH_BASE + glyph,
        None => crate::race::active_cars::model_of(number),
    }
}
