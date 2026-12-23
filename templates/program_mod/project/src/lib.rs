//! The program of the mod `{{id}}`.
//!
//! It draws one line on the race screen: the speed of the car the view follows.
//!
//! How the game and this program work together:
//!
//! 1. `mod.toml`, in the mod's folder (`mods/{{id}}/` in the game's folder), lists this program
//!    and one piece of HUD, `speed_line`.
//! 2. When the mod is switched on, the game calls [`init`] once. `init` answers with the
//!    program's handlers: which function the game is to call for what.
//! 3. After that the game calls [`draw_speed_line`] each time it draws the race screen.
//!
//! The API is the crate `rc2k_program`; `cargo doc --open` in this folder shows its pages.
#![deny(unsafe_code)]

use rc2k_program::draw::{
    Anchor, DrawCmd, Font, HAnchor, Point, Rgba, TextAlign, VAnchor, Valid,
};
use rc2k_program::guest::{self, Failure, Level};
use rc2k_program::handlers::Handlers;
use rc2k_program::hud::{HudFrameIn, HudInput, HudInputs};
use rc2k_program::registration::InitIn;

/// The piece of HUD this program draws: the `id` under `[[hud_pieces]]` in the mod's manifest,
/// `mods/{{id}}/mod.toml` in the game's folder (`id = "speed_line"`, shown to the player as
/// "Speed line").
const SPEED_LINE_PIECE: &str = "speed_line";

/// Called once by the game when the mod is switched on. The answer is the list of what the
/// program handles.
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    // A line in the game's log (rc2k.log in the game's folder): the way to see what a program does.
    guest::log(Level::Info, "the speed line is ready");

    let mut handlers = Handlers::new();
    // "While a race is on the screen, call `draw_speed_line` to draw the piece speed_line, and
    // tell it the speed of each car." A piece is told only the inputs it lists here.
    handlers.hud_frame(SPEED_LINE_PIECE, &[HudInput::Speed], draw_speed_line);
    Ok(handlers)
}

/// The colour of the line: red, green, blue and how solid it is, each 0 to 255.
const WHITE: Rgba = [235, 235, 235, 255];

/// The handler of `Event::HudFrame` for the piece `speed_line`. `frame` is what the game tells
/// about the frame (the view on the screen and the cars of the race); the answer is the list of
/// what to draw.
fn draw_speed_line(frame: HudFrameIn) -> Result<Vec<DrawCmd>, Failure> {
    let mut drawing = vec![
        // The drawing stays good until a car's speed changes: the game asks again only then.
        DrawCmd::Meta {
            valid: Valid::UntilChange(HudInputs::of(&[HudInput::Speed])),
            rate_divisor: 1,
        },
        // What follows is measured from the middle of the view's top edge. A view is 600 units
        // high whatever the screen's size.
        DrawCmd::Anchor(Anchor {
            h: HAnchor::Centre,
            v: VAnchor::Top,
        }),
    ];

    // The car the view follows (in a replay or a split screen it is not always car 0).
    if let Some(car) = frame.viewed_car() {
        // The game's HUD fonts have capital letters, digits and punctuation. "SPEED" is plain
        // words; a text that begins with `text:` would be a key of the mod's language files
        // (`mods/{{id}}/lang/<language>.toml`), shown in the player's language.
        let speed = car.speed.max(0.0) as u32;
        drawing.push(DrawCmd::Text {
            font: Font::Game(1),
            text: format!("SPEED {speed}"),
            at: Point { x: 0.0, y: 90.0 },
            size: 24.0,
            align: TextAlign::Centre,
            color: WHITE,
        });
    }

    Ok(drawing)
}

// Connects `init` to the game.
rc2k_program::interface_program!(init);
