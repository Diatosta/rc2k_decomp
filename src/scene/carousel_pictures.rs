//! The pictures the carousel's entries show (the cars, the stages): which four are wanted, which
//! four are held, and the slots they go to. Shared by `scene::choose_carousel_pictures` and
//! `update`.

use crate::errors::BadInput;
use crate::menu::lists_store::CarListParts;
use crate::menu::owner::Menus;
use crate::scene::textures::SLOTS;

const KIND: usize = 0x2BC;

/// Updates the carousel pictures for the four entries given: each entry's picture (the
/// first dword of its record) is wanted and shown; the held pictures that are still wanted stay
/// where they are, the others give their places to the newly wanted ones
/// (`rc2k_core::scene::carousel::keep_held`); and each held picture's eight textures go to its
/// eight slots (`rc2k_core::scene::carousel::picture_textures`). Nothing is written before a
/// refusal.
pub fn update(
    menus: &Menus,
    scene: &crate::scene::owner::Scene,
    entries: [u32; 4],
    data: &crate::game_data::owner::GameData,
) -> Result<(), BadInput> {
    let (carousel, cars) = (&menus.screens.carousel, &data.cars.table);
    let Some(table) = carousel.list() else {
        return Err(BadInput("no carousel entries' records"));
    };
    let mut wanted = [0u32; 4];
    let mut record = 0;
    for (n, &entry) in entries.iter().enumerate() {
        if entry >= crate::menu::lists_store::most_list_entries() {
            return Err(BadInput("a carousel entry past the records"));
        }
        // The list is a run of record pointers, one dword per entry.
        record = menus
            .lists
            .car_entry(CarListParts::of(menus, data), table, entry)?;
        if record == 0 {
            return Err(BadInput("a carousel entry without its record"));
        }
        // A car a mod adds shows the pictures of its model, or its own.
        wanted[n] = crate::menu::car_bodies::front_place_of(
            crate::game_data::cars_store::description(cars, record)?.car,
        );
    }
    let _ = record;
    show(menus, scene, wanted)
}

/// Makes the pictures of the four cars' places `wanted` (`menu::car_bodies::front_place_of`) the ones
/// the carousel holds: see `update`.
pub fn show(
    menus: &Menus,
    scene: &crate::scene::owner::Scene,
    wanted: [u32; 4],
) -> Result<(), BadInput> {
    let carousel = &menus.screens.carousel;
    let scene_textures = &scene.textures;
    let first_slot: u32 = scene_textures.kinds.borrow().kind_first_slots[KIND];
    if first_slot.checked_add(32).is_none_or(|end| end > SLOTS) {
        return Err(BadInput("the pictures' slots lie past the table"));
    }
    let first_texture: u32 = scene_textures.first_textures()[KIND];
    carousel.write().pictures.shown = wanted;

    // Logic: `rc2k_core::scene::carousel::{keep_held, picture_textures}`.
    let (wanted, held) =
        rc2k_core::scene::carousel::keep_held(wanted, carousel.read().pictures.held);
    {
        let mut kept = carousel.write();
        kept.pictures.wanted = wanted;
        kept.pictures.held = held;
    }
    let textures = rc2k_core::scene::carousel::picture_textures(held, first_texture);
    for (n, texture) in textures.into_iter().enumerate() {
        scene.texture_places_mut().slot_wanted[first_slot as usize + n] = texture;
    }
    Ok(())
}
