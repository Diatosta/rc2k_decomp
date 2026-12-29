//! `scene::set_up_front_end_scene`: the front end's 3D set-up: which textures and objects the
//! menus need, and everything loaded.
//!
//! One list of stores and 50 calls, in this order:
//! - the loading bar's range 0 .. 100; the loading picture; `scene::reset_texture_tables`;
//! - the textures needed (`NEEDS`): level 0 and a tag for the menus' own 42 system and 8 video
//!   textures from 0x258, the carousel pictures' 0x110 and 0x20 from 0x2BC, and texture 0x87;
//! - `scene::set_up_textures`, `scene::set_up_object_memory`, `scene::clear_slot_kinds`;
//! - the scene's colours and sizes, the front end's own fog (`scene::fog`), the `scene_set_up`
//!   switch = 1, `scene::fill_light_tables`;
//! - the slots' kinds: slot 0 kind 1, slots 1 ..= 0x28 kinds 0x259 .. 0x280, slots 0x29 ..= 0x2C
//!   kinds 0x28B .. 0x28E, slots 0x2D ..= 0x4E the 0x22 known kinds (`scene::known_kind`);
//! - `scene::load_front_end_objects` and nine lines in the game's log with the points and faces
//!   loaded (`scene::load_front_end_objects_logged`); `scene::reset_texture_places`;
//! - the kinds' pictures (the kind pictures table): kind 0x87 picture 0x82A, kinds 0x258 ..
//!   0x271 the 26 of `MENU_PICTURES`, and eight in a row from kind 0x2BC + 8 * place for each
//!   of 33 known kinds (`scene::known_kind_picture` of places 0 ..= 0x1D, 0x1F, 0x20, 0x21, and
//!   the seven numbers after it; place 0x1E's eight are left alone);
//! - `scene::reload_system_textures` with the loading bar,
//!   `scene::allocate_point_records`;
//! - the colours again, `scene::fill_scene_light_tables`, `scene::set_view_matrices`,
//!   `scene::reload_slot_textures`;
//! - the colours a third time with the stage's lamp level = 0x7F, `scene_set_up` = 1,
//!   `scene::fill_light_tables`, the reflections setting = 1.
//!
//! A refusal by one of its parts comes with the work half done.

use crate::errors::Refused;
use crate::scene::allocate_point_records::allocate_point_records;
use crate::scene::clear_slot_kinds::clear_slot_kinds;
use crate::scene::fill_light_tables::fill_light_tables;
use crate::scene::fill_scene_light_tables::fill_scene_light_tables;
use crate::scene::known_kind::known_kind;
use crate::scene::known_kind_picture::known_kind_picture;
use crate::scene::object_tables_store::TextureLevels;
use crate::scene::reload_slot_textures::reload_slot_textures;
use crate::scene::reset_texture_places::reset_texture_places;
use crate::scene::reset_texture_tables::reset_texture_tables;
use crate::scene::set_up_object_memory::set_up_object_memory;
use crate::scene::view_matrix::set_view_matrices;

// ---- game data ----
fn system_levels(levels: &mut TextureLevels) -> &mut [u32; 1024] {
    &mut levels.system_levels
}
fn video_levels(levels: &mut TextureLevels) -> &mut [u32; 1024] {
    &mut levels.video_levels
}
type Levels = for<'a> fn(&'a mut TextureLevels) -> &'a mut [u32; 1024];
/// The textures needed: how many, the first, the levels' table, the tag.
const NEEDS: [(usize, usize, Levels, u32); 6] = [
    (0x2A, 0x258, system_levels, 0x63),
    (8, 0x258, video_levels, 0x63),
    (0x110, 0x2BC, system_levels, 0x51),
    (0x20, 0x2BC, video_levels, 0x51),
    (1, 0x87, system_levels, 0x63),
    (1, 0x87, video_levels, 0x63),
];

/// The tag of the cars' pictures' textures (`NEEDS`), which the models' pictures have too.
const CAR_PICTURES_TAG: u32 = 0x51;

/// The pictures of kinds 0x258 on.
pub(crate) const MENU_PICTURES: [u32; 26] = [
    0x7D1, 0x7D2, 0x7D3, 0x7D5, 0x7D7, 0x7D8, 0x7D9, 0x7DA, 0x7DB, 0x7DC, 0x7DE, 0x7DF, 0x7E1,
    0x7E2, 0x7E3, 0x7E6, 0x7E8, 0x7EE, 0x7EF, 0x7F0, 0x7F3, 0x7F4, 0x7F5, 0x7F6, 0x7F7, 0x7F8,
];

/// The known kinds whose pictures the carousels show: every place but 0x1E.
fn picture_places() -> impl Iterator<Item = u32> {
    (0..0x22).filter(|&place| place != 0x1E)
}

fn colours(course: &crate::race::owner_course::Course, dark_third: u32) {
    {
        let mut prefs = course.stage_prefs.borrow_mut();
        prefs.lit_colour = [0xFF; 3];
        prefs.dark_colour = [0, 0, dark_third];
    }
}

