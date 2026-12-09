//! Hexadecimal text to bytes, strict: a digit is `0-9`, `a-f` or `A-F` and nothing else (the
//! standard library's number parser would also take a leading `+`).

use alloc::vec::Vec;

/// The value of one hexadecimal digit.
fn digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// The bytes `text` spells (two digits a byte, either case), or `None` when its length is odd or
/// a character is not a digit.
pub fn hex_to_vec(text: &str) -> Option<Vec<u8>> {
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    let (pairs, _) = bytes.as_chunks::<2>();
    pairs
        .iter()
        .map(|&[high, low]| Some(digit(high)? << 4 | digit(low)?))
        .collect()
}

/// The `N` bytes `text` spells, or `None` when it is not exactly `2 * N` digits.
pub fn hex_to_array<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != 2 * N {
        return None;
    }
    hex_to_vec(text)?.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_are_strict() {
        assert_eq!(hex_to_vec("00ffA1"), Some(alloc::vec![0, 255, 0xA1]));
        assert_eq!(hex_to_vec("+f"), None);
        assert_eq!(hex_to_vec("-1"), None);
        assert_eq!(hex_to_vec("abc"), None);
        assert_eq!(hex_to_vec("é1"), None);
        assert_eq!(hex_to_array::<2>("0102"), Some([1, 2]));
        assert_eq!(hex_to_array::<2>("01"), None);
        assert_eq!(hex_to_array::<1>("+1"), None);
    }
}
