//! The letters of the game's texts: which character each byte of a text stands for. A text is one
//! byte a character and the bytes are places in the font sheets, so the letters are those of the
//! fonts of the language installed: the western releases' are Windows-1252's, the Polish
//! release's sheets have the Polish letters at 0x80 .. 0x9A and Latin-1 above.
//!
//! This is for what is read, typed and drawn. Paths and what else goes to the system are
//! Windows-1252 whatever the language (`files::ansi`).

use crate::files::ansi;
use std::sync::atomic::{AtomicU8, Ordering};

/// Where a language's fonts have their letters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Layout {
    #[default]
    Western,
    Polish,
}

/// The Polish release's letters outside ASCII and Latin-1.
const POLISH: [(u8, char); 21] = [
    (0x80, 'ą'),
    (0x81, 'ć'),
    (0x82, 'ę'),
    (0x83, 'ł'),
    (0x84, 'ń'),
    (0x85, 'ś'),
    (0x86, 'ź'),
    (0x87, 'ż'),
    (0x88, 'ä'),
    (0x89, 'ë'),
    (0x8A, 'š'),
    (0x8B, 'é'),
    (0x90, 'Ą'),
    (0x91, 'Ć'),
    (0x92, 'Ę'),
    (0x93, 'Ł'),
    (0x94, 'Ń'),
    (0x95, 'Ś'),
    (0x96, 'Ź'),
    (0x97, 'Ż'),
    (0x9A, 'Š'),
];

/// The Polish letters without their marks, for a language whose fonts lack them.
const PLAIN: [(char, u8); 16] = [
    ('ą', b'a'),
    ('ć', b'c'),
    ('ę', b'e'),
    ('ł', b'l'),
    ('ń', b'n'),
    ('ś', b's'),
    ('ź', b'z'),
    ('ż', b'z'),
    ('Ą', b'A'),
    ('Ć', b'C'),
    ('Ę', b'E'),
    ('Ł', b'L'),
    ('Ń', b'N'),
    ('Ś', b'S'),
    ('Ź', b'Z'),
    ('Ż', b'Z'),
];

impl Layout {
    /// The layout of the language a `.loc` file names (its name without the ending, any case).
    pub fn of_language(name: &str) -> Layout {
        if name.eq_ignore_ascii_case("polish") {
            Layout::Polish
        } else {
            Layout::Western
        }
    }

    /// A byte's character.
    pub fn letter(self, byte: u8) -> char {
        let own = match self {
            Layout::Western => None,
            Layout::Polish => match POLISH.iter().find(|(code, _)| *code == byte) {
                Some(&(_, letter)) => Some(letter),
                // No Windows-1252 sign stands in the place of a letter the sheets lack.
                None => Some(char::from(byte)),
            },
        };
        own.unwrap_or_else(|| ansi::ansi_letter(byte))
    }

    /// The byte of a character, if the layout has it. A character of both Latin-1 and the
    /// layout's own places is the Latin-1 byte: the case tables of the languages hold that one.
    pub fn byte(self, letter: char) -> Option<u8> {
        match u32::from(letter) {
            // The C1 controls stand for the byte of their number: no text has them as
            // characters, and files written as Latin-1 have the fonts' own letters so.
            0..=0xFF => Some(letter as u8),
            _ => match self {
                Layout::Western => ansi::ansi_byte(letter),
                Layout::Polish => POLISH
                    .iter()
                    .find(|(_, own)| *own == letter)
                    .map(|&(code, _)| code),
            },
        }
    }

    /// The text `bytes` stand for.
    pub fn text(self, bytes: &[u8]) -> String {
        bytes.iter().map(|&b| self.letter(b)).collect()
    }

    /// `text` as bytes; a character the layout lacks is a `?`.
    pub fn bytes(self, text: &str) -> Vec<u8> {
        text.chars().map(|c| self.byte(c).unwrap_or(b'?')).collect()
    }

    /// `bytes` for a text of an options file. Versions that knew one layout alone wrote every
    /// name as Windows-1252, so its signs, which no other layout has, stand for their byte.
    pub fn kept_bytes(self, text: &str) -> Vec<u8> {
        text.chars()
            .map(|c| self.byte(c).or_else(|| ansi::ansi_byte(c)).unwrap_or(b'?'))
            .collect()
    }

    /// `text` as the bytes of a name shown here that was typed on another machine, whose language
    /// may have other letters: one this layout lacks is the letter without its mark, or a `?`.
    pub fn name_bytes(self, text: &str) -> Vec<u8> {
        let plain = |letter| {
            let (_, plain) = PLAIN.iter().find(|(marked, _)| *marked == letter)?;
            Some(*plain)
        };
        text.chars()
            .map(|c| self.byte(c).or_else(|| plain(c)).unwrap_or(b'?'))
            .collect()
    }

    /// Whether a byte is one of the letters only this layout has at its place.
    pub fn is_own(self, byte: u8) -> bool {
        self == Layout::Polish && POLISH.iter().any(|(code, _)| *code == byte)
    }

    /// The byte a typed character enters a text field as: none for a control character and for
    /// one the layout lacks.
    pub fn typed(self, letter: char) -> Option<u8> {
        if letter.is_control() {
            return None;
        }
        self.byte(letter)
    }

    /// The byte of a character the font sheets certainly draw by the layout: ASCII, Latin-1 and
    /// the language's own letters, not Windows-1252's signs (which the sheets have no glyph for).
    pub fn drawn(self, letter: char) -> Option<u8> {
        if letter.is_control() || (self == Layout::Western && u32::from(letter) > 0xFF) {
            return None;
        }
        self.byte(letter)
    }

