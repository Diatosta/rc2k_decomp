//! The lists of cars that can be chosen, and what the cheats add to them. A list holds the
//! addresses of car descriptions and ends with -1; each has a room of so many dwords before the
//! next variable.

use crate::Invalid;
use crate::race::car_class::{A8, Group};

/// A list's end mark.
pub const END: u32 = u32::MAX;

/// The game's secret cars, by car number: the list its car choices are kept free of until a
/// cheat or an arcade win opens one.
pub const SECRET_CARS: [u32; 11] = [23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 6];

/// A list's entries before its end (`word` its dwords, asked in order up to the end).
/// Refused: no end within `room`.
pub fn entries(room: usize, word: impl Fn(usize) -> u32) -> Result<Vec<u32>, Invalid> {
    let cars: Vec<u32> = (0..room).map(word).take_while(|&e| e != END).collect();
    if cars.len() == room {
        return Err(Invalid("a list of cars without its end"));
    }
    Ok(cars)
}

/// `menu::add_clio_car`, for one list: where the car goes (over the end mark, with no new end after
/// it: a slip kept as is), none when the list has it.
pub fn place_if_missing(cars: &[u32], car: u32) -> Option<usize> {
    (!cars.contains(&car)).then_some(cars.len())
}

/// `menu::add_shown_car`: the shown car, entry `shown` of the shown list; it goes over
/// the cars' list's end mark, with no new end after it (as `add_clio_car`). Refused: a
/// shown car past its list.
pub fn shown_car(shown_list: &[u32], shown: u32) -> Result<u32, Invalid> {
    shown_list
        .get(shown as usize)
        .copied()
        .ok_or(Invalid("a shown car past the list"))
}

/// `menu::remove_secret_cars`: each list without the secret cars. Refused: a list left with no car,
/// more cars than the scratch list (`scratch`) has room for.
pub fn without_secret(
    lists: &[Vec<u32>],
    secret: &[u32],
    scratch: usize,
) -> Result<Vec<Vec<u32>>, Invalid> {
    lists
        .iter()
        .map(|cars| {
            let kept: Vec<u32> = cars
                .iter()
                .copied()
                .filter(|car| !secret.contains(car))
                .collect();
            if kept.is_empty() {
                return Err(Invalid("a list of cars with none that is not secret"));
            }
            if kept.len() > scratch {
                return Err(Invalid("more cars than the scratch list has room for"));
            }
            Ok(kept)
        })
        .collect()
}

/// What adding a car to a list came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Added {
    /// The car was put on the list.
    Put,
    /// The list had the car already.
    AlreadyThere,
}

/// The car added to a list of `room` dwords unless it is there.
/// Refused: no room for the car and the end after it.
pub(crate) fn add_car(cars: &mut Vec<u32>, room: usize, car: u32) -> Result<Added, Invalid> {
    if cars.contains(&car) {
        return Ok(Added::AlreadyThere);
    }
    if cars.len() + 2 > room {
        return Err(Invalid("a list of cars without room for one more"));
    }
    cars.push(car);
    Ok(Added::Put)
}

/// Where entry `n` of a list the player chooses a car from is, when the cars the mods add come after
/// the `own` entries of the list as it is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// The kept list's entry.
    Kept(u32),
    /// The `k`th of the cars the mods add.
    Added(u32),
    /// The list's end.
    End,
}

/// Entry `n` of a list of `own` kept entries followed by `added` cars: the kept ones, the added ones,
/// the end mark; past it the list as it is kept goes on, `added` entries earlier.
pub fn entry_among(own: u32, added: u32, n: u32) -> Entry {
    if n < own {
        return Entry::Kept(n);
    }
    let past = n - own;
    if past < added {
        Entry::Added(past)
    } else if past == added {
        Entry::End
    } else {
        Entry::Kept(n - added)
    }
}

/// The lists of cars the menus hand to the car screens and the carousels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarList {
    /// The single rally's first list (by `ScreenFlow.car_list_kind`), the network game's
    /// without a won car.
    First,
    /// The single rally's second, the time trial's and the arcade's.
    Second,
    /// The network game's with a won car (the Clio and the extra cars).
    WithClio,
    /// The championship's.
    Championship,
    /// The A8 game's (and the six fixed kinds' carousel).
    A8,
    /// The cheat "Unlock Cars"'s (bit 1).
    Cheat,
    /// The arcade's shown cars.
    Shown,
    /// The network game's list without a won car: `First`'s cars, and those the mods in force add
    /// (a network game's mods in force are the session's, the same on every machine).
    NetFirst,
    /// The network game's list with a won car: `WithClio`'s cars, and those the session's mods add.
    NetWithClio,
    /// The cars a mod's program asked the car screen to pick from (`PickCar`), in its order: kept
    /// in memory for the one screen, never in the saved lists.
    Picked,
    /// The cheat "Unlock Cars"'s in the first championship: its cars but the A8 ones, which have a
    /// championship of their own.
    CheatChampionship,
    /// The part of an event's list its category row shows (`car_browser::Browser`): only while a
    /// car choice with the row is open, never handed to one.
    InCategory,
}