/// The front end's scene set up.
pub fn set_up_front_end_scene_in(o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    let (race, scene) = (o.race, o.scene);
    let shared = &race.shared;
    let frame = &race.frame;
    let course = &race.course;
    // The menus' textures always have one level: the mipmapping option is the races' (each race
    // copies it in again from its settings), so the last race's value does not carry over here.
    shared.vars_mut().mip_setting = 0;
    crate::logfile::load_times::begin("front end scene: loading picture");
    crate::menu::show_loading_picture::show_loading_picture_in(o)?;
    crate::logfile::load_times::phase("front end scene: textures made");
    reset_texture_tables(scene);
    // The cars mods add with a model of their own, held while they are near the front of a ring, have
    // eight textures a place after the game's 34 cars'.
    let held_cars = rc2k_core::scene::car_pool::PLACES;
    for (count, first, levels, tag) in NEEDS {
        let count = if first == 0x2BC && count == 0x110 {
            count + 8 * held_cars
        } else {
            count
        };
        let mut tables = scene.texture_levels_mut();
        for texture in first..first + count {
            levels(&mut tables)[texture] = 0;
            tables.texture_tags[texture] = tag;
        }
    }
    // The pictures of the models mods' programs show on the rally modes menu's ring have their
    // textures too: the programs are asked for their entries after this, so they are kept for.
    {
        let mut tables = scene.texture_levels_mut();
        for kind in rc2k_core::scene::ring_models::RESERVED_KINDS {
            tables.system_levels[kind as usize] = 0;
            tables.texture_tags[kind as usize] = CAR_PICTURES_TAG;
        }
    }
    crate::scene::set_up_textures::set_up_textures(shared, scene, o.gfx, &o.gfx.draw_calls)?;
    crate::logfile::load_times::phase("front end scene: object memory, lights");
    set_up_object_memory(race, scene)?;
    clear_slot_kinds(scene);
    colours(course, 0);
    // The scene's settings stored before the fog is cleared, after the two colours.
    {
        let mut prefs = course.stage_prefs.borrow_mut();
        prefs.scene_size_a = 0x100;
        prefs.scene_size_b = 0x100;
        prefs.fog_low = 0;
        prefs.fog_high = 0;
        prefs.fog_colour = [0; 3];
        prefs.fog_near = 0;
        prefs.fog_start = 0;
        prefs.fog_end = 0;
    }
    o.scene.scratch.front_end().fog.borrow_mut().clear();
    shared.switches.borrow_mut().scene_set_up = true;
    fill_light_tables(scene, race)?;

    scene.texture_levels_mut().slot_kinds[0] = 1;
    for slot in 1..0x29 {
        scene.texture_levels_mut().slot_kinds[slot] = 0x258 + slot as u32;
    }
    for slot in 0x29..0x2D {
        scene.texture_levels_mut().slot_kinds[slot] = 0x262 + slot as u32;
    }
    for place in 0..0x22usize {
        scene.texture_levels_mut().slot_kinds[0x2D + place] =
            known_kind(race.kind_tables(), place as u32);
    }
    crate::logfile::load_times::phase("front end scene: objects");
    crate::scene::load_front_end_objects_logged::load_front_end_objects_logged(race, scene)?;
    crate::menu::ring_models::set_up_done(scene, race);
    crate::logfile::load_times::phase("front end scene: texture places");
    reset_texture_places(scene);

    scene.texture_places_mut().kind_pictures[0x87] = 0x82A;
    for (k, &picture) in MENU_PICTURES.iter().enumerate() {
        scene.texture_places_mut().kind_pictures[0x258 + k] = picture;
    }
    for place in picture_places() {
        let mut picture = known_kind_picture(race.kind_tables(), place);
        for k in 0..8 {
            scene.texture_places_mut().kind_pictures[0x2BC + place as usize * 8 + k] = picture;
            picture = picture.wrapping_add(1);
        }
    }
    // A car of the game a mod gave another model has that model's pictures in its place. (A car a
    // mod adds with a model of its own has a place only while it is held: `menu::car_bodies`.)
    for (number, own) in crate::race::active_cars::active().own_cars() {
        let cars = crate::race::active_cars::active();
        let Some(place) = cars.fixed_front_place_of(number) else {
            continue;
        };
        for (k, picture) in own.pictures.into_iter().enumerate() {
            scene.texture_places_mut().kind_pictures[0x2BC + place as usize * 8 + k] = picture;
        }
    }
    // The cars with a model of their own are drawn with the groups their records name, in the menus
    // as in a race: the records are those of the cars in force now.
    crate::race::stage_prefs::lay_own_records(&mut race.frame.light_records.borrow_mut());
    crate::logfile::load_times::phase("front end scene: system textures");
    crate::scene::reload_system_textures::reload_system_textures(
        o,
        &mut crate::race::loading_bar_frame::LoadingBar::new(o),
    )?;
    crate::logfile::load_times::phase("front end scene: records, lights");
    allocate_point_records(&scene.scratch, course)?;
    colours(course, 0);
    fill_scene_light_tables(race, scene)?;
    set_view_matrices(
        race.course.reads(),
        frame,
        &o.scene.scratch.front_end().matrices,
    );
    crate::logfile::load_times::phase("front end scene: slot textures");
    reload_slot_textures(frame, scene)?;
    crate::logfile::load_times::phase("front end scene: rest");
    colours(course, 0x7F);
    shared.switches.borrow_mut().scene_set_up = true;
    fill_light_tables(scene, race)?;
    shared.vars_mut().graphics.reflections = 1u32;
    crate::logfile::load_times::end();
    Ok(())
}
