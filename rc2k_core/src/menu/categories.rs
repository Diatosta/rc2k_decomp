//! The drivers of the categories in the game's first championship. The A8 championship is for the
//! A8 class alone.
//!
//! A car can say it races in a category that is none of the game's classes
//! (`race::car_class::Category`), and a mod's A8 car can be driven in the first championship,
//! which has no A8 class. Each such group that a player drives in has `DRIVERS` rivals of its
//! own for the event. The championship's 180 drivers stay 180: the group borrows them from the 90
//! of the A8 class, which that championship never shows.
//!
//! In an event a borrowed group is numbered after the classes (`FIRST_GROUP`), in the order of
//! the players who first need it. The number is the class of its players and drivers until the
//! event ends, in a saved game too; what it stands for is worked out from the players' cars.

use crate::Invalid;
use crate::race::car_class::{A8, Group};
use crate::race::car_index::{self, CLASSES};

/// The number of the first borrowed group: the one after the game's classes.
pub const FIRST_GROUP: u32 = CLASSES as u32;
/// The most groups an event borrows drivers for: one for each player.
pub const MOST_GROUPS: usize = 4;
/// The drivers of a borrowed group, its players taking the last ones' places: two pages of
/// results, and four groups fit in the drivers a championship does not show.
pub const DRIVERS: usize = 20;
/// The first driver a group borrows: the A8 class's first.
const FIRST_BORROWED: usize = 0;

/// Whether the drivers of `class` show in the summary and the overall results of a
/// championship, `grouped` the first one's (every class but the A8, and the borrowed groups) and
/// else the A8 one's (that class alone).
pub fn is_ranked(class: u32, grouped: bool) -> bool {
    (class != A8) == grouped
}

/// The groups drivers are borrowed for, the first `FIRST_GROUP`, when the players race in
/// `players`.
pub fn borrowed(players: &[Group]) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for group in players {
        if needs_drivers(group) && !groups.contains(group) {
            groups.push(group.clone());
        }
    }
    groups
}

fn needs_drivers(group: &Group) -> bool {
    match group {
        Group::Category(_) => true,
        Group::Class(class) => *class == A8,
    }
}

/// The class number a player of `group` has in an event with the `groups` borrowed for; none for
/// a category that is not among them.
pub fn class_in_event(group: &Group, groups: &[Group]) -> Option<u32> {
    match (groups.iter().position(|g| g == group), group) {
        (Some(place), _) => Some(FIRST_GROUP + place as u32),
        (None, Group::Class(class)) => Some(*class),
        (None, Group::Category(_)) => None,
    }
}

/// The drivers (by their places in the table) the `place`th borrowed group has.
pub fn drivers_of(place: usize) -> std::ops::Range<usize> {
    let first = FIRST_BORROWED + place * DRIVERS;
    first..first + DRIVERS
}

/// The class each of `count` drivers has in an event, `own` the class of driver `n` without any
/// borrowing.
pub fn driver_class(n: usize, own: u32, groups: usize) -> u32 {
    (0..groups)
        .find(|&place| drivers_of(place).contains(&n))
        .map_or(own, |place| FIRST_GROUP + place as u32)
}

/// The car a borrowed driver has: the category's `cars` dealt in turn, the first to the group's
/// first driver; none without a car.
pub fn dealt_car(cars: &[u32], driver: usize) -> Option<u32> {
    (!cars.is_empty()).then(|| cars[driver % cars.len()])
}

/// The time on a stage that stands for a group, as a class's time does for the class, from the
/// stage's four class times: the A8 class's own, or the time of a car as fast as the mean of the
/// category's cars (their `indices`). None for a category without a car, or for a class past the
/// four.
pub fn stage_time(group: &Group, indices: &[u32], class_times: [u32; CLASSES]) -> Option<u32> {
    match group {
        Group::Class(class) => class_times.get(*class as usize).copied(),
        Group::Category(_) => {
            let count = u64::try_from(indices.len()).ok().filter(|&n| n != 0)?;
            let sum: u64 = indices.iter().copied().map(u64::from).sum();
            let mean = (sum + count / 2) / count;
            Some(car_index::stage_time(
                u32::try_from(mean).ok()?,
                class_times,
            ))
        }
    }
}

/// How the classes a saved game holds agree with what its players' cars race in: the groups it
/// has borrowed drivers for. `players` are what the cars race in, `saved` the players' classes
/// and `drivers` the drivers' as the file has them.
///
/// A game saved before a mod's A8 car had drivers of its own in the first championship has that
/// player in the A8 class still and nothing borrowed; it goes on that way. Anything else that
/// does not agree is refused.
pub fn saved_groups(
    players: &[Group],
    saved: &[u32],
    drivers: &[u32],
) -> Result<Vec<Group>, Invalid> {
    let borrows = drivers.iter().any(|&class| class >= FIRST_GROUP);
    if !borrows && saved.iter().all(|&class| class < FIRST_GROUP) {
        return if players.iter().any(|group| group.category().is_some()) {
            Err(Invalid(
                "a car of the saved game has a category the game was not saved with",
            ))
        } else {
            Ok(Vec::new())
        };
    }
    let groups = borrowed(players);
    let players_agree = players.len() == saved.len()
        && players
            .iter()
            .zip(saved)
            .all(|(group, class)| class_in_event(group, &groups) == Some(*class));
    let drivers_agree = drivers.iter().enumerate().all(|(n, &class)| {
        let expected = driver_class(n, class.min(FIRST_GROUP - 1), groups.len());
        class == expected
    });
    if !players_agree || !drivers_agree {
        return Err(Invalid(
            "the saved game's categories are not those of its players' cars",
        ));
    }
    Ok(groups)
}

