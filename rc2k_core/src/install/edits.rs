//! The installer's edit items being edited: what a key does to the text, and the limits on it.

use crate::Invalid;
use crate::strings::bytes::Bytes;

/// What a key does to an edit being edited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditKey {
    /// 1: the edit ended and the text put back from the backup.
    Escape,
    /// 0x1C: the edit ended; a blank text gets the record's default.
    Enter,
    /// 0x6E: the text cleared.
    Clear,
    /// 0xE: its last byte cut.
    Backspace,
    /// 0x66, 0x6B, 0x68, 0x69: nothing.
    Arrow,
    /// Any other: the key made a character (`input::key_to_char`).
    Other,
}

impl EditKey {
    /// The key's way, for a key that is not a character itself (bit 8 of the key code clear).
    pub fn of(key: u8) -> EditKey {
        match key {
            1 => EditKey::Escape,
            0x1C => EditKey::Enter,
            0x6E => EditKey::Clear,
            0xE => EditKey::Backspace,
            0x66 | 0x6B | 0x68 | 0x69 => EditKey::Arrow,
            _ => EditKey::Other,
        }
    }
}

/// Whether a text (to its NUL) is nothing but spaces and control bytes: Enter clears it
/// then. Where the look stopped is the byte past the NUL, or the first byte above a space.
pub fn blank(text: &(impl Bytes + ?Sized)) -> Result<(bool, usize), Invalid> {
    let mut n = 0;
    loop {
        let b = text
            .byte(n)
            .ok_or(Invalid("an edit's text without its NUL"))?;
        if b > 0x20 {
            return Ok((false, n));
        }
        n += 1;
        if b < 1 {
            return Ok((true, n));
        }
    }
}

/// Whether a character goes into the text: one of a space or more, with room for it (the
/// text's length not `most`; a longer one takes it too).
pub fn takes(ch: u8, length: usize, most: u8) -> bool {
    ch >= 0x20 && length != most as usize
}

/// Whether the text, measured `width` wide (signed), is wider than the record allows.
pub fn too_wide(width: u32, widest: u16) -> bool {
    (width as i32) > widest as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editing() {
        assert_eq!(EditKey::of(1), EditKey::Escape);
        assert_eq!(EditKey::of(0x6B), EditKey::Arrow);
        assert_eq!(EditKey::of(0x20), EditKey::Other);
        assert_eq!(blank(b"  \t\0x"), Ok((true, 4)));
        assert_eq!(blank(b" a\0"), Ok((false, 1)));
        assert!(blank(b"  ").is_err());
        assert!(takes(b'a', 3, 4));
        assert!(!takes(b'a', 4, 4));
        assert!(!takes(0x1F, 0, 4));
        assert!(too_wide(0x31, 0x30));
        assert!(!too_wide(0x8000_0000, 0x30));
    }
}
