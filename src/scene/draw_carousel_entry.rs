//! `scene::draw_carousel_entry`: one entry of the main menu's carousel at its place in the row.
//!
//! The object's variables for `scene::draw_menu_object`:
//! - x = the carousel's spacing times (place - 1), plus the high half of the spacing times the
//!   carousel's turn inverted (the turn as a fraction of 2^32);
//! - the angle about y from the clock: its low sixteen bits times 8, as sixteen bits; the
//!   angle about x = 0;
//! - y and z = the carousel's y and z; the front entry (place 0) is brought forward by the high
//!   half of the carousel's depth step times the turn inverted, the next one (place 1) by that
//!   of the turn itself: the one leaving the front goes back as the one arriving comes
//!   forward;
//! - the view window's offsets = 0;
//! - the entry's kind from the carousel's kinds, kept as the shown kind; a kind above 0x258
//!   has a size, a y and an angle about x of its own in the records of twelve bytes (by the
//!   kind less 0x259);
//! - the current object = the first object of that kind (`scene::find_object_of_kind`:
//!   objects 1 ..= 0xFF, else 0).
//!
//! Then `scene::draw_menu_object`. Five call sites in `scene::draw_carousel`. Refuses an entry
//! of 0x100 or more and a kind past the records.

use crate::errors::{BadInput, Refused};
use crate::menu::carousel_store::EntryLook;
use crate::menu::owner::Menus;
use crate::race::owner_shared::RaceShared;
use rc2k_core::scene::carousel::{CARS_RING, RingGeometry, own_place_number, ring_place};

// ---- game data ----

/// The entries a carousel has kinds for: more than any of the game's own menus has, and the cars
/// the mods in the menus add to a list of cars.
pub(crate) fn entries() -> u32 {
    crate::menu::lists_store::most_list_entries()
}
/// The kinds that have their own places (`own_places` holds 73 records: a kind
/// below this limit but past them is refused).
pub(crate) const OWN: u32 = 0x88;

/// How much farther than on the car choice a car stands on a menu of objects, as a fraction.
const CAR_FARTHER: (i64, i64) = (3, 2);

/// What the function sets before it draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    place: [u32; 3],
    /// None: left as it is.
    size: Option<u32>,
    angle_x: u32,
    angle_y: u32,
    kind: u32,
    object: u32,
}

pub(crate) use crate::scene::find_object_of_kind::find_object_of_kind;

/// A kind's own place: its size, y and angle (12 bytes each in the menu lists' own places).
/// A kind below `OWN` but past the table's 73 records is refused.
pub(crate) fn own_place(
    lists: &crate::menu::lists_store::MenuLists,
    own: u32,
) -> Result<[u32; 3], BadInput> {
    let place = *lists
        .read()
        .own_places
        .get(own as usize)
        .ok_or(BadInput("a kind past the 73 own places"))?;
    Ok([place.size, place.y, place.angle])
}

