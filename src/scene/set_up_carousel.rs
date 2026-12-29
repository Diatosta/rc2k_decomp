//! `scene::set_up_carousel`: the carousel of the current menu: its entries' kinds, the
//! eight textures of its menu, its size, place and spacing. Takes a list of cars (the given-cars menus
//! only).
//!
//! 21 menus have their own set-up, all here. Seventeen are only stores
//! (`scene/carousel_set_ups.rs`): the carousel is switched on, the eight textures are set to
//! -1 and then that menu's numbers, the object's size, the entries' kinds, the entry count, the
//! front, angle and direction 0, and the spacing and place.
//! - 0xB (the list of all cars) and 0xD (a list given by the caller): the list is kept as the
//!   carousel's list; for each entry until -1, the car's number (its first dword) picks a kind
//!   from `car_kinds`, which goes to the next entry's kind; the count goes to the carousel's
//!   count (and one less to the cars' last-index variable); then the size (0xF, 0xC), the
//!   front, angle and direction 0, the spacing and place of the cars' carousels, the angle
//!   about x (0x10FF) and the height (0xFFFE6000);
//! - 0xE as 0xD, but first the list is counted from its second entry (its first is not looked
//!   at) and a list of one car has that car copied over its -1 (this shows one car twice: the
//!   list is changed, and is then read on to its next -1);
//! - 0xC the six fixed kinds 0x195 .. 0x1BD with the fixed list of cars.
//!
//! 26 callers (the screen loops' set-up). Refuses, for the cars' carousels, no list, a list
//! without its -1 within 0x100 entries, an entry that is not there, and a car's number of 0x400
//! or more.

use crate::errors::{BadInput, Refused};
use crate::menu::lists_store::{CarList, CarListParts};
use crate::scene::carousel_set_ups::PLAIN;

// ---- game data ----
use crate::menu::carousel_store::Carousel;
use rc2k_core::menu::navigation::Way;
use rc2k_core::scene::carousel::{self, CARS_RING, CarouselMenu};

/// A dword of the menus' carousel or of its list of textures.
#[derive(Clone, Copy)]
pub enum Field {
    /// `Carousel::textures[k]`.
    Texture(usize),
    /// `carousel.kinds[k]`.
    Kind(usize),
    Count,
    Front,
    Angle,
    Spacing,
    Y,
    Z,
    Forward,
}

impl Field {
    /// `value` stored in the field.
    pub fn set(self, carousel: &Carousel, value: u32) {
        let mut fields = carousel.write();
        match self {
            Field::Texture(k) => fields.textures[k] = value,
            Field::Kind(k) => fields.kinds[k] = value,
            Field::Count => fields.count = value,
            Field::Front => fields.front = value,
            Field::Angle => fields.angle = value,
            Field::Spacing => fields.spacing = value,
            Field::Y => fields.y = value,
            Field::Z => fields.z = value,
            Field::Forward => fields.forward = value,
        }
    }
}

/// One step of a carousel's set-up.
#[derive(Clone, Copy)]
pub enum Op {
    /// A dword of the menus' carousel.
    Set(Field, u32),
    /// A dword of the race block's, found at run time (those statics do not deref in a `const`).
    Run(fn(&crate::scene::scratch_store::DrawingScratch, u32), u32),
    /// The carousel at rest (its turn's direction).
    AtRest,
    /// The eight textures of the menu set to -1.
    Fill,
}

/// The cars' carousels' stores after their entries.
const CARS_TAIL: [Op; 9] = [
    Op::Set(Field::Front, 0),
    Op::Set(Field::Angle, 0),
    Op::AtRest,
    Op::Set(Field::Spacing, CARS_RING.spacing),
    Op::Set(Field::Y, CARS_RING.y),
    Op::Set(Field::Z, CARS_RING.z),
    Op::Set(Field::Forward, CARS_RING.forward),
    Op::Run(
        |scratch, value| scratch.front_end().object.borrow_mut().angles[0] = value,
        CAR_TILT,
    ),
    Op::Run(
        |scratch, value| scratch.front_end().object.borrow_mut().place[1] = value,
        0xFFFE_6000,
    ),
];

/// The objects of its levels: the numbers 1 to 6.
const LEVEL_KINDS: [u32; 6] = [0x259, 0x25A, 0x25B, 0x25C, 0x25D, 0x25E];

/// The object of the options menu's mods item, the same as the save code item's before it.
const MODS_KIND: u32 = 0x268;

/// The object of an entry a mod's program has in the rally modes menu when the entry chose
/// none: the time trial's, whose textures the menu already holds.
const RALLY_MODE_KIND: u32 = 0x26B;

/// How a car stands on a ring: its size and its tilt towards the player, as the car choice's
/// tail sets them for every car.
pub(crate) const CAR_SIZE: u32 = 0xC;
pub(crate) const CAR_TILT: u32 = 0x10FF;

/// The six kinds of the fixed-cars menu.
const FIXED_KINDS: [u32; 6] = [0x195, 0x199, 0x19F, 0x1A5, 0x1AD, 0x1BD];

