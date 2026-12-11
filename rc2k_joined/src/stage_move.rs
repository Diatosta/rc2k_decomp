//! The one-time move of a saved document from the numbers a mod's stages had (their place in the
//! course) to their ids (`stage_names`). A document of the game's stages only has nothing to move.
//!
//! The move reads the document as text and changes only what names a mod stage: the numbers of the
//! fields `join`, `join_to` and `stage` (which become `join_id`, `join_to_id` and `stage_id`, the
//! id as text) and the `stage <number>` words of a face's name. Everything else, comments and
//! order included, is left as it is. A number the course has no stage of a mod for is refused,
//! naming the line: it is not guessed at.

use crate::course_joins::identity_of;
use crate::doc_entries;
use crate::stage_names::{StageNames, is_mod_number};

/// The fields that hold a stage's number, and the fields of its id that replace them.
const STAGE_FIELDS: [(&str, &str); 3] = [
    ("join", "join_id"),
    ("join_to", "join_to_id"),
    ("stage", "stage_id"),
];

/// The document with every mod stage named by its id, as `names` (the stages of the course the
/// numbers were of, as that course numbers them) says. `None`: nothing in it names a mod stage by
/// number. Refused: a number no mod stage of `names` has, or a result that no longer reads as a
/// document.
pub fn to_stage_ids(text: &str, names: &StageNames) -> Result<Option<String>, String> {
    let mut out = String::with_capacity(text.len());
    let mut changed = false;
    for (n, line) in text.split_inclusive('\n').enumerate() {
        let moved = move_line(line, names).map_err(|why| format!("line {}: {why}", n + 1))?;
        changed |= moved != line;
        out.push_str(&moved);
    }
    if !changed {
        return Ok(None);
    }
    names
        .clone()
        .in_force(|| doc_entries::parse_document(&out))
        .map_err(|why| format!("the moved document does not read: {why}"))?;
    Ok(Some(out))
}

fn move_line(line: &str, names: &StageNames) -> Result<String, String> {
    let Some((key, value)) = line.split_once('=') else {
        return Ok(line.to_owned());
    };
    let key_name = key.trim();
    let value_text = value.trim_start();
    // A whole number in one of the stage fields.
    if let Some((_, id_key)) = STAGE_FIELDS.iter().find(|(k, _)| *k == key_name) {
        let digits = value_text
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(value_text.len());
        if let Ok(number) = value_text[..digits].parse::<u32>()
            && is_mod_number(identity_of(number))
        {
            let id = names.text_of(number)?;
            let indent = &key[..key.len() - key.trim_start().len()];
            return Ok(format!(
                "{indent}{id_key} = \"{id}\"{}",
                &value_text[digits..]
            ));
        }
        return Ok(line.to_owned());
    }
    // A face's name inside a text: `stage 101 face 5`.
    if !value_text.starts_with('"') || !value_text.contains("stage ") {
        return Ok(line.to_owned());
    }
    let mut moved = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(at) = rest.find("stage ") {
        let after = at + "stage ".len();
        moved.push_str(&rest[..after]);
        rest = &rest[after..];
        let digits = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        match rest[..digits].parse::<u32>() {
            Ok(number) if digits > 0 && is_mod_number(identity_of(number)) => {
                moved.push_str(&names.text_of(number)?);
                rest = &rest[digits..];
            }
            _ => {}
        }
    }
    moved.push_str(rest);
    Ok(moved)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> StageNames {
        StageNames::new(vec![(102, "night".into()), (104, "lake".into())]).unwrap()
    }

    #[test]
    fn a_document_of_the_games_stages_has_nothing_to_move() {
        let text = "format = 1\nmode = \"connected:joins\"\n\n[[entry]]\nkind = 1     # Delete a face\njoin = 41\nface = \"stage 41 face 12 kind 1\"\n";
        assert_eq!(to_stage_ids(text, &names()).unwrap(), None);
    }

    /// The documents the connected rally ships name the game's stages only: nothing moves.
    #[test]
    fn the_documents_the_mod_ships_have_nothing_to_move() {
        for text in [
            include_str!("../../mods/connected/programs/joins/wales_fwd.toml"),
            include_str!("../../mods/connected/programs/joins/manx_back.toml"),
        ] {
            assert_eq!(to_stage_ids(text, &names()).unwrap(), None);
        }
    }

    #[test]
    fn the_numbers_of_mod_stages_become_their_ids_and_the_rest_stays() {
        let text = "[[entry]]\nkind = 1     # Delete a face\njoin = 102\nface = \"stage 102 face 7 kind 1\"\n\n[[entry]]\nkind = 1\njoin = 41\nface = \"stage 41 face 9\"\n";
        let moved = to_stage_ids(text, &names()).unwrap().unwrap();
        assert_eq!(
            moved,
            "[[entry]]\nkind = 1     # Delete a face\njoin_id = \"night\"\nface = \"stage night face 7 kind 1\"\n\n[[entry]]\nkind = 1\njoin = 41\nface = \"stage 41 face 9\"\n"
        );
        // Moved once: the next time there is nothing.
        assert_eq!(to_stage_ids(&moved, &names()).unwrap(), None);
        // And it reads, naming the stage by its id wherever the course puts it now.
        let other = StageNames::new(vec![(101, "night".into())]).unwrap();
        let entries = other
            .in_force(|| doc_entries::parse_document(&moved))
            .unwrap();
        assert_eq!(entries[0].join, 101);
    }

    #[test]
    fn a_number_with_no_mod_stage_is_refused_with_its_line() {
        let text = "[[entry]]\nkind = 1\njoin = 103\nface = \"stage 41 face 9\"\n";
        let why = to_stage_ids(text, &names()).unwrap_err();
        assert!(why.starts_with("line 3:") && why.contains("103"), "{why}");
        let text = "[[entry]]\nkind = 1\njoin = 41\nface = \"stage 105 face 9\"\n";
        assert!(to_stage_ids(text, &names()).unwrap_err().contains("line 4"));
    }
}