/// Reads only.
fn settings(
    shared: &RaceShared,
    scene: &crate::scene::owner::Scene,
    menus: &Menus,
    view_scale: f64,
    entry: u32,
    row: u32,
) -> Result<Settings, BadInput> {
    let screens = &menus.screens;
    if entry >= entries() {
        return Err(BadInput("a carousel entry past the table"));
    }
    let ring = {
        let carousel = screens.carousel.read();
        RingGeometry {
            spacing: carousel.spacing,
            y: carousel.y,
            z: carousel.z,
            forward: carousel.forward,
        }
    };
    let place = ring_place(ring, screens.carousel.read().angle, row);
    let clock: u32 = shared.run().scene_clock;
    let mut set = Settings {
        place,
        size: None,
        angle_x: 0,
        angle_y: ((clock as u16) << 3) as u32,
        kind: screens.carousel.read().kinds[entry as usize],
        object: 0,
    };
    // A car on a menu of objects stands as the cars of the car choice do.
    let car = matches!(
        screens.carousel.read().look_of(entry),
        Some(EntryLook::Car { .. })
    );
    if car {
        // The car is drawn at its size of the car choice. That ring stands farther from the
        // camera than a menu's: the car is put farther along the line of sight, so it is seen
        // where the menu's own object would be, and half again as far as the car choice has
        // it, which leaves the caption under it to be read.
        let front = |ring: RingGeometry| i64::from(ring.z.wrapping_sub(ring.forward) as i32);
        let (cars, menu) = (
            front(CARS_RING) * CAR_FARTHER.0 / CAR_FARTHER.1,
            front(ring),
        );
        if menu <= 0 {
            return Err(BadInput("a carousel whose front is behind the camera"));
        }
        set.place = set
            .place
            .map(|along| (i64::from(along as i32) * cars / menu) as i32 as u32);
        set.size = Some(crate::scene::set_up_carousel::CAR_SIZE);
        set.angle_x = crate::scene::set_up_carousel::CAR_TILT;
    }
    // A model of a mod's is turned about its origin, upright, at the size that takes its farthest
    // point to the same distance from its middle whatever its own size.
    let model = match screens.carousel.read().look_of(entry) {
        Some(EntryLook::Model { reach, .. }) => Some(reach),
        _ => None,
    };
    if let Some(reach) = model {
        let front = f64::from(ring.z.wrapping_sub(ring.forward) as i32);
        let wanted = rc2k_core::scene::ring_models::scene_units(
            rc2k_core::scene::ring_models::FIT_RADIUS_PIXELS,
            front,
            view_scale,
        )
        .ok_or(BadInput(
            "a carousel whose front is behind the camera, or a view with no scale",
        ))?;
        set.size = Some(rc2k_core::scene::ring_models::size_for(reach, wanted));
        set.angle_x = 0;
    }
    // A car with a model of its own is a kind in the range of the own places, but has none.
    let own_number =
        (!car && model.is_none() && !crate::race::active_cars::active().is_own_kind(set.kind))
            .then(|| own_place_number(set.kind))
            .flatten();
    if let Some(own) = own_number {
        if own >= OWN {
            return Err(BadInput("a kind past the records of the kinds' own places"));
        }
        let [size, y, angle] = own_place(&menus.lists, own)?;
        set.size = Some(size);
        set.place[1] = y;
        set.angle_x = angle;
    }
    set.object = find_object_of_kind(set.kind, scene);
    Ok(set)
}

/// Carousel entry `entry` in row place `row` set
/// up and drawn by `draw`.
pub fn draw_carousel_entry(
    shared: &RaceShared,
    view: &crate::race::view_scratch::ViewScratch,
    menus: &Menus,
    scene: &crate::scene::owner::Scene,
    entry: u32,
    row: u32,
    draw: &mut dyn FnMut() -> Result<(), Refused>,
) -> Result<(), Refused> {
    // An entry shown as a flat picture has no object: the picture is laid after the objects.
    if menus.screens.carousel.read().look_of(entry) == Some(EntryLook::Picture) {
        return Ok(());
    }
    let view_scale = f64::from(view.polygon.window.borrow().view_scale);
    let set = settings(shared, scene, menus, view_scale, entry, row)?;
    // A car whose body is not there yet is not drawn.
    if crate::menu::car_bodies::body_is_missing(set.kind, set.object) {
        return Ok(());
    }
    view.object.borrow_mut().place = set.place;
    if let Some(size) = set.size {
        view.object.borrow_mut().size = size;
    }
    view.object.borrow_mut().angles[0] = set.angle_x;
    view.object.borrow_mut().angles[1] = set.angle_y;
    view.polygon.window.borrow_mut().view_offset = [0; 2];
    menus.screens.carousel.write().kind = set.kind;
    view.cars.borrow_mut().object_number = set.object;
    draw()
}
