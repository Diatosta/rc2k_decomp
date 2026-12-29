//! The interface program of the mod `connected`: the route bar, a HUD piece that replaces the
//! game's progress bar on the courses the mod's builder makes, and the mod's section of the debug
//! window.
//!
//! The mod's files this program works with, in mods/connected/: `mod.toml` names it and its HUD
//! piece `route_bar`. It needs nothing of the road builder: the bar is made of what any course
//! gives a HUD call.
#![deny(unsafe_code)]

mod route;

use rc2k_program::guest::Failure;
use rc2k_program::handlers::Handlers;
use rc2k_program::hud::HudInput;
use rc2k_program::registration::InitIn;

/// The piece's id in the mod's manifest, mods/connected/mod.toml (`id = "route_bar"` under
/// `[[hud_pieces]]`, shown to the player as "Route bar").
const ROUTE_BAR_PIECE: &str = "route_bar";

/// Called once, when the game starts the program. The answer is the list of what the program
/// handles.
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // "While a race is on the screen, call `route::draw_route_bar` to draw the piece route_bar
    // (as mods/connected/mod.toml lists it), and tell it the course's timed places and each
    // car's way along it."
    // The handler is in the raw form (the game's block in, the drawing's block out) so that it
    // puts in the parts of the bar it keeps from call to call as they were written.
    handlers.hud_frame_raw(ROUTE_BAR_PIECE, &[HudInput::Course], route::draw_route_bar);
    // "When the debug window opens in a race, call `route::debug_section` for my section of it."
    handlers.debug_section(route::debug_section);
    Ok(handlers)
}

// Connects `init` to the game.
rc2k_program::interface_program!(init);
