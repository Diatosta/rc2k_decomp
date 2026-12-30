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
use crate::errors::Refused;
use crate::hud::layout_common::sprite;
use crate::hud::owner::Hud;
use crate::hud::pen::Pen;
use crate::owners::Owners;
use crate::race::active_cars;
use crate::race::owner_frame::Frame;
use crate::render::TextureId;
use crate::scene::load_hud_car_icons::icon_source;
use rc2k_core::drive::replay_frames::plays_inputs;
use rc2k_core::gfx::big_picture::BigPicture;
use rc2k_core::hud::quads;
use rc2k_core::hud::small_cars::{IconOf, Sheet, SmallCar, shrink, small_car};
use rc2k_program::draw::Blend;
use std::collections::HashMap;

/// The made pictures of the race that runs.
pub struct SmallCars(Option<Made>);

struct Made {
    texture: TextureId,
    /// The sheet's side in pixels.
    side: u32,
    /// Each icon's picture: its rectangle on the sheet.
    places: Vec<(IconOf, [u32; 4])>,
}

impl SmallCars {
    pub const fn new() -> Self {
        Self(None)
    }
}

/// The small picture of car `number` of those in force.
fn picture_of(number: u32) -> SmallCar {
    let icon = active_cars::icon_of(number).map(|own| IconOf::Mod {
        picture: own.picture,
        mask: own.mask,
    });
    let known = (number as usize) < active_cars::count();
    small_car(number, icon, known.then(|| active_cars::model_of(number)))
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
    let mut icons: Vec<IconOf> = Vec::new();
    for car in cars_of_the_race(o)? {
        if let SmallCar::Made(icon) = picture_of(car)
            && !icons.contains(&icon)
        {
            icons.push(icon);
        }
    }
    // Several of the game's icons lie on one sheet: each is read once.
    let mut read: HashMap<[Vec<u8>; 2], Option<BigPicture>> = HashMap::new();
    let mut made: Vec<(IconOf, Vec<u32>)> = Vec::new();
    for icon in icons {
        let source = icon_source(o.scene, o.race, icon)?;
        let sheet = match read.entry([source.picture, source.mask]) {
            std::collections::hash_map::Entry::Occupied(held) => held.into_mut(),
            std::collections::hash_map::Entry::Vacant(room) => {
                let [picture, mask] = room.key();
                let whole = crate::gfx::replacement_picture::whole_picture(picture, Some(mask))?;
                room.insert(whole)
            }
        };
        // A picture that cannot be read is told by its reader, and its car has none here.
        if let Some(sheet) = sheet {
            match shrink(sheet, source.corner) {
                Some(small) => made.push((icon, small)),
                None => crate::program_log::log(&format!(
                    "hud: the icon {icon:?} is empty: its car has no picture on the progress bar"
                )),
            }
        }
    }
    let new = (!made.is_empty()).then(|| {
        let (icons, pictures): (Vec<IconOf>, Vec<Vec<u32>>) = made.into_iter().unzip();
        let sheet = Sheet::of(&pictures);
        let side = sheet.side as u32;
        crate::program_log::log(&format!(
            "hud: {} small car pictures made for the progress bar",
            icons.len()
        ));
        Made {
            texture: make_picture_level(side, sheet.rgba()),
            side,
            places: icons
                .into_iter()
                .enumerate()
                .map(|(n, icon)| (icon, sheet.rect(n)))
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
    let icon = match picture_of(number) {
        SmallCar::OfGame(rect) => return sprite(frame, hud, pen, rect, x, y),
        SmallCar::Made(icon) => icon,
    };
    // An icon that could not be read has no picture: none rather than another car's.
    let Some((note, side, rect)) = hud.small_cars.0.as_ref().and_then(|made| {
        let (_, rect) = made.places.iter().find(|(of, _)| *of == icon)?;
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
