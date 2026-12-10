//! The stages a mod adds, listed one by one in the stage choice: each is a table of its own (one
//! stage, `Rally::of_stage`) after the rallies of the mods, in the mods' order and each mod's by
//! name. A mod's rally is the only way the arcade and the championship reach its stages; the
//! single rally and the time trial list every stage.
//!
//! A table is named by what the player reads in the choice: the mod and the stage, such as
//! `line_stage: Line Stage`.

use super::rally::MOST_NAME_LEN;

/// The most tables the mods' rallies and these stages make together: each has a text id for its
/// name, and the ids past this are of the drives' names.
pub const NAME_ROOM: usize = 0x80;

/// The most stages that are listed when the mods' rallies are `rallies`: the rest are not.
pub fn room_for_stages(rallies: usize) -> usize {
    NAME_ROOM.saturating_sub(rallies)
}

/// The width of the separator between the mod and the stage.
const SEPARATOR: &str = ": ";

/// What the choice calls the stage `name` of the mod `mod_id`: `mod: name`, as long as the
/// choice's rally names (`MOST_NAME_LEN`). A label that is too long keeps the stage's name whole
/// and cuts the mod's id (`long_mod_na..: Line Stage`); a stage name that leaves no room for the
/// mod is cut itself, with `..` at the end.
pub fn label(mod_id: &str, name: &str) -> String {
    let whole = format!("{mod_id}{SEPARATOR}{name}");
    if whole.chars().count() <= MOST_NAME_LEN {
        return whole;
    }
    let room = MOST_NAME_LEN
        .saturating_sub(name.chars().count())
        .saturating_sub(SEPARATOR.len());
    // The cut id is at least a letter and the two dots.
    if room >= 3 {
        let kept: String = mod_id.chars().take(room - 2).collect();
        return format!("{kept}..{SEPARATOR}{name}");
    }
    cut(name)
}

/// `text` cut to `MOST_NAME_LEN` characters, with `..` at the end of a cut one.
fn cut(text: &str) -> String {
    if text.chars().count() <= MOST_NAME_LEN {
        return text.to_owned();
    }
    let kept: String = text.chars().take(MOST_NAME_LEN - 2).collect();
    format!("{kept}..")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_names_the_mod_and_the_stage() {
        assert_eq!(label("line_stage", "Line Stage"), "line_stage: Line Stage");
    }

    #[test]
    fn a_long_label_cuts_the_mods_id_and_keeps_the_stage() {
        let made = label("a_mod_with_a_very_long_id", "Line Stage");
        assert_eq!(made, "a_mod_with_a_v..: Line Stage");
        assert_eq!(made.chars().count(), MOST_NAME_LEN);
    }

    #[test]
    fn a_stage_name_with_no_room_for_the_mod_stands_alone() {
        let name = "abcdefghijklmnopqrstuvwxyz1";
        assert_eq!(label("m", name), name);
        // Room for one letter of the mod and the two dots.
        assert_eq!(
            label("modx", "abcdefghijklmnopqrstuvw"),
            "m..: abcdefghijklmnopqrstuvw"
        );
    }

    #[test]
    fn every_label_fits_the_rally_names() {
        for id in ["a", "line_stage", &"m".repeat(48)] {
            for name in ["x", "Line Stage", &"n".repeat(28)] {
                assert!(
                    label(id, name).chars().count() <= MOST_NAME_LEN,
                    "{id} {name}"
                );
            }
        }
    }

    #[test]
    fn the_room_is_what_the_rallies_leave() {
        assert_eq!(room_for_stages(0), NAME_ROOM);
        assert_eq!(room_for_stages(6), NAME_ROOM - 6);
        assert_eq!(room_for_stages(300), 0);
    }
}
