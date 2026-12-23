//! The program of the sample mod "Dash HUD". It replaces seven pieces of the game's own HUD
//! with its own:
//!
//! - the **rev counter** ([`rev_counter`]): a dial whose scale is painted for the car in use,
//!   and a needle picture turned by the engine's revs;
//! - the **gear** ([`gear`]): the game's own gear frame with the gear written in the mod's font;
//! - the **map** ([`minimap`]): the route round the car drawn as lines and cut to a circle,
//!   inside the game's own map ring;
//! - the **pause notice** and the **question to retire** ([`notice`]): the game's words on a plate
//!   of the mod's;
//! - the **tyre change** ([`tyre_change`]): the roadside change's screen, a wheel turning;
//! - the **overview map** ([`overview_map`]): the whole course in the quarter three players leave
//!   free.
//!
//! How the game and this program work together:
//!
//! 1. `mod.toml`, in the mod's folder, lists this program and seven pieces of HUD. Each piece
//!    says `replaces = ...`: while it is switched on, the game leaves its own piece out.
//! 2. When the game first needs the program it calls [`init`] once. `init` answers with the
//!    program's handlers: which function draws which piece, and what each is told of the race.
//! 3. From then on, each time the game draws the race it calls the functions, and draws the lists
//!    of commands they return. The pause, the question and the tyre change are called only while
//!    they are up.
//!
//! The mod's folder also holds the files the drawings use: `programs/dial.png`,
//! `programs/needle.png` and `programs/digits.ttf`. The `README.md` beside this crate's
//! `Cargo.toml` walks through all of it, function by function.
#![deny(unsafe_code)]

mod dial;
mod gear;
mod minimap;
mod notice;
mod overview_map;
mod rev_counter;
mod tyre_change;

use rc2k_program::guest::Failure;
use rc2k_program::handlers::Handlers;
use rc2k_program::hud::HudInput;
use rc2k_program::registration::InitIn;

/// The mod's font file, by its path in the mod: the file mods/dash_hud/programs/digits.ttf. A
/// drawing names it to write in it (`Font::File`), and the dial's numbers are painted with it.
pub const FONT_FILE: &str = "programs/digits.ttf";

/// Called once by the game when it starts the program. The answer is the list of what the
/// program handles.
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // Each line says: "to draw the piece with this id, call this function, and tell it these
    // parts of the race". A piece is told nothing it does not list. The ids are those of the
    // `[[hud_pieces]]` of the mod's manifest, mods/dash_hud/mod.toml: `id = "rev_counter"`,
    // `id = "gear"`, `id = "minimap"` and so on.
    handlers.hud_frame("rev_counter", &[HudInput::Engine], rev_counter::draw);
    handlers.hud_frame("gear", &[HudInput::Engine], gear::draw);
    handlers.hud_frame("minimap", &[HudInput::Map], minimap::draw);
    handlers.hud_frame("pause", &[HudInput::Pause], notice::pause);
    handlers.hud_frame(
        "quit_question",
        &[HudInput::QuitQuestion],
        notice::quit_question,
    );
    handlers.hud_frame("tyre_change", &[HudInput::TyreChange], tyre_change::draw);
    handlers.hud_frame("overview_map", &[HudInput::Map], overview_map::draw);
    Ok(handlers)
}

// Connects `init` to the game.
rc2k_program::interface_program!(init);
