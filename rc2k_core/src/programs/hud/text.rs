//! A mod's text on the screen: which of the game's fonts a font number of a draw list is, what the
//! font's letters are made of, and a text put where its anchor says (`TextRun`, in screen pixels).
//! The game draws a run with the font's own glyphs, scaled to the run's height.

use super::view::PxRect;
use rc2k_program::draw::{Rgba, TextAlign};

/// The fonts a program may name, by number: the race's notice font in its own colours (0) and in
/// the brighter palette of the second set of the game's fonts (1).
pub const FONTS: u8 = 2;

/// The font a font number of a draw list is, among the game's fonts used in the race.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameFont {
    /// The notice font (the car's warnings, "get ready").
    Notice,
    /// The same letters in the brighter palette.
    Bright,
}

impl GameFont {
    /// The font a draw list's number stands for; none past `FONTS`.
    pub fn of_number(number: u8) -> Option<GameFont> {
        match number {
            0 => Some(GameFont::Notice),
            1 => Some(GameFont::Bright),
            _ => None,
        }
    }

    /// The place of the game's font object in the race's font block.
    pub fn object(self) -> usize {
        match self {
            GameFont::Notice => 2,
            GameFont::Bright => 3,
        }
    }
}

/// `text` as the bytes the fonts draw: the fonts have capitals, digits and punctuation, so a
/// letter is drawn as its capital. The draw list's checks have kept anything else out; a
/// character past ASCII that gets here anyway is a `?`.
pub fn font_bytes(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| {
            if c.is_ascii_graphic() || c == ' ' {
                c.to_ascii_uppercase() as u8
            } else {
                b'?'
            }
        })
        .collect()
}

/// One text, put on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct TextRun {
    pub font: GameFont,
    pub text: Vec<u8>,
    /// The point of the line's top the text is aligned to, in screen pixels.
    pub at: [f32; 2],
    /// The height of the line, in screen pixels.
    pub height: f32,
    pub align: TextAlign,
    pub colour: Rgba,
    /// Nothing is drawn outside this: the view's part and the clips the text is in.
    pub clip: PxRect,
}

impl TextRun {
    /// The left edge of a text `width` pixels wide.
    pub fn left(&self, width: f32) -> f32 {
        match self.align {
            TextAlign::Left => self.at[0],
            TextAlign::Centre => self.at[0] - width / 2.0,
            TextAlign::Right => self.at[0] - width,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_font_number_below_the_count_is_a_game_font() {
        for n in 0..FONTS {
            assert!(GameFont::of_number(n).is_some());
        }
        assert_eq!(GameFont::of_number(FONTS), None);
        assert_ne!(GameFont::Notice.object(), GameFont::Bright.object());
    }

    #[test]
    fn letters_are_capitals_and_what_the_fonts_have_not_is_a_question_mark() {
        assert_eq!(font_bytes("Engine 7%"), b"ENGINE 7%");
        assert_eq!(font_bytes("caf\u{e9}"), b"CAF?");
    }

    #[test]
    fn a_text_is_aligned_by_its_width() {
        let run = |align| TextRun {
            font: GameFont::Notice,
            text: b"X".to_vec(),
            at: [100.0, 0.0],
            height: 10.0,
            align,
            colour: [255; 4],
            clip: PxRect {
                x: 0.0,
                y: 0.0,
                w: 1.0,
                h: 1.0,
            },
        };
        assert_eq!(run(TextAlign::Left).left(30.0), 100.0);
        assert_eq!(run(TextAlign::Centre).left(30.0), 85.0);
        assert_eq!(run(TextAlign::Right).left(30.0), 70.0);
    }
}
