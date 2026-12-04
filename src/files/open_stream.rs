//! Opens a file as a buffered stream.
//!
//! Stores the mode in the stream, opens the file with `open_by_mode` and, if that worked, stores
//! the file and an empty buffer (position 0, 0 bytes). After a failure only the mode is stored.
//! Refuses what `open_by_mode` refuses.

use crate::errors::BadInput;
use crate::files::stream::Stream;
use rc2k_core::files::io::{Io, Mode};

/// The file `path` opened as `stream`; why it did not open, if it did not.
pub fn open_stream(stream: &mut Stream, path: &[u8], mode: Mode) -> Result<Io<()>, BadInput> {
    Ok(rc2k_core::files::io::open_stream(
        &mut crate::files::handle::GameFiles::new(),
        stream,
        path,
        mode,
    )?)
}
