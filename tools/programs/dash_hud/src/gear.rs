//! The gear: the game's own frame, with the gear written in the mod's font.
//!
//! It shows the two things a drawing can borrow: a picture of the game's own HUD
//! (`PictureRef::Game`) and a font file of the mod (`Font::File`). The game draws the text
//! with the font; the program only names the file.

use crate::FONT_FILE;
use rc2k_program::draw::{Anchor, DrawCmd, Font, HAnchor, Point, RectF, TextAlign, VAnchor};
use rc2k_program::guest::Failure;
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

/// The height of the gear's letter, in units, and its colour (red, green, blue, alpha).
const LETTER_SIZE: f32 = 38.0;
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
        // The letter in the mod's font, centred in the frame.
        DrawCmd::Text {
            font: Font::File(FONT_FILE.into()),
            text: letter,
            at: Point {
                x: FRAME.x + FRAME.w / 2.0,
                y: FRAME.y + (FRAME.h - LETTER_SIZE) / 2.0,
            },
            size: LETTER_SIZE,
            align: TextAlign::Centre,
            color: LETTER_COLOR,
        },
    ])
}
