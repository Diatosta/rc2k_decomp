//! The pause notice and the question to retire: the game's own words on a plate of the mod's.
//!
//! The game says the words in the player's language, and gives them to the piece
//! (`HudInput::Pause`, `HudInput::QuitQuestion`): the piece draws a plate with a coloured edge
//! and writes the words on it in the game's own font. It is called only while the notice is up,
//! so it never looks for the moment itself. The keys that end the pause and answer the question
//! stay the game's.
//!
//! The plate is as wide as the words: the game measures them (`guest::text_widths`), as it is the
//! game's font and the words depend on the language.

use rc2k_program::draw::{Anchor, DrawCmd, Font, HAnchor, Point, RectF, TextAlign, VAnchor, Valid};
use rc2k_program::guest::{self, Failure};
use rc2k_program::hud::{HudFrameIn, HudInput, HudInputs};

/// The game's font the words are written in (the brighter palette) and how high its line is, in
/// units.
const FONT: u8 = 1;
const SIZE: f32 = 26.0;
/// How wide a letter is as a share of the line's height, for the estimate used when the game
/// cannot measure.
const ESTIMATED_LETTER: f32 = 0.62;
/// How far the plate reaches round the words, across and up and down, and how thick its edge is.
const MARGIN_ACROSS: f32 = 22.0;
const MARGIN_DOWN: f32 = 12.0;
const EDGE: f32 = 3.0;
/// Where the plate's top edge is, in units from the view's top: the place of the game's notice.
const TOP: f32 = 124.0;
const PLATE: [u8; 4] = [12, 18, 56, 235];
const WORDS: [u8; 4] = [255, 255, 255, 255];
/// The edge's colour for each of the two notices.
const PAUSE_EDGE: [u8; 4] = [255, 190, 40, 255];
const QUESTION_EDGE: [u8; 4] = [255, 90, 70, 255];

/// The handler of the piece `pause`. It is told the pause notice's words (`HudInput::Pause`).
pub fn pause(frame: HudFrameIn) -> Result<Vec<DrawCmd>, Failure> {
    let words = frame.viewed_car().and_then(|car| car.pause.as_deref());
    plate(words, PAUSE_EDGE, HudInput::Pause)
}

/// The handler of the piece `quit_question`. It is told the question's words
/// (`HudInput::QuitQuestion`).
pub fn quit_question(frame: HudFrameIn) -> Result<Vec<DrawCmd>, Failure> {
    let words = frame
        .viewed_car()
        .and_then(|car| car.quit_question.as_deref());
    plate(words, QUESTION_EDGE, HudInput::QuitQuestion)
}

/// The plate with `words` on it, its edge `edge`, centred across the view. The drawing stays as
/// it is until `input` changes (the words are the same for as long as the notice lasts).
fn plate(words: Option<&str>, edge: [u8; 4], input: HudInput) -> Result<Vec<DrawCmd>, Failure> {
    // A view whose car shows no such notice draws nothing.
    let Some(words) = words else {
        return Ok(Vec::new());
    };
    // The game measures the words in its font. Where it cannot (its fonts are not loaded), the
    // plate is made for a plain estimate of the width: a plate a little too wide or narrow beats
    // none.
    let width = guest::text_widths(FONT, &[words])
        .ok()
        .and_then(|widths| widths.first().map(|w| w.units(SIZE)))
        .unwrap_or_else(|| ESTIMATED_LETTER * SIZE * words.chars().count() as f32);
    let (plate_width, plate_height) = (width + 2.0 * MARGIN_ACROSS, SIZE + 2.0 * MARGIN_DOWN);
    let left = -plate_width / 2.0;
    let rect = |x: f32, y: f32, w: f32, h: f32, color| DrawCmd::Rect {
        rect: RectF { x, y, w, h },
        color,
    };
    Ok(vec![
        DrawCmd::Meta {
            valid: Valid::UntilChange(HudInputs::of(&[input])),
            rate_divisor: 1,
        },
        // Measured from the middle of the view's top edge.
        DrawCmd::Anchor(Anchor {
            h: HAnchor::Centre,
            v: VAnchor::Top,
        }),
        // The edge is the plate's rectangle a little larger, under the plate.
        rect(
            left - EDGE,
            TOP - EDGE,
            plate_width + 2.0 * EDGE,
            plate_height + 2.0 * EDGE,
            edge,
        ),
        rect(left, TOP, plate_width, plate_height, PLATE),
        // `at` is the middle of the line's top edge.
        DrawCmd::Text {
            font: Font::Game(FONT),
            text: words.to_owned(),
            at: Point {
                x: 0.0,
                y: TOP + MARGIN_DOWN,
            },
            size: SIZE,
            align: TextAlign::Centre,
            color: WORDS,
        },
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_words_draw_nothing() {
        assert!(plate(None, PAUSE_EDGE, HudInput::Pause).unwrap().is_empty());
    }
}
