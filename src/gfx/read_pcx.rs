//! Decodes a PCX file into the picture buffer.
//! Zeroes the header (`header`, 0x80 bytes) and reads the file's first 0x80 bytes into it with
//! `files::read_file`; then by the header's number of planes: 1 goes to `read_pcx_8bit`, 3 to
//! `read_pcx_24bit` (each opens the file again), anything else is a failure. Refuses what
//! `read_file` and the readers refuse.

use crate::gfx::pcx::read_header;
use crate::gfx::picture_error::{PictureError, PictureFailure};
use crate::gfx::read_pcx_8bit::read_pcx_8bit;
use crate::gfx::read_pcx_24bit::read_pcx_24bit;

/// Decodes the picture; says why when it cannot.
pub fn read_pcx(path: &[u8], gfx: &crate::gfx::owner::Gfx) -> Result<(), PictureError> {
    read_header(path, gfx)?;
    use rc2k_core::gfx::pcx::{Kind, kind};
    match kind(&gfx.pictures.pcx.header.read()) {
        Some(Kind::Palette) => read_pcx_8bit(path, gfx),
        Some(Kind::Planes) => read_pcx_24bit(path, gfx),
        None => Err(PictureFailure::UnsupportedPlanes.into()),
    }
}