/// A store of the tables (never a `Fill`).
fn run_op(carousel: &Carousel, scratch: &crate::scene::scratch_store::DrawingScratch, op: Op) {
    match op {
        Op::Set(field, value) => field.set(carousel, value),
        Op::Run(write, value) => write(scratch, value),
        Op::AtRest => carousel.write().direction = Way::Still,
        Op::Fill => unreachable!("the cars' tail has no fill"),
    }
}

/// Runs `f` with a reader of the list's entries (by number) that answers the list's end
/// where an entry is past the lists, and refuses afterwards: the core's checks take
/// readers that cannot fail.
fn reading<R>(
    parts: CarListParts,
    list: CarList,
    f: impl FnOnce(&dyn Fn(usize) -> u32) -> R,
) -> Result<R, BadInput> {
    let failed = std::cell::Cell::new(None);
    let read = |n: usize| match list_entry(parts, list, n) {
        Ok(word) => word,
        Err(e) => {
            failed.set(Some(e));
            carousel::END
        }
    };
    let result = f(&read);
    match failed.take() {
        Some(e) => Err(e),
        None => Ok(result),
    }
}

fn list_entry(parts: CarListParts, list: CarList, n: usize) -> Result<u32, BadInput> {
    parts.lists.car_entry(parts, list, n as u32)
}

/// The checks of a list of cars, before anything is written (see
/// `rc2k_core::scene::carousel::check_cars`).
fn check_cars(parts: CarListParts, list: CarList, from_second: bool) -> Result<(), Refused> {
    reading(parts, list, |read| {
        let failed = std::cell::Cell::new(None);
        // A car's number: the first dword of the description its handle names.
        let number =
            |car: u32| match crate::game_data::cars_store::description(&parts.cars.table, car)
                .map(|d| d.car)
            {
                Ok(n) => n,
                Err(e) => {
                    failed.set(Some(e));
                    carousel::END
                }
            };
        let checked = carousel::check_cars(
            read,
            number,
            from_second,
            crate::menu::lists_store::most_list_entries() as usize,
            crate::race::active_cars::count() as u32,
        );
        failed.take().map_or(Ok(checked), Err)
    })???;
    Ok(())
}

/// The cars' carousels, from the list; `size` the object's size.
fn cars(
    parts: CarListParts,
    scratch: &crate::scene::scratch_store::DrawingScratch,
    list: CarList,
    size: u32,
) -> Result<(), BadInput> {
    {
        parts.carousel.set_list(list);
        let mut n = 0;
        loop {
            let car = list_entry(parts, list, n)?;
            if car == carousel::END {
                break;
            }
            // A car a mod adds is shown as its model, or as its own model.
            let number = crate::game_data::cars_store::description(&parts.cars.table, car)?.car;
            let kind = car_kind(parts, number)?;
            parts.carousel.write().kinds[n] = kind;
            n += 1;
        }
        parts.carousel.write().count = n as u32;
        let last = (n as u32).wrapping_sub(1);
        parts.cars.table.write().last_car = last;
        scratch.front_end().object.borrow_mut().size = size;
        for op in CARS_TAIL {
            run_op(parts.carousel, scratch, op);
        }
    }
    Ok(())
}

/// The pictures the menu `menu` holds for its own objects (`Carousel::textures`), for a menu
/// with a plain list.
pub(crate) fn menu_pictures(menu: CarouselMenu) -> Vec<u32> {
    PLAIN[menu as usize]
        .unwrap_or_default()
        .iter()
        .filter_map(|op| match op {
            Op::Set(Field::Texture(_), picture) => Some(*picture),
            _ => None,
        })
        .collect()
}

/// The kind of the object car `number` is shown as on a ring: its model's, or its own model.
pub(crate) fn car_kind(parts: CarListParts, number: u32) -> Result<u32, BadInput> {
    let first = crate::race::active_cars::model_of(number);
    // `car_kinds` has 35 entries; a number past them is refused (fixed: "Four tables read past
    // their end" in `wiki/playing/Fixed-bugs.md`).
    Ok(match crate::race::active_cars::own_record_of(number) {
        Some(_) => crate::race::active_cars::kinds().known_object_kinds[number as usize],
        None => *parts
            .lists
            .read()
            .car_kinds
            .get(first as usize)
            .ok_or(BadInput("a car past the 35 car kinds"))?,
    })
}

