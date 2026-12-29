//! The few places the menus hold the bodies and pictures of the cars mods add with a model of their
//! own: which cars are wanted, which car to make ready next, and whose place a car that is ready takes.
//!
//! The game's own cars have their objects and pictures in the menus' scene from its set-up. A mod may
//! add any number of cars, so theirs are held only while they are near the front of a ring of cars:
//! `PLACES` at a time, each an object slot and the eight texture kinds after the game's cars'. A car
//! that has no place is not drawn; one comes in when its files have been read (off the game's thread)
//! and takes the place, and the room in the objects' memory, of the cars least wanted.

use std::ops::Range;

/// The cars held at once: the four entries a ring of cars shows and one more to each side.
pub const PLACES: usize = 6;

/// The first of the places the menus' pictures and objects of the cars have: after the game's 34.
pub const FIRST_FRONT_PLACE: u32 = crate::race::car_def::CARS as u32;

/// The object slots the held cars stand in, whole: past the eight race cars' slots (the last is 0xF3),
/// which no race uses.
pub const SLOTS: Range<u32> = 0xF4..0xF4 + PLACES as u32;

/// The place among the models (`FIRST_FRONT_PLACE` on) of the car held in `place`.
pub fn front_place(place: usize) -> u32 {
    FIRST_FRONT_PLACE + place as u32
}

/// The object slot of the car held in `place`.
pub fn slot(place: usize) -> u32 {
    SLOTS.start + place as u32
}

/// The texture kinds of the eight pictures of the car held in `place`.
pub fn picture_kinds(place: usize) -> Range<u32> {
    let first = super::ring_models::CAR_PICTURES_KIND + 8 * front_place(place);
    first..first + 8
}

/// The cars held, by place, and when each was last wanted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pool {
    held: [Option<u32>; PLACES],
    /// The count of `want` calls at the last one that named the place's car.
    wanted_at: [u64; PLACES],
    calls: u64,
}

impl Pool {
    /// The place car `car` is held in.
    pub fn place_of(&self, car: u32) -> Option<usize> {
        self.held.iter().position(|&held| held == Some(car))
    }

    /// The car held in `place`.
    pub fn car_in(&self, place: usize) -> Option<u32> {
        self.held.get(place).copied().flatten()
    }

    /// The cars held, with their places.
    pub fn held(&self) -> impl Iterator<Item = (usize, u32)> + '_ {
        let places = self.held.iter().enumerate();
        places.filter_map(|(place, car)| car.map(|car| (place, car)))
    }

    /// The cars `wanted` (the nearest to the front first) are wanted now. Gives the first of them
    /// that is not held and that `can_come` allows (a car whose files are damaged cannot): the one
    /// to make ready next.
    pub fn want(&mut self, wanted: &[u32], can_come: impl Fn(u32) -> bool) -> Option<u32> {
        self.calls += 1;
        for &car in wanted {
            if let Some(place) = self.place_of(car) {
                self.wanted_at[place] = self.calls;
            }
        }
        let mut missing = wanted.iter().filter(|&&car| self.place_of(car).is_none());
        missing.find(|&&car| can_come(car)).copied()
    }

    /// A place no car is held in.
    pub fn empty_place(&self) -> Option<usize> {
        self.held.iter().position(Option::is_none)
    }

    /// The car held that goes first when `car`, one of the cars `wanted` (the nearest to the front
    /// first), needs a place or room: of those not wanted any more the one wanted longest ago; else
    /// the one farthest from the front, if `car` is nearer. None when every car held is nearer the
    /// front than `car`.
    pub fn to_go_for(&self, car: u32, wanted: &[u32]) -> Option<u32> {
        let rank = |car: u32| wanted.iter().position(|&w| w == car);
        let not_wanted = self.held().filter(|&(_, held)| rank(held).is_none());
        if let Some((_, gone)) = not_wanted.min_by_key(|&(place, _)| self.wanted_at[place]) {
            return Some(gone);
        }
        let farthest = self
            .held()
            .map(|(_, held)| held)
            .max_by_key(|&held| rank(held))?;
        match (rank(car), rank(farthest)) {
            (Some(new), Some(held)) if held > new => Some(farthest),
            _ => None,
        }
    }

    /// `car` is held in `place` from now, as one wanted at the last call; gives the car that was.
    pub fn put(&mut self, place: usize, car: u32) -> Option<u32> {
        self.wanted_at[place] = self.calls;
        self.held[place].replace(car)
    }

    /// The place of `car` is empty again.
    pub fn take_out(&mut self, car: u32) {
        if let Some(place) = self.place_of(car) {
            self.held[place] = None;
        }
    }

    /// No car is held.
    pub fn clear(&mut self) {
        *self = Pool::default();
    }
}

