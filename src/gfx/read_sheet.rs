//! Two of the game's picture readers as Rust functions, for the sprite and font builder.
//! `read_sheet` is `gfx::read_sheet`: it zeroes the PCX header, reads the file's first 0x80 bytes
//! and goes by the planes: one to `read_pcx_indexed`, three to `gfx::read_pcx_24bit`, anything else
//! fails. `read_pcx_indexed` is `gfx::read_pcx_indexed`: `gfx::read_pcx_8bit` but for two things:
//! the picture flags become 0x100, so that the layout is of one byte a pixel, and what is stored is
//! the palette number itself.

use crate::errors::BadInput;
use crate::files::read_stream_byte::read_stream_byte;
use crate::files::stream::Stream;
use crate::gfx::lay_out_pcx::lay_out_pcx;
use crate::gfx::pcx::{HEADER_PLANES, on_stream, read_header, read_stream_header};
use crate::gfx::picture::{put_or_end, with_buffer};
use crate::gfx::picture_error::{PictureError, PictureFailure, was_read};
use crate::gfx::read_pcx_8bit::read_file_palette;
use crate::gfx::read_pcx_24bit::read_pcx_24bit;

/// The part between the open and the close.
fn read_rows(stream: &mut Stream, gfx: &crate::gfx::owner::Gfx) -> Result<(), PictureError> {
    let pictures = &gfx.pictures;
    read_file_palette(stream, gfx)?;
    read_stream_header(stream, gfx)?;
    pictures.picture.flags.set(0x100u32);
    lay_out_pcx(gfx)?;

    let (width, height, line_bytes): (u32, u32, u32) = (
        pictures.decoder.width.get(),
        pictures.decoder.height.get(),
        pictures.pcx.line_bytes.get(),
    );
    if height == 0 {
        return Err(BadInput("a PCX picture without rows").into());
    }
    let gap: u32 = pictures.decoder.row_gap.get();
    // The byte offset in the decoded buffer.
    let mut to = 0usize;
    // The byte a run repeats, and how much of the run is left.
    let (mut byte, mut run) = (0u8, 0u32);
    with_buffer(
        &pictures.buffers,
        pictures.decoder.pixels.get(),
        |pixels| -> Result<(), BadInput> {
            for _ in 0..height {
                // A line of no bytes still takes one turn.
                for column in 0..line_bytes.max(1) {
                    if run == 0 {
                        byte = read_stream_byte(stream)?.value();
                        run = 1;
                        if byte >= 0xC0 {
                            run = byte as u32 - 0xC0;
                            byte = read_stream_byte(stream)?.value();
                        }
                    }
                    if column < width {
                        put_or_end(pixels, to, &[byte]);
                        to = to.wrapping_add(1);
                    }
                    run = run.wrapping_sub(1);
                }
                to = to.wrapping_add(gap as usize);
            }
            Ok(())
        },
    )??;
    Ok(())
}

fn read_pcx_indexed(path: &[u8], gfx: &crate::gfx::owner::Gfx) -> Result<(), PictureError> {
    on_stream(path, |stream| read_rows(stream, gfx))
}

/// Reads the sheet; says why when it cannot.
fn read_sheet_or_why(path: &[u8], gfx: &crate::gfx::owner::Gfx) -> Result<(), PictureError> {
    read_header(path, gfx)?;
    match gfx.pictures.pcx.header.get(HEADER_PLANES) {
        1 => read_pcx_indexed(path, gfx),
        3 => read_pcx_24bit(path, gfx),
        _ => Err(PictureFailure::UnsupportedPlanes.into()),
    }
}

/// Returns whether the picture was read (a failure is logged, as a picture's is).
pub fn read_sheet(path: &[u8], gfx: &crate::gfx::owner::Gfx) -> Result<bool, BadInput> {
    was_read(read_sheet_or_why(path, gfx), path)
}
