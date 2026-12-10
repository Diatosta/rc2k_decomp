//! The arcade's levels: which are open, and what a level's end does. A level's "opened" byte is
//! `Arcade.levels_won[level - 1]`; winning a level opens the next (`Arcade.levels_won[level]`).

use crate::Invalid;

/// The arcade's levels, 1 .. 5.
pub const LEVELS: u32 = 5;

/// The first level of the mods' rallies: the game's levels are 0 .. 5 (the arcade's first is the
/// menu's "start" item, the others its levels 1 .. 5).
pub const FIRST_MOD_LEVEL: u32 = 6;

/// The mods' levels the level choice shows at once: its items 7 to 12. More levels are on further
/// pages of the same six items.
pub const LEVELS_PER_PAGE: usize = 6;

/// The most mod levels the arcade has room for (sixteen pages of the level choice).
pub const MOST_MOD_LEVELS: usize = 16 * LEVELS_PER_PAGE;

/// How many pages of the level choice `count` mod levels fill (at least one: the game's own levels
/// are on it whatever the mods make).
pub fn level_pages(count: usize) -> usize {
    count.div_ceil(LEVELS_PER_PAGE).max(1)
}

/// A page of the level choice kept to the pages there are for `count` mod levels.
pub fn clamp_page(page: usize, count: usize) -> usize {
    page.min(level_pages(count) - 1)
}

/// The page after (`up`) or before `page`, round the ends.
pub fn step_page(page: usize, count: usize, up: bool) -> usize {
    let pages = level_pages(count);
    let page = clamp_page(page, count);
    if up {
        (page + 1) % pages
    } else {
        (page + pages - 1) % pages
    }
}

/// How many of the six mod items of `page` have a level, out of `count` levels.
pub fn items_on_page(page: usize, count: usize) -> usize {
    count
        .saturating_sub(page * LEVELS_PER_PAGE)
        .min(LEVELS_PER_PAGE)
}

/// The mods' level (its place among them) that mod item `slot` (from 0, items 7 to 12) of `page`
/// stands for, if `count` levels reach it.
pub fn level_of_slot(page: usize, slot: usize, count: usize) -> Option<usize> {
    (slot < items_on_page(page, count)).then_some(page * LEVELS_PER_PAGE + slot)
}

/// The page of the level choice that shows the mods' level `n`.
pub fn page_of_level(n: usize) -> usize {
    n / LEVELS_PER_PAGE
}

/// The mods' level (its place among the levels the mods' rallies make, `mod_levels`) an arcade level
/// is, if it is one.
pub fn mod_level_of(level: u32) -> Option<usize> {
    level
        .checked_sub(FIRST_MOD_LEVEL)
        .map(|k| k as usize)
        .filter(|&k| k < MOST_MOD_LEVELS)
}

/// What an arcade level of the mods is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModLevel {
    /// A rally as a whole (its place among the mods' rallies).
    Rally(usize),
    /// One drive of a rally of drives: the rally, the drive's place in the rally's file, and its
    /// number among the rally's levels (from 1, in the arcade's order).
    Drive {
        rally: usize,
        drive: usize,
        number: usize,
    },
}

impl ModLevel {
    /// The place of the level's rally among the mods' rallies.
    pub fn rally(self) -> usize {
        match self {
            ModLevel::Rally(rally) | ModLevel::Drive { rally, .. } => rally,
        }
    }
}

/// The arcade levels the mods' rallies make, in the order of the rallies: a rally of drives gives a
/// level to each of its drives (`drives` is how many it has, the arcade going through them from
/// the last of the rally's file to the first, as it does the game's rallies, each numbered from
/// 1 in that order), any other rally one level (`drives` is 0). The arcade has room for
/// `MOST_MOD_LEVELS`: the rest are left out.
pub fn mod_levels(drives: impl IntoIterator<Item = usize>) -> Vec<ModLevel> {
    let mut levels = Vec::new();
    for (rally, drives) in drives.into_iter().enumerate() {
        if drives == 0 {
            levels.push(ModLevel::Rally(rally));
        }
        for number in 1..=drives {
            levels.push(ModLevel::Drive {
                rally,
                drive: drives - number,
                number,
            });
        }
    }
    levels.truncate(MOST_MOD_LEVELS);
    levels
}

/// The arcade level of the game that has the rally of a track (its place in the game's stage
/// table, six to a rally): a mod rally's rivals and start shares are that level's. The levels
/// run from the sixth rally (level 0) down to the first (level 5).
pub fn rival_level(track: u32) -> u32 {
    LEVELS.saturating_sub((track / 6).min(LEVELS))
}

/// The cheat "Unlock Arcade": bit 0 of the cheats.
pub(crate) const UNLOCK_ARCADE: u32 = 1;

/// The menu's sound for a level not open.
pub const CLOSED_SOUND: u32 = 8;

