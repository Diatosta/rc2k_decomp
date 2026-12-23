//! The places an editor mode's handler lists ([`EditorEvent::Places`]), checked before the editor
//! shows them.

use super::super::interface::text::check_text;
use super::super::interface::{open_block, read_record, too_many};
use super::ops::check_place;
use crate::programs::Refusal;
use rc2k_program::editor::event::EditorEvent;
use rc2k_program::editor::places::ModePlace;
use rc2k_program::limits::*;
use rc2k_program::tags::interface as tag;
use std::collections::HashSet;

/// Checks the reply to `editor.places`: at most `MAX_EDITOR_PLACES` places, each with a plain name
/// of its own, a plain short note and places within the course's bounds.
pub fn decode_places(bytes: &[u8]) -> Result<Vec<ModePlace>, Refusal> {
    let block = open_block(
        bytes,
        EditorEvent::Places.limits().output_bytes,
        tag::EDITOR_PLACES_TAGS,
    )?;
    let mut places = Vec::new();
    let mut names = HashSet::new();
    for data in block.all(tag::OUT_EDITOR_PLACE) {
        if places.len() == MAX_EDITOR_PLACES {
            return Err(too_many("places", MAX_EDITOR_PLACES));
        }
        let place = read_record(tag::OUT_EDITOR_PLACE, data, 1, ModePlace::read)?;
        check_text("place name", &place.name, MAX_LABEL_CHARS, false, false)?;
        check_text(
            "place note",
            &place.note,
            MAX_EDITOR_PLACE_NOTE_CHARS,
            false,
            true,
        )?;
        check_place(&place.at)?;
        check_place(&place.toward)?;
        if !names.insert(place.name.clone()) {
            return Err(Refusal::new(format!(
                "has two places named {:?}",
                place.name
            )));
        }
        places.push(place);
    }
    Ok(places)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::editor::places::places_reply;

    fn place(name: &str) -> ModePlace {
        ModePlace::new(name, [1, 2, 3], [4, 2, 3])
    }

    #[test]
    fn places_are_read_in_order_and_none_is_a_list_of_none() {
        let mut first = place("Join 41-42");
        first.note = "3 entries".into();
        let places = vec![first, place("Join 42-43")];
        assert_eq!(
            decode_places(&places_reply(&places).unwrap()).unwrap(),
            places
        );
        assert_eq!(decode_places(&places_reply(&[]).unwrap()).unwrap(), []);
    }

    #[test]
    fn a_place_past_a_limit_or_named_twice_is_refused() {
        let mut long_note = place("a");
        long_note.note = "x".repeat(MAX_EDITOR_PLACE_NOTE_CHARS + 1);
        let mut far = place("a");
        far.toward[0] = i32::MIN;
        let bad: Vec<Vec<ModePlace>> = vec![
            vec![place("")],
            vec![place(&"n".repeat(MAX_LABEL_CHARS + 1))],
            vec![place("a\u{202E}")],
            vec![long_note],
            vec![far],
            vec![place("a"), place("a")],
            (0..=MAX_EDITOR_PLACES)
                .map(|n| place(&n.to_string()))
                .collect(),
        ];
        for places in bad {
            let bytes = places_reply(&places).unwrap();
            assert!(decode_places(&bytes).is_err(), "{:?}", places.first());
        }
        let most: Vec<ModePlace> = (0..MAX_EDITOR_PLACES)
            .map(|n| place(&n.to_string()))
            .collect();
        assert_eq!(
            decode_places(&places_reply(&most).unwrap()).unwrap().len(),
            MAX_EDITOR_PLACES
        );
    }

    #[test]
    fn a_place_as_far_as_the_course_numbers_reach_is_listed() {
        let far = ModePlace::new(
            "a",
            [MAX_EDITOR_COORDINATE, 0, -MAX_EDITOR_COORDINATE],
            [-MAX_EDITOR_COORDINATE, 0, MAX_EDITOR_COORDINATE],
        );
        let places = vec![far];
        assert_eq!(
            decode_places(&places_reply(&places).unwrap()).unwrap(),
            places
        );
    }

    #[test]
    fn a_reply_of_another_kind_is_refused() {
        let ops = rc2k_program::editor::ops::ops_reply(&[rc2k_program::editor::ops::Op::Status {
            text: "x".into(),
            refused: false,
        }])
        .unwrap();
        assert!(decode_places(&ops).is_err());
    }
}
