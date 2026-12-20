//! The game's choice screens a program shows with its own offer (`GameScreen::Players`,
//! `GameScreen::ChooseStage`): which of the players' items are on the ring and where they stand,
//! and how the stage choice walks the program's rallies.

use super::starters::Seats;
use rc2k_program::action::StageRef;

/// The single rally's players' items 1 to 7, in the order of its menu: one player, two on a split
/// screen, two to four in turn, three and four on a split screen. The way back is item 8.
pub const SINGLE_RALLY_SEATS: [Seats; 7] = [
    Seats::One,
    Seats::Split,
    Seats::Two,
    Seats::Three,
    Seats::Four,
    Seats::SplitThree,
    Seats::SplitFour,
];

/// The players' way back.
pub const PLAYERS_BACK_ITEM: u32 = SINGLE_RALLY_SEATS.len() as u32 + 1;

/// The players' choice a single rally's players' item stands for: how many race, and whether
/// together on one split screen (`true`) or taking turns.
pub fn seats_choice(seats: Seats) -> (u32, bool) {
    match seats {
        Seats::One => (1, false),
        Seats::Two => (2, false),
        Seats::Three => (3, false),
        Seats::Four => (4, false),
        Seats::Split => (2, true),
        Seats::SplitThree => (3, true),
        Seats::SplitFour => (4, true),
    }
}

/// Whether a program's choice of `fewest` to `most` players offers the item of `seats`: its
/// number is within the range, and a split screen's only when the choice offers the split screen
/// (`split`).
pub fn seats_offered(seats: Seats, fewest: u8, most: u8, split: bool) -> bool {
    let (count, on_split) = seats_choice(seats);
    (u32::from(fewest)..=u32::from(most)).contains(&count) && (split || !on_split)
}

/// The players' items a program's choice of `fewest` to `most` players shows: those it offers
/// (`seats_offered`), and the way back, in the menu's order.
pub fn players_items(fewest: u8, most: u8, split: bool) -> Vec<u32> {
    SINGLE_RALLY_SEATS
        .iter()
        .zip(1..)
        .filter(|(seats, _)| seats_offered(**seats, fewest, most, split))
        .map(|(_, item)| item)
        .chain([PLAYERS_BACK_ITEM])
        .collect()
}

/// The place on the ring (the carousel's entry) of the players' item `item` among `shown`; the
/// first item for one that is not shown.
pub fn players_entry(shown: &[u32], item: u32) -> u32 {
    shown.iter().position(|&i| i == item).unwrap_or(0) as u32
}

/// One rally of a program's stage choice: its place among the registry's rallies and its stages as
/// the choice's first set drives them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChoiceRally {
    pub at: usize,
    pub stages: Vec<StageRef>,
}

/// The game's own rallies: the stage choice's second set lists them the other way round.
const GAME_RALLIES: usize = crate::content::registry::GAME_RALLIES;

/// The stage choice's rally number (`sub`, from 0) of the registry's rally `at` in the set `group`
/// (0 the first, 1 the second): the second set lists the game's rallies in the reverse order, the
/// mods' after them in the same order in both.
pub fn choice_sub(at: usize, group: u32) -> u32 {
    if group != 0 && at < GAME_RALLIES {
        (GAME_RALLIES - 1 - at) as u32
    } else {
        at as u32
    }
}

/// The rally after (`right`) or before `k` among `count`, round the ends.
pub fn step_rally(k: usize, count: usize, right: bool) -> usize {
    match (right, count) {
        (_, 0) => 0,
        (true, _) => (k + 1) % count,
        (false, _) => (k + count - 1) % count,
    }
}

/// The stage the choice shows: stage `number` (from 1) of `rally`, driven the way its rally lists
/// it in the first set and the other way in the second. None for a number the rally has not.
pub fn chosen_stage(rally: &ChoiceRally, group: u32, number: u32) -> Option<StageRef> {
    let listed = rally.stages.get((number as usize).checked_sub(1)?)?;
    Some(StageRef::new(
        listed.place,
        listed.backwards != (group != 0),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::tables::EventStart;
    use crate::menu::tables_data::{ItemFn, MENUS};

    #[test]
    fn the_seats_are_the_single_rally_players_items_in_order() {
        let menu = MENUS
            .iter()
            .find(|m| {
                m.items
                    .iter()
                    .any(|i| i.action == ItemFn::StartEvent(EventStart::SingleRally, Seats::One))
            })
            .unwrap();
        for (seats, item) in SINGLE_RALLY_SEATS.iter().zip(&menu.items[..7]) {
            assert_eq!(
                item.action,
                ItemFn::StartEvent(EventStart::SingleRally, *seats)
            );
        }
        assert_eq!(menu.items[7].action, ItemFn::GoBack);
        assert_eq!(menu.items[7].id, PLAYERS_BACK_ITEM);
    }

    #[test]
    fn a_choice_of_players_shows_the_players_in_turn_within_its_range() {
        assert_eq!(players_items(1, 4, false), [1, 3, 4, 5, 8]);
        assert_eq!(players_items(2, 3, false), [3, 4, 8]);
        assert_eq!(players_items(4, 4, false), [5, 8]);
        let shown = players_items(2, 4, false);
        assert_eq!(players_entry(&shown, 3), 0);
        assert_eq!(players_entry(&shown, 5), 2);
        assert_eq!(players_entry(&shown, PLAYERS_BACK_ITEM), 3);
        assert_eq!(players_entry(&shown, 1), 0);
    }

    #[test]
    fn a_choice_with_the_split_screen_shows_its_items_within_the_range_too() {
        // The menu's order: one, two split, two to four in turn, three and four split.
        assert_eq!(players_items(1, 4, true), [1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(players_items(3, 4, true), [4, 5, 6, 7, 8]);
        assert_eq!(players_items(1, 1, true), [1, 8]);
        assert!(seats_offered(Seats::SplitFour, 2, 4, true));
        assert!(!seats_offered(Seats::SplitFour, 2, 4, false));
        assert!(!seats_offered(Seats::Split, 3, 4, true));
        assert_eq!(seats_choice(Seats::SplitThree), (3, true));
        assert_eq!(seats_choice(Seats::Three), (3, false));
    }

    #[test]
    fn the_second_set_lists_the_games_rallies_the_other_way_round() {
        assert_eq!(choice_sub(0, 0), 0);
        assert_eq!(choice_sub(0, 1), 5);
        assert_eq!(choice_sub(5, 1), 0);
        assert_eq!(choice_sub(7, 1), 7);
        assert_eq!(step_rally(2, 3, true), 0);
        assert_eq!(step_rally(0, 3, false), 2);
        assert_eq!(step_rally(0, 1, true), 0);
    }

    #[test]
    fn the_stage_taken_is_driven_the_way_its_set_drives_it() {
        let rally = ChoiceRally {
            at: 7,
            stages: vec![StageRef::new(1000, false), StageRef::new(12, true)],
        };
        assert_eq!(chosen_stage(&rally, 0, 1), Some(StageRef::new(1000, false)));
        assert_eq!(chosen_stage(&rally, 1, 1), Some(StageRef::new(1000, true)));
        assert_eq!(chosen_stage(&rally, 0, 2), Some(StageRef::new(12, true)));
        assert_eq!(chosen_stage(&rally, 1, 2), Some(StageRef::new(12, false)));
        assert_eq!(chosen_stage(&rally, 0, 0), None);
        assert_eq!(chosen_stage(&rally, 0, 3), None);
    }
}
