//! `scene::load_blend_sheet`: a picture a built course makes of other pictures (a fade).
//!
//! The pictures a sheet mixes (`rc2k_core::programs::sheets`) are read as any texture picture is
//! and made ready for the texture (its alpha made, graded: `gfx::texture_upload::ready_picture`),
//! once each for all the sheets; the sheet's pixels are mixed from them and put in the picture
//! buffer, to be uploaded as they are (the picture is `ready`).

use crate::errors::{BadInput, Refused};
use crate::gfx::load_picture_to_texture::TexturePicture;
use crate::gfx::texture_upload::{Record, ready_picture};
use crate::scene::load_texture_picture::load_texture_picture;
use rc2k_core::programs::sheets::{CANVAS, Image, render, sources};
use rc2k_program::built::Sheet;
use std::collections::HashMap;
use std::sync::Arc;

/// The sheet's picture, made for `texture`.
pub fn load_blend_sheet(
    race: &'static crate::race::owner::Race,
    gfx: &crate::gfx::owner::Gfx,
    sheet: &Sheet,
    texture: u32,
    scene: &crate::scene::owner::Scene,
    system: &crate::system::owner::System,
) -> Result<TexturePicture, Refused> {
    let mut images: HashMap<u32, Arc<Image>> = HashMap::new();
    for picture in sources(sheet) {
        // A picture the sheets mix, read for `texture` and made ready, or as it was kept when an
        // earlier sheet read it. Another size than a texture's own (256 or less, square) is refused.
        let record = Record::of(texture, gfx)?;
        let key = {
            let r = record.get();
            (picture, record.keeps_alpha(), r.format)
        };
        let image = if let Some(kept) = crate::race::program_course::cached_source(key) {
            kept
        } else {
            let (read, _) = load_texture_picture(race, gfx, picture, texture, scene, system)?;
            let (width, height) = (read.width as usize, read.height as usize);
            if width == 0 || height == 0 || width > CANVAS || height > CANVAS {
                return Err(
                    BadInput("a picture of a texture fade is larger than a texture").into(),
                );
            }
            ready_picture(&record, read.pixels, read.width, read.height, gfx)?;
            let pixels = crate::gfx::picture::read_bytes(
                &gfx.pictures.buffers,
                read.pixels,
                0,
                width * height * 4,
            )?;
            let image = Arc::new(Image {
                width,
                height,
                pixels,
            });
            crate::race::program_course::keep_source(key, image.clone());
            image
        };
        images.insert(picture, image);
    }
    let pixels =
        render(sheet, |picture| images.get(&picture).map(|image| &**image)).map_err(|e| {
            crate::program_log::log(&format!(
                "race::program_course: the fade picture {} could not be made: {}",
                sheet.picture, e.0
            ));
            BadInput("a texture fade's picture could not be made")
        })?;
    // The picture buffer as an empty texture picture has it, the sheet written over it.
    let (buffer, width, height, _) =
        crate::gfx::read_texture_picture::read_texture_picture(None, gfx, system)?;
    if (width as usize, height as usize) != (CANVAS, CANVAS) {
        return Err(BadInput("a picture buffer that is not a sheet's size").into());
    }
    crate::gfx::picture::write_bytes(&gfx.pictures.buffers, buffer, 0, &pixels)?;
    Ok(TexturePicture {
        texture,
        pixels: buffer,
        width,
        height,
        ready: true,
    })
}