/// `list` is the list of cars for the given-cars menus (the other menus use their own).
// Logic: `rc2k_core::scene::carousel::{check_cars, list_end}`
pub fn set_up_carousel(
    parts: CarListParts,
    scratch: &crate::scene::scratch_store::DrawingScratch,
    list: Option<CarList>,
) -> Result<(), Refused> {
    parts.carousel.write().looks.clear();
    let given = || list.ok_or(BadInput("no list of cars"));
    {
        let menu = parts.carousel.read().menu;
        match menu {
            CarouselMenu::AllCars => {
                check_cars(parts, CarList::First, false)?;
                cars(parts, scratch, CarList::First, 0xF)?;
            }
            CarouselMenu::FixedCars => {
                parts.carousel.set_list(CarList::A8);
                scratch.front_end().object.borrow_mut().size = 0xCu32;
                let cars = crate::race::active_cars::active();
                for (entry, kind) in FIXED_KINDS.into_iter().enumerate() {
                    parts.carousel.write().kinds[entry] = cars.shown_kind(kind);
                }
                parts.carousel.write().count = 6u32;
                parts.cars.table.write().last_car = 5u32;
                for op in CARS_TAIL {
                    run_op(parts.carousel, scratch, op);
                }
            }
            CarouselMenu::GivenCars => {
                let list = given()?;
                check_cars(parts, list, false)?;
                cars(parts, scratch, list, 0xC)?;
            }
            CarouselMenu::GivenFromSecond => {
                let list = given()?;
                check_cars(parts, list, true)?;
                let count = reading(parts, list, |read| {
                    let most = crate::menu::lists_store::most_list_entries() as usize;
                    carousel::list_end(read, 1, most).unwrap_or(0)
                })?;
                if count == 1 {
                    let first = list_entry(parts, list, 0)?;
                    parts.lists.set_car_entry(parts, list, 1, first)?;
                }
                cars(parts, scratch, list, 0xC)?;
            }
            _ => {
                let ops = PLAIN[menu as usize].ok_or(BadInput("a menu without its list"))?;
                for op in ops {
                    match *op {
                        Op::Set(field, value) => field.set(parts.carousel, value),
                        Op::Run(write, value) => write(scratch, value),
                        Op::AtRest => parts.carousel.write().direction = Way::Still,
                        Op::Fill => parts.carousel.write().textures = [carousel::NONE; 8],
                    }
                }
                // Without network play the main menu has no network entry in its carousel.
                if !crate::platform::caps::NETWORK && menu == CarouselMenu::MainMenu {
                    let mut carousel = parts.carousel.write();
                    carousel.kinds[2] = carousel.kinds[3];
                    carousel.kinds[3] = carousel.kinds[4];
                    carousel.count = 4u32;
                }
                // The options menu has an item for the mods' page before the way back's, with an
                // object of its own: the way back's object stays with the last item.
                if menu == CarouselMenu::Options {
                    let mut carousel = parts.carousel.write();
                    let back = carousel.count as usize - 1;
                    carousel.kinds[back + 1] = carousel.kinds[back];
                    carousel.kinds[back] = MODS_KIND;
                    carousel.count += 1;
                }
                // The rally modes menu has an object for each entry of the mods' programs before
                // the way back's; a program's own ring has its items' objects in place of the
                // game's.
                if menu == CarouselMenu::StartRally {
                    let objects = crate::programs::menus::rally_mode_objects();
                    let shown = objects
                        .iter()
                        .map(|object| {
                            crate::menu::rally_mode_ring::shown_as(parts, object.as_ref())
                        })
                        .collect::<Result<Vec<_>, BadInput>>()?;
                    let mut carousel = parts.carousel.write();
                    let way_back = carousel.kinds[carousel.count as usize - 1];
                    let first = crate::menu::program_screen::ring_game_objects() as usize;
                    for (k, shown) in shown.iter().enumerate() {
                        carousel.kinds[first + k] = shown.kind.unwrap_or(RALLY_MODE_KIND);
                        if let Some(look) = shown.look {
                            carousel.looks.push(((first + k) as u32, look));
                        }
                        // The pictures the object needs go to the menu's free places.
                        for &picture in &shown.pictures {
                            if carousel.textures.contains(&picture) {
                                continue;
                            }
                            let free = carousel
                                .textures
                                .iter()
                                .position(|&held| held == carousel::NONE)
                                .ok_or(BadInput("a menu object past the menu's pictures"))?;
                            carousel.textures[free] = picture;
                        }
                    }
                    carousel.kinds[first + shown.len()] = way_back;
                    carousel.count = (first + shown.len() + 1) as u32;
                }
                // A program's choice of players has an object for each number it offers and the
                // way back.
                if menu == CarouselMenu::Players
                    && let Some(items) = crate::menu::program_screen::players_items_shown()
                {
                    let mut carousel = parts.carousel.write();
                    let kinds = carousel.kinds.clone();
                    for (entry, item) in items.iter().enumerate() {
                        carousel.kinds[entry] = kinds[*item as usize - 1];
                    }
                    carousel.count = items.len() as u32;
                }
                // The arcade's level choice has an object for each of the mods' levels, a number
                // like the game's levels', before the way back's.
                if menu == CarouselMenu::ArcadeSelectLevel {
                    let mut carousel = parts.carousel.write();
                    let first = carousel.count as usize - 1;
                    let rallies = crate::mods::arcade_level_count();
                    let back = carousel.kinds[first];
                    for k in 0..rallies {
                        carousel.kinds[first + k] = LEVEL_KINDS[k % LEVEL_KINDS.len()];
                    }
                    carousel.kinds[first + rallies] = back;
                    carousel.count += rallies as u32;
                }
            }
        }
        Ok(())
    }
}
