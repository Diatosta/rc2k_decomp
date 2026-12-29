//! The categories of the game's championship that runs: which groups borrowed drivers of the
//! classes the championship does not show, and with which cars (the rules are
//! `rc2k_core::menu::categories`). A new championship borrows them once its drivers are shuffled
//! (`borrow`), a loaded one takes the groups its drivers have (`resume`), and the drivers are
//! the game's again when it is over or left (`around_championship`).
//!
//! With no player in a category (nor in an A8 car in the first championship) nothing is
//! borrowed and every table is made as without this.

use crate::errors::{BadInput, Refused};
use crate::game_data::owner::GameData;
use crate::menu::owner::Menus;
use crate::menu::standings::{counted_players, walked};
use rc2k_core::menu::categories::{self as rules, FIRST_GROUP};
use rc2k_core::menu::modes::EventMode;
use rc2k_core::race::car_class::Group;
use std::cell::RefCell;

/// A group with borrowed drivers.
struct Borrowed {
    group: Group,
    /// The index (`rc2k_core::race::car_index`) of each car of the category.
    indices: Vec<u32>,
}

/// The groups of the championship that runs, the first `FIRST_GROUP`; none outside one.
struct Event {
    a8: bool,
    groups: Vec<Borrowed>,
}

impl Event {
    const NONE: Event = Event {
        a8: false,
        groups: Vec::new(),
    };
}

thread_local! {
    /// The menus' thread alone runs events and draws their pages.
    static EVENT: RefCell<Event> = const { RefCell::new(Event::NONE) };
}

/// The classes and groups of the event that runs, one past the last number.
pub fn class_count() -> u32 {
    EVENT.with_borrow(|event| FIRST_GROUP + event.groups.len() as u32)
}

/// The name of the class or group `class` when it is a borrowed one's of the event that runs.
pub fn borrowed_name(class: u32) -> Option<String> {
    let place = class.checked_sub(FIRST_GROUP)? as usize;
    EVENT.with_borrow(|event| Some(event.groups.get(place)?.group.name()?.to_owned()))
}

/// The drivers of the class or group `class`; none for a number that is neither.
pub fn driver_count(class: u32) -> Option<u32> {
    match class.checked_sub(FIRST_GROUP) {
        None => rc2k_core::saves::defaults::CLASS_DRIVER_COUNTS
            .get(class as usize)
            .copied(),
        Some(_) => (class < class_count()).then_some(rules::DRIVERS as u32),
    }
}

/// The time that stands for the class or group `class` on a stage of the class times `times`; none
/// for a number that is neither.
pub fn class_time(class: u32, times: [u32; 4]) -> Option<u32> {
    match class.checked_sub(FIRST_GROUP) {
        None => times.get(class as usize).copied(),
        Some(place) => EVENT.with_borrow(|event| {
            let borrowed = event.groups.get(place as usize)?;
            rules::stage_time(&borrowed.group, &borrowed.indices, times)
        }),
    }
}

/// The entries of the standings tables the players of each class or group take from: the
/// `game`'s for the four classes, the last borrowed driver's for each group.
pub fn player_places(game: [usize; 4]) -> Vec<usize> {
    EVENT.with_borrow(|event| {
        let borrowed = 0..event.groups.len();
        game.into_iter()
            .chain(borrowed.map(|place| rules::drivers_of(place, event.a8).end - 1))
            .collect()
    })
}

/// The class of the game a record is kept under for a player of the event's class `class` with car
/// `car`: a borrowed group's number means nothing after the event.
pub fn record_class(class: u32, car: u32) -> Result<u32, BadInput> {
    if class < FIRST_GROUP {
        return Ok(class);
    }
    crate::game_data::cars_store::game_class_of_car(car)
        .ok_or(BadInput("a player of a category whose car is not there"))
}

/// What each player of the event races in.
fn players(menus: &Menus, data: &GameData) -> Result<Vec<Group>, Refused> {
    counted_players(&menus.screens, &data.slots)?
        .iter()
        .map(|player| {
            let player = player.get();
            crate::game_data::cars_store::group_of_car(player.car_number)
                .ok_or_else(|| BadInput("a player's car that is not there").into())
        })
        .collect()
}

/// The numbers of the cars there are of the category `group`; none are looked for of a class, whose
/// drivers keep their cars.
fn cars_of(group: &Group) -> Vec<u32> {
    if group.category().is_none() {
        return Vec::new();
    }
    (0..crate::race::active_cars::count() as u32)
        .filter(|&car| crate::game_data::cars_store::group_of_car(car).as_ref() == Some(group))
        .collect()
}

fn put_in_force(groups: Vec<Group>, a8: bool) -> Result<(), BadInput> {
    let borrowed = groups
        .into_iter()
        .map(|group| {
            let indices = cars_of(&group)
                .into_iter()
                .map(|car| {
                    crate::race::active_cars::index_of(car)
                        .ok_or(BadInput("a category's car that is not in force"))
                })
                .collect::<Result<_, _>>()?;
            Ok(Borrowed { group, indices })
        })
        .collect::<Result<_, BadInput>>()?;
    EVENT.set(Event {
        a8,
        groups: borrowed,
    });
    Ok(())
}