impl CarList {
    const ALL: [CarList; 12] = [
        Self::First,
        Self::Second,
        Self::WithClio,
        Self::Championship,
        Self::A8,
        Self::Cheat,
        Self::Shown,
        Self::NetFirst,
        Self::NetWithClio,
        Self::Picked,
        Self::CheatChampionship,
        Self::InCategory,
    ];

    /// The list of every car an event takes, whose own list is this one: what the cheat "Unlock
    /// Cars" shows in its place, and a car named on the command line is looked for in. The A8
    /// championship takes no car but its own list's, and the first none of the A8 class.
    pub fn every_car(self) -> CarList {
        match self {
            Self::A8 => Self::A8,
            Self::Championship | Self::CheatChampionship => Self::CheatChampionship,
            _ => Self::Cheat,
        }
    }

    /// Whether a car of `group` may be on the list. Only the two championships ask: the A8's cars
    /// are of that class alone, the first's of any other class or category.
    pub fn takes(self, group: &Group) -> bool {
        let a8 = *group == Group::Class(A8);
        match self {
            Self::A8 => a8,
            Self::Championship | Self::CheatChampionship => !a8,
            _ => true,
        }
    }

    /// The number a game variable keeps for the list (0 stands for none).
    pub fn code(self) -> u32 {
        Self::ALL
            .iter()
            .position(|&l| l == self)
            .map_or(0, |n| n as u32 + 1)
    }

    /// The list a game variable's number names: none for 0. Refused: a number naming no
    /// list.
    pub fn from_code(code: u32) -> Result<Option<CarList>, Invalid> {
        match code {
            0 => Ok(None),
            n => Self::ALL
                .get(n as usize - 1)
                .copied()
                .map(Some)
                .ok_or(Invalid("a number that names no list of cars")),
        }
    }
}

/// `menu::cheat_car_list`: whether the cheat's car list is chosen: the
/// cheat "Unlock Cars" (bit 1) on.
pub fn cheat_cars(cheats: u32) -> bool {
    cheats & 1 << 1 != 0
}

/// What a cheat does besides being logged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cheat {
    /// The bit stays set (other code looks at it).
    Stays,
    /// The bit is cleared.
    Cleared,
    /// The bit is cleared and its car added to the first list; `true` (an A8 car): to the
    /// second too.
    Car(bool),
    /// The bit stays set and `RaceState.settings.a8_game` becomes 1.
    Stores,
}

/// What each cheat does, by bit (the cheat's name beside it).
pub const CHEATS: [Cheat; 19] = [
    Cheat::Stays,      // 1 Unlock Arcade
    Cheat::Stays,      // 2 Unlock Cars
    Cheat::Car(true),  // 3 Spud
    Cheat::Car(false), // 4 Sheep
    Cheat::Car(true),  // 5 Cow
    Cheat::Car(true),  // 6 MF Sports
    Cheat::Car(true),  // 7 Max Power
    Cheat::Car(false), // 8 Local Shop
    Cheat::Car(false), // 9 Bolt's Pug
    Cheat::Car(false), // 10 Skip
    Cheat::Cleared,    // 11
    Cheat::Car(true),  // 12 MF Hatchback
    Cheat::Car(false), // 13 Sheep Wagon
    Cheat::Stays,      // 14 No Damage
    Cheat::Stays,      // 15 Damage Timer
    Cheat::Stays,      // 16
    Cheat::Stays,      // 17 Arcade Timer
    Cheat::Stores,     // 18 Enable A8 Game
    Cheat::Stores,     // 19 Reverse Sim Tracks
];

/// A list and its room.
pub struct List {
    pub cars: Vec<u32>,
    pub room: usize,
    /// A car was added.
    pub changed: bool,
}

/// What `apply_cheats` leaves: the cheats' bits, whether `RaceState.settings.a8_game` becomes 1,
/// and the bits whose lines are logged, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    pub cheats: u32,
    pub stores: bool,
    pub logged: Vec<usize>,
}

