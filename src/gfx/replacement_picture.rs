//! A texture's big picture: the file the game loads for it is a picture of any size, or a PNG
//! (`TX0900.png`, with its own alpha) stands beside or instead of the PCX (`TX0900.pcx`); the PNG
//! wins when both are there.
//!
//! A file bigger than the texture is the big picture: the GPU renderer draws it as it is
//! (`render::hires`) and the game keeps a copy shrunk to the texture's own size. A PCX of the
//! texture's size or less is the game's usual load, byte for byte as before. A PNG of any size is
//! read here (the game's own PNG reader takes no alpha), its copy at the texture's size. A file
//! that cannot be read is shown as missing, with a notice for the player, as the game's own
//! pictures are.

use crate::errors::{BadInput, Refused};
use crate::gfx::load_picture_to_texture::TexturePicture;
use crate::gfx::texture_upload::Record;
use crate::render::hires::Replacement;
use rc2k_core::gfx::big_picture::{game_copy, is_bigger, png_name, size_of};
use rc2k_core::gfx::pixels::KEPT;
use std::sync::Arc;

/// What a texture's load takes from a file the game's own reader does not take.
pub struct Replaced {
    /// The game's copy, at the texture's size.
    pub game: TexturePicture,
    /// The big picture the GPU draws, when the file is bigger than the texture and the renderer
    /// draws big pictures.
    pub big: Option<Arc<Replacement>>,
}

/// The file at `path` (a size of 0 and `None` when it cannot be read).
fn read_all(path: &[u8]) -> Result<Option<Vec<u8>>, Refused> {
    let (size, ok) = crate::files::file_size::file_size(path)?;
    let mut file = vec![0u8; size as usize];
    let read = crate::files::read_file::read_file_into(path, &mut file, 0)?;
    Ok((ok && read.ok && read.bytes_read == Some(size)).then_some(file))
}

/// The picture for `texture` from the PNG beside `original`, or from `original` when it is a
/// PCX bigger than the texture; `None` when the game's usual load is to be made.
pub fn replacement_for(
    original: &[u8],
    texture: u32,
    gfx: &crate::gfx::owner::Gfx,
) -> Result<Option<Replaced>, Refused> {
    let record = Record::of(texture, gfx)?;
    let size = (record.get().width, record.get().height);
    let png = match png_name(original) {
        Some(name) if crate::files::file_exists::file_exists(&name)? => Some(name),
        _ => None,
    };
    let path = match png {
        Some(png) => png,
        None => {
            // A PCX is looked at in its head first: most are the texture's size.
            if !crate::files::file_exists::file_exists(original)? {
                return Ok(None);
            }
            let mut head = [0u8; 0x100];
            let read = crate::files::read_file::read_file_into(original, &mut head, 0)?;
            let got = read.bytes_read.unwrap_or(0).min(0x100) as usize;
            match size_of(&head[..got]) {
                Ok((width, height)) if is_bigger(width, height, size) => original.to_vec(),
                _ => return Ok(None),
            }
        }
    };
    let Some(file) = read_all(&path)? else {
        return damaged(&path, "the file cannot be read");
    };
    let replacement = match Replacement::new(file) {
        Ok(replacement) => replacement,
        Err(why) => return damaged(&path, why.0),
    };
    let picture = match replacement.decode() {
        Ok(picture) => picture,
        Err(why) => return damaged(&path, why.0),
    };
    let bigger = is_bigger(replacement.width, replacement.height, size);
    if bigger {
        crate::program_log::log(&format!(
            "gfx: texture {texture:#x} has a big picture {} x {}",
            replacement.width, replacement.height
        ));
    }
    let game = put_game_copy(&picture, texture, gfx)?;
    Ok(Some(Replaced {
        game,
        big: (bigger && crate::render::hires::wanted()).then(|| Arc::new(replacement)),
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
