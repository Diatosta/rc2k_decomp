//! `scene::load_texture_picture`: loads a numbered picture into a system texture.
//!
//! A picture is `tx<number>.pcx`, four decimal digits, and with it goes the picture numbered
//! one higher (by the look of it its transparency). The folder is by the number: `files\a`
//! under 900, `files\m` for 900 and 901, `files\a` up to 999, `files\b` up to 1999,
//! `files\g\frnt` up to 2999, else `files\s\extr`. The digits are written into all six names
//! and into five of the six second names (the `files\s\extr` one keeps its `xxxx`; and the
//! `files\m` name gets its third digit twice: slips of the 1999 code, kept).
//!
//! For a picture 1000 .. 1999 of a car (the texture less kind 0x100's first texture, over 8, is
//! a car's number under `RaceView::race_cars`): "carnum `<n>` grav `<g>`" is logged, g being
//! `RaceVars.car_tyres[0][car]`; with g at 3 or more and the file there, the picture is taken
//! from `files\b\gravel` instead, and its second name logged.
//!
//! A mod's car with a model of its own names the pictures that take the place of its own on such tyres
//! (`gravel_pictures` of its file): then the other picture is read, as if it were the one asked for.
//!
//! A PNG beside the file, or a PCX bigger than the texture (`gfx::replacement_picture`), is the
//! texture's big picture for the GPU, and its shrunk copy is the game's picture.
//!
//! Then the picture is read for the texture with the name and the second name
//! (`gfx::load_picture_to_texture::read_picture_for_texture`) and returned; the one caller,
//! `scene::load_changed_texture_picture`, uploads it.
//!
//! The digits, the names, the folder and the gravel rule are in the core crate
//! (`rc2k_core::scene::pictures`).

use crate::errors::{BadInput, Refused};
use crate::gfx::load_picture_to_texture::{TexturePicture, read_picture_for_texture};
use crate::gfx::texture_upload::{Record, ready_picture};
use crate::logfile::log_int::log_int;
use rc2k_core::programs::sheets::{CANVAS, Image, render, sources};
use std::collections::HashMap;
use std::sync::Arc;

// ---- game data ----

use crate::logfile::log_write::log_nul;
use rc2k_core::race::stage_objects::CAR_PICTURE_KINDS;
use rc2k_core::scene::pictures::{GRAVEL, folder, names, picture_car, takes_gravel, texture_car};

/// The six folders' picture names and second names with the picture's number in them.
fn write_names(course: &crate::race::owner_course::Course, number: u32) -> Result<(), BadInput> {
    let mut paths = course.level_paths_mut();
    for ((name, second_name, at), (first, second)) in
        paths.picture_names_mut().into_iter().zip(names(number))
    {
        write_digits(name, at, &first)?;
        if let Some(second) = second {
            write_digits(second_name, at, &second)?;
        }
    }
    Ok(())
}

/// `digits` written into the name from byte `at` on.
fn write_digits(name: &mut [u8], at: usize, digits: &[u8]) -> Result<(), BadInput> {
    name.get_mut(at..at + digits.len())
        .ok_or(BadInput("a picture's file number past its name"))?
        .copy_from_slice(digits);
    Ok(())
}

/// The names of the two files `load_texture_picture` opens for picture `number` (the picture and
/// its second one), not a car's gravel picture.
pub fn picture_file_names(
    course: &crate::race::owner_course::Course,
    number: u32,
) -> Result<(Vec<u8>, Vec<u8>), BadInput> {
    write_names(course, number)?;
    let paths = course.level_paths();
    let (name, second) = paths.picture_names()[folder(number, false)];
    Ok((
        name.text("a texture folder")?,
        second.text("a texture folder's second name")?,
    ))
}

/// The size (width, height) of picture `number`'s file, as `load_texture_picture` reads it for a
/// texture of the course (not a car's gravel picture); `None` when it cannot be read or is no PCX.
pub fn picture_size(
    course: &crate::race::owner_course::Course,
    number: u32,
) -> Result<Option<(u32, u32)>, BadInput> {
    use rc2k_core::scene::pictures::{PCX_HEAD, pcx_size};
    write_names(course, number)?;
    let path = course.level_paths().picture_names()[folder(number, false)]
        .0
        .text("a texture folder")?;
    let mut head = [0u8; PCX_HEAD];
    let read = crate::files::read_whole_file::read_whole_file_len(&path, &mut head)?;
    Ok(pcx_size(&head[..read]))
}

/// The tyre number of the race's car `car`: eight cars have one, and the car is under the race's cars,
/// which every write holds to eight (`init_texture_levels` holds them again at each stage).
fn tyre_of(shared: &crate::race::owner_shared::RaceShared, car: u32) -> Result<u32, BadInput> {
    let tyres = shared.vars().car_tyres;
    let tyre = tyres.get(car as usize).copied();
    tyre.ok_or(BadInput("a car past the eight tyre switches"))
}

