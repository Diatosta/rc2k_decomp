//! The carousel's pictures: the four visible entries, the four held pictures with their eight
//! texture slots each, the entries drawn, and the lists of cars.

use crate::Invalid;

/// No picture.
pub const NONE: u32 = super::pictures::NONE;

/// The front end's menus that have a carousel of objects, in the order of their numbers (the number
/// indexes the menus' tables).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CarouselMenu {
    #[default]
    MainMenu = 0,
    StartRally = 1,
    /// The new simulations' and the time trial's players.
    NewSimulation = 2,
    /// A set-up the tables hold that no screen selects.
    Unused3 = 3,
    /// A set-up the tables hold that no screen selects.
    Unused4 = 4,
    ArcadeSelectLevel = 5,
    NetworkRally = 6,
    Options = 7,
    PlayerDetails = 8,
    Information = 9,
    /// The championship's standings and service reviews.
    ChampionshipStandings = 0xA,
    /// All the cars.
    AllCars = 0xB,
    /// The six fixed kinds of cars.
    FixedCars = 0xC,
    /// A list of cars the caller gives.
    GivenCars = 0xD,
    /// Such a list counted from its second entry.
    GivenFromSecond = 0xE,
    /// The single rally's and the arcade's first review.
    Review = 0xF,
    /// The arcade's next-level and retry reviews.
    ArcadeReview = 0x10,
    InGameOptions = 0x11,
    /// A set-up the tables hold that no screen selects.
    Unused12 = 0x12,
    ChampionshipRaces = 0x13,
    ChampionshipEnd = 0x14,
    /// The single rally's players.
    Players = 0x15,
}

impl CarouselMenu {
    /// The menus whose carousel shows pictures (the cars' menus).
    pub fn shows_pictures(self) -> bool {
        matches!(
            self,
            Self::AllCars | Self::FixedCars | Self::GivenCars | Self::GivenFromSecond
        )
    }
}

/// The four visible entries (one before the front, three after), wrapping at `count`.
pub fn visible_entries(front: u32, count: u32) -> [u32; 4] {
    let mut entry = if front == 0 { count } else { front }.wrapping_sub(1);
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

/// Held pictures still wanted stay in place; the others give their places to the newly
/// wanted, in order. Gives what is left wanted and the held.
pub fn keep_held(mut wanted: [u32; 4], mut held: [u32; 4]) -> ([u32; 4], [u32; 4]) {
    for held in &mut held {
        match wanted.iter().position(|w| w == held) {
            Some(place) => wanted[place] = NONE,
            None => *held = NONE,
        }
    }
    for &w in &wanted {
        if w != NONE
            && let Some(free) = held.iter().position(|&h| h == NONE)
        {
            held[free] = w;
        }
    }
    (wanted, held)
}

/// Each place's eight slots want its picture's eight textures (picture * 8 from the kind's
/// first, wrapping).
pub fn picture_textures(held: [u32; 4], first_texture: u32) -> [u32; 32] {
    std::array::from_fn(|n| {
        (held[n / 8] << 3)
            .wrapping_add(first_texture)
            .wrapping_add(n as u32 % 8)
    })
}

/// The entries drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Drawn {
    /// None (no entries, or a count past 0x80000000, signed).
    Nothing,
    /// (entry, place): the one before the front at -1, the front at 0, the next at 1, and
    /// while the carousel turns the one after at 2. A carousel of one has its entry in front and
    /// nothing beside it.
    Row(Vec<(u32, u32)>),
}

/// The entries drawn; `front` and `turning` are asked only for a row.
pub fn drawn(count: u32, front: impl FnOnce() -> u32, turning: impl FnOnce() -> bool) -> Drawn {
    if count == 1 {
        return Drawn::Row(vec![(0, 0)]);
    }
    if (count.wrapping_sub(1) as i32) < 0 {
        return Drawn::Nothing;
    }
    let entries = visible_entries(front(), count);
    let shown = if turning() { 4 } else { 3 };
    Drawn::Row(
        entries[..shown]
            .iter()
            .zip([BEFORE_FRONT, 0, 1, 2])
            .map(|(&e, place)| (e, place))
            .collect(),
    )
}

/// The place a row has before the front entry (the row's number is signed).
pub const BEFORE_FRONT: u32 = u32::MAX;

/// Where the entries of a ring stand: the x spacing of the places, the y and z of the row, and how
/// far the entry in front is brought forward (16.16 numbers, as the object's place is).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RingGeometry {
    pub spacing: u32,
    pub y: u32,
    pub z: u32,
    pub forward: u32,
}

