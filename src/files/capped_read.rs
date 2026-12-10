//! Reading the player's own files in `var` with a size cap. A settings or list file is a few
//! lines; a record file holds the tables of times: a file past its cap is refused with its
//! reason (as any other bad file is), never read whole.

use std::io::{Error, ErrorKind, Read};
use std::path::Path;

/// The most a settings or list file (`rc2k_mods.toml`'s neighbours, texture sets, HUD choices,
/// the options) may hold.
pub(crate) const MOST_SETTINGS_BYTES: u64 = 1 << 20;
/// The most a record file (the mods' best times) may hold.
pub(crate) const MOST_RECORDS_BYTES: u64 = 16 << 20;

/// The file's bytes, not more than `most`: an `InvalidData` error that names the cap when the
/// file is longer. A missing file is the system's `NotFound`, as `std::fs::read` gives it.
pub(crate) fn read_capped(path: &Path, most: u64) -> std::io::Result<Vec<u8>> {
    let file = std::fs::File::open(path)?;
    let mut bytes = Vec::new();
    // One byte more than the cap tells a file that is exactly the cap from one past it, whatever
    // its length says (a file may grow while it is read).
    file.take(most + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > most {
        return Err(Error::new(
            ErrorKind::InvalidData,
            format!("it is longer than the {most} bytes the game reads of it"),
        ));
    }
    Ok(bytes)
}

/// `read_capped` as text; bytes that are not text are `InvalidData`, as `read_to_string` says.
pub(crate) fn read_text_capped(path: &Path, most: u64) -> std::io::Result<String> {
    String::from_utf8(read_capped(path, most)?)
        .map_err(|_| Error::new(ErrorKind::InvalidData, "it is not text"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("rc2k_capped_{name}_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_file_up_to_its_cap_is_read_and_one_byte_more_is_refused_with_its_reason() {
        let dir = folder("cap");
        let path = dir.join("list.toml");
        std::fs::write(&path, vec![b'a'; 100]).unwrap();
        assert_eq!(read_capped(&path, 100).unwrap().len(), 100);
        let refused = read_capped(&path, 99).unwrap_err();
        assert_eq!(refused.kind(), ErrorKind::InvalidData);
        assert!(refused.to_string().contains("99 bytes"), "{refused}");
        assert_eq!(read_text_capped(&path, 100).unwrap().len(), 100);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_missing_file_stays_not_found_and_text_must_be_text() {
        let dir = folder("miss");
        let missing = read_capped(&dir.join("none"), 10).unwrap_err();
        assert_eq!(missing.kind(), ErrorKind::NotFound);
        let path = dir.join("bin");
        std::fs::write(&path, [0xff, 0xfe]).unwrap();
        assert_eq!(
            read_text_capped(&path, 10).unwrap_err().kind(),
            ErrorKind::InvalidData
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_caps_are_one_megabyte_for_settings_and_sixteen_for_records() {
        assert_eq!(MOST_SETTINGS_BYTES, 1_048_576);
        assert_eq!(MOST_RECORDS_BYTES, 16_777_216);
    }
}
