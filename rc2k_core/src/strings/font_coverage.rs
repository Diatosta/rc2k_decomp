//! Which characters the game's fonts draw. A text is bytes in the fonts' letters
//! (`strings::letters`) and each byte from
//! 0x20 up is one glyph of the font's sheet; a sheet has a cell for every code from 0x20 to 0xFF,
//! but some cells are empty. The four sheets of the menus and the screens (the 13, 21, 23 and
//! 27 pixel fonts) are empty at the same codes, so one list serves all four.
//!
//! The texts this game adds (`strings::own`) may only use characters the fonts draw: a test holds
//! every shipped language file to `missing`, so that no character of a translation vanishes
//! unseen. A translator whose language needs a character of the list writes the nearest letter
//! instead; the sheets draw every letter of the Western European languages.

use super::letters::Layout;

/// The codes from 0x20 whose cell is empty in the western font sheets: the space and 0x7F (which draw
/// nothing by design), the codes 0x80 ..= 0x87 and 0x8C ..= 0xA0 of the code page's punctuation
/// and controls, and `¢ ¥ ¦ ¨ SHY ± ´ ¶ ¸ ¼ ½ ¾ × ÷`.
pub const EMPTY_CODES: &[u8] = &[
    0x20, 0x7F, 0x80, 0x81, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x8C, 0x8D, 0x8E, 0x8F, 0x90, 0x91,
    0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9A, 0x9B, 0x9C, 0x9D, 0x9E, 0x9F, 0xA0, 0xA2,
    0xA5, 0xA6, 0xA8, 0xAD, 0xB1, 0xB4, 0xB6, 0xB8, 0xBC, 0xBD, 0xBE, 0xD7, 0xF7,
];

/// The codes of `EMPTY_CODES` where the Polish sheets have the language's letters.
const POLISH_CODES: [std::ops::RangeInclusive<u8>; 3] = [0x80..=0x87, 0x90..=0x97, 0x9A..=0x9A];

/// Whether the font sheets with `letters` draw something for `code` (a space is not: it only
/// advances).
pub fn draws(letters: Layout, code: u8) -> bool {
    let own = letters == Layout::Polish && POLISH_CODES.iter().any(|codes| codes.contains(&code));
    own || code >= 0x20 && !EMPTY_CODES.contains(&code)
}

