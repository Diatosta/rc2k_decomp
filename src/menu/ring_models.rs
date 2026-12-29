//! The 3D models mods' programs show on the rally modes menu's ring
//! (`rc2k_program::menu::MenuObject::Model`): checked when the entries are asked for, loaded into
//! the object slots and texture places the front end's scene keeps for them (`rc2k_core::scene::ring_models`),
//! and found again for the carousel that has an object for each.
//!
//! The front end loads its objects and their textures once, when its scene is set up, before any
//! program has been asked for its entries. A model is a mod's own asset (`assets.toml`), so it is
//! read through the same checks as one a stage holds; what is loaded here is the few models the entries
//! name, after the scene's own objects, and again when the entries name others.

use crate::errors::{BadInput, Refused};
use crate::owners::Owners;
use rc2k_core::mods::added::ModelAsset;
use rc2k_core::scene::object_shape::{ALL_GROUPS, Added, Parsed, ShapeRequest, parse_shape};
use rc2k_core::scene::ring_models::{self as rules, Room, Used};
use std::sync::{Mutex, MutexGuard};

/// The most bytes of a model's file: the game's room for an object file.
const MOST_FILE_BYTES: u64 = crate::scene::objects::FILE_ROOM as u64;

/// A model the entries of the menu name, checked.
#[derive(Clone, Debug)]
struct Checked {
    /// Its id, `modid/name`.
    id: String,
    /// The object kind the game loads it as.
    kind: u32,
    /// The numbers of the pictures its faces name by place in its list.
    pictures: Vec<u32>,
    /// What its shape takes of the objects' memory.
    added: Added,
    /// The distance of its farthest point from its origin, in its own units.
    reach: u32,
}

/// A model that stands in the scene now: the place of `checked` among the models of the menu.
#[derive(Clone, Debug)]
struct Standing {
    checked: Checked,
}

/// The models the rows of the last check need, in the order met.
static CHECKED: Mutex<Vec<Checked>> = Mutex::new(Vec::new());

/// The models loaded into the slots now, in the order of the slots.
static STANDING: Mutex<Vec<Standing>> = Mutex::new(Vec::new());

/// What the objects' memory held when the scene's own objects were loaded, and its room.
static BASE: Mutex<Option<(Used, Room)>> = Mutex::new(None);

