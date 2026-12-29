//! `scene::draw_highlighted_object`: the 3D part of a frame of the menus that show one object,
//! the highlighted item's.
//!
//! `scene::clear_depth_buffer`, `scene::assign_kind_textures`, `scene::assign_menu_textures`,
//! `scene::map_texture_places`, `scene::load_slot_textures`, then `draw_highlighted`: the
//! lights' draw mode = 0 and
//! - the turn about y from the clock (the scene clock times 8, its low sixteen bits), the
//!   place's x 0 and its z the carousel's z;
//! - the kind the highlighted item (numbered from 1) has in the carousel's kinds; a kind above
//!   0x258 takes its size from the twelve-byte records of the kinds' own places (`OWN`), and
//!   the y and the turn about x unless they are all ones there;
//! - the kind to the shown kind, its first object (`scene::find_object_of_kind`) to the
//!   current object, and `scene::draw_menu_object` with it.
//!
//! In twelve of the menus' scene lists (the options and the screens under them). Refuses a
//! highlighted item of 0 or past the 0x100 kinds, a kind past the records, and what its parts
//! refuse. The menus and draw lists run its `run` (`menu::table_routes`).

use crate::errors::{BadInput, Refused};
use crate::menu::owner::Menus;
use crate::scene::assign_kind_textures::assign_kind_textures;
use crate::scene::assign_menu_textures::assign_menu_textures;
use crate::scene::clear_depth_buffer::clear_depth_buffer;
use crate::scene::draw_carousel_entry::{OWN, entries, find_object_of_kind, own_place};
use crate::scene::draw_menu_object::draw_menu_object_with_steps;
use crate::scene::load_slot_textures::load_slot_textures;
use crate::scene::map_texture_places::map_texture_places;
use rc2k_core::scene::carousel::{own_place_number, own_place_value};

// ---- game data ----

/// The highlighted item's object set up and drawn by `draw`.
pub fn draw_highlighted(
    shared: &crate::race::owner_shared::RaceShared,
    menus: &Menus,
    cars: &crate::race::car_draw_state::CarDrawState,
    object_place: &crate::scene::object_place::ObjectPlace,
    draw: &mut dyn FnMut() -> Result<(), Refused>,
    scene: &crate::scene::owner::Scene,
) -> Result<(), Refused> {
    let screens = &menus.screens;
    let item = screens.loop_flags.read().item.wrapping_sub(1);
    if item >= entries() {
        return Err(BadInput("a highlighted item of 0 or past the carousel's kinds").into());
    }
    let kind = screens.carousel.read().kinds[item as usize];
    // A car with a model of its own is a kind in the range of the own places, but has none.
    let own = (!crate::race::active_cars::active().is_own_kind(kind))
        .then(|| own_place_number(kind))
        .flatten();
    if own.is_some_and(|own| own >= OWN) {
        return Err(BadInput("a kind past the records of the kinds' own places").into());
    }
    let clock: u32 = shared.run().scene_clock;
    object_place.borrow_mut().angles[1] = (clock << 3) & 0xFFFF;
    object_place.borrow_mut().place[2] = screens.carousel.read().z;
    object_place.borrow_mut().place[0] = 0u32;
    if let Some(own) = own {
        let [size, y, angle] = own_place(&menus.lists, own)?;
        object_place.borrow_mut().size = size;
        if let Some(y) = own_place_value(y) {
            object_place.borrow_mut().place[1] = y;
        }
        if let Some(angle) = own_place_value(angle) {
            object_place.borrow_mut().angles[0] = angle;
        }
    }
    screens.carousel.write().kind = kind;
    let object = find_object_of_kind(kind, scene);
    cars.borrow_mut().object_number = object;
    draw()
}

/// The six calls in order.
pub fn run(o: crate::owners::Owners<'static>) -> Result<(), crate::errors::Refused> {
    let (scene, race, menus, system) = (o.scene, o.race, o.menus, o.system);
    let scratch = o.scene.scratch.front_end();
    clear_depth_buffer(
        scene,
        system,
        o.scene.scratch.game_scratch(),
        &scratch.polygon,
    );
    assign_kind_textures(scene)?;
    assign_menu_textures(&menus.screens.carousel, scene)?;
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
    draw_highlighted(
        &race.shared,
        menus,
        &ctx.view.cars,
        &ctx.view.object,
        &mut || draw_menu_object_with_steps(&ctx),
        scene,
    )
}