/// The bytes of `text` that no font sheet with `letters` draws, in order, without
/// the space, the line break (0x0A) and the codes below 0x20 that move the pen.
pub fn missing(letters: Layout, text: &[u8]) -> Vec<u8> {
    text.iter()
        .copied()
        .filter(|&code| code > 0x20 && !draws(letters, code))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::glyphs::{RUN_LENGTHS, Sheet, SheetPixels, backdrop_of, transparent_of};

    #[test]
    fn the_letters_of_western_languages_are_drawn() {
        for c in "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.,:;!?'\"()[]-+*/=<>%&#@$_\\|^~`{}"
            .bytes()
        {
            assert!(draws(Layout::Western, c), "{}", c as char);
        }
        for c in
            "ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖØÙÚÛÜÝÞßàáâãäåæçèéêëìíîïðñòóôõöøùúûüýþÿªº°©®£§¿¡«»µ·¹²³".chars()
        {
            let byte = Layout::Western.byte(c).unwrap();
            assert!(draws(Layout::Western, byte), "{c}");
        }
    }

    #[test]
    fn the_polish_letters_are_drawn_by_the_polish_sheets_alone() {
        let letters = Layout::Polish.bytes("ąćęłńóśźżĄĆĘŁŃÓŚŹŻšŠéçü");
        assert_eq!(missing(Layout::Polish, &letters), Vec::<u8>::new());
        assert!(!draws(Layout::Western, 0x83));
        assert!(!draws(Layout::Polish, 0x98));
    }

    #[test]
    fn a_missing_character_is_named() {
        assert_eq!(missing(Layout::Western, b"a b\n"), Vec::<u8>::new());
        assert_eq!(
            missing(Layout::Western, &[b'a', 0x85, b' ', 0xD7, b'b']),
            vec![0x85, 0xD7]
        );
    }

    /// A sheet of the 8-bit PCX file `bytes`: its pixels and palette (as 0x00RRGGBB).
    fn read_pcx(bytes: &[u8]) -> (u32, u32, Vec<u8>, [u32; 256]) {
        let word = |at: usize| u32::from(bytes[at]) | u32::from(bytes[at + 1]) << 8;
        let (width, height) = (word(8) - word(4) + 1, word(10) - word(6) + 1);
        let row = word(0x42) as usize;
        let mut pixels = Vec::new();
        let mut at = 0x80;
        for _ in 0..height {
            let mut line = Vec::new();
            while line.len() < row {
                let mut byte = bytes[at];
                at += 1;
                let mut run = 1;
                if byte >= 0xC0 {
                    run = usize::from(byte - 0xC0);
                    byte = bytes[at];
                    at += 1;
                }
                line.extend(std::iter::repeat_n(byte, run));
            }
            pixels.extend(&line[..width as usize]);
        }
        let palette_at = bytes.len() - 0x300;
        let palette = std::array::from_fn(|n| {
            let rgb = &bytes[palette_at + 3 * n..][..3];
            u32::from(rgb[0]) << 16 | u32::from(rgb[1]) << 8 | u32::from(rgb[2])
        });
        (width, height, pixels, palette)
    }

    struct Grid {
        width: u32,
        bytes: Vec<u8>,
    }

    impl SheetPixels for Grid {
        fn byte(&self, x: u32, y: u32) -> u8 {
            self.bytes[(y * self.width + x) as usize]
        }
        fn set_byte(&mut self, x: u32, y: u32, value: u8) {
            self.bytes[(y * self.width + x) as usize] = value;
        }
        fn dword(&self, _: u32, _: u32) -> u32 {
            unreachable!("a palette sheet")
        }
        fn set_dword(&mut self, _: u32, _: u32, _: u32) {
            unreachable!("a palette sheet")
        }
    }

    /// What `draws` says against the game's own sheets, when the game's files are at hand
    /// (`RC2K_GAME_DIR` names the game's folder, `RC2K_GAME_LANGUAGE` its language, the western
    /// letters without it): exactly the codes it does not have drawn have no pixel.
    #[test]
    fn the_list_is_what_the_sheets_hold() {
        let Some(dir) = std::env::var_os("RC2K_GAME_DIR") else {
            eprintln!("RC2K_GAME_DIR not set: the sheets are not read");
            return;
        };
        let letters = std::env::var("RC2K_GAME_LANGUAGE")
            .map_or(Layout::Western, |name| Layout::of_language(&name));
        let expected: Vec<u8> = (0x20..=0xFF).filter(|&c| !draws(letters, c)).collect();
        let dir = std::path::Path::new(&dir).join("files/d");
        let fonts = std::fs::read_dir(dir.join("FNT"))
            .or_else(|_| std::fs::read_dir(dir.join("fnt")))
            .unwrap();
        let mut checked = 0;
        for entry in fonts.flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if !["fnt13_00", "fnt21_00", "fnt23_00", "fnt27_00"]
                .iter()
                .any(|sheet| name == format!("{sheet}.pcx"))
            {
                continue;
            }
            let (width, height, pixels, palette) = read_pcx(&std::fs::read(entry.path()).unwrap());
            let copy = pixels.clone();
            let mut grid = Grid {
                width,
                bytes: pixels,
            };
            let mut convert = |p| p;
            let mut sheet = Sheet {
                flags: RUN_LENGTHS,
                pixel_size: 1,
                width,
                height,
                backdrop: 0,
                transparent: 0,
                convert: &mut convert,
                soften: false,
                pixels: &mut grid,
            };
            sheet.backdrop = backdrop_of(&sheet);
            sheet.transparent = transparent_of(false, sheet.backdrop, &palette);
            let (backdrop, transparent) = (sheet.backdrop, sheet.transparent);
            let glyphs = sheet.glyphs().unwrap();
            assert_eq!(glyphs.len(), 224, "{name}");
            let empty: Vec<u8> = glyphs
                .iter()
                .enumerate()
                .filter(|(_, glyph)| {
                    !(glyph.y..glyph.y + glyph.height).any(|y| {
                        (glyph.x..glyph.x + glyph.width).any(|x| {
                            let pixel = u32::from(copy[(y * width + x) as usize]);
                            pixel != backdrop && pixel != transparent
                        })
                    })
                })
                .map(|(n, _)| 0x20 + n as u8)
                .collect();
            assert_eq!(empty, expected, "{name}");
            checked += 1;
        }
        assert_eq!(checked, 4);
    }
}
