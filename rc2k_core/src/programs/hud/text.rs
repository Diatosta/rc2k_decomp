//! A mod's text on the screen: which of the game's fonts a font number of a draw list is, what the
//! font's letters are made of, and a text put where its anchor says (`TextRun`, in screen pixels).
//! The game draws a run with the font's own glyphs, scaled to the run's height.

use super::view::PxRect;
use rc2k_program::draw::{Rgba, TextAlign};

/// The fonts a program may name, by number: the race's notice font in its own colours (0) and in
/// the brighter palette of the second set of the game's fonts (1).
pub const FONTS: u8 = rc2k_program::limits::GAME_FONTS;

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

/// The first byte of the fonts' glyph sheet is the space (0x20) and its last the Latin-1 `ÿ`
/// (0xFF), but the sheet has glyphs only for 0x20 .. 0x7E and 0xA1 .. 0xFF: the range between
/// is the code page's controls and the non-breaking space.
const SPACE: u8 = 0x20;
const LAST_ASCII: u8 = 0x7E;
const NO_BREAK_SPACE: u8 = 0xA0;

/// The byte the fonts draw `c` as, if they have a glyph for it.
///
/// The fonts hold the ASCII graphics, the space and the Latin-1 letters and signs (`é ç ã ü ñ ß
/// ¿ £ ...`), and every letter is drawn as its capital: an `é` as the `É` glyph, a `ß` and a `ÿ`
/// (whose capitals are not one Latin-1 letter) as themselves. The no-break space is a space.
/// Nothing else has a glyph: no control character, no letter outside Latin-1 (`ő`, `ž`, `ж`,
/// the euro sign), no combining mark (a letter with its accent must come as the one precomposed
/// character, `é` and not `e` and U+0301).
pub fn font_byte(c: char) -> Option<u8> {
    let latin1 = |c: char| u8::try_from(u32::from(c)).ok();
    let mut capitals = c.to_uppercase();
    // A capital that is one Latin-1 character stands for the letter; else the letter itself.
    let drawn = match (capitals.next(), capitals.next()) {
        (Some(capital), None) if latin1(capital).is_some() => capital,
        _ => c,
    };
    match latin1(drawn)? {
        NO_BREAK_SPACE => Some(SPACE),
        byte @ SPACE..=LAST_ASCII => Some(byte),
        // Latin-1's signs and letters; the division sign (0xF7) and the multiplication sign
        // (0xD7) have glyphs of their own.
        byte if byte > NO_BREAK_SPACE => Some(byte),
        _ => None,
    }
}

/// `text` as the bytes the fonts draw (`font_byte`), or the first character they cannot.
pub fn font_bytes(text: &str) -> Result<Vec<u8>, char> {
    text.chars().map(|c| font_byte(c).ok_or(c)).collect()
}

/// The first character of `text` the fonts have no glyph for (`font_byte`).
pub fn first_unsupported(text: &str) -> Option<char> {
    text.chars().find(|c| font_byte(*c).is_none())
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
    fn letters_are_capitals_and_accented_letters_are_latin_1_capitals() {
        assert_eq!(font_bytes("Engine 7%").unwrap(), b"ENGINE 7%");
        assert_eq!(font_bytes("caf\u{e9}").unwrap(), b"CAF\xC9");
        assert_eq!(
            font_bytes("\u{e7}\u{e3}\u{fc}\u{f1}").unwrap(),
            [0xC7, 0xC3, 0xDC, 0xD1]
        );
        assert_eq!(font_bytes("\u{c9}\u{c7}").unwrap(), [0xC9, 0xC7]);
        // No single Latin-1 capital: drawn as themselves.
        assert_eq!(
            font_bytes("\u{df}\u{ff}\u{b5}").unwrap(),
            [0xDF, 0xFF, 0xB5]
        );
        assert_eq!(
            font_bytes("\u{bf}\u{a3}\u{d7}\u{f7}").unwrap(),
            [0xBF, 0xA3, 0xD7, 0xF7]
        );
        assert_eq!(font_bytes("a\u{a0}b").unwrap(), b"A B");
    }

    #[test]
    fn what_the_fonts_have_not_is_named() {
        assert_eq!(font_bytes("ok \u{20ac}"), Err('\u{20ac}'));
        assert_eq!(font_bytes("\u{17e}"), Err('\u{17e}'));
        assert_eq!(font_bytes("\u{436}"), Err('\u{436}'));
        assert_eq!(font_bytes("a\tb"), Err('\t'));
        assert_eq!(font_bytes("\u{7f}"), Err('\u{7f}'));
        assert_eq!(font_bytes("\u{85}"), Err('\u{85}'));
        assert_eq!(font_bytes("\u{1F600}"), Err('\u{1F600}'));
        assert_eq!(first_unsupported("fine \u{e9}"), None);
        assert_eq!(first_unsupported("\u{e9} \u{4e2d}!"), Some('\u{4e2d}'));
    }

    #[test]
    fn combining_marks_are_not_composed() {
        // "e" and a combining acute accent: the mark has no glyph, the text is refused.
        assert_eq!(font_bytes("e\u{301}"), Err('\u{301}'));
        assert_eq!(font_bytes("n\u{303}"), Err('\u{303}'));
    }

    #[test]
    fn a_hostile_text_is_judged_character_by_character_and_in_full() {
        let long = "\u{e9}".repeat(200_000);
        assert_eq!(font_bytes(&long).unwrap().len(), 200_000);
        let bad = format!("{}\u{203d}", "a".repeat(100_000));
        assert_eq!(first_unsupported(&bad), Some('\u{203d}'));
        // Every character there is gives a byte of the sheet's range or none, never a control.
        for c in char::MIN..=char::MAX {
            if let Some(byte) = font_byte(c) {
                assert!((SPACE..=LAST_ASCII).contains(&byte) || byte > NO_BREAK_SPACE);
            }
        }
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