/// The picture to read in place of `number` for a race car of a model of its own on gravel or snow tyres;
/// none for any other picture, other tyres, or a car that has no other for it.
fn own_gravel_picture(
    shared: &crate::race::owner_shared::RaceShared,
    scene: &crate::scene::owner::Scene,
    number: u32,
    texture: u32,
) -> Result<Option<u32>, BadInput> {
    // A car may wear a pack's picture too, so any number a mod's picture can have is looked at.
    if number < *rc2k_core::mods::added::PICTURE_NUMBERS.start() {
        return Ok(None);
    }
    let first = scene.textures.first_textures()[CAR_PICTURE_KINDS];
    let Some(car) = texture_car(texture, first, shared.view().race_cars) else {
        return Ok(None);
    };
    if !takes_gravel(tyre_of(shared, car)?) {
        return Ok(None);
    }
    let kind = shared.vars().race_car_kinds[car as usize];
    let own = crate::race::active_cars::active()
        .own_cars()
        .find_map(|(n, own)| (n == kind).then_some(own));
    Ok(own.and_then(|own| own.gravel_picture(number)))
}

// Logic: `rc2k_core::scene::pictures`
pub fn load_texture_picture(
    race: &'static crate::race::owner::Race,
    gfx: &crate::gfx::owner::Gfx,
    number: u32,
    texture: u32,
    scene: &crate::scene::owner::Scene,
    system: &crate::system::owner::System,
) -> Result<
    (
        TexturePicture,
        Option<std::sync::Arc<crate::render::hires::Replacement>>,
    ),
    Refused,
> {
    let (course, shared) = (&race.course, &race.shared);
    // A built course's fade picture is made of others.
    let kind = scene.texture_places().texture_of[texture as usize];
    if let Some(sheet) = crate::race::program_course::sheet(number, kind) {
        // A picture a built course makes of other pictures: a fade between two stages' textures.
        // The pictures it mixes are read as any texture picture is and made ready for the texture
        // (its alpha made, graded: `gfx::texture_upload::ready_picture`), once each for all the
        // sheets; the sheet's pixels are mixed from them (`rc2k_core::programs::sheets`) and put
        // in the picture buffer, to be uploaded as they are (the picture is `ready`).
        let mut images: HashMap<u32, Arc<Image>> = HashMap::new();
        for picture in sources(&sheet) {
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
            render(&sheet, |picture| images.get(&picture).map(|image| &**image)).map_err(|e| {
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
        let made = TexturePicture {
            texture,
            pixels: buffer,
            width,
            height,
            ready: true,
        };
        return Ok((made, None));
    }
    // The van of a service area's picture may have a picture of its own.
    if let Some(file) = crate::race::car_picture::service::van_sheet(number) {
        let replaced =
            crate::gfx::replacement_picture::replacement_from(file, "the van", texture, gfx)?;
        return Ok((replaced.game, replaced.big));
    }
    let number = own_gravel_picture(shared, scene, number, texture)?.unwrap_or(number);
    write_names(course, number)?;
    // The names as the numbers just made them: copied, so no borrow is held while files are read.
    let paths = course.level_paths().clone();
    let mut gravel_chosen = false;
    let car = picture_car(
        number,
        texture,
        || scene.textures.first_textures()[CAR_PICTURE_KINDS],
        || shared.view().race_cars,
    );
    if let Some(car) = car {
        log_nul(b"carnum", false, 1);
        log_int(car as i32, false, 1);
        log_nul(b"grav", false, 1);
        let gravel = tyre_of(shared, car)?;
        log_int(gravel as i32, false, 1);
        if takes_gravel(gravel)
            && crate::files::file_exists::file_exists(
                &paths.picture_names()[GRAVEL].0.text("a texture folder")?,
            )?
        {
            gravel_chosen = true;
            log_nul(
                &paths.picture_names()[GRAVEL].1.text("a folder's name")?[..],
                false,
                1,
            );
        }
    }
    let (name, second) = paths.picture_names()[folder(number, gravel_chosen)];
    let mut big = None;
    // A PNG beside the file, or a PCX bigger than the texture (`gfx::replacement_picture`): the
    // GPU draws it as it is, and the game's copy is made from it.
    let picture = match crate::gfx::replacement_picture::replacement_for(
        &name.text("a texture folder")?,
        &second.text("a texture folder's second name")?,
        texture,
        gfx,
    )? {
        Some(replaced) => {
            big = replaced.big;
            replaced.game
        }
        None => read_picture_for_texture(Some(name), Some(second), texture, gfx, system)?,
    };
    Ok((picture, big))
}
