//! The pieces of the game's own HUD a mod's HUD piece may replace.
//!
//! A `[[hud_pieces]]` entry of a mod's manifest may say `replaces = "progress_bar"`. While the
//! mod is in force, its program runs and the player has the piece switched on, the game does not
//! draw the piece it replaces and the mod's piece is drawn in its place. This is only on a course
//! a program builds, of the mod itself or of a mod that needs it (`mods::depends::is_or_needs`):
//! never on the game's own stages. The ids are the ones
//! in `REPLACEABLE`; more pieces of the game's HUD are added there, each with an id that stays.

/// A piece of the game's HUD a mod may replace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Replaceable {
    /// The progress bar along the top of the race: its strip, its parts and the markers on it
    /// (and, on a course a program built, the thin bar of the whole course under it).
    ProgressBar,
}

/// Every replaceable piece with its id in the manifest.
pub const REPLACEABLE: [(&str, Replaceable); 1] = [("progress_bar", Replaceable::ProgressBar)];

impl Replaceable {
    /// The piece a manifest's id names, or the refusal that lists the ids there are.
    pub fn from_id(id: &str) -> Result<Replaceable, String> {
        REPLACEABLE
            .iter()
            .find(|(known, _)| *known == id)
            .map(|&(_, piece)| piece)
            .ok_or_else(|| {
                let known: Vec<&str> = REPLACEABLE.iter().map(|(known, _)| *known).collect();
                format!(
                    "`replaces` is `{id}`, which is none of the game's pieces ({})",
                    known.join(", ")
                )
            })
    }

    /// The piece's id in the manifest.
    pub fn id(self) -> &'static str {
        REPLACEABLE
            .iter()
            .find(|&&(_, piece)| piece == self)
            .map_or("", |&(id, _)| id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_id_reads_back_to_its_piece() {
        for (id, piece) in REPLACEABLE {
            assert_eq!(Replaceable::from_id(id), Ok(piece));
            assert_eq!(piece.id(), id);
        }
    }

    #[test]
    fn an_id_that_is_none_is_refused_with_the_list() {
        let why = Replaceable::from_id("speedo").unwrap_err();
        assert!(
            why.contains("speedo") && why.contains("progress_bar"),
            "{why}"
        );
    }
}
