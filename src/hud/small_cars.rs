//! The small pictures of the cars ahead and behind on the progress bar's end caps
//! (`rc2k_core::hud::small_cars` says which car has which): the game's own from its sheet, the
//! others from a sheet of the program's own.
//!
//! That sheet is made while the race loads (`load`), of every car the race may name there: its
//! own cars (the arcade), the rivals it ranks its splits against and the kept drives it compares
//! them with. No file is read while the race runs. The sheet is a picture of the program's own
//! (`texture_store::levels::make_picture_level`), which every renderer draws and a reset of the
//! graphics leaves as it is; the next race's takes its place.

use crate::draw_calls::texture_store::levels::{
    make_picture_level, picture_note, release_picture_level,
};
use crate::errors::{BadInput, Refused};
use crate::hud::layout_common::sprite;
use crate::hud::owner::Hud;
use crate::hud::pen::Pen;
use crate::owners::Owners;
use crate::race::active_cars;
use crate::race::owner_frame::Frame;
use crate::render::TextureId;
use crate::scene::load_hud_car_icons::ModPicturePath;
use rc2k_core::drive::replay_frames::plays_inputs;
use rc2k_core::gfx::big_picture::BigPicture;
use rc2k_core::hud::quads;
use rc2k_core::hud::small_cars::{
    MOD_ICON, Part, Sheet, SmallCar, Source, game_results_part, shrink, small_car,
};
use rc2k_core::race::car_media::Slot;
use rc2k_program::draw::Blend;
use std::collections::HashMap;

/// The made pictures of the race that runs.
pub struct SmallCars(Option<Made>);

struct Made {
    texture: TextureId,
    /// The sheet's side in pixels.
    side: u32,
    /// What each picture is made from, and its rectangle on the sheet.
    places: Vec<(Source, [u32; 4])>,
}

impl SmallCars {
    pub const fn new() -> Self {
        Self(None)
    }
}

/// The small picture of car `number` of those in force.
fn picture_of(number: u32) -> SmallCar {
    let own = match active_cars::media_path(number, Slot::Results) {
        Some(_) => Some(Source::Results(number)),
        None => active_cars::icon_of(number).map(|own| Source::Icon {
            picture: own.picture,
            mask: own.mask,
        }),
    };
    let known = (number as usize) < active_cars::count();
    small_car(number, own, known.then(|| active_cars::model_of(number)))
}

/// The paths of a picture and, where it has one, of its mask.
#[derive(PartialEq, Eq, Hash)]
struct Files {
    picture: Vec<u8>,
    mask: Option<Vec<u8>>,
}

/// Where `source` is: its files, and the part of the picture the car is in (none: all of it).
fn place_of(source: Source) -> Result<(Files, Option<Part>), Refused> {
    let alone = |picture| Files {
        picture,
        mask: None,
    };
    Ok(match source {
        Source::Results(car) => {
            let picture = active_cars::media_path(car, Slot::Results)
                .ok_or(BadInput("a car without the results picture it had"))?;
            (alone(picture), None)
        }
        Source::Icon { picture, mask } => {
            let files = Files {
                picture: ModPicturePath::of(picture).0,
                mask: Some(ModPicturePath::of(mask).0),
            };
            (files, Some(MOD_ICON))
        }
        Source::GameResults(car) => {
            let sheet = crate::gfx::texts::MBUTS
                .split_last()
                .map_or(&[][..], |(_, path)| path);
            (alone(sheet.to_vec()), Some(game_results_part(car)))
        }
    })
}

/// The cars the race may name as ahead or behind.
fn cars_of_the_race(o: Owners<'static>) -> Result<Vec<u32>, Refused> {
    let race = o.race;
    let racing = race.shared.view().race_cars as usize;
    let mut cars: Vec<u32> = race
        .shared
        .vars()
        .race_car_kinds
        .iter()
        .take(racing)
        .copied()
        .collect();
    let rivals = crate::physics::fill_rival_table::rivals_in_force(o, &race.shared.vars())?;
    cars.extend(rivals.iter().map(|rival| rival.car));
    cars.extend(race.course.league().names);
    if plays_inputs(race.course.replay_mode())
        && let Some(ext) = &race.replay.v2().lock().ext
        && let Some(league) = &ext.league
    {
        cars.extend(league.names);
    }
    if crate::race::program_course::is_active() {
        let runs =
            crate::race::course_splits::made_runs(|| crate::race::route_made_runs::made_runs(o))?;
        cars.extend(runs.iter().map(|run| run.car));
    }
    Ok(cars)
}