/// `menu::apply_cheats` on the two lists (`car` gives a cheat's car by its bit). Refused
/// (nothing changed for the caller to write): a list without room for a car more.
pub fn apply_cheats(
    cheats: u32,
    first: &mut List,
    second: &mut List,
    car: impl Fn(usize) -> u32,
) -> Result<Applied, Invalid> {
    let mut a = Applied {
        cheats,
        stores: false,
        logged: Vec::new(),
    };
    for (bit, does) in CHEATS.into_iter().enumerate() {
        if a.cheats & (1 << bit) == 0 {
            continue;
        }
        a.logged.push(bit);
        match does {
            Cheat::Stays => {}
            Cheat::Cleared => a.cheats &= !(1 << bit),
            Cheat::Car(both) => {
                a.cheats &= !(1 << bit);
                let car = car(bit);
                if add_car(&mut first.cars, first.room, car)? == Added::Put {
                    first.changed = true;
                }
                if both && add_car(&mut second.cars, second.room, car)? == Added::Put {
                    second.changed = true;
                }
            }
            Cheat::Stores => a.stores = true,
        }
    }
    Ok(a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cars_a_mod_adds_come_after_the_kept_ones_and_before_the_end() {
        let at = |n| entry_among(3, 2, n);
        assert_eq!(
            (0..8).map(at).collect::<Vec<_>>(),
            [
                Entry::Kept(0),
                Entry::Kept(1),
                Entry::Kept(2),
                Entry::Added(0),
                Entry::Added(1),
                Entry::End,
                Entry::Kept(4),
                Entry::Kept(5),
            ]
        );
        // With none added the list is the kept one, its end where it was.
        assert_eq!(entry_among(3, 0, 3), Entry::End);
        assert_eq!(entry_among(3, 0, 4), Entry::Kept(4));
    }

    #[test]
    fn lists() {
        let words = [5, 6, END, 7];
        assert_eq!(entries(4, |n| words[n]), Ok(vec![5, 6]));
        assert!(entries(2, |n| words[n]).is_err());
        assert!(cheat_cars(2) && !cheat_cars(0xFFFF_FFFD));
        for list in CarList::ALL {
            assert_eq!(CarList::from_code(list.code()), Ok(Some(list)));
        }
        assert_eq!(CarList::from_code(0), Ok(None));
        assert!(CarList::from_code(13).is_err());
        assert_eq!(shown_car(&[7, 8], 1), Ok(8));
        assert!(shown_car(&[7, 8], 2).is_err());
        assert_eq!(place_if_missing(&[5, 6], 6), None);
        assert_eq!(place_if_missing(&[5, 6], 9), Some(2));
        assert_eq!(
            without_secret(&[vec![1, 2, 3], vec![2, 4]], &[2], 5),
            Ok(vec![vec![1, 3], vec![4]])
        );
        assert!(without_secret(&[vec![2]], &[2], 5).is_err());
        assert!(without_secret(&[vec![1, 3]], &[2], 1).is_err());
        let mut cars = vec![1];
        assert_eq!(add_car(&mut cars, 3, 1), Ok(Added::AlreadyThere));
        assert_eq!(add_car(&mut cars, 3, 2), Ok(Added::Put));
        assert!(add_car(&mut cars, 3, 4).is_err());
    }

    #[test]
    fn the_a8_cars_and_the_others_have_a_championship_each() {
        let groups = ["A8", "A7", "A5", "BR7"].map(|name| Group::parse(name).unwrap());
        let taken = |list: CarList| groups.each_ref().map(|group| list.takes(group));
        assert_eq!(taken(CarList::A8), [true, false, false, false]);
        for list in [CarList::Championship, CarList::Championship.every_car()] {
            assert_eq!(taken(list), [false, true, true, true]);
        }
        assert_eq!(taken(CarList::Second.every_car()), [true; 4]);
        assert_eq!(CarList::A8.every_car(), CarList::A8);
    }

    #[test]
    fn cheats() {
        let mut first = List {
            cars: vec![100],
            room: 10,
            changed: false,
        };
        let mut second = List {
            cars: vec![],
            room: 10,
            changed: false,
        };
        let bits = 1 | 1 << 6 | 1 << 10 | 1 << 17;
        let a = apply_cheats(bits, &mut first, &mut second, |bit| 200 + bit as u32).unwrap();
        assert_eq!(
            a,
            Applied {
                cheats: 1 | 1 << 17,
                stores: true,
                logged: vec![0, 6, 10, 17],
            }
        );
        assert_eq!((first.cars, first.changed), (vec![100, 206], true));
        assert_eq!((second.cars, second.changed), (vec![206], true));
        // Max Power already in the first list goes to the second all the same.
        let mut first = List {
            cars: vec![206],
            room: 10,
            changed: false,
        };
        let mut second = List {
            cars: vec![],
            room: 10,
            changed: false,
        };
        apply_cheats(1 << 6, &mut first, &mut second, |bit| 200 + bit as u32).unwrap();
        assert!(!first.changed && second.changed);
        assert_eq!(second.cars, vec![206]);
    }
}