/// Whether a saved A8 championship goes on: its cars are of the class alone, so neither a player's
/// car, nor the class of a player (`saved`) or a driver (`drivers`), is of a category. The game
/// once let such cars in, and a game saved then is refused.
pub fn check_saved_a8(players: &[Group], saved: &[u32], drivers: &[u32]) -> Result<(), Invalid> {
    let category = players.iter().any(|group| group.category().is_some())
        || saved
            .iter()
            .chain(drivers)
            .any(|&class| class >= FIRST_GROUP);
    if category {
        return Err(Invalid(
            "the A8 championship takes A8 cars only, and the saved game has another",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::car_index::CLASS_INDEX;
    use crate::saves::defaults::{CLASS_DRIVER_COUNTS, CLASS_FIRST_DRIVERS};

    fn group(name: &str) -> Group {
        Group::parse(name).unwrap()
    }

    /// The class of each of the 180 drivers.
    fn own_classes() -> Vec<u32> {
        let mut classes = vec![0; 180];
        for class in 0..CLASSES {
            let first = CLASS_FIRST_DRIVERS[class] as usize;
            let count = CLASS_DRIVER_COUNTS[class] as usize;
            classes[first..first + count].fill(class as u32);
        }
        classes
    }

    fn in_event(groups: usize) -> Vec<u32> {
        let own = own_classes();
        (0..180).map(|n| driver_class(n, own[n], groups)).collect()
    }

    #[test]
    fn a_group_borrows_only_drivers_the_championship_does_not_show() {
        let own = own_classes();
        for n in (0..MOST_GROUPS).flat_map(drivers_of) {
            assert!(!is_ranked(own[n], true), "driver {n}");
        }
        assert_eq!(in_event(0), own);
        let four = in_event(MOST_GROUPS);
        for k in 0..MOST_GROUPS as u32 {
            let of = four.iter().filter(|&&c| c == FIRST_GROUP + k).count();
            assert_eq!(of, DRIVERS);
        }
    }

    #[test]
    fn categories_and_classes_mix_in_any_order_of_the_players() {
        let players = [group("A6"), group("N2000"), group("A8"), group("n2000")];
        let groups = borrowed(&players);
        assert_eq!(groups, [group("N2000"), group("A8")]);
        let classes = |players: &[Group], groups: &[Group]| -> Vec<Option<u32>> {
            players.iter().map(|g| class_in_event(g, groups)).collect()
        };
        assert_eq!(
            classes(&players, &groups),
            [Some(2), Some(4), Some(5), Some(4)]
        );
        // With the game's own cars nothing is borrowed.
        assert!(borrowed(&[group("A7"), group("A5")]).is_empty());
        assert_eq!(class_in_event(&group("S1600"), &groups), None);
    }

    #[test]
    fn the_ranked_classes_are_the_championships_and_the_borrowed_groups() {
        let ranked = |grouped| {
            (0..6)
                .filter(|&c| is_ranked(c, grouped))
                .collect::<Vec<_>>()
        };
        assert_eq!(ranked(true), [1, 2, 3, 4, 5]);
        assert_eq!(ranked(false), [0]);
    }

    #[test]
    fn a_groups_time_follows_its_cars() {
        let times = [30_000, 31_000, 32_000, 33_000];
        assert_eq!(stage_time(&group("A8"), &[], times), Some(30_000));
        let n2000 = group("N2000");
        assert_eq!(stage_time(&n2000, &[], times), None);
        assert_eq!(stage_time(&n2000, &[CLASS_INDEX[1]], times), Some(31_000));
        // The mean of two cars, not the faster one.
        let mean = CLASS_INDEX[1];
        assert_eq!(
            stage_time(&n2000, &[mean - 400, mean + 400], times),
            Some(31_000)
        );
        assert_eq!(dealt_car(&[34, 36], 3), Some(36));
        assert_eq!(dealt_car(&[34], 19), Some(34));
        assert_eq!(dealt_car(&[], 0), None);
    }

    #[test]
    fn a_saved_games_groups_are_its_players() {
        let players = [group("A7"), group("N2000")];
        let good = in_event(1);
        assert_eq!(
            saved_groups(&players, &[1, 4], &good),
            Ok(vec![group("N2000")])
        );
        // A game with no category, and one with a mod's A8 car from before it had drivers.
        let own = own_classes();
        assert_eq!(saved_groups(&[group("A7")], &[1], &own), Ok(vec![]));
        let with_a8 = [group("A7"), group("A8")];
        assert_eq!(saved_groups(&with_a8, &[1, 0], &own), Ok(vec![]));
        // The category is not the saved one, a player's class or a driver's is another.
        assert!(saved_groups(&players, &[1, 1], &own).is_err());
        assert!(saved_groups(&[group("A7"), group("A7")], &[1, 4], &good).is_err());
        assert!(saved_groups(&players, &[1, 5], &good).is_err());
        assert!(saved_groups(&players, &[1, 4], &in_event(2)).is_err());
        assert!(saved_groups(&players, &[1, 4], &own).is_err());
    }

    #[test]
    fn a_saved_a8_championship_goes_on_with_a8_cars_only() {
        let own = own_classes();
        assert_eq!(check_saved_a8(&[group("A8")], &[0], &own), Ok(()));
        assert!(check_saved_a8(&[group("A8"), group("N2000")], &[0, 0], &own).is_err());
        assert!(check_saved_a8(&[group("A8")], &[4], &own).is_err());
        assert!(check_saved_a8(&[group("A8")], &[0], &in_event(1)).is_err());
    }
}
