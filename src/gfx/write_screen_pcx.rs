//! Writes the locked surface as a 24-bit PNG file (an older version wrote PCX). The
//! file is `name` when set, else the next screenshot in `savedata\snapshot\`: one more than the
//! highest `NNN.png` already there, or the lowest free number once `999.png` is there, so no
//! picture is written over (with all thousand there none is written, and the player is told).
//!
//! Kept as the game's screenshots had it: a 16-bit pixel goes into the low half of the running
//! value, whose upper half the conversion gets as it was, and pixels of other sizes are not
//! read (the last value is used). Refuses what `open_stream` refuses.

use crate::errors::{BadInput, Refused};
use crate::files::search::DIRECTORY;
use crate::files::stream::with_stream;
use crate::files::write_stream_block::write_stream_all;
use rc2k_core::race::viewer::SNAPSHOT_NUMBERS;

/// The folder every screenshot goes into (the key's and the replay viewer's snapshot button).
pub const SNAPSHOT_FOLDER: &[u8] = b"savedata\\snapshot";

/// Makes the screenshots' folder when it is not there yet (a failure shows when the file is
/// opened).
pub fn make_snapshot_folder() {
    let _ = std::fs::create_dir_all(crate::files::host_path(SNAPSHOT_FOLDER));
}

/// Which numbers the `NNN.png` files in the screenshots' folder have.
fn taken_snapshot_numbers() -> [bool; SNAPSHOT_NUMBERS] {
    let mut pattern = SNAPSHOT_FOLDER.to_vec();
    pattern.extend_from_slice(b"\\???.png");
    let mut taken = [false; SNAPSHOT_NUMBERS];
    if crate::files::search::first(&pattern, DIRECTORY) {
        loop {
            let name = crate::files::search::found_name();
            if let Some(number) =
                rc2k_core::race::viewer::snapshot_number(|n| name.get(n).copied().unwrap_or(0))
            {
                taken[number as usize] = true;
            }
            if !crate::files::search::next(DIRECTORY) {
                break;
            }
        }
    }
    crate::files::search::close();
    taken
}

/// The next screenshot's path: a number no picture in the folder has; none when the folder holds
/// all thousand.
fn next_snapshot_path() -> Option<Vec<u8>> {
    make_snapshot_folder();
    let next = rc2k_core::race::viewer::free_snapshot_number(&taken_snapshot_numbers())?;
    let mut path = SNAPSHOT_FOLDER.to_vec();
    path.extend_from_slice(format!("\\{next:03}.png").as_bytes());
    Some(path)
}

/// Whether it worked. `name` is the file's path without its NUL, or None for the next numbered
/// screenshot. `to_photos`: a picture written is also added to the phone's photo library
/// (the screenshots; not the replay's picture sequence).
pub fn write_screen_pcx(
    name: Option<&[u8]>,
    to_photos: bool,
    gfx: &crate::gfx::owner::Gfx,
    system: &crate::system::owner::System,
) -> Result<bool, Refused> {
    // A frame the GPU holds (a race, a replay's view, a 3D menu) is not in the canvas yet: the
    // picture would be the canvas's key colour where the 3D is.
    if let Some(screen) = crate::draw_calls::fans::noted::screen(&system.session.screen.copied()) {
        crate::render::bring_back(&screen);
    }
    let path = match name {
        Some(name) => name.to_vec(),
        None => match next_snapshot_path() {
            Some(path) => path,
            None => {
                crate::saves::not_saved::tell(
                    "savedata/snapshot/NNN.png",
                    "the folder holds 000.png to 999.png: none is written over",
                );
                return Ok(false);
            }
        },
    };
    with_stream(|stream| {
        if let Err(failure) = crate::files::open_stream::open_stream(
            stream,
            &path,
            rc2k_core::files::io::Mode::Create,
        )? {
            crate::files::log_failure("opening the screenshot", &path, &failure);
            return Ok(false);
        }
        let mut ok = match picture(gfx, system)? {
            Some(png) => {
                let written = write_stream_all(stream, &png)?;
                if let Err(failure) = &written {
                    crate::files::log_failure("writing the screenshot", &path, failure);
                }
                let written = written.is_ok();
                // The browser keeps no file the player can reach: the picture is also handed
                // over as a download.
                #[cfg(web)]
                if written {
                    crate::platform::ffi::web::download(
                        &String::from_utf8_lossy(&path),
                        &png,
                        "image/png",
                    );
                }
                written
            }
            None => false,
        };
        let closed = crate::files::close_stream::close_stream(stream)?;
        if let Err(failure) = &closed {
            crate::files::log_failure("closing the screenshot", &path, failure);
        }
        ok = ok && closed.is_ok();
        Ok(ok)
    })
    .inspect(|&written| {
        if written && to_photos {
            crate::platform::ffi::photo_library::add(&crate::files::host_path(&path));
        }
    })
}

/// The surface as a PNG file's bytes.
fn picture(
    gfx: &crate::gfx::owner::Gfx,
    system: &crate::system::owner::System,
) -> Result<Option<Vec<u8>>, Refused> {
    let rows = crate::gfx::rows::Rows::surface(gfx)?;
    // The running value the conversion carries from pixel to pixel.
    let mut carried: u32 = 0x80;
    let mut rgb = Vec::new();
    let width = gfx.drawing.draw_surface.width.get();
    if rows.count() == 0 {
        return Err(BadInput("a surface without rows").into());
    }
    for y in 0..rows.count() {
        let format =
            crate::gfx::pixel_format::layout(system, gfx, gfx.drawing.draw_surface.format.get())?;
        // The row's pixels (none for other sizes).
        let bits = gfx.drawing.draw_surface.bits_per_pixel.get();
        let pixels = match bits {
            0x10 => rows.read(y, 0, 2 * width as usize, "the surface")?,
            0x20 => rows.read(y, 0, 4 * width as usize, "the surface")?,
            _ => Vec::new(),
        };
        let planes = rc2k_core::gfx::pcx::screen_planes(width, &mut carried, &mut |x, carried| {
            let x = x as usize;
            match bits {
                0x10 => crate::gfx::pixel_to_components::pixel_to_components(
                    &format,
                    carried & 0xFFFF_0000
                        | u16::from_le_bytes([pixels[2 * x], pixels[2 * x + 1]]) as u32,
                ),
                0x20 => crate::gfx::pixel_to_components::pixel_to_components(
                    &format,
                    u32::from_le_bytes([
                        pixels[4 * x],
                        pixels[4 * x + 1],
                        pixels[4 * x + 2],
                        pixels[4 * x + 3],
                    ]),
                ),
                _ => carried,
            }
        });
        let w = width as usize;
        for x in 0..w {
            rgb.extend_from_slice(&[planes[x], planes[w + x], planes[2 * w + x]]);
        }
    }
    Ok(Some(rc2k_core::gfx::png_write::encode_rgb(
        width,
        rows.count(),
        &rgb,
    )?))
}
