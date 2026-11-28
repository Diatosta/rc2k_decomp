//! A PCX file: a header of 0x80 bytes (+4 .. +0xA the picture's left, top, right and bottom as
//! words; +0x41 the number of planes, 1 or 3; +0x42 the bytes of one plane of one row as a word),
//! then the rows, run-length coded: a byte of 0xC0 or more is a count (less 0xC0) for the byte
//! after it, any other byte stands for itself. With one plane a byte is a palette number and the
//! palette, 0x300 bytes, is the end of the file.

use crate::files::stream::Stream;
use crate::gfx::picture_error::{PictureError, PictureFailure};
use crate::memory::plain_buffer::PlainBuffer;
use std::cell::Cell;

pub const HEADER_LEN: usize = 0x80;
pub(super) const HEADER_PLANES: usize = 0x41;
pub(super) const FILE_PALETTE_LEN: usize = 0x300;

/// The PCX file being decoded.
pub struct Pcx {
    /// The picture's width, as the header says.
    pub file_width: Cell<u32>,
    /// Its height.
    pub file_height: Cell<u32>,
    pub line_bytes: Cell<u32>,
    pub planes: Cell<u32>,
    /// The header as read from the file, 0x80 bytes.
    pub header: PlainBuffer<HEADER_LEN>,
    /// The palette as read from the file, three bytes an entry.
    pub file_palette: PlainBuffer<FILE_PALETTE_LEN>,
    /// The biggest picture that is taken.
    pub limit: Cell<PictureLimit>,
}

/// The biggest picture a PCX file may hold, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PictureLimit {
    pub width: u32,
    pub height: u32,
}

impl PictureLimit {
    /// What a picture file is taken up to unless a caller sets another: 800 x 600.
    pub const SCREEN: PictureLimit = PictureLimit {
        width: 0x320,
        height: 0x258,
    };
}

impl Pcx {
    pub const fn new() -> Self {
        Pcx {
            file_width: Cell::new(0),
            file_height: Cell::new(0),
            line_bytes: Cell::new(0),
            planes: Cell::new(0),
            header: PlainBuffer::new([0; HEADER_LEN]),
            file_palette: PlainBuffer::new([0; FILE_PALETTE_LEN]),
            limit: Cell::new(PictureLimit::SCREEN),
        }
    }
}

/// The header zeroed and the file's first 0x80 bytes read into it (`files::read_file`); fails
/// when the file is missing or the read does not work.
pub fn read_header(path: &[u8], gfx: &crate::gfx::owner::Gfx) -> Result<(), PictureError> {
    let mut header = [0u8; HEADER_LEN];
    let read = crate::files::read_file::read_file_into(path, &mut header, 0)?;
    gfx.pictures.pcx.header.write(&header);
    if read.ok {
        Ok(())
    } else if read.bytes_read.is_none() {
        Err(PictureFailure::Missing.into())
    } else {
        Err(PictureFailure::HeaderUnreadable.into())
    }
}

/// The header read through `stream` (`files::read_stream_block`); fails when the read does not
/// work. The bytes past a short read stay as they were.
pub(super) fn read_stream_header(
    stream: &mut Stream,
    gfx: &crate::gfx::owner::Gfx,
) -> Result<(), PictureError> {
    let pictures = &gfx.pictures;
    let mut header = pictures.pcx.header.read();
    let failed = crate::files::read_stream_block::read_stream_block(stream, &mut header)?.1;
    pictures.pcx.header.write(&header);
    if failed {
        return Err(PictureFailure::HeaderUnreadable.into());
    }
    Ok(())
}

/// `path` opened as the stream (mode 0), `rows` run on it, the stream closed; fails when any of
/// the three does.
pub(super) fn on_stream(
    path: &[u8],
    rows: impl FnOnce(&mut Stream) -> Result<(), PictureError>,
) -> Result<(), PictureError> {
    use crate::files::{close_stream::close_stream, open_stream::open_stream};
    crate::files::stream::with_stream(|stream| {
        if let Err(failure) = open_stream(stream, path, rc2k_core::files::io::Mode::Read)? {
            // The system's reason is logged here: `picture_error::was_read` logs every failure
            // but this one, which it takes for a file that is not there.
            crate::files::log_failure("opening the picture", path, &failure);
            return Err(PictureFailure::Missing.into());
        }
        let rows = rows(stream);
        let closed = close_stream(stream)?;
        rows?;
        closed.map_err(|failure| {
            crate::files::log_failure("closing the picture", path, &failure);
            PictureFailure::CloseFailed.into()
        })
    })
}

#[cfg(test)]
impl Pcx {
    /// Every value of the record, in field order: what a test keeps to put back.
    pub fn values(&self) -> Vec<u32> {
        let mut out = vec![
            self.file_width.get(),
            self.file_height.get(),
            self.line_bytes.get(),
            self.planes.get(),
            self.limit.get().width,
            self.limit.get().height,
        ];
        out.extend(self.header.read().iter().map(|&b| u32::from(b)));
        out.extend(self.file_palette.read().iter().map(|&b| u32::from(b)));
        out
    }

    /// The values `values` returned put back.
    pub fn set_values(&self, values: &[u32]) {
        let mut values = values.iter().copied();
        let mut next = || values.next().expect("a value kept for every field");
        self.file_width.set(next());
        self.file_height.set(next());
        self.line_bytes.set(next());
        self.planes.set(next());
        let width = next();
        self.limit.set(PictureLimit {
            width,
            height: next(),
        });
        self.header.write(&std::array::from_fn(|_| next() as u8));
        self.file_palette
            .write(&std::array::from_fn(|_| next() as u8));
    }
}