/// Makes the sheet of the race that is being loaded, in place of the last race's.
pub(crate) fn load(o: Owners<'static>) -> Result<(), Refused> {
    let mut sources: Vec<Source> = Vec::new();
    for car in cars_of_the_race(o)? {
        if let SmallCar::Made(source) = picture_of(car)
            && !sources.contains(&source)
        {
            sources.push(source);
        }
    }
    // The game's results pictures lie on one sheet: a file is read once.
    let mut read: HashMap<Files, Option<BigPicture>> = HashMap::new();
    let mut made: Vec<(Source, Vec<u32>)> = Vec::new();
    for source in sources {
        let (files, part) = place_of(source)?;
        let picture = match read.entry(files) {
            std::collections::hash_map::Entry::Occupied(held) => held.into_mut(),
            std::collections::hash_map::Entry::Vacant(room) => {
                let Files { picture, mask } = room.key();
                let whole =
                    crate::gfx::replacement_picture::whole_picture(picture, mask.as_deref())?;
                room.insert(whole)
            }
        };
        // A picture that cannot be read is told by its reader, and its car has none here.
        if let Some(picture) = picture {
            match shrink(picture, part) {
                Some(small) => made.push((source, small)),
                None => crate::program_log::log(&format!(
                    "hud: {source:?} is an empty picture: its car has none on the progress bar"
                )),
            }
        }
    }
    let new = (!made.is_empty()).then(|| {
        let (sources, pictures): (Vec<Source>, Vec<Vec<u32>>) = made.into_iter().unzip();
        let sheet = Sheet::of(&pictures);
        let side = sheet.side as u32;
        crate::program_log::log(&format!(
            "hud: {} small car pictures made for the progress bar",
            sources.len()
        ));
        Made {
            texture: make_picture_level(side, sheet.rgba()),
            side,
            places: sources
                .into_iter()
                .enumerate()
                .map(|(n, source)| (source, sheet.rect(n)))
                .collect(),
        }
    });
    let old = std::mem::replace(&mut o.race.hud.get().borrow_mut().small_cars.0, new);
    if let Some(old) = old {
        release_picture_level(old.texture);
    }
    Ok(())
}

/// Draws car `number`'s small picture with its corner at (x, y) of the HUD's layout, as the
/// sprites beside it are placed.
pub(super) fn draw(
    frame: &Frame,
    hud: &mut Hud,
    pen: Pen,
    number: u32,
    [x, y]: [u32; 2],
) -> Result<(), Refused> {
    let source = match picture_of(number) {
        SmallCar::OfGame(rect) => return sprite(frame, hud, pen, rect, x, y),
        SmallCar::Made(source) => source,
    };
    // A picture that could not be read is not there: none rather than another car's.
    let Some((note, side, rect)) = hud.small_cars.0.as_ref().and_then(|made| {
        let (_, rect) = made.places.iter().find(|(of, _)| *of == source)?;
        let note = picture_note(made.texture, made.side, made.side)?;
        Some((note, made.side, *rect))
    }) else {
        return Ok(());
    };
    let [_, _, width, height] = rect;
    hud.block.quad.set_places(quads::sprite_places(rect));
    crate::hud::add_sprite::put_corners(hud, x, y, width, height);
    let words = hud.block.quad.words();
    let (corners, _, _) = quads::quad_vertices(&words, side as f32, hud.block.uv_scale_y);
    for (at, corner) in pen.vertices.write().iter_mut().zip(&corners) {
        at.x = corner.x;
        at.y = corner.y;
    }
    crate::hud::add_polygon::place_polygon(frame, hud, pen, corners.len());
    let mut placed = [[0.0; 4]; 4];
    for ((to, at), corner) in placed
        .iter_mut()
        .zip(pen.vertices.read().iter())
        .zip(&corners)
    {
        *to = [at.x, at.y, corner.u, corner.v];
    }
    let [alpha, red, green, blue] = corners[0].colour.to_be_bytes();
    crate::hud::mod_batch::draw_picture_fan(
        hud,
        pen,
        note,
        &placed,
        [red, green, blue, alpha],
        Blend::Alpha,
    );
    Ok(())
}
