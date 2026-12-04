//! The savegame preview's variables: the `usesavegamekeys` setting, the slot shown and
//! whether there is a saved game to show. A struct of plain cells (only the game thread reaches
//! it), one static.

use std::cell::Cell;

/// The slot the preview shows when the game starts: past the ten pages of ten but not the
/// "nothing shown" of `shown_slot`.
const FIRST_SHOWN_SLOT: u32 = 0x65;

/// The savegame preview.
pub struct SavegamePreview {
    /// The `usesavegamekeys` setting of `var\ral.cfg` (a number: the settings table writes it);
    /// 0 lets `menu::load_savegame` call `keep_player_settings`.
    pub use_savegame_keys: Cell<u32>,
    /// The slot whose saved game is shown (none: no slot is shown).
    pub shown_slot: Cell<Option<u32>>,
    /// Whether there is nothing to show (`screens::draw_savegame_preview`).
    pub nothing_to_show: Cell<bool>,
}

/// The first values (`tests::savegame_preview_starts_as_the_games`).
impl SavegamePreview {
    pub const fn new() -> Self {
        SavegamePreview {
            use_savegame_keys: Cell::new(0),
            shown_slot: Cell::new(Some(FIRST_SHOWN_SLOT)),
            nothing_to_show: Cell::new(true),
        }
    }
}
