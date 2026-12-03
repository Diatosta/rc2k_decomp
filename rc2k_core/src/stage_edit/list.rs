//! The words of the editor's list of stages: one name to a slot of the replays' screen, whose
//! columns have room for about twenty characters of the list's font.

/// The most characters of a name.
pub const ROOM: usize = 20;

/// The room of a mod's id beside its stage's name.
const MOD_ROOM: usize = 7;

/// `text` cut to `most` bytes, with `..` at the end of a cut one.
fn fit(text: &[u8], most: usize) -> Vec<u8> {
    if text.len() <= most {
        return text.to_vec();
    }
    let mut kept = text[..most.saturating_sub(2)].to_vec();
    kept.extend(b"..");
    kept
}

/// A stage of the game: its course number (its rally's number and the stage's place in it) and
/// its name.
pub fn game_label(course: u32, name: &[u8]) -> Vec<u8> {
    let mut text = format!("{course} ").into_bytes();
    text.extend(name);
    fit(&text, ROOM)
}

/// A stage of a mod: its name and the mod's id after it, the id cut first.
pub fn mod_label(name: &[u8], mod_id: &[u8]) -> Vec<u8> {
    let id = fit(mod_id, MOD_ROOM);
    // " (" and ")" around the id.
    let room = ROOM.saturating_sub(id.len() + 3).max(1);
    let mut text = fit(name, room);
    text.extend(b" (");
    text.extend(id);
    text.push(b')');
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_stage_is_its_number_and_name() {
        assert_eq!(game_label(41, b"Clocaenog"), b"41 Clocaenog");
        let long = game_label(41, b"A very long stage name indeed");
        assert_eq!(long.len(), ROOM);
        assert!(long.ends_with(b".."));
    }

    #[test]
    fn a_mod_stage_shows_its_mod_within_the_room() {
        assert_eq!(mod_label(b"Flat", b"sample"), b"Flat (sample)");
        let cut = mod_label(b"Flat Sample Stage One", b"sample_track");
        assert!(cut.len() <= ROOM, "{}", String::from_utf8_lossy(&cut));
        assert!(cut.ends_with(b"(sampl..)"));
    }
}
