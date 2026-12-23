//! Whether a fatal error is a game file that is not there, which the player can put right.

/// The codes raised where a file of the game could not be read. An error of any other code may
/// come with a last file that is not there (one the game only looked for): that file is not
/// what went wrong.
const FILE_NOT_READ: [u32; 8] = [
    // The language's `.loc` file, and its texts.
    0x80E3_8381,
    0x80E1_8010,
    // The fatal error's own font.
    crate::gfx::screenshot::JADE_UNREAD,
    // A sheet of a font, and the first sheet of the race's font.
    0x80E4_F010,
    0x80E4_8062,
    // A page's picture.
    0x8071_2345,
    // The installer's data, and its palette.
    0x80AF_7444,
    0x80AF_7445,
];

/// The missing file that the fatal error `code` is about: `last_file`, the last one the game
/// asked for and did not get, when the code is of a file that could not be read and the file is
/// not `there` (one that is there is damaged, or cannot be opened).
pub fn missing_file(
    code: u32,
    last_file: Option<&[u8]>,
    there: impl FnOnce(&[u8]) -> bool,
) -> Option<&[u8]> {
    if !FILE_NOT_READ.contains(&code) {
        return None;
    }
    last_file.filter(|path| !path.is_empty() && !there(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOC: u32 = 0x80E3_8381;

    #[test]
    fn a_file_that_is_not_there_is_named() {
        let path: &[u8] = b"files\\locale\\*.loc";
        assert_eq!(missing_file(LOC, Some(path), |_| false), Some(path));
    }

    #[test]
    fn a_file_that_is_there_is_not_missing() {
        assert_eq!(missing_file(LOC, Some(b"a"), |_| true), None);
    }

    #[test]
    fn another_error_does_not_blame_the_last_file() {
        let never = |_: &[u8]| -> bool { unreachable!("the file is not looked for") };
        assert_eq!(missing_file(0x8060_0902, Some(b"a"), never), None);
        assert_eq!(missing_file(LOC, None, never), None);
    }
}
