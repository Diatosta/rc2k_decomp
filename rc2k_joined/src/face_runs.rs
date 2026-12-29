//! Many faces, or corners of many faces, named in few characters: what an entry of the join
//! editor holds when a command is about a whole selection (hundreds or thousands of faces), so
//! that such a command makes a few entries and not one for every face.
//!
//! A run is one text of faces that are named the same way: faces of one stage (by their numbers
//! in the stage's file), or faces the builder made (by where their centres are, in hundredths of
//! a metre, as the builder finds a face it made again). The faces are kept in order, each as its
//! distance from the one before, each distance a number of as many bytes as it needs, the bytes
//! as URL-safe base64 (the packing of a sculpt entry's places):
//!
//! - `stage 41 faces <base64>`: a face is its number and its kind (`ANY_KIND` for any picture);
//! - `made faces <base64>`: a face is its centre's x, height and z and its kind.
//!
//! A run of corners (`stage 41 corners ..`, `made corners ..`) has one more byte for each face:
//! which of its corners are meant, bit 0 for corner 0 to bit 3 for corner 3.
//!
//! A stage is spelt as a document spells it (`stage_names`): the number of a stage of the game,
//! the id of a mod's.

use crate::join_edit::{CornerKey, FaceKey};
use crate::sculpt_edit::{read_number, unbase64};
use crate::stage_names;

/// The most hundredths of a metre a made face's centre may lie from the origin: the course's own
/// range.
const MOST_CENTRE: i32 = 3_000_000;
/// The most faces one run holds (a text the documents' fields take holds far fewer).
pub const MOST_RUN_FACES: usize = 1024;

/// What a run lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lists {
    Faces,
    Corners,
}

/// Whose faces a run holds: a stage's (its tag) or the builder's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Whose {
    Stage(u32),
    Made,
}

/// A face as a run holds it: its numbers (a stage's face: its number; a made face: its centre's
/// x, z and height in hundredths of a metre, in the order the runs are sorted by), its kind and
/// the corners meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Item {
    whose: Whose,
    numbers: [i32; 3],
    kind: u16,
    corners: u8,
}

fn key_of(item: &Item) -> FaceKey {
    let [a, b, c] = item.numbers;
    match item.whose {
        Whose::Stage(stage) => FaceKey::Stage {
            stage,
            face: a as u32,
            kind: item.kind,
        },
        Whose::Made => FaceKey::Centre {
            at: [a, c, b].map(|h| f64::from(h) / 100.0),
            kind: item.kind,
        },
    }
}

/// How many of an item's numbers a run writes.
fn numbers_of(whose: Whose) -> usize {
    match whose {
        Whose::Stage(_) => 1,
        Whose::Made => 3,
    }
}

/// Whether a text of a document's face or corner field is a run (and not one face's name).
pub fn is_run(text: &str) -> bool {
    let mut words = text.split_whitespace();
    match words.next() {
        Some("made") => true,
        Some("stage") => matches!(words.nth(1), Some("faces" | "corners")),
        _ => false,
    }
}

/// The items of a run and what it lists.
fn unpack(run: &str) -> Result<(Vec<Item>, Lists), String> {
    let mut words = run.split_whitespace();
    let whose = match words.next() {
        Some("made") => Whose::Made,
        Some("stage") => Whose::Stage(stage_names::tag_of(
            words.next().ok_or("a list of faces names no stage")?,
        )?),
        _ => return Err("a list of faces begins with `stage` or `made`".to_owned()),
    };
    let lists = match words.next() {
        Some("faces") => Lists::Faces,
        Some("corners") => Lists::Corners,
        _ => return Err("a list is of `faces` or of `corners`".to_owned()),
    };
    let text = words.next().ok_or("a list of faces is empty")?;
    if words.next().is_some() {
        return Err("a list of faces has words left over".to_owned());
    }
    let bytes = unbase64(text).map_err(|_| "a list of faces is not base64".to_owned())?;
    let mut bytes = bytes.into_iter().peekable();
    let mut items = Vec::new();
    let mut before = Item {
        whose,
        numbers: [0; 3],
        kind: 0,
        corners: 0,
    };
    while bytes.peek().is_some() {
        if items.len() == MOST_RUN_FACES {
            return Err(format!("a list holds {MOST_RUN_FACES} faces at most"));
        }
        let mut item = before;
        for k in 0..numbers_of(whose) {
            item.numbers[k] = before.numbers[k].wrapping_add(read_number(&mut bytes)?);
        }
        match whose {
            Whose::Stage(_) if item.numbers[0] < 0 => {
                return Err("a face's number in a list is below 0".to_owned());
            }
            Whose::Made if item.numbers.iter().any(|n| n.abs() > MOST_CENTRE) => {
                return Err("a made face of a list is outside the course".to_owned());
            }
            _ => {}
        }
        let kind = i32::from(before.kind).wrapping_add(read_number(&mut bytes)?);
        item.kind =
            u16::try_from(kind).map_err(|_| "a face's kind in a list is not one".to_owned())?;
        if lists == Lists::Corners {
            item.corners = bytes.next().ok_or("a list of corners ends inside a face")?;
            if !(1..16).contains(&item.corners) {
                return Err("a face of a list of corners names no corner of 0 to 3".to_owned());
            }
        }
        items.push(item);
        before = item;
    }
    if items.is_empty() {
        return Err("a list of faces is empty".to_owned());
    }
    Ok((items, lists))
}

/// The faces a run of faces holds, in its order.
pub fn unpack_faces(run: &str) -> Result<Vec<FaceKey>, String> {
    match unpack(run)? {
        (items, Lists::Faces) => Ok(items.iter().map(key_of).collect()),
        (_, Lists::Corners) => Err("a list of corners where one of faces should be".to_owned()),
    }
}

/// The corners a run of corners holds: its faces in order, each face's corners from 0 up.
pub fn unpack_corners(run: &str) -> Result<Vec<CornerKey>, String> {
    match unpack(run)? {
        (items, Lists::Corners) => Ok(items
            .iter()
            .flat_map(|item| {
                let face = key_of(item);
                (0..4)
                    .filter(|k| item.corners & (1 << k) != 0)
                    .map(move |corner| CornerKey { face, corner })
            })
            .collect()),
        (_, Lists::Faces) => Err("a list of faces where one of corners should be".to_owned()),
    }
}

/// How many faces the runs hold together (0 for a run that does not read).
pub fn count(runs: &[String]) -> usize {
    runs.iter()
        .map(|run| unpack(run).map_or(0, |(items, _)| items.len()))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_that_is_no_run_is_refused_and_a_single_name_is_not_taken_for_one() {
        assert!(!is_run("stage 41 face 1234 kind 3"));
        assert!(!is_run("centre 100.5 3 -20.25 kind 3"));
        assert!(!is_run("at 12.5 left out 5 up 1.2 kind 3"));
        assert!(is_run("stage 41 faces AAAA"));
        assert!(is_run("made corners AAAA"));
        for bad in [
            "",
            "made",
            "made faces",
            "made faces !!!!",
            "made lights AAAA",
            "stage faces AAAA",
            "stage 41 faces AAAA more",
            // A number cut short.
            "stage 41 faces gA",
            // A corner mask of nothing.
            "stage 41 corners AAAA",
        ] {
            assert!(unpack(bad).is_err(), "{bad}");
        }
    }
}
