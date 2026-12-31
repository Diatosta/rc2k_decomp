//! The car choice's row of categories (the advanced page's "choose cars by category"): while a car
//! choice with the row is open, its carousel shows the part of the event's list that is of the
//! category chosen (`CarList::InCategory`, `rc2k_core::menu::car_browser`). Everything on the
//! screen reads that list and the entry shown in it; on leaving, the event's list and the shown
//! car's place in it are put back, so what comes after the choice is the same with the row or
//! without it.

use crate::errors::{BadInput, Refused};
use crate::game_data::cars_store::{description, group_of_car};
use crate::menu::lists_store::{CarList, CarListParts, most_list_entries};
use crate::menu::owner::Menus;
use crate::menu::screen_loop::{Entry, carousel};
use crate::owners::Owners;
use crate::strings::append_string_by_id::own_text;
use rc2k_core::menu::car_browser::Browser;
use rc2k_core::menu::car_lists::END;
use rc2k_core::scene::carousel::{CARS_RING, CarouselMenu, RAISED};
use rc2k_core::strings::letters;
use rc2k_core::strings::own::id;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

static ON: AtomicBool = AtomicBool::new(false);

/// The first item of a car choice's menu: the car's name, highlighted when the row is not there.
const CAR_ITEM: u32 = 1;

/// A car choice with the row.
struct Open {
    browser: Browser,
    /// What the heading's buffer held: the row borrows it for its text, and the page the car
    /// choice goes back to may still show it.
    heading: Vec<u8>,
}