/// The ring the cars' menus turn their cars on.
pub const CARS_RING: RingGeometry = RingGeometry {
    spacing: 0x36BC0,
    y: 0xFFFF_4000,
    z: 0x5F000,
    forward: 0x20000,
};

/// How much higher the cars stand on a car choice with a row more over the car's name, so that the
/// front one, the nearest and lowest on the screen, stays clear of the row's words.
pub const RAISED: u32 = 0x3400;

/// The place (x, y, z) an entry has in the ring at `row` (`BEFORE_FRONT`, 0 the front, 1, 2),
/// while the ring is `turn` of the way round its step (the carousel's angle, a fraction of 2^32;
/// 0 at rest): the row moves sideways by the turn's share of a spacing, and the entry leaving
/// the front goes back as the one arriving comes forward.
pub fn ring_place(ring: RingGeometry, turn: u32, row: u32) -> [u32; 3] {
    let high = |a: u32, b: u32| ((u64::from(a) * u64::from(b)) >> 32) as u32;
    let x = high(ring.spacing, !turn)
        .wrapping_add((ring.spacing as i32).wrapping_mul(row.wrapping_sub(1) as i32) as u32);
    let z = match row {
        0 => ring.z.wrapping_sub(high(!turn, ring.forward)),
        1 => ring.z.wrapping_sub(high(turn, ring.forward)),
        _ => ring.z,
    };
    [x, ring.y, z]
}

/// The first kind that has a place of its own (the kinds below it are the known ones and the
/// car kinds; the number is signed).
const FIRST_OWN_KIND: u32 = 0x259;

/// The number of a kind's own place, for a kind that has one.
pub fn own_place_number(kind: u32) -> Option<u32> {
    ((kind as i32) >= FIRST_OWN_KIND as i32).then(|| kind - FIRST_OWN_KIND)
}

/// What a kind's own place holds for a y or an angle it leaves as the object has it.
const NOT_SET: u32 = u32::MAX;

/// A kind's own place's y or angle word as what it sets: `None` for the word that leaves it.
pub fn own_place_value(word: u32) -> Option<u32> {
    (word != NOT_SET).then_some(word)
}

/// The entries a list of the game's own is looked at through for its end (-1). A list the mods'
/// cars follow is looked at that many entries further.
pub const LIST_ENTRIES: usize = 0x100;
pub const END: u32 = crate::menu::car_lists::END;

/// Where a list's end is from entry `from` on, within `most` entries.
pub fn list_end(entry: impl Fn(usize) -> u32, from: usize, most: usize) -> Option<usize> {
    (from..most).find(|&n| entry(n) == END)
}