/// A level item is open with the cheat on, or when its opened byte (`opened`, asked only without
/// the cheat) is 1.
pub fn level_open(cheats: u32, opened: impl FnOnce() -> u8) -> bool {
    cheats & UNLOCK_ARCADE != 0 || opened() == 1
}

/// `menu::arcade_level_end`: the level was won (`Results.positions[0]`, the place, 1).
pub fn won(place: u32) -> bool {
    place == 1
}

/// The won level, whose next level's byte is marked. Refused: a level past 5 (the byte
/// past the table).
pub fn won_level(level: u32) -> Result<u32, Invalid> {
    if level > LEVELS {
        return Err(Invalid("an arcade level past 5"));
    }
    Ok(level)
}

/// Won the first time: the next level's byte still 0 (then it is made 1 and the secret
/// car shown).
pub fn first_win(next_opened: u8) -> bool {
    next_opened == 0
}

/// `menu::arcade_finale`: the levels left after `level` (`RaceState.results.stage_index`, the
/// finale's drive), wrapping when `level` is past 5.
pub fn levels_left(level: u32) -> u32 {
    LEVELS.wrapping_sub(level)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_open_and_end() {
        assert!(level_open(1, || unreachable!()));
        assert!(level_open(0x8000_0001, || unreachable!()));
        assert!(level_open(2, || 1));
        assert!(!level_open(2, || 2));
        assert!(!level_open(0, || 0));
        assert!(won(1) && !won(0) && !won(2));
        assert_eq!(won_level(5), Ok(5));
        assert!(won_level(6).is_err());
        assert!(first_win(0) && !first_win(1));
        assert_eq!(levels_left(1), 4);
        assert_eq!(levels_left(6), u32::MAX);
    }

    #[test]
    fn the_mods_levels_follow_the_games() {
        assert_eq!(mod_level_of(5), None);
        assert_eq!(mod_level_of(6), Some(0));
        assert_eq!(mod_level_of(11), Some(5));
        assert_eq!(mod_level_of(12), Some(6));
        assert_eq!(mod_level_of(FIRST_MOD_LEVEL + MOST_MOD_LEVELS as u32), None);
    }

    #[test]
    fn a_rally_of_drives_makes_a_level_of_each_drive_from_the_last() {
        use ModLevel::{Drive, Rally};
        assert_eq!(mod_levels([0, 0]), vec![Rally(0), Rally(1)]);
        assert_eq!(
            mod_levels([0, 3]),
            vec![
                Rally(0),
                Drive {
                    rally: 1,
                    drive: 2,
                    number: 1
                },
                Drive {
                    rally: 1,
                    drive: 1,
                    number: 2
                },
                Drive {
                    rally: 1,
                    drive: 0,
                    number: 3
                },
            ]
        );
        // Six drives are six levels, and the arcade's room ends the levels there are.
        let levels = mod_levels([6, 0]);
        assert_eq!(levels.len(), 7);
        assert_eq!(
            mod_levels(vec![0; MOST_MOD_LEVELS + 5]).len(),
            MOST_MOD_LEVELS
        );
        assert_eq!(mod_levels([]), Vec::new());
    }

    #[test]
    fn the_level_choice_pages_hold_every_mod_level() {
        assert_eq!(level_pages(0), 1);
        assert_eq!(level_pages(6), 1);
        assert_eq!(level_pages(7), 2);
        assert_eq!(level_pages(MOST_MOD_LEVELS), 16);
        assert_eq!(items_on_page(0, 7), 6);
        assert_eq!(items_on_page(1, 7), 1);
        assert_eq!(items_on_page(2, 7), 0);
        // The six items show the level of their place on the page; those past the levels none.
        assert_eq!(level_of_slot(0, 5, 7), Some(5));
        assert_eq!(level_of_slot(1, 0, 7), Some(6));
        assert_eq!(level_of_slot(1, 1, 7), None);
        assert_eq!(level_of_slot(0, 0, 0), None);
        assert_eq!(page_of_level(5), 0);
        assert_eq!(page_of_level(6), 1);
        // The pages go round, and a page past the last is the last.
        assert_eq!(step_page(0, 13, true), 1);
        assert_eq!(step_page(2, 13, true), 0);
        assert_eq!(step_page(0, 13, false), 2);
        assert_eq!(step_page(5, 13, false), 1);
        assert_eq!(step_page(0, 3, true), 0);
        assert_eq!(clamp_page(9, 7), 1);
    }

    #[test]
    fn a_mod_rallys_rivals_are_those_of_the_level_of_its_first_stages_rally() {
        // Track 0 is in the stage table's first rally, which is the arcade's level 5; the sixth
        // rally (tracks 30 .. 35) is its level 0.
        assert_eq!(rival_level(0), 5);
        assert_eq!(rival_level(5), 5);
        assert_eq!(rival_level(6), 4);
        assert_eq!(rival_level(30), 0);
        assert_eq!(rival_level(35), 0);
    }
}
