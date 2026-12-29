//! `scene::draw_car_object`: the 3D part of a frame of the car specification screen.
//!
//! Only with the shown page at 0: `scene::clear_depth_buffer`, `scene::assign_kind_textures`,
//! `pick_pictures`, `scene::map_texture_places`, `scene::load_slot_textures`,
//! `draw_shown_car`. The last two of those have one caller each:
//! - `pick_pictures`: with the carousel menu at 0xB, the entry before the car shown and the
//!   three after it, wrapping at the carousel's count, go to the carousel's picture slots,
//!   then `scene::update_carousel_pictures`;
//! - `draw_shown_car`: the lights' draw mode = 0; the turn about y from the clock (times 8,
//!   sixteen bits), the place's z, the car's kind from the carousel's kinds to the shown
//!   kind, its object to the current object, `scene::draw_menu_object` with it.
//!
//! Refuses an entry past the 0x100 kinds, and what its parts refuse. The menus and draw lists
//! run its `run` (`menu::table_routes`).

use crate::errors::{BadInput, Refused};
use crate::menu::owner::{Menus, Screens};
use crate::race::owner_shared::RaceShared;
use crate::scene::assign_kind_textures::assign_kind_textures;
use crate::scene::carousel_pictures::update;
use crate::scene::clear_depth_buffer::clear_depth_buffer;
use crate::scene::draw_carousel_entry::{entries, find_object_of_kind};
use crate::scene::draw_menu_object::draw_menu_object_with_steps;
use crate::scene::load_slot_textures::load_slot_textures;
use crate::scene::map_texture_places::map_texture_places;
use rc2k_core::scene::carousel::CarouselMenu;

// ---- game data ----

/// The four carousel entries around the car shown.
pub fn picked(car: u32, count: u32) -> [u32; 4] {
    let mut entry = if car == 0 { count } else { car }.wrapping_sub(1);
    let mut entries = [entry; 4];
    for next in &mut entries[1..] {
        entry = entry.wrapping_add(1);
        if entry == count {
            entry = 0;
        }
        *next = entry;
    }
    entries
}

/// Picks the carousel's four pictures around the car shown.
pub fn pick_pictures(
    menus: &Menus,
    scene: &crate::scene::owner::Scene,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    let screens = &menus.screens;
    if screens.carousel.read().menu != CarouselMenu::AllCars {
        return Ok(());
    }
    let entries = picked(
        screens.event.read().shown.car,
        screens.carousel.read().count,
    );
    screens.carousel.write().pictures.wanted = entries;
    update(menus, scene, entries, data)?;
    Ok(())
}

/// The car shown's object set up and drawn by `draw`.
pub fn draw_shown_car(
    shared: &RaceShared,
    cars: &crate::race::car_draw_state::CarDrawState,
    object_place: &crate::scene::object_place::ObjectPlace,
    screens: &Screens,
    draw: &mut dyn FnMut() -> Result<(), Refused>,
    scene: &crate::scene::owner::Scene,
) -> Result<(), Refused> {
    let car: u32 = screens.event.read().shown.car;
    if car >= entries() {
        return Err(BadInput("a car shown past the carousel's kinds").into());
    }
    let clock: u32 = shared.run().scene_clock;
    object_place.borrow_mut().angles[1] = (clock << 3) & 0xFFFF;
    object_place.borrow_mut().place[2] = screens.carousel.read().z;
    let kind = screens.carousel.read().kinds[car as usize];
    screens.carousel.write().kind = kind;
    let object = find_object_of_kind(kind, scene);
    // A car whose body is not there yet is not drawn.
    if crate::menu::car_bodies::body_is_missing(kind, object) {
        return Ok(());
    }
    cars.borrow_mut().object_number = object;
    draw()
}

/// Nothing on a page other than the first, else its six calls in order.
pub fn run(o: crate::owners::Owners<'static>) -> Result<(), crate::errors::Refused> {
    let data = o.data;
    let (scene, race, menus, system) = (o.scene, o.race, o.menus, o.system);
    if menus.screens.event.read().shown.car_page != 0 {
        return Ok(());
    }
    let scratch = o.scene.scratch.front_end();
    clear_depth_buffer(
        scene,
        system,
        o.scene.scratch.game_scratch(),
        &scratch.polygon,
    );
    crate::menu::car_bodies::frame(o, crate::menu::car_bodies::Ring::ShownCar)?;
    assign_kind_textures(scene)?;
    pick_pictures(menus, scene, data)?;
    map_texture_places(scene);
    load_slot_textures(&race.frame, scene)?;
    scene.light_work_mut().draw_mode = 0;
    // The front end's 3D draws on a slot of its own.
    let ctx = crate::race::view_scratch::DrawCtx::new(
        race,
        scene,
        o.input,
        scratch,
        o.scene.scratch.game_scratch(),
        crate::scene::workers::DrawReads::on_game_thread(crate::scene::workers::LentOwners::of(o)),
    );
    let _held = crate::scene::view_matrices::hold(&ctx.view.matrices, ctx.reads.matrices, ctx.part);
    draw_shown_car(
        &race.shared,
        &ctx.view.cars,
        &ctx.view.object,
        &menus.screens,
        &mut || draw_menu_object_with_steps(&ctx),
        scene,
    )
}