fn lock<T>(m: &'static Mutex<T>) -> MutexGuard<'static, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The front end's scene was set up: its own objects are all there is in the objects' memory, and no
/// model stands.
pub fn set_up_done(scene: &crate::scene::owner::Scene, race: &crate::race::owner::Race) {
    let used = Used {
        points: scene.objects.tables.borrow().point_count,
        face_bytes: scene.object_work().face_cursor,
        faces: scene.texture_levels().face_count,
    };
    let lists = race.course.lists.borrow();
    let room = Room {
        point_bytes: lists.object_points_room,
        face_bytes: lists.face_memory_room,
    };
    *lock(&BASE) = Some((used, room));
    lock(&STANDING).clear();
    crate::menu::car_bodies::scene_set_up(scene, room);
}

/// The id of a model an entry of the mod `mod_id` named: a bare name is the mod's own.
pub fn full_id(mod_id: &str, named: &str) -> String {
    if named.contains('/') {
        named.to_owned()
    } else {
        format!("{mod_id}/{named}")
    }
}

/// A new round of checks begins: the models of the rows before are forgotten.
pub fn begin_checks() {
    lock(&CHECKED).clear();
}

/// Whether the menu can show the model `named` (an entry of the mod `mod_id` named it), and if it
/// can, keeps what loading it needs. Refused, in words: no mod in force adds the model, its file
/// is not there or is not an object file, it lists more pictures than a menu holds, a face names
/// a picture of the game's or of the model's list past its end, or it has no extent; or the
/// entries so far show as many different models as the menu holds (`MODEL_ROOM`), or their models
/// and this one need more of the objects' memory than the menu has left.
pub fn check(mod_id: &str, named: &str) -> Result<(), String> {
    let id = full_id(mod_id, named);
    if lock(&CHECKED).iter().any(|c| c.id == id) {
        return Ok(());
    }
    if lock(&CHECKED).len() >= rc2k_program::menu::MODEL_ROOM {
        return Err(format!(
            "shows the model {id}, and the menu's entries show {} different models already, as many as it holds",
            rc2k_program::menu::MODEL_ROOM
        ));
    }
    let assets = crate::mods::assets();
    let model = assets
        .models
        .iter()
        .find(|m| m.id == id)
        .ok_or_else(|| format!("shows the model {id}, which no mod in force adds"))?;
    let checked = read(model).map_err(|why| format!("shows the model {id}, and {why}"))?;
    let (used, room) =
        (*lock(&BASE)).ok_or("shows a model before the menus' objects are loaded")?;
    let mut all: Vec<Added> = lock(&CHECKED).iter().map(|c| c.added).collect();
    all.push(checked.added);
    rules::fits(used, room, &all).map_err(|what| {
        format!("shows the model {id}, and the models of the menu's entries need more of {what} than the menu has room for")
    })?;
    lock(&CHECKED).push(checked);
    Ok(())
}

/// The model's file read and walked the way the game loads it.
fn read(model: &ModelAsset) -> Result<Checked, String> {
    let bytes = crate::mods::own_file(model.mod_id.as_str(), &model.file, MOST_FILE_BYTES)?
        .ok_or_else(|| format!("its file {} is not in the mod", model.file))?;
    let request = ShapeRequest {
        group_mask: ALL_GROUPS,
        all_points: true,
        turned: false,
        ground_drop: 0,
    };
    let Parsed::Shape(shape) = parse_shape(&bytes, request)
        .map_err(|why| format!("its file {} is not an object file: {}", model.file, why.0))?
    else {
        return Err(format!("its file {} has no faces to show", model.file));
    };
    rules::check_faces(&shape, model.pictures.len())?;
    let reach = rules::reach(&shape.points).ok_or_else(|| {
        format!(
            "its file {} has no extent: every point is at its origin",
            model.file
        )
    })?;
    Ok(Checked {
        id: model.id.clone(),
        kind: model.kind,
        pictures: model.pictures.clone(),
        added: shape.added(),
        reach,
    })
}

/// The models the rows of the last check need, distinct, in the order of the rows' first names.
fn needed(ids: &[String]) -> Result<Vec<Checked>, BadInput> {
    let checked = lock(&CHECKED);
    let mut found: Vec<Checked> = Vec::new();
    for id in ids {
        if found.iter().any(|c| c.id == *id) {
            continue;
        }
        found.push(
            checked
                .iter()
                .find(|c| c.id == *id)
                .ok_or(BadInput("a model that was not checked"))?
                .clone(),
        );
    }
    Ok(found)
}

/// Makes the models `ids` (the full ids of the entries' models, checked) the ones in the scene: when
/// they are the ones in it already nothing is done; else the models after the scene's own objects are
/// loaded anew, and their pictures, and the carousel's pictures that were held are let go.
pub fn load(o: Owners<'static>, ids: &[String]) -> Result<(), Refused> {
    let models = needed(ids)?;
    let same = {
        let standing = lock(&STANDING);
        standing.len() == models.len()
            && standing.iter().zip(&models).all(|(s, m)| {
                s.checked.id == m.id && s.checked.kind == m.kind && s.checked.pictures == m.pictures
            })
    };
    if same {
        return Ok(());
    }
    let (race, scene) = (o.race, o.scene);
    let (used, _) =
        (*lock(&BASE)).ok_or(BadInput("models before the menus' objects are loaded"))?;
    // The objects' memory goes back to what the scene's own objects fill, and the models' slots are empty.
    {
        scene.objects.tables.borrow_mut().point_count = used.points;
        scene.texture_levels_mut().face_count = used.faces;
        scene.object_work_mut().face_cursor = used.face_bytes;
        let mut slots = scene.objects.slots.borrow_mut();
        for slot in rules::SLOTS {
            let slot = slot as usize;
            slots.first_point[slot] = 0;
            slots.point_counts[slot] = 0;
            slots.normal_counts[slot] = 0;
            slots.first_face[slot] = 0;
            slots.face_counts[slot] = 0;
        }
        let mut tables = scene.objects.tables.borrow_mut();
        for slot in rules::SLOTS {
            tables.object_kinds[slot as usize] = rc2k_core::scene::textures::NONE;
        }
    }
    for (n, model) in models.iter().enumerate() {
        let slot = rules::slot(n);
        scene.texture_levels_mut().slot_kinds[slot as usize] = model.kind;
        scene.object_work_mut().loading_kind = model.kind;
        scene.object_work_mut().loading_slot = slot;
        crate::scene::load_object::load_object(scene, race)?;
    }
    for slot in rules::SLOTS.skip(models.len()) {
        scene.texture_levels_mut().slot_kinds[slot as usize] = 0;
    }
    {
        let point_bytes = scene.objects.tables.borrow().point_count.wrapping_mul(12);
        let face_bytes = scene.object_work().face_cursor;
        let mut work = scene.object_work_mut();
        work.point_memory_total = point_bytes;
        work.face_memory_total = face_bytes;
    }
    // The pictures: the kinds of each model's place name them, the rest of the eight none.
    for (n, model) in models.iter().enumerate() {
        for k in 0..rc2k_program::menu::MODEL_PICTURES {
            let kind = rules::picture_kind(n, k) as usize;
            scene.texture_places_mut().kind_pictures[kind] =
                model.pictures.get(k).copied().unwrap_or(0);
        }
    }
    crate::scene::reload_system_textures::reload_kinds(o, rules::RESERVED_KINDS)?;
    forget_held_pictures(o);
    // The cars held near the front of a ring stand after the models.
    crate::menu::car_bodies::models_changed(o)?;
    *lock(&STANDING) = models
        .into_iter()
        .map(|checked| Standing { checked })
        .collect();
    Ok(())
}

/// The models the rally modes menu's entries were checked for and stand in the scene, kept while a
/// program's own ring shows its own (`menu::program_screen`).
#[derive(Clone)]
pub struct Kept {
    checked: Vec<Checked>,
    ids: Vec<String>,
}

/// The models of the menu now, kept to be put back.
pub fn keep() -> Kept {
    Kept {
        checked: lock(&CHECKED).clone(),
        ids: lock(&STANDING)
            .iter()
            .map(|s| s.checked.id.clone())
            .collect(),
    }
}

/// The models `kept` are the menu's again: their checks, and those that stood in the scene loaded
/// again if another ring's took their places.
pub fn put_back(o: Owners<'static>, kept: Kept) -> Result<(), Refused> {
    put_back_checks(&kept);
    load(o, &kept.ids)
}

/// The checks of the models `kept` are the menu's again (no other ring's models were loaded).
pub fn put_back_checks(kept: &Kept) {
    *lock(&CHECKED) = kept.checked.clone();
}

/// The carousel's pictures held in the video slots are let go: a place that holds a model's pictures
/// may hold others now, so each slot gets its texture copied again.
fn forget_held_pictures(o: Owners<'static>) {
    let (menus, scene) = (o.menus, o.scene);
    menus.screens.carousel.write().pictures.held = [rc2k_core::scene::textures::NONE; 4];
    let first_slot =
        scene.textures.kinds.borrow().kind_first_slots[rules::CAR_PICTURES_KIND as usize];
    let mut places = scene.texture_places_mut();
    for slot in first_slot..first_slot + 32 {
        places.slot_loaded[slot as usize] = rc2k_core::scene::textures::NONE;
    }
}

/// What the ring needs of the model the entry named: its kind, the place of its pictures and its
/// reach. None when it does not stand in the scene.
pub fn standing(full_id: &str) -> Option<(u32, u32, u32)> {
    lock(&STANDING)
        .iter()
        .enumerate()
        .find(|(_, s)| s.checked.id == full_id)
        .map(|(n, s)| (s.checked.kind, rules::picture_place(n), s.checked.reach))
}
