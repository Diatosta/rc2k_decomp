//! The pieces of the game's own HUD a mod's HUD piece may replace.
//!
//! A `[[hud_pieces]]` entry of a mod's manifest may say `replaces = "rev_counter"`. While the
//! mod is in force, its program runs and the player has the piece switched on, the game does not
//! draw the piece it replaces in that player's view and the mod's piece is drawn in its place.
//! The pieces are `rc2k_program::hud::GamePiece`'s, each with an id that stays.
//!
//! The player's own switch of the game's piece (the HUD options of the player) goes on working:
//! a piece switched off there is not drawn, and neither is what replaces it (`option_bit`).

use crate::drive::race_ticks;
use crate::hud::pieces;
pub use rc2k_program::hud::GamePiece as Replaceable;

/// The piece a manifest's `replaces` names, or the refusal that lists the ids there are.
pub fn from_id(id: &str) -> Result<Replaceable, String> {
    Replaceable::from_id(id).ok_or_else(|| {
        let known: Vec<&str> = Replaceable::ALL.iter().map(|piece| piece.id()).collect();
        format!(
            "`replaces` is `{id}`, which is none of the game's pieces ({})",
            known.join(", ")
        )
    })
}

/// The bit of a player's HUD options (`hud::pieces`) that switches the game's piece: with it off
/// the game draws nothing there, and a mod's piece that replaces it is not drawn either. The start
/// lights, the pause notice, the question to retire, the tyre change and the overview map have no
/// switch.
pub fn option_bit(piece: Replaceable) -> Option<u32> {
    match piece {
        Replaceable::ProgressBar | Replaceable::Splits => Some(pieces::PROGRESS_BAR),
        Replaceable::RevCounter => Some(pieces::REV_COUNTER),
        Replaceable::Gear | Replaceable::Speed => Some(pieces::CAR_INFO),
        Replaceable::StageClock | Replaceable::DriverPanel => Some(pieces::DRIVER_INFO),
        Replaceable::Minimap => Some(pieces::MAP_AREA),
        Replaceable::Messages => Some(pieces::MESSAGE_DISPLAY),
        Replaceable::PaceNotes => Some(pieces::PACE_NOTES),
        Replaceable::StartLights
        | Replaceable::Pause
        | Replaceable::QuitQuestion
        | Replaceable::TyreChange
        | Replaceable::OverviewMap => None,
    }
}

/// The piece of the game's HUD that draws the notice `notice` of a car's block: the pause notice
/// and the question to retire have pieces of their own, every other notice is a message.
pub fn notice_piece(notice: u32) -> Replaceable {
    match notice {
        race_ticks::PAUSE_NOTICE => Replaceable::Pause,
        race_ticks::QUIT_NOTICE | race_ticks::QUIT_NOTICE_THIRD => Replaceable::QuitQuestion,
        _ => Replaceable::Messages,
    }
}

/// Which of the game's pieces mods replace in each of the four views of a frame: a bit for each
/// piece (`1 << piece as u32`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReplacedSet {
    views: [u32; VIEWS],
}

/// The views a frame has at most.
pub const VIEWS: usize = 4;

impl ReplacedSet {
    /// Nothing replaced.
    pub const NONE: ReplacedSet = ReplacedSet { views: [0; VIEWS] };

    /// `piece` is replaced in view `view` (a view past the four: nothing).
    pub fn set(&mut self, piece: Replaceable, view: usize) {
        if let Some(bits) = self.views.get_mut(view) {
            *bits |= 1 << piece as u32;
        }
    }

    /// `piece` is replaced in every view.
    pub fn set_all(&mut self, piece: Replaceable) {
        for view in 0..VIEWS {
            self.set(piece, view);
        }
    }

    /// Whether `piece` is replaced in view `view`.
    pub fn has(&self, piece: Replaceable, view: usize) -> bool {
        self.views
            .get(view)
            .is_some_and(|bits| bits & (1 << piece as u32) != 0)
    }

    /// The four views' bits, for a place that keeps them as plain numbers.
    pub fn bits(&self) -> [u32; VIEWS] {
        self.views
    }

    /// The set of four views' bits.
    pub fn from_bits(views: [u32; VIEWS]) -> ReplacedSet {
        ReplacedSet { views }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_id_reads_back_to_its_piece() {
        for piece in Replaceable::ALL {
            assert_eq!(from_id(piece.id()), Ok(piece));
        }
    }

    #[test]
    fn an_id_that_is_none_is_refused_with_the_list() {
        let why = from_id("speedo").unwrap_err();
        assert!(
            why.contains("speedo") && why.contains("progress_bar") && why.contains("rev_counter"),
            "{why}"
        );
    }

    #[test]
    fn a_notice_belongs_to_the_piece_that_draws_it() {
        assert_eq!(notice_piece(race_ticks::PAUSE_NOTICE), Replaceable::Pause);
        assert_eq!(
            notice_piece(race_ticks::quit_notice(false)),
            Replaceable::QuitQuestion
        );
        assert_eq!(
            notice_piece(race_ticks::quit_notice(true)),
            Replaceable::QuitQuestion
        );
        // The start's words and a split time are messages.
        assert_eq!(notice_piece(0x40), Replaceable::Messages);
        assert_eq!(notice_piece(0), Replaceable::Messages);
    }

    #[test]
    fn a_set_holds_each_piece_by_view() {
        let mut set = ReplacedSet::NONE;
        set.set(Replaceable::RevCounter, 1);
        set.set(Replaceable::Minimap, 9);
        assert!(set.has(Replaceable::RevCounter, 1));
        assert!(!set.has(Replaceable::RevCounter, 0));
        assert!(!set.has(Replaceable::Minimap, 3) && !set.has(Replaceable::Minimap, 9));
        set.set_all(Replaceable::ProgressBar);
        assert!((0..VIEWS).all(|view| set.has(Replaceable::ProgressBar, view)));
        assert_eq!(ReplacedSet::from_bits(set.bits()), set);
    }

    #[test]
    fn the_pieces_with_a_switch_name_one_bit_of_the_options() {
        for piece in Replaceable::ALL {
            match option_bit(piece) {
                Some(bit) => assert_eq!(bit.count_ones(), 1, "{piece:?}"),
                None => assert!(
                    matches!(
                        piece,
                        Replaceable::StartLights
                            | Replaceable::Pause
                            | Replaceable::QuitQuestion
                            | Replaceable::TyreChange
                            | Replaceable::OverviewMap
                    ),
                    "{piece:?}"
                ),
            }
        }
    }
}