    /// The capital of a letter; a byte with no capital in the sheets (`ß`, `ÿ`) is itself.
    pub fn upper(self, byte: u8) -> u8 {
        let mut capitals = self.letter(byte).to_uppercase();
        match (capitals.next(), capitals.next()) {
            (Some(capital), None) => self.drawn(capital).unwrap_or(byte),
            _ => byte,
        }
    }
}

/// The layout of the installed language, set once at the start (`install`).
static INSTALLED: AtomicU8 = AtomicU8::new(Layout::Western as u8);

/// Takes the layout of the installed language.
pub fn install(layout: Layout) {
    INSTALLED.store(layout as u8, Ordering::Relaxed);
}

/// The layout of the installed language; the western one before `install`.
pub fn installed() -> Layout {
    if INSTALLED.load(Ordering::Relaxed) == Layout::Polish as u8 {
        Layout::Polish
    } else {
        Layout::Western
    }
}

/// `Layout::text` of the installed language.
pub fn text_of(bytes: &[u8]) -> String {
    installed().text(bytes)
}

/// `Layout::bytes` of the installed language.
pub fn bytes_of(text: &str) -> Vec<u8> {
    installed().bytes(text)
}

/// `Layout::name_bytes` of the installed language.
pub fn name_bytes_of(text: &str) -> Vec<u8> {
    installed().name_bytes(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_from_a_machine_of_another_language_keeps_its_letters() {
        let name = "Łukasz Żółć";
        assert_eq!(Layout::Polish.name_bytes(name), Layout::Polish.bytes(name));
        assert_eq!(Layout::Western.name_bytes(name), b"Lukasz Z\xF3lc");
        assert_eq!(Layout::Polish.name_bytes("José"), b"Jos\xE9");
        assert_eq!(Layout::Western.name_bytes("\u{436}"), b"?");
    }

    #[test]
    fn only_the_polish_layout_has_letters_of_its_own() {
        assert!(Layout::Polish.is_own(0x83) && !Layout::Polish.is_own(0x98));
        assert!(!Layout::Western.is_own(0x83) && !Layout::Polish.is_own(b'a'));
    }

    #[test]
    fn polish_letters_have_their_places() {
        let bytes = Layout::Polish.bytes("Łukasz Żółć");
        assert_eq!(bytes, b"\x93ukasz \x97\xF3\x83\x81");
        assert_eq!(Layout::Polish.text(&bytes), "Łukasz Żółć");
        assert_eq!(Layout::Polish.typed('ł'), Some(0x83));
        assert_eq!(Layout::Polish.typed('€'), None);
        assert_eq!(Layout::Polish.bytes("a€"), b"a?");
    }

    #[test]
    fn a_letter_with_two_places_is_read_from_both_and_written_as_latin_1() {
        assert_eq!(Layout::Polish.text(b"Coup\x8B, Coup\xE9"), "Coupé, Coupé");
        assert_eq!(Layout::Polish.byte('é'), Some(0xE9));
    }

    #[test]
    fn the_western_layout_is_windows_1252() {
        for byte in 0..=0xFF {
            let text = Layout::Western.text(&[byte]);
            assert_eq!(text, ansi::ansi_text(&[byte]));
            assert_eq!(Layout::Western.bytes(&text), [byte]);
        }
        assert_eq!(Layout::Western.bytes("ł€"), b"?\x80");
        assert_eq!(Layout::Western.typed('ł'), None);
        assert_eq!(Layout::Western.typed('\u{81}'), None);
        assert_eq!(Layout::Western.typed('\n'), None);
    }

    #[test]
    fn every_byte_comes_back_or_as_its_letter() {
        for byte in 0..=0xFF {
            let letter = Layout::Polish.letter(byte);
            let back = Layout::Polish.byte(letter).unwrap();
            assert_eq!(Layout::Polish.letter(back), letter, "{byte:#x}");
        }
    }

    #[test]
    fn a_text_kept_as_latin_1_is_read_by_the_installed_letters() {
        // A name stored one character a byte, as score files of older versions have it.
        assert_eq!(Layout::Polish.bytes("Pawe\u{83}"), b"Pawe\x83");
    }

    #[test]
    fn a_name_an_older_version_kept_as_windows_1252_is_read_as_the_same_bytes() {
        let bytes = Layout::Polish.bytes("Paweł Żuk");
        let older = ansi::ansi_text(&bytes);
        assert_eq!(Layout::Polish.kept_bytes(&older), bytes);
        assert_eq!(Layout::Polish.kept_bytes("Paweł Żuk"), bytes);
    }

    #[test]
    fn capitals() {
        for (layout, small, capital) in [
            (Layout::Western, b'a', b'A'),
            (Layout::Western, 0xE3, 0xC3),
            (Layout::Western, 0xF7, 0xF7),
            (Layout::Western, 0xFF, 0xFF),
            (Layout::Western, 0xDF, 0xDF),
            (Layout::Western, 0xB5, 0xB5),
            (Layout::Polish, 0x83, 0x93),
            (Layout::Polish, 0xF3, 0xD3),
            (Layout::Polish, 0x8A, 0x9A),
            (Layout::Polish, b'1', b'1'),
        ] {
            assert_eq!(layout.upper(small), capital, "{layout:?} {small:#x}");
        }
    }

    #[test]
    fn a_language_is_named_by_its_file() {
        assert_eq!(Layout::of_language("POLISH"), Layout::Polish);
        assert_eq!(Layout::of_language("portuges"), Layout::Western);
    }
}
