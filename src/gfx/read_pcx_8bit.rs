//! Decodes a PCX file of one plane, 8 bits a pixel with a palette, into the picture buffer as
//! 32-bit pixels.
//! Opens the file as the stream `stream`; reads the palette, the last 0x300 bytes of the file, with
//! a seek and a plain read on the stream's file, and seeks back to the start; reads the header
//! through the stream; sets the picture flags to 0x800 and calls `lay_out_pcx`. Then the rows: for
//! each of the row's bytes (the header's count, which may be more than the width) the next palette
//! number, whose dword is stored if the byte is within the decoded width. A run goes on across the
//! end of a row. After a row the destination moves on by the row gap. What `read_stream_byte` says
//! about the end of the file is not looked at: a file that ends early is filled up with palette
//! entry 0. It fails if the open, a seek, the palette's read, the header's read or the close fails.
//! A count byte of 0xC0, a run of none, makes a run of 2^32: the rest of the picture. Refuses a
//! decoded height of 0 and what `open_stream` refuses.

use crate::errors::BadInput;
use crate::files::handle::{FileId, read_slice, seek};
use crate::files::read_stream_byte::{ByteRead, read_stream_byte};
use crate::files::stream::Stream;
use crate::gfx::lay_out_pcx::lay_out_pcx;
use crate::gfx::pcx::{FILE_PALETTE_LEN, on_stream, read_stream_header};
use crate::gfx::picture::{put, with_buffer};
use crate::gfx::picture_error::{PictureError, PictureFailure};

/// The file's palette read with a seek and a plain read on the stream's file, and the file back
/// at the start; fails when one of them does.
pub(super) fn read_file_palette(
    stream: &Stream,
    gfx: &crate::gfx::owner::Gfx,
) -> Result<(), PictureError> {
    let worked = stream.file.is_some_and(|file| {
        seek(file, -(FILE_PALETTE_LEN as i32), 2).is_some()
            && read_palette(file, &gfx.pictures.pcx.file_palette)
            && seek(file, 0, 0).is_some()
    });
    if worked {
        Ok(())
    } else {
        Err(PictureFailure::PaletteUnreadable.into())
    }
}

/// The palette's bytes read from `file` into `palette` (those the file has): whether the read
/// worked.
fn read_palette(
    file: FileId,
    palette: &crate::memory::plain_buffer::PlainBuffer<FILE_PALETTE_LEN>,
) -> bool {
    let mut bytes = [0u8; FILE_PALETTE_LEN];
    let (got, ok) = read_slice(file, &mut bytes);
    for (k, &b) in bytes[..got as usize].iter().enumerate() {
        palette.set(k, b);
    }
    ok
}

/// The part between the open and the close.
fn read_rows(stream: &mut Stream, gfx: &crate::gfx::owner::Gfx) -> Result<(), PictureError> {
    let pictures = &gfx.pictures;
    read_file_palette(stream, gfx)?;
    read_stream_header(stream, gfx)?;
    pictures.picture.flags.set(0x800u32);
    let layout = lay_out_pcx(gfx)?;
    let palette: [u32; 256] = pictures.decoder.palette();
    // A pixel past the buffer (a header that claims more than the buffer holds) is skipped and
    // refused after the decode: the file is damaged.
    let past = std::cell::Cell::new(false);
    with_buffer(&pictures.buffers, pictures.decoder.pixels.get(), |pixels| {
        rc2k_core::gfx::pcx::decode_8bit(
            &layout,
            &palette,
            || read_stream_byte(stream).map(ByteRead::value),
            |to, pixel| {
                if !put(pixels, to as usize, &pixel.to_le_bytes()) {
                    past.set(true);
                }
            },
        )
    })??
    .ok_or(BadInput("a PCX picture without rows"))?;
    if past.get() {
        return Err(BadInput("a decoded pixel past the picture buffer").into());
    }
    Ok(())
}

pub(super) fn read_pcx_8bit(path: &[u8], gfx: &crate::gfx::owner::Gfx) -> Result<(), PictureError> {
    on_stream(path, |stream| read_rows(stream, gfx))
}
