//! `scene::draw_main_menu_objects`: the 3D part of a frame of the menus with a carousel.
//!
//! `scene::clear_depth_buffer`; `scene::assign_kind_textures`;
//! `scene::choose_carousel_pictures`; `scene::assign_menu_textures`;
//! `scene::map_texture_places`; `scene::load_slot_textures`; `scene::draw_main_menu_carousel`.
//! Reached through the menus' scene lists; the menus and draw lists run its `run`
//! (`menu::table_routes`).

use crate::scene::assign_kind_textures::assign_kind_textures;
use crate::scene::assign_menu_textures::assign_menu_textures;
use crate::scene::choose_carousel_pictures::choose_carousel_pictures;
use crate::scene::clear_depth_buffer::clear_depth_buffer;
use crate::scene::draw_main_menu_carousel::draw_main_menu_carousel;
use crate::scene::load_slot_textures::load_slot_textures;
use crate::scene::map_texture_places::map_texture_places;

/// Its seven calls in order. The slots-in-use count the textures' loading gives back is the
/// row place of a lone entry.
pub fn run(o: crate::owners::Owners<'static>) -> Result<(), crate::errors::Refused> {
    let count = prepare(o)?;
    draw(o, |menus, ctx| draw_main_menu_carousel(menus, ctx, count))?;
    // The entries of the mods' programs that are flat pictures stand over the objects.
    crate::menu::rally_mode_ring::draw_pictures(o)
}

/// The first six calls: the depth buffer cleared and the textures of the entries seen made ready.
/// Gives the slots in use (the row place of a lone entry).
pub fn prepare(o: crate::owners::Owners<'static>) -> Result<u32, crate::errors::Refused> {
    let data = o.data;
    let (scene, race, menus, system) = (o.scene, o.race, o.menus, o.system);
    let scratch = o.scene.scratch.front_end();
    clear_depth_buffer(
        scene,
        system,
        o.scene.scratch.game_scratch(),
        &scratch.polygon,
    );
    crate::menu::car_bodies::frame(o, crate::menu::car_bodies::Ring::Carousel)?;
    assign_kind_textures(scene)?;
    choose_carousel_pictures(menus, scene, data)?;
    crate::menu::rally_mode_ring::choose_car_pictures(menus, scene)?;
    assign_menu_textures(&menus.screens.carousel, scene)?;
    map_texture_places(scene);
    Ok(load_slot_textures(&race.frame, scene)?)
}

/// What the front end's 3D draws with: `f` draws on its context, on a slot of its own.
pub fn draw<R>(
    o: crate::owners::Owners<'static>,
    f: impl FnOnce(&crate::menu::owner::Menus, &crate::race::view_scratch::DrawCtx<'_>) -> R,
) -> R {
    let (scene, race, menus) = (o.scene, o.race, o.menus);
    let scratch = o.scene.scratch.front_end();
    let ctx = crate::race::view_scratch::DrawCtx::new(
        race,
        scene,
        o.input,
        scratch,
        o.scene.scratch.game_scratch(),
        crate::scene::workers::DrawReads::on_game_thread(crate::scene::workers::LentOwners::of(o)),
    );
    let _held = crate::scene::view_matrices::hold(&ctx.view.matrices, ctx.reads.matrices, ctx.part);
    f(menus, &ctx)
}