/// A new championship's drivers are ready: each group its players need gets its own, and the
/// players are of their groups.
pub(super) fn borrow(menus: &Menus, data: &GameData, a8: bool) -> Result<(), Refused> {
    let players = players(menus, data)?;
    let groups = rules::borrowed(&players, a8);
    put_in_force(groups.clone(), a8)?;
    if groups.is_empty() {
        return Ok(());
    }
    if walked(&data.cars)? != crate::game_data::drivers_store::DRIVER_COUNT {
        return Err(BadInput("a championship without its 180 drivers").into());
    }
    for (place, group) in groups.iter().enumerate() {
        let cars = cars_of(group);
        let mut table = data.cars.drivers.write();
        for (k, n) in rules::drivers_of(place, a8).enumerate() {
            let driver = &mut table.drivers[n];
            driver.class = FIRST_GROUP + place as u32;
            if let Some(car) = rules::dealt_car(&cars, k) {
                driver.car = car;
            }
        }
        crate::program_log::log(&format!(
            "menu::categories: {} drivers of {} with the cars {cars:?}",
            rules::DRIVERS,
            group.name().unwrap_or_default()
        ));
    }
    let slots = counted_players(&menus.screens, &data.slots)?;
    for (player, group) in slots.iter().zip(&players) {
        let class = rules::class_in_event(group, &groups)
            .ok_or(BadInput("a player's category without drivers"))?;
        player.update(|p| p.class = class);
    }
    Ok(())
}

/// A saved championship was put back: the groups its drivers were borrowed for are in force again, or
/// the reason its file does not agree with its players' cars.
pub(super) fn resume(menus: &Menus, data: &GameData) -> Result<Result<(), &'static str>, Refused> {
    let players = players(menus, data)?;
    let saved: Vec<u32> = counted_players(&menus.screens, &data.slots)?
        .iter()
        .map(|p| p.get().class)
        .collect();
    let drivers: Vec<u32> = data
        .cars
        .drivers
        .read()
        .drivers
        .iter()
        .map(|d| d.class)
        .collect();
    let a8 = menus.play.champ_view.read().event_mode == EventMode::A8;
    match rules::saved_groups(&players, &saved, &drivers, a8) {
        Ok(groups) => Ok(Ok(put_in_force(groups, a8)?)),
        Err(why) => Ok(Err(why.0)),
    }
}

