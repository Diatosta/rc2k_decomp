//! A texture's replacement picture: a PNG or PCX of any size beside the original's name
//! (`tx0900.pcx` is replaced by `tx0900.hires.png` or `tx0900.hires.pcx`, in the same folder).
//!
//! The GPU renderer draws the replacement as it is (`render::hires`); the game keeps a copy at
//! its own texture's size, which is the original's picture when the original is there, and the
//! replacement shrunk when it is not. A replacement that cannot be read is shown as missing,
//! with a notice for the player, as the game's own pictures are.

use crate::errors::{BadInput, Refused};
use crate::gfx::load_picture_to_texture::TexturePicture;
use crate::gfx::texture_upload::Record;
use crate::render::hires::Replacement;
use rc2k_core::gfx::big_picture::{game_copy, replacement_names};
use rc2k_core::gfx::pixels::KEPT;
use std::sync::Arc;

/// What a replacement gives a texture's load.
pub struct Replaced {
    /// The game's copy, when there is no original to read.
    pub game: Option<TexturePicture>,
    /// The picture the GPU draws, when the renderer draws replacements.
    pub big: Option<Arc<Replacement>>,
}

/// The replacement for the picture file `original`, read as far as the load needs: `None` when
/// there is none (or replacements are off, or nothing wants it).
pub fn replacement_for(
    original: &[u8],
    texture: u32,
    gfx: &crate::gfx::owner::Gfx,
) -> Result<Option<Replaced>, Refused> {
    if !crate::render::hires::enabled() {
        return Ok(None);
    }
    let Some(names) = replacement_names(original) else {
        return Ok(None);
    };
    let mut found = None;
    for name in names {
        if crate::files::file_exists::file_exists(&name)? {
            found = Some(name);
            break;
        }
    }
    let Some(path) = found else {
        return Ok(None);
    };
    let wants_game = !crate::files::file_exists::file_exists(original)?;
    let wants_big = crate::render::hires::wanted();
    if !wants_game && !wants_big {
        return Ok(None);
    }
    let (size, ok) = crate::files::file_size::file_size(&path)?;
    let mut file = vec![0u8; size as usize];
    let read = crate::files::read_file::read_file_into(&path, &mut file, 0)?;
    if !ok || !read.ok || read.bytes_read != Some(size) {
        return damaged(&path, "the file cannot be read");
    }
    let replacement = match Replacement::new(file) {
        Ok(replacement) => replacement,
        Err(why) => return damaged(&path, why.0),
    };
    let picture = match replacement.decode() {
        Ok(picture) => picture,
        Err(why) => return damaged(&path, why.0),
    };
    crate::program_log::log(&format!(
        "gfx: texture {texture:#x} has a replacement picture {} x {}",
        replacement.width, replacement.height
    ));
    let game = if wants_game {
        Some(put_game_copy(&picture, texture, gfx)?)
    } else {
        None
    };
    Ok(Some(Replaced {
        game,
        big: wants_big.then(|| Arc::new(replacement)),
    }))
}

fn damaged(path: &[u8], why: &str) -> Result<Option<Replaced>, Refused> {
    let name = crate::error_dialog::file_name(path);
    crate::program_log::log(&format!("gfx: the picture {name} cannot be used: {why}"));
    crate::error_dialog::notice_once(
        &name,
        &crate::error_dialog::text_with(rc2k_core::strings::own::id::BAD_PICTURE, &name),
    );
    Ok(None)
}

/// The replacement made into the game's picture of `texture`, in the picture buffer.
fn put_game_copy(
    picture: &rc2k_core::gfx::big_picture::BigPicture,
    texture: u32,
    gfx: &crate::gfx::owner::Gfx,
) -> Result<TexturePicture, Refused> {
    let record = Record::of(texture, gfx)?;
    let (width, height) = (record.get().width, record.get().height);
    let copy = game_copy(picture, width, height, record.keeps_alpha());
    let pictures = &gfx.pictures;
    if !crate::gfx::picture::has_picture(pictures) {
        return Err(BadInput("no picture buffer").into());
    }
    crate::gfx::picture::set_size(
        pictures,
        rc2k_core::gfx::picture_size::rows_following(width, height),
    );
    let bytes =
        |pixels: &[u32]| -> Vec<u8> { pixels.iter().flat_map(|p| p.to_le_bytes()).collect() };
    let colours = bytes(&copy.colours);
    let second = copy.second.as_deref().map(bytes);
    crate::gfx::picture::with_picture(pictures, |buffer| {
        let placed = crate::gfx::picture::put(buffer, 0, &colours)
            && second
                .as_deref()
                .is_none_or(|second| crate::gfx::picture::put(buffer, KEPT, second));
        placed.then_some(())
    })?
    .ok_or(BadInput("a texture bigger than the picture buffer's room"))?;
    Ok(TexturePicture {
        texture,
        pixels: pictures.picture.buffer.get(),
        width,
        height,
    })
}
