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
use crate::logfile::log_int::log_int;

// ---- game data ----

use crate::logfile::log_write::log_nul;
use rc2k_core::scene::pictures::{GRAVEL, folder, names, picture_car, takes_gravel};

/// The six folders' picture names and second names with the picture's number in them.
fn write_names(
    course: &'static crate::race::owner_course::Course,
    number: u32,
) -> Result<(), BadInput> {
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
        let made = crate::scene::load_blend_sheet::load_blend_sheet(
            race, gfx, &sheet, texture, scene, system,
        )?;
        return Ok((made, None));
    }
    write_names(course, number)?;
    // The names as the numbers just made them: copied, so no borrow is held while files are read.
    let paths = course.level_paths().clone();
    let mut gravel_chosen = false;
    let car = picture_car(
        number,
        texture,
        || scene.textures.first_textures()[0x100], // Textures::first_textures[256],
        || shared.view().race_cars,
    );
    if let Some(car) = car {
        log_nul(b"carnum", false, 1);
        log_int(car as i32, false, 1);
        log_nul(b"grav", false, 1);
        // Eight cars' gravel switches; the car is under the race's cars, which every
        // write holds to eight (`init_texture_levels` holds them again at each stage).
        let gravel = *shared
            .vars()
            .car_tyres
            .get(car as usize)
            .ok_or(BadInput("a car past the eight tyre switches"))?;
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