/// `championship` run with the drivers it borrows given back afterwards, whether it ends, is
/// left or refuses: each has the class and the car it had before.
pub(super) fn around_championship(
    championship: impl FnOnce() -> Result<(), Refused>,
    data: &GameData,
) -> Result<(), Refused> {
    let drivers = &data.cars.drivers;
    let own: std::collections::HashMap<u32, (u32, u32)> = drivers
        .read()
        .drivers
        .iter()
        .map(|d| (d.name_entry, (d.class, d.car)))
        .collect();
    let result = championship();
    EVENT.set(Event::NONE);
    for driver in &mut drivers.write().drivers {
        if driver.class < FIRST_GROUP {
            continue;
        }
        if let Some(&(class, car)) = own.get(&driver.name_entry) {
            (driver.class, driver.car) = (class, car);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_core::race::car_def::{CARS, ModCar, NewCar};

    /// The first car a mod adds, and the second.
    const FIRST: u32 = CARS as u32;
    /// A car of the game's A8 class, one of its A7 and one of its A5.
    const AN_A8_CAR: u32 = 2;
    const AN_A7_CAR: u32 = 3;
    const AN_A5_CAR: u32 = 13;

    fn added(id: &str, category: &str) -> ModCar {
        let text = format!("[car]\nname = \"X\"\nmodel = 3\ncategory = \"{category}\"\n");
        let car = NewCar::parse(id, &text).unwrap();
        ModCar {
            id: car.content_id(&"m".parse().unwrap()),
            car,
            own: None,
            icon: None,
        }
    }

    /// The class and the car of each driver.
    fn drivers(data: &GameData) -> Vec<(u32, u32)> {
        let table = data.cars.drivers.read();
        table.drivers.iter().map(|d| (d.class, d.car)).collect()
    }

    /// `test` with two cars of a mod in one category and one in another in force, and the players in
    /// `cars`; the game as it was afterwards.
    fn with_players(cars: &[u32], test: impl FnOnce(&'static Menus, &'static GameData)) {
        let data = crate::test_support::own::data();
        let _g = crate::test_support::test_lock();
        let menus = crate::test_support::own::menus();
        let before = drivers(data);
        let records: Vec<_> = data
            .slots
            .records
            .iter()
            .map(crate::game_data::players_store::PlayerRecord::get)
            .collect();
        let count = menus.screens.event.read().player_count;
        let end = data.cars.drivers.read().end;
        let new = [
            added("a", "N2000"),
            added("b", "n2000"),
            added("c", "S1600"),
        ];
        crate::race::active_cars::put_in_force(&[], &new);
        menus.screens.event.write().player_count = cars.len() as u32;
        data.cars.drivers.write().end = crate::game_data::drivers_store::END;
        for (record, &car) in data.slots.records.iter().zip(cars) {
            let class = crate::game_data::cars_store::game_class_of_car(car).unwrap();
            record.update(|p| p.take_car(car, class));
        }
        test(menus, data);
        assert_eq!(drivers(data), before, "the drivers are the game's again");
        crate::race::active_cars::put_in_force(&[], &[]);
        menus.screens.event.write().player_count = count;
        data.cars.drivers.write().end = end;
        for (record, was) in data.slots.records.iter().zip(records) {
            record.set(was);
        }
    }

    fn classes(data: &GameData, players: usize) -> Vec<u32> {
        let records = &data.slots.records[..players];
        records.iter().map(|r| r.get().class).collect()
    }

    #[test]
    fn a_championship_with_the_games_cars_borrows_nothing() {
        with_players(&[AN_A7_CAR, AN_A5_CAR], |menus, data| {
            let before = (drivers(data), classes(data, 2));
            borrow(menus, data, false).unwrap();
            assert_eq!((drivers(data), classes(data, 2)), before);
            assert_eq!(class_count(), FIRST_GROUP);
            assert_eq!(player_places([89, 139, 169, 179]), [89, 139, 169, 179]);
            assert_eq!(class_time(2, [10, 20, 30, 40]), Some(30));
            assert_eq!((class_time(4, [10; 4]), driver_count(4)), (None, None));
        });
    }

    #[test]
    fn each_category_has_drivers_in_its_cars_until_the_championship_is_over() {
        let players = [FIRST + 1, AN_A5_CAR, FIRST + 2, FIRST];
        with_players(&players, |menus, data| {
            let before = drivers(data);
            around_championship(
                || {
                    borrow(menus, data, false)?;
                    assert_eq!(classes(data, 4), [4, 3, 5, 4]);
                    let now = drivers(data);
                    assert_eq!(now[..3], [(4, FIRST), (4, FIRST + 1), (4, FIRST)]);
                    assert_eq!(now[20], (5, FIRST + 2));
                    assert_eq!(now[40..], before[40..]);
                    // Each group under the name its first player's car writes.
                    assert_eq!(borrowed_name(4).as_deref(), Some("n2000"));
                    assert_eq!(borrowed_name(5).as_deref(), Some("S1600"));
                    assert_eq!((borrowed_name(3), borrowed_name(6)), (None, None));
                    assert_eq!(player_places([89, 139, 169, 179])[4..], [19, 39]);
                    assert_eq!((driver_count(5), driver_count(6)), (Some(20), None));
                    // Cars with their model's figures are as fast as each other.
                    let times = [30_000, 31_000, 32_000, 33_000];
                    assert_eq!(class_time(4, times), class_time(5, times));
                    // A best time is kept under the car's class of the game.
                    assert_eq!(record_class(5, FIRST + 2)?, before[90].0);
                    assert_eq!(record_class(3, AN_A5_CAR)?, 3);
                    Err(BadInput("left").into())
                },
                data,
            )
            .unwrap_err();
            assert_eq!(class_count(), FIRST_GROUP);
        });
    }

    #[test]
    fn an_a8_car_in_the_first_championship_has_a8_rivals() {
        with_players(&[AN_A8_CAR], |menus, data| {
            let before = drivers(data);
            around_championship(
                || {
                    borrow(menus, data, false)?;
                    assert_eq!(classes(data, 1), [4]);
                    assert_eq!(borrowed_name(4).as_deref(), Some("A8"));
                    assert_eq!(class_time(4, [10, 20, 30, 40]), Some(10));
                    // The rivals keep their own cars.
                    let now = drivers(data);
                    assert!((0..20).all(|n| now[n] == (4, before[n].1)));
                    assert_eq!(now[20..], before[20..]);
                    Ok(())
                },
                data,
            )
            .unwrap();
        });
    }

    #[test]
    fn the_a8_championship_lends_the_other_classes_drivers() {
        with_players(&[AN_A8_CAR, FIRST], |menus, data| {
            around_championship(
                || {
                    borrow(menus, data, true)?;
                    assert_eq!(classes(data, 2), [0, 4]);
                    let now = drivers(data);
                    assert!(now[..90].iter().all(|d| d.0 == 0));
                    assert!(now[90..110].iter().all(|d| d.0 == 4));
                    Ok(())
                },
                data,
            )
            .unwrap();
        });
    }

    #[test]
    fn a_saved_game_goes_on_only_with_its_categories() {
        with_players(&[FIRST, AN_A5_CAR], |menus, data| {
            around_championship(
                || {
                    borrow(menus, data, false)?;
                    EVENT.set(Event::NONE);
                    assert_eq!(resume(menus, data)?, Ok(()));
                    assert_eq!(borrowed_name(4).as_deref(), Some("N2000"));
                    // The car is of the game's classes now.
                    data.slots.records[0].update(|p| p.car_number = AN_A5_CAR);
                    assert!(resume(menus, data)?.is_err());
                    Ok(())
                },
                data,
            )
            .unwrap();
        });
    }
}