/// Checks a list of cars before anything is written: refuses a list without its end within `most`
/// entries, a missing car, or a car number that is none of the `cars` in force. With `from_second` (the given-from-second menu) the list
/// is checked as it is after a list of one has had its car copied over its end.
pub fn check_cars(
    entry: impl Fn(usize) -> u32,
    number: impl Fn(u32) -> u32,
    from_second: bool,
    most: usize,
    cars: u32,
) -> Result<(), Invalid> {
    let copied = if from_second {
        let count = list_end(&entry, 1, most).ok_or(Invalid("a list of cars without its end"))?;
        count == 1
    } else {
        false
    };
    for n in 0..most {
        let car = if copied && n == 1 { entry(0) } else { entry(n) };
        if car == END {
            return Ok(());
        }
        if car == 0 {
            return Err(Invalid("a car that is not there"));
        }
        if number(car) >= cars {
            return Err(Invalid("a car's number past the table"));
        }
    }
    Err(Invalid("a list of cars without its end"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_kinds_from_0x259_have_an_own_place() {
        assert_eq!(super::own_place_number(0x258), None);
        assert_eq!(super::own_place_number(0x259), Some(0));
        assert_eq!(super::own_place_number(0x2E0), Some(0x87));
        assert_eq!(super::own_place_number(u32::MAX), None);
    }

    #[test]
    fn an_own_place_word_of_all_ones_sets_nothing() {
        assert_eq!(super::own_place_value(u32::MAX), None);
        assert_eq!(super::own_place_value(0), Some(0));
        assert_eq!(super::own_place_value(0x5FF), Some(0x5FF));
    }

    use super::*;

    #[test]
    fn carousel() {
        assert!(!CarouselMenu::ChampionshipStandings.shows_pictures());
        assert!(
            CarouselMenu::AllCars.shows_pictures()
                && CarouselMenu::GivenFromSecond.shows_pictures()
        );
        assert!(!CarouselMenu::Review.shows_pictures());
        // The numbers index the menus' tables.
        assert_eq!(CarouselMenu::MainMenu as usize, 0);
        assert_eq!(CarouselMenu::AllCars as usize, 0xB);
        assert_eq!(CarouselMenu::ArcadeReview as usize, 0x10);
        assert_eq!(CarouselMenu::Players as usize, 0x15);
        assert_eq!(visible_entries(0, 5), [4, 0, 1, 2]);
        assert_eq!(visible_entries(3, 5), [2, 3, 4, 0]);
        assert_eq!(visible_entries(0, 0), [u32::MAX, 0, 1, 2]);
        assert_eq!(
            keep_held([3, 9, 9, 0x41], [9, 7, NONE, 3]),
            ([NONE, NONE, 9, 0x41], [9, 9, 0x41, 3])
        );
        let t = picture_textures([1, NONE, 0, 2], 0x100);
        assert_eq!(
            (t[0], t[7], t[8], t[15], t[16], t[31]),
            (0x108, 0x10F, 0xF8, 0xFF, 0x100, 0x117)
        );
    }

    #[test]
    fn a_ring_at_rest_has_its_entries_a_spacing_apart_and_the_front_forward() {
        let ring = CARS_RING;
        let at = |row| ring_place(ring, 0, row);
        // At rest `!turn` is all ones: the high half of the spacing is the spacing less one, so
        // the front is one short of the middle.
        let x = |row: u32| at(row)[0] as i32;
        let spacing = ring.spacing as i32;
        assert_eq!(x(0), -1);
        assert_eq!(x(BEFORE_FRONT), -1 - spacing);
        assert_eq!(x(1), spacing - 1);
        assert_eq!(x(2), 2 * spacing - 1);
        // The front is brought forward and the rest stand at the row's depth.
        assert_eq!(at(0)[2], ring.z - (ring.forward - 1));
        assert_eq!([at(1)[2], at(2)[2]], [ring.z; 2]);
        assert_eq!(at(1)[1], ring.y);
        // A turn of half the way: the row has moved half a spacing, and the front and the next
        // stand level in depth.
        let half = |row| ring_place(ring, 0x8000_0000, row);
        assert_eq!(half(0)[0] as i32, -(spacing / 2) - 1);
        assert_eq!(half(0)[2], half(1)[2] + 1);
    }

    #[test]
    fn drawn_entries() {
        assert_eq!(
            drawn(1, || unreachable!(), || unreachable!()),
            Drawn::Row(vec![(0, 0)])
        );
        assert_eq!(
            drawn(0, || unreachable!(), || unreachable!()),
            Drawn::Nothing
        );
        assert_eq!(
            drawn(5, || 0, || false),
            Drawn::Row(vec![(4, u32::MAX), (0, 0), (1, 1)])
        );
        assert_eq!(
            drawn(3, || 2, || true),
            Drawn::Row(vec![(1, u32::MAX), (2, 0), (0, 1), (1, 2)])
        );
    }

    #[test]
    fn car_lists() {
        let list = [0x100u32, 0x200, END, 0x300, END];
        let entry = |n: usize| list.get(n).copied().unwrap_or(0);
        assert_eq!(list_end(entry, 1, LIST_ENTRIES), Some(2));
        assert_eq!(list_end(entry, 1, 2), None);
        assert!(check_cars(entry, |c| c / 0x100, false, LIST_ENTRIES, 0x400).is_ok());
        assert!(check_cars(entry, |c| c / 0x100, false, 2, 0x400).is_err());
        assert!(check_cars(entry, |c| c / 0x100, false, LIST_ENTRIES, 2).is_err());
        assert!(check_cars(entry, |c| c * 4, false, LIST_ENTRIES, 0x400).is_err());
        // A list of one has its car over its end: then check on to the next end.
        let one = [0x100u32, END, 0x200, END];
        let entry = |n: usize| one.get(n).copied().unwrap_or(0);
        assert!(check_cars(entry, |_| 1, true, LIST_ENTRIES, 0x400).is_ok());
        assert!(check_cars(entry, |_| 1, false, LIST_ENTRIES, 0x400).is_ok());
        let one = [0x100u32, END, 0, END];
        let entry = |n: usize| one.get(n).copied().unwrap_or(0);
        assert!(check_cars(entry, |_| 1, true, LIST_ENTRIES, 0x400).is_err());
        let two = [0x100u32, 0x100, 0, END];
        let entry = |n: usize| two.get(n).copied().unwrap_or(0);
        assert!(check_cars(entry, |_| 1, false, LIST_ENTRIES, 0x400).is_err());
    }
}
