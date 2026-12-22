//! Writes the game's kept options, `var\ral.dat`.
//!
//! The file is put together in the scratch block: "R5CI", 0, 0x50004, the time
//! (`clock::packed_local_time`), the 69 pieces of `saves::options_state` in the same order, taken
//! from the captured options, and "####"; then `files::write_file`. Refuses what `write_file`
//! refuses.

use crate::clock::packed_local_time::packed_local_time;
use crate::errors::Refused;
use crate::files::write_file::write_file_or_why;
use crate::owners::Owners;
use crate::saves::options_state::capture;

const HEAD_LEN: usize = 0x10;
/// The whole file's length.
fn file_len() -> usize {
    HEAD_LEN + rc2k_core::options::model::PIECES_LEN + 4
}

/// The file written; a write that fails is told (`saves::not_saved`) and the game goes on.
pub(super) fn save_options(o: Owners<'static>, path: &[u8]) -> Result<(), Refused> {
    // The file holds the game's own records, not those of mods that change play.
    crate::saves::game_records::as_the_game(o, || write_options(o, path))
}

fn write_options(o: Owners<'static>, path: &[u8]) -> Result<(), Refused> {
    let file = &o.system.work().files.buffer;
    let owned = capture(o)?.to_pieces();
    let pieces: Vec<&[u8]> = owned.iter().map(std::vec::Vec::as_slice).collect();
    let bytes = rc2k_core::saves::kept::options_file(packed_local_time(), &pieces);
    file.write_at(0, &bytes, "the scratch buffer")?;
    let data = file.read_at(0, file_len(), "the scratch buffer")?;
    if let Err(why) = write_file_or_why(path, &data)? {
        crate::saves::not_saved::tell(&crate::files::ansi_text(path), &why.to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The options file's bytes (time 0) from the stores' first values: a checksum fixed
    /// before the pieces became typed fields.
    #[test]
    fn options_file_bytes_are_unchanged() {
        let _lock = crate::test_support::test_lock();
        let owned = capture(crate::test_support::own::owners())
            .unwrap()
            .to_pieces();
        let refs: Vec<&[u8]> = owned.iter().map(Vec::as_slice).collect();
        let bytes = rc2k_core::saves::kept::options_file(0, &refs);
        let sum = rc2k_core::checksum::fnv1a(&bytes);
        assert_eq!((bytes.len(), sum), (file_len(), 2_461_667_189_847_992_428));
    }
}
