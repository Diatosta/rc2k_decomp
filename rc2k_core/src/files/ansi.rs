//! Texts as the system's ANSI functions take them: bytes in Windows-1252, for paths and whatever
//! else goes to the system. The letters of what is shown are the installed language's
//! (`strings::letters`).

/// Windows-1252's characters for 0x80 .. 0x9F (the rest of the code page is Latin-1).
const CP1252_HIGH: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž', '\u{8F}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}', 'ž', 'Ÿ',
];

/// The character of a byte.
pub fn ansi_letter(byte: u8) -> char {
    match byte {
        0x80..=0x9F => CP1252_HIGH[usize::from(byte - 0x80)],
        _ => char::from(byte),
    }
}

/// The byte of a character, if the code page has it.
pub fn ansi_byte(letter: char) -> Option<u8> {
    match u32::from(letter) {
        0..=0x7F | 0xA0..=0xFF => Some(letter as u8),
        _ => CP1252_HIGH
            .iter()
            .position(|&h| h == letter)
            .map(|n| 0x80 + n as u8),
    }
}

/// Bytes as text, read the way the system's ANSI functions read them.
pub fn ansi_text(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| ansi_letter(b)).collect()
}

/// Text as bytes (`ansi_text`'s inverse); a character the code page lacks becomes `?`, as
/// Windows' conversion writes it.
pub fn ansi_bytes(text: &str) -> Vec<u8> {
    text.chars().map(|c| ansi_byte(c).unwrap_or(b'?')).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ansi_text_is_windows_1252() {
        assert_eq!(ansi_text(b"files\\b\\tx1822.pcx"), "files\\b\\tx1822.pcx");
        assert_eq!(ansi_text(&[0x80, 0xE7, 0xE3, 0x9C]), "€çãœ");
        assert_eq!(ansi_bytes("€çãœ"), [0x80, 0xE7, 0xE3, 0x9C]);
        assert_eq!(ansi_bytes("a\u{3B1}"), b"a?");
    }
}
