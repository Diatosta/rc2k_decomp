//! The program of the mod `{{id}}`.
//!
//! It draws one line on the race screen: the speed of the car the view follows.
//!
//! How the game and this program work together:
//!
//! 1. `mod.toml`, in the mod's folder, lists this program and one piece of HUD, `speed_line`.
//! 2. When the mod is switched on, the game calls [`init`] once. `init` answers with what the
//!    program wants to be called for, and gives each a number.
//! 3. After that the game calls [`call`] with one of those numbers each time the thing happens.
//!
//! The API is the crate `rc2k_program`; `cargo doc --open` in this folder shows its pages.
#![deny(unsafe_code)]

use rc2k_program::block::BlockWriter;
use rc2k_program::draw::{
    Anchor, DrawCmd, HAnchor, Point, Rgba, TextAlign, VAnchor, Valid, write_draw_list,
};
use rc2k_program::event::Event;
use rc2k_program::guest::{self, Failure, Level};
use rc2k_program::hud::{HudFrameIn, INPUT_SPEED};
use rc2k_program::registration::{InitIn, InitOut, Param};

/// The piece of HUD this program draws: the `id` under `[[hud_pieces]]` in `mod.toml`.
const SPEED_LINE_PIECE: &str = "speed_line";

/// The number the game calls this program with to draw that piece. Any number will do: it only
/// has to be the same where it is registered (`init`) and where it is answered (`call`).
const DRAW_SPEED_LINE: u32 = 1;

/// Called once by the game when the mod is switched on. The answer is the list of what the
/// program handles.
fn init(_game: InitIn) -> Result<InitOut, Failure> {
    // A line in the game's log (rc2k.log in the game's folder): the way to see what a program does.
    guest::log(Level::Info, "the speed line is ready");

    // "While a race is on the screen, call me with DRAW_SPEED_LINE to draw the piece speed_line."
    let handles = InitOut::new().on(
        Event::HudFrame,
        DRAW_SPEED_LINE,
        Param::Piece(SPEED_LINE_PIECE.into()),
    );
    Ok(handles)
}

/// Called by the game each time something registered in `init` happens. `handler` is the number
/// given there, `input` is what the game tells about it, and the answer goes back to the game.
fn call(handler: u32, input: &[u8]) -> Result<Vec<u8>, Failure> {
    match handler {
        DRAW_SPEED_LINE => draw_speed_line(input),
        other => Err(Failure(format!(
            "the game called handler {other}, which init did not register"
        ))),
    }
}

/// The colour of the line: red, green, blue and how solid it is, each 0 to 255.
const WHITE: Rgba = [235, 235, 235, 255];

/// Answers `Event::HudFrame` for the piece `speed_line`: the list of what to draw.
fn draw_speed_line(input: &[u8]) -> Result<Vec<u8>, Failure> {
    // What the game tells about the frame: the view on the screen and the cars of the race.
    let frame = HudFrameIn::parse(input).ok_or("the frame the game sent could not be read")?;

    let mut drawing = vec![
        // The drawing stays good until a car's speed changes: the game asks again only then.
        DrawCmd::Meta {
            valid: Valid::UntilChange(INPUT_SPEED),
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
    let viewed_car = frame.cars.iter().find(|car| car.slot == frame.viewed);
    if let Some(car) = viewed_car {
        // The game's HUD fonts have capital letters, digits and punctuation.
        let speed = car.speed.max(0.0) as u32;
        drawing.push(DrawCmd::Text {
            font: 1,
            text: format!("SPEED {speed}"),
            at: Point { x: 0.0, y: 90.0 },
            size: 24.0,
            align: TextAlign::Centre,
            color: WHITE,
        });
    }

    // The answer is the drawing packed as the game reads it.
    let mut answer = BlockWriter::new();
    write_draw_list(&drawing, &mut answer)?;
    Ok(answer.finish())
}

// Connects `init` and `call` to the game.
rc2k_program::interface_program!(init, call);
