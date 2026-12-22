//! A mode's places: the spots of its course a player goes to (a join, a marker, a problem), which
//! the editor lists and marks for the mode.
//!
//! A mode that has places says so in its description ([`ModeSpec::places`](super::mode::ModeSpec::places),
//! a [`PlacesSpec`] with the list's title) and gives [`EditorMode::places`](crate::handlers::EditorMode::places)
//! a function. While the mode is open the editor asks that function for the places
//! ([`EditorEvent::Places`](super::event::EditorEvent::Places)) whenever the document or the course
//! has changed, and shows them:
//!
//! - in the Item panel, a list under the spec's title, in the order given: each place's name, its
//!   note and a **go** button;
//! - on the map window (Shift+M), a mark with the name at each place; a click on a mark goes there;
//! - PageDown and PageUp go to the next and the previous place of the list.
//!
//! Going to a place puts the camera behind it and above, looking at it along its direction
//! ([`ModePlace::toward`]). The editor keeps the place gone to last for each course (by its name)
//! and goes back to it when the mode is opened on that course again.
//!
//! The game knows nothing of what a place is: the program decides what it lists, names and notes.
//!
//! ```
//! use rc2k_program::editor::places::{ModePlace, PlacesIn};
//! use rc2k_program::guest::Failure;
//!
//! /// One course unit is 1/65 536 of a metre.
//! const UNIT: i32 = 65_536;
//!
//! /// The handler of `EditorEvent::Places`: two places along the x axis, looking the way x grows.
//! fn places(_call: PlacesIn) -> Result<Vec<ModePlace>, Failure> {
//!     let mut first = ModePlace::new("First bend", [100 * UNIT, 0, 0], [130 * UNIT, 0, 0]);
//!     first.note = "2 pins".into();
//!     let second = ModePlace::new("Second bend", [400 * UNIT, 0, 0], [430 * UNIT, 0, 0]);
//!     Ok(vec![first, second])
//! }
//! # assert_eq!(places(PlacesIn { document_revision: 0, course_revision: 0 }).unwrap().len(), 2);
//! ```

use crate::block::{BlockError, BlockWriter, Fields};
#[cfg(doc)]
use crate::limits::*;
use crate::tags::interface as tag;
use crate::wire::Out;
use alloc::string::String;
use alloc::vec::Vec;

/// That a mode has places, and the title of their list: [`ModeSpec::places`](super::mode::ModeSpec::places).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PlacesSpec {
    /// The title of the list in the Item panel ("Joins"), 1 to [`MAX_LABEL_CHARS`] characters.
    pub title: String,
}

impl PlacesSpec {
    /// Places listed under `title`.
    pub fn new(title: impl Into<String>) -> PlacesSpec {
        PlacesSpec {
            title: title.into(),
        }
    }
}

/// What [`EditorMode::places`](crate::handlers::EditorMode::places) is given: the state the places
/// are asked for. The handler asks for the rest (the document's entries, the route, the faces) with
/// [`guest::editor_query`](crate::guest::editor_query).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacesIn {
    /// The document's revision, as [`PanelIn::document_revision`](super::calls::PanelIn::document_revision).
    pub document_revision: u32,
    /// The course's revision, as [`OverlayIn::course_revision`](super::overlay3::OverlayIn::course_revision).
    pub course_revision: u32,
}

/// A place of the mode's course, in the answer of [`EditorMode::places`](crate::handlers::EditorMode::places).
///
/// The game refuses (the call fails) more than [`MAX_EDITOR_PLACES`] places, a name that is empty,
/// longer than [`MAX_LABEL_CHARS`] characters, not plain text or the same as another place's, a note
/// longer than [`MAX_EDITOR_PLACE_NOTE_CHARS`] characters or not plain text, and a coordinate more
/// than [`MAX_EDITOR_COORDINATE`] from 0.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ModePlace {
    /// The place's name in the list and on the map ("Join 41-42"); the editor keeps the place
    /// gone to last by it.
    pub name: String,
    /// The place, in course units (1/65 536 of a metre).
    pub at: [i32; 3],
    /// A place the view looks toward from `at` (along the road), in course units. The camera
    /// stands behind `at` on the line from `toward` through it. The same x and z as `at`: no
    /// direction, the camera keeps its heading.
    pub toward: [i32; 3],
    /// A few words beside the name ("3 entries"), at most [`MAX_EDITOR_PLACE_NOTE_CHARS`]
    /// characters; may be empty.
    pub note: String,
}

impl ModePlace {
    /// The place `name` at `at`, looking toward `toward`, with no note.
    pub fn new(name: impl Into<String>, at: [i32; 3], toward: [i32; 3]) -> ModePlace {
        ModePlace {
            name: name.into(),
            at,
            toward,
            note: String::new(),
        }
    }

    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.text(&self.name);
        for c in self.at.iter().chain(&self.toward) {
            out.i32(*c);
        }
        out.text(&self.note);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<ModePlace> {
        let name = String::from(f.text()?);
        let at = [f.i32()?, f.i32()?, f.i32()?];
        let toward = [f.i32()?, f.i32()?, f.i32()?];
        let note = String::from(f.text()?);
        Some(ModePlace {
            name,
            at,
            toward,
            note,
        })
    }
}

/// The places as the block the game reads: one record each, in order. A handler given to
/// [`EditorMode::places`](crate::handlers::EditorMode::places) returns the list and has no need of
/// this; a mode in the raw form answers with it.
pub fn places_reply(places: &[ModePlace]) -> Result<Vec<u8>, BlockError> {
    let mut block = BlockWriter::new();
    for place in places {
        let mut out = Out::new(1);
        place.write(&mut out);
        block.record_out(tag::OUT_EDITOR_PLACE, out)?;
    }
    Ok(block.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::Block;
    use crate::wire::Rec;

    #[test]
    fn places_round_trip_in_order_and_a_cut_record_is_refused() {
        let mut first = ModePlace::new("Join 41-42", [1, -2, 3], [4, 5, -6]);
        first.note = "3 entries".into();
        let places = [first, ModePlace::new("Join 42-43", [7, 8, 9], [7, 8, 9])];
        let bytes = places_reply(&places).unwrap();
        let block = Block::parse(&bytes).unwrap();
        let mut read = Vec::new();
        for record in block.records() {
            assert_eq!(record.tag, tag::OUT_EDITOR_PLACE);
            let mut rec = Rec::open(record.data).unwrap();
            read.push(ModePlace::read(&mut rec.fields).unwrap());
            assert!(rec.ends(1));
            for cut in 2..record.data.len() {
                let mut rec = Rec::open(&record.data[..cut]).unwrap();
                assert_eq!(ModePlace::read(&mut rec.fields), None, "cut at {cut}");
            }
        }
        assert_eq!(read, places);
    }
}
