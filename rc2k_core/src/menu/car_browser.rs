//! The car choice's row of categories: the cars an event offers split by what they race in, and the
//! part of them the carousel shows. Only the choice is by category; the event's own list and the
//! place of a car in it stay as they are (`Browser::place`).

use crate::Invalid;
use crate::menu::car_lists::END;
use crate::race::car_class::Group;
use std::collections::BTreeSet;

/// The cars of one value of the row, and the one last looked at.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Shelf {
    /// What they race in; none for the value that shows every car.
    group: Option<Group>,
    /// Their places in the event's list, in its order. Never empty.
    places: Vec<u32>,
    /// The entry last looked at, the first until then.
    front: u32,
}

/// The cars of an event's list by category, with the value the row shows.
///
/// The values are every car, then the game's classes and the mods' categories that have a car in
/// the list, each in the order of `Group`. A list whose cars are all of one category has that one
/// value alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Browser {
    /// The entries of the event's list before its end.
    cars: Vec<u32>,
    shelves: Vec<Shelf>,
    at: usize,
}

impl Browser {
    /// The list `cars` (each entry with what its car races in), opened on the category of the car
    /// at `current`. Refused: no car, or a current one past the list.
    pub fn new(cars: &[(u32, Group)], current: u32) -> Result<Browser, Invalid> {
        let (_, own) = cars
            .get(current as usize)
            .ok_or(Invalid("a current car past the list of cars"))?;
        // A category written in letters of either size keeps the first car's writing: a set does
        // not replace what it has (`collect` might).
        let mut groups = BTreeSet::new();
        groups.extend(cars.iter().map(|(_, group)| group));
        let shelf = |wanted: Option<&Group>| Shelf {
            group: wanted.cloned(),
            places: (0..)
                .zip(cars)
                .filter(|(_, (_, group))| wanted.is_none_or(|wanted| wanted == group))
                .map(|(place, _)| place)
                .collect(),
            front: 0,
        };
        let every = (groups.len() > 1).then(|| shelf(None));
        let mut shelves: Vec<Shelf> = every
            .into_iter()
            .chain(groups.into_iter().map(|group| shelf(Some(group))))
            .collect();
        let at = shelves
            .iter()
            .position(|shelf| shelf.group.as_ref() == Some(own))
            .ok_or(Invalid("a car of no category"))?;
        let opened = &mut shelves[at];
        opened.front = opened
            .places
            .iter()
            .position(|&place| place == current)
            .ok_or(Invalid("a car not among its category's"))? as u32;
        Ok(Browser {
            cars: cars.iter().map(|&(entry, _)| entry).collect(),
            shelves,
            at,
        })
    }

    fn shelf(&self) -> &Shelf {
        &self.shelves[self.at]
    }

    /// The category shown; none when every car is.
    pub fn group(&self) -> Option<&Group> {
        self.shelf().group.as_ref()
    }

    /// Entry `n` of the cars shown, the end mark past them.
    pub fn entry(&self, n: u32) -> u32 {
        self.place(n).map_or(END, |place| self.cars[place as usize])
    }

    /// The place in the event's list of entry `n` of the cars shown; none past them.
    pub fn place(&self, n: u32) -> Option<u32> {
        self.shelf().places.get(n as usize).copied()
    }

    /// The entry of the cars shown to start on: the one last looked at, the first until then.
    pub fn front(&self) -> u32 {
        self.shelf().front
    }

    /// The next category (`on`) or the one before, round the ends, with `shown` kept as the entry
    /// looked at in the one left. Whether another one is shown: there may be only one.
    pub fn step(&mut self, shown: u32, on: bool) -> bool {
        let count = self.shelves.len();
        if count == 1 {
            return false;
        }
        self.shelves[self.at].front = shown;
        self.at = (self.at + if on { 1 } else { count - 1 }) % count;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cars(groups: &[&str]) -> Vec<(u32, Group)> {
        (100..)
            .zip(groups)
            .map(|(entry, name)| (entry, Group::parse(name).unwrap()))
            .collect()
    }

    fn name(browser: &Browser) -> &str {
        browser.group().map_or("every", |g| g.name().unwrap())
    }

    fn shown(browser: &Browser) -> Vec<u32> {
        (0..)
            .map(|n| browser.entry(n))
            .take_while(|&entry| entry != END)
            .collect()
    }

    #[test]
    fn the_values_are_every_car_the_classes_and_the_mods_categories() {
        let list = cars(&["A7", "WRC", "A5", "A8", "BR7", "A7", "br7"]);
        let mut browser = Browser::new(&list, 5).unwrap();
        // The current car's category, on that car.
        assert_eq!((name(&browser), browser.front()), ("A7", 1));
        let mut seen = Vec::new();
        loop {
            seen.push((name(&browser).to_owned(), shown(&browser)));
            assert!(browser.step(browser.front(), true));
            if name(&browser) == "A7" {
                break;
            }
        }
        let expected: [(&str, &[u32]); 6] = [
            ("A7", &[100, 105]),
            ("A5", &[102]),
            // Written in letters of either size, one category.
            ("BR7", &[104, 106]),
            ("WRC", &[101]),
            ("every", &[100, 101, 102, 103, 104, 105, 106]),
            ("A8", &[103]),
        ];
        assert_eq!(
            seen,
            expected.map(|(name, cars)| (name.to_owned(), cars.to_vec()))
        );
    }

    #[test]
    fn a_category_opens_on_the_car_last_looked_at_there() {
        let list = cars(&["A8", "A7", "A8", "A8", "A7"]);
        let mut browser = Browser::new(&list, 2).unwrap();
        assert_eq!((name(&browser), browser.front()), ("A8", 1));
        // Turned to the third A8 car, then on to the A7: its first.
        browser.step(2, true);
        assert_eq!((name(&browser), browser.front()), ("A7", 0));
        browser.step(1, false);
        assert_eq!((name(&browser), browser.front()), ("A8", 2));
        browser.step(2, true);
        assert_eq!((name(&browser), browser.front()), ("A7", 1));
    }

    #[test]
    fn a_shown_entry_has_its_place_in_the_events_list() {
        let list = cars(&["A8", "A7", "A6", "A7"]);
        let browser = Browser::new(&list, 1).unwrap();
        assert_eq!(
            [0, 1, 2].map(|n| browser.place(n)),
            [Some(1), Some(3), None]
        );
        assert_eq!([0, 1, 2].map(|n| browser.entry(n)), [101, 103, END]);
    }

    #[test]
    fn a_list_of_one_category_has_it_as_its_only_value() {
        let list = cars(&["A8", "A8"]);
        let mut browser = Browser::new(&list, 1).unwrap();
        let before = browser.clone();
        assert!(!browser.step(0, true) && !browser.step(0, false));
        assert_eq!(browser, before);
        assert_eq!((name(&browser), browser.front()), ("A8", 1));
        assert_eq!(shown(&browser), [100, 101]);
    }

    #[test]
    fn no_cars_and_a_current_one_past_them_are_refused() {
        assert!(Browser::new(&[], 0).is_err());
        assert!(Browser::new(&cars(&["A8"]), 1).is_err());
    }
}
