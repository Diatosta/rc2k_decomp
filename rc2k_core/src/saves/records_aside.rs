//! The game's own records while a set of mods that changes play is in force: kept aside when the
//! game's own set is left, brought back when it is entered again, and left aside while one set of
//! mods gives way to another.

/// What a switch between two play sets does with the game's own records.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Aside {
    /// The game's own set is left: its records are kept aside.
    KeepAside,
    /// The game's own set is entered: the records kept aside come back.
    BringBack,
    /// One set of mods gives way to another: the game's records stay where they are kept.
    StayAside,
}

/// What a switch from a set (`from_game`: the game's own) to a different one (`to_game`) does with
/// the game's own records; `None` for the game's own set to itself, which is no switch.
pub fn on_switch(from_game: bool, to_game: bool) -> Option<Aside> {
    match (from_game, to_game) {
        (true, true) => None,
        (true, false) => Some(Aside::KeepAside),
        (false, true) => Some(Aside::BringBack),
        (false, false) => Some(Aside::StayAside),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_games_records_stay_aside_from_one_set_of_mods_to_another() {
        assert_eq!(on_switch(true, false), Some(Aside::KeepAside));
        assert_eq!(on_switch(false, false), Some(Aside::StayAside));
        assert_eq!(on_switch(false, true), Some(Aside::BringBack));
        assert_eq!(on_switch(true, true), None);
    }
}