/// The cars a ring wants held, the nearest to the front first: those of the entries from `reach`
/// before the front to `reach` after it going round the ring's `count` entries, each once, `PLACES` at
/// most; `car_of` gives the car of an entry that shows one held here (none for the game's cars and
/// other entries).
pub fn wanted_around(
    front: u32,
    count: u32,
    reach: u32,
    car_of: impl Fn(u32) -> Option<u32>,
) -> Vec<u32> {
    let mut wanted: Vec<u32> = Vec::new();
    if count == 0 {
        return wanted;
    }
    let front = front % count;
    let mut add = |entry: u32| {
        if let Some(car) = car_of(entry)
            && !wanted.contains(&car)
            && wanted.len() < PLACES
        {
            wanted.push(car);
        }
    };
    add(front);
    for step in 1..=reach.min(count) {
        add((front + step % count) % count);
        add((front + count - step % count) % count);
    }
    wanted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_places_follow_the_games_cars_and_stay_inside_the_kinds() {
        assert_eq!(front_place(0), 34);
        assert_eq!(slot(PLACES - 1), 0xF9);
        assert_eq!(picture_kinds(0), 0x3CC..0x3D4);
        assert!(picture_kinds(PLACES - 1).end <= 0x400);
    }

    #[test]
    fn a_car_wanted_and_not_held_is_made_ready_the_nearest_first_and_never_a_damaged_one() {
        let mut pool = Pool::default();
        assert_eq!(pool.want(&[40, 41, 39], |_| true), Some(40));
        assert_eq!(pool.want(&[40, 41, 39], |car| car != 40), Some(41));
        pool.put(0, 40);
        assert_eq!(pool.want(&[40, 41, 39], |_| true), Some(41));
        pool.put(1, 41);
        pool.put(2, 39);
        assert_eq!(pool.want(&[40, 41, 39], |_| true), None);
        assert_eq!(pool.want(&[], |_| true), None);
    }

    #[test]
    fn a_ready_car_takes_an_empty_place_then_that_of_the_car_least_wanted() {
        let mut pool = Pool::default();
        for car in 100..100 + PLACES as u32 {
            pool.want(&[car], |_| true);
            let place = pool.empty_place().unwrap();
            assert_eq!(pool.to_go_for(car, &[car]), (car > 100).then_some(100));
            assert_eq!(pool.put(place, car), None);
        }
        assert_eq!(pool.empty_place(), None);
        // Of the cars not wanted any more, the one wanted longest ago goes first.
        let wanted = [100, 200, 102];
        pool.want(&wanted, |_| true);
        assert_eq!(pool.to_go_for(200, &wanted), Some(101));
        pool.take_out(101);
        assert_eq!(pool.put(pool.empty_place().unwrap(), 200), None);
        assert_eq!(pool.place_of(200), Some(1));
        assert_eq!(pool.to_go_for(300, &wanted), Some(103));
        // All the cars held are wanted: the farthest from the front goes for a nearer one only.
        let all = [100, 200, 102, 103, 104, 105];
        pool.want(&all, |_| true);
        assert_eq!(pool.to_go_for(102, &all), Some(105));
        assert_eq!(pool.to_go_for(105, &all), None);
        // A car that came ready too late (it is not wanted) takes no wanted car's place.
        assert_eq!(pool.to_go_for(999, &all), None);
        pool.clear();
        assert_eq!(pool.held().count(), 0);
        assert_eq!(pool.to_go_for(1, &[1]), None);
    }

    #[test]
    fn the_cars_wanted_are_those_around_the_front_going_round_the_ring() {
        // Entries 0 .. 9 show cars 50 .. 59, but entry 2 one of the game's.
        let car_of = |entry: u32| (entry != 2).then_some(50 + entry);
        assert_eq!(
            wanted_around(0, 10, 3, car_of),
            vec![50, 51, 59, 58, 53, 57]
        );
        assert_eq!(wanted_around(5, 10, 1, car_of), vec![55, 56, 54]);
        // A short ring names each car once; an empty one none.
        assert_eq!(wanted_around(1, 2, 3, car_of), vec![51, 50]);
        assert_eq!(wanted_around(7, 1, 3, car_of), vec![50]);
        assert!(wanted_around(0, 0, 3, car_of).is_empty());
        // Never more than the places.
        assert_eq!(wanted_around(0, 300, 10, Some).len(), PLACES);
    }
}
