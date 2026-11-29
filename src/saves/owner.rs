//! The saves' owner: the saved games' and best times' stores in one struct, handed by reference
//! to the code that uses them.

use std::cell::RefCell;

use crate::saves::best_times::BestTables;
use crate::saves::best_times_store::{BestTimes, RallyTimes};
use crate::saves::preview_store::SavegamePreview;
use crate::saves::write_savegame_slot::SaveGames;

/// The bytes a saved game's or a replay's name takes in its list.
pub const SLOT_NAME_LEN: usize = 0x20;

/// The saved game's file name, the number's two digits last (`files::numbered_path`).
pub const SAVEGAME_TEMPLATE: &[u8] = b"savedata\\savegame\\svgame00";
/// The options file's name.
pub const OPTIONS_PATH: &[u8] = b"var\\ral.dat";

/// The file names and kept values that belong to no larger store.
pub struct Files {
    /// The four dwords the options file keeps (the third is -1 at start; here and in
    /// `saves::save_options`); nothing else of the game reads them.
    pub options_kept: RefCell<[u32; 4]>,
}

impl Files {
    pub const fn new() -> Self {
        Files {
            options_kept: RefCell::new([0, 0, u32::MAX, 0]),
        }
    }
}

/// The saves' state.
pub struct Saves {
    pub best_times: BestTimes,
    /// The nine typed best-times tables.
    pub best_tables: BestTables,
    pub rally_times: RallyTimes,
    pub savegame_preview: SavegamePreview,
    pub save_games: SaveGames,
    pub files: Files,
}

impl Saves {
    /// The state at start-up: every store in its first state.
    pub const fn new() -> Self {
        Self {
            best_times: BestTimes::new(),
            best_tables: BestTables::new(),
            rally_times: RallyTimes::new(),
            savegame_preview: SavegamePreview::new(),
            save_games: SaveGames::new(),
            files: Files::new(),
        }
    }
}