thread_local! {
    /// The car choice that is open with the row, none without it. The menus' thread alone runs
    /// the screens and draws them.
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

/// Whether the car choice has the row (the advanced page's switch).
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

pub fn set_on(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// Whether the car choice that is open has the row.
pub fn is_open() -> bool {
    OPEN.with_borrow(Option::is_some)
}

/// Entry `n` of the cars of the category shown, the end mark past them (`CarList::InCategory`).
pub fn entry(n: u32) -> Result<u32, BadInput> {
    OPEN.with_borrow(|open| {
        open.as_ref()
            .map(|open| open.browser.entry(n))
            .ok_or(BadInput("a category's cars with no car choice by category"))
    })
}

/// Whether a car choice from `list` may have the row: a mod's picker names its own cars in its own
/// order, and the cars an arcade win shows are no choice.
fn has_categories(list: CarList) -> bool {
    !matches!(list, CarList::Picked | CarList::Shown | CarList::InCategory)
}

/// A car choice's set-up, once its carousel shows the event's list with the player's car in front:
/// with the row, the carousel is turned over to the cars of that car's category. `row` is the
/// row's item and `saved_item` the slot the screen keeps its highlight in: with no row the
/// highlight cannot be on it.
pub(super) fn begin(entry: &Entry, saved_item: usize, row: u32) -> Result<(), Refused> {
    OPEN.set(None);
    let (menus, data) = (entry.menus, entry.owners.data);
    let list = entry.cars.ok_or(BadInput("no list of cars"))?;
    if !on() || !has_categories(list) {
        let items = &menus.screens.items;
        if items.current(saved_item) == row {
            items.set_current(saved_item, CAR_ITEM);
        }
        return Ok(());
    }
    let parts = CarListParts::of(menus, data);
    let mut cars = Vec::new();
    for n in 0..most_list_entries() {
        let handle = menus.lists.car_entry(parts, list, n)?;
        if handle == END {
            break;
        }
        let car = description(&data.cars.table, handle)?.car;
        let group = group_of_car(car).ok_or(BadInput("a list's car that is not in force"))?;
        cars.push((handle, group));
    }
    let current = menus.screens.event.read().shown.car;
    OPEN.set(Some(Open {
        browser: Browser::new(&cars, current)?,
        heading: menus.text_buffers.stage_heading.read().to_vec(),
    }));
    show(entry)
}

/// The next category (`on`) or the one before: its cars on the carousel, at rest, the one last
/// looked at there in front.
pub(super) fn step(o: Owners<'static>, on: bool) -> Result<(), Refused> {
    let shown = o.menus.screens.event.read().shown.car;
    let another = OPEN
        .with_borrow_mut(|open| open.as_mut().map(|open| open.browser.step(shown, on)))
        .ok_or(BadInput("a category stepped with no row of categories"))?;
    if another {
        show(&Entry::new(o))?;
    }
    Ok(())
}

/// The car choice is left: the event's own list is the carousel's again, the shown car in front.
pub(super) fn leave(entry: &Entry) -> Result<(), Refused> {
    let Some(open) = OPEN.take() else {
        return Ok(());
    };
    let shown = entry.menus.screens.event.read().shown.car;
    let place = open
        .browser
        .place(shown)
        .ok_or(BadInput("a shown car past its category's"))?;
    carousel(entry, entry.cars)?;
    put_in_front(entry.menus, place);
    let heading = &entry.menus.text_buffers.stage_heading;
    heading.write_at(0, &open.heading, "the heading before the row")?;
    Ok(())
}

/// The carousel set up with the cars of the category shown, and the row's text.
fn show(entry: &Entry) -> Result<(), Refused> {
    let menus = entry.menus;
    let (front, group) = OPEN
        .with_borrow(|open| {
            let browser = &open.as_ref()?.browser;
            Some((browser.front(), browser.group().cloned()))
        })
        .ok_or(BadInput("no row of categories to show"))?;
    // The given list as it is: one car of a category is shown once.
    menus.screens.carousel.write().menu = CarouselMenu::GivenCars;
    carousel(entry, Some(CarList::InCategory))?;
    menus.screens.carousel.write().y = CARS_RING.y.wrapping_add(RAISED);
    put_in_front(menus, front);
    let mut text = match group {
        None => own_text(entry.owners.strings, id::EVERY_CATEGORY),
        Some(group) => letters::bytes_of(group.name().ok_or(BadInput("a class that has no name"))?),
    };
    text.push(0);
    menus
        .text_buffers
        .stage_heading
        .write_at(0, &text, "the car's category")?;
    Ok(())
}

/// Entry `entry` of the carousel's list in front and shown.
fn put_in_front(menus: &Menus, entry: u32) {
    menus.screens.carousel.write().front = entry;
    menus.screens.event.write().shown.car = entry;
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_core::menu::tables::MENUS;
    use rc2k_core::menu::tables_data::ItemFn;

    /// The row's item on each car choice, as the screens name it, over the car's name: with the
    /// row left out, the car's name and the gearing lead to each other as if it were not there.
    #[test]
    fn the_row_is_the_item_the_screens_name() {
        use rc2k_core::menu::navigation::{Link, walk};
        let menus = &crate::test_support::own::menus().tables.menus;
        for (menu, row, below) in [
            (
                &menus.select_car,
                super::super::select_car_loop::CATEGORY_ROW,
                2,
            ),
            (
                &menus.car_specs_display,
                super::super::car_specs_display_loop::CATEGORY_ROW,
                CAR_ITEM,
            ),
        ] {
            let item = |n| menu.fixed_item(n).unwrap();
            assert_eq!(
                item(row).on_key[2..],
                [ItemFn::PreviousCarCategory, ItemFn::NextCarCategory]
            );
            assert_eq!(item(row).action, item(CAR_ITEM).action);
            assert!(item(row).y < item(CAR_ITEM).y);
            // Up and down from the car's name, and from the item under it.
            for (from, up_or_down) in [(CAR_ITEM, 0), (CAR_ITEM, 1), (below, 0), (below, 1)] {
                let Link::To(first) = item(from).links[up_or_down] else {
                    panic!("{from} leads nowhere");
                };
                let to = |hidden: bool| {
                    walk(first, |n| {
                        Ok((item(n).links[up_or_down], hidden && n == row))
                    })
                    .unwrap()
                };
                let other = if from == CAR_ITEM { below } else { CAR_ITEM };
                assert_eq!(to(true), other);
            }
        }
        let rows = MENUS
            .iter()
            .flat_map(|menu| menu.items)
            .filter(|item| item.on_key.contains(&ItemFn::NextCarCategory));
        assert_eq!(rows.count(), 2);
    }
}
