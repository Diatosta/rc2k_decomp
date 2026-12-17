//! The gear: the game's own frame, with the gear written in the mod's font.
//!
//! It shows the two things a drawing can borrow: a picture of the game's own HUD
//! (`PictureRef::Game`) and a font file of the mod (`Font::File`). The game draws the text
//! with the font; the program only names the file.
//!
//! The letter is centred in the frame's window by what is seen of it. A text is placed by its
//! line, and a letter does not fill its line: the font leaves room above, below and beside it.
//! The program asks the game where in the line the letter is (`guest::text_box`) and places
//! the line so that the letter's middle is the window's middle.

use crate::FONT_FILE;
use rc2k_program::draw::{Anchor, DrawCmd, Font, HAnchor, Point, RectF, TextAlign, VAnchor};
use rc2k_program::guest::{self, Failure};
use rc2k_program::hud::HudFrameIn;
use rc2k_program::picture::{GamePicture, PictureRef};

/// Where the game draws its own gear frame, in units from the bottom left corner of the view:
/// 9 units in, its top 67 units above the bottom, 46 wide and 60 high (the table of
/// `rc2k_program::hud::GamePiece` gives the places of all the game's pieces).
const FRAME: RectF = RectF {
    x: 9.0,
    y: -67.0,
    w: 46.0,
    h: 60.0,
};

/// The frame's window: the opening the gear shows in. The game puts its own gear picture
/// there, 8 units in from the frame's left and top edges, 30 units wide and 44 high
/// (`GamePicture::GearFrame` says so).
const WINDOW: RectF = RectF {
    x: FRAME.x + 8.0,
    y: FRAME.y + 8.0,
    w: 30.0,
    h: 44.0,
};
/// The middle of the window: where the middle of the letter goes.
const WINDOW_MIDDLE: Point = Point {
    x: WINDOW.x + WINDOW.w / 2.0,
    y: WINDOW.y + WINDOW.h / 2.0,
};

/// The height of the line the gear's letter is written on, in units, and the letter's colour
/// (red, green, blue, alpha). With this font a letter is 0.95 of its line high: 34 units here,
/// which leaves 5 units of the window above and below it.
const LINE_HEIGHT: f32 = 36.0;
const LETTER_COLOR: [u8; 4] = [255, 70, 50, 255];

/// The handler of the piece `gear`. It is told the engine of each car (`HudInput::Engine`),
/// which holds the gear.
pub fn draw(frame: HudFrameIn) -> Result<Vec<DrawCmd>, Failure> {
    // The car this view follows. Without it (or its engine) there is nothing to draw.
    let Some(engine) = frame.viewed_car().and_then(|car| car.engine) else {
        return Ok(Vec::new());
    };

    // -1 is reverse, 0 is neutral, 1 and up are the forward gears.
    let letter = match engine.gear {
        -1 => "R".to_string(),
        0 => "N".to_string(),
        forward => forward.to_string(),
    };

    // Where the letter is in its line, in units from the line's left end and top edge. The
    // game measures in line heights; `at_size` makes that units for a line this high.
    let ink = guest::text_box(FONT_FILE, &letter)?.at_size(LINE_HEIGHT);
    let ink_middle = Point {
        x: (ink.left + ink.right) / 2.0,
        y: (ink.top + ink.bottom) / 2.0,
    };

    Ok(vec![
        // The game keeps its gear to the bottom left corner of the view: so do we, by
        // measuring from that corner. y is negative because it is above the bottom edge.
        DrawCmd::Anchor(Anchor {
            h: HAnchor::Left,
            v: VAnchor::Bottom,
        }),
        // The game's own frame, at the game's own place and size.
        DrawCmd::Picture {
            picture: PictureRef::Game(GamePicture::GearFrame),
            rect: FRAME,
            part: None,
            turn: 0.0,
            pivot: Point { x: 0.0, y: 0.0 },
            color: [255, 255, 255, 255],
        },
        // The letter in the mod's font. `at` is the line's left end and top edge
        // (`TextAlign::Left`): placed so that the letter's middle is the window's middle.
        DrawCmd::Text {
            font: Font::File(FONT_FILE.into()),
            text: letter,
            at: Point {
                x: WINDOW_MIDDLE.x - ink_middle.x,
                y: WINDOW_MIDDLE.y - ink_middle.y,
            },
            size: LINE_HEIGHT,
            align: TextAlign::Left,
            color: LETTER_COLOR,
        },
    ])
}
