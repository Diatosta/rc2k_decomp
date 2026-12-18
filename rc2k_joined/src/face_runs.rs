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

use crate::join_edit::{CornerKey, FaceKey, FaceRef};
use crate::sculpt_edit::{base64, push_number, read_number, unbase64};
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

impl Lists {
    fn word(self) -> &'static str {
        match self {
            Lists::Faces => "faces",
            Lists::Corners => "corners",
        }
    }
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

/// The hundredths of a metre `metres` is, when it is a whole number of them.
fn hundredths(metres: f64) -> Result<i32, String> {
    let h = (metres * 100.0).round();
    if !h.is_finite() || h.abs() > f64::from(MOST_CENTRE) {
        return Err("a made face's centre is outside the course".to_owned());
    }
    if (h / 100.0 - metres).abs() > 1e-9 {
        return Err(
            "a made face's centre is not in whole hundredths of a metre: it is named on its own"
                .to_owned(),
        );
    }
    Ok(h as i32)
}

fn item_of(face: &FaceRef, corners: u8) -> Result<Item, String> {
    match face.key()? {
        FaceKey::Stage { stage, face, kind } => Ok(Item {
            whose: Whose::Stage(stage),
            numbers: [
                i32::try_from(face).map_err(|_| "a face's number is too large".to_owned())?,
                0,
                0,
            ],
            kind,
            corners,
        }),
        FaceKey::Centre { at, kind } => Ok(Item {
            whose: Whose::Made,
            numbers: [hundredths(at[0])?, hundredths(at[2])?, hundredths(at[1])?],
            kind,
            corners,
        }),
        FaceKey::Piece { .. } => Err(
            "a face named by its place along the road is named on its own, not in a list"
                .to_owned(),
        ),
    }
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

fn head_of(whose: Whose, lists: Lists) -> Result<String, String> {
    Ok(match whose {
        Whose::Stage(stage) => format!("stage {} {} ", stage_names::text_of(stage)?, lists.word()),
        Whose::Made => format!("made {} ", lists.word()),
    })
}

/// The bytes of `item` after `before` (the item before it in its run; a run's first follows an
/// item of zeros).
fn item_bytes(item: &Item, before: &Item, lists: Lists) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(12);
    for k in 0..numbers_of(item.whose) {
        push_number(&mut bytes, item.numbers[k].wrapping_sub(before.numbers[k]));
    }
    push_number(&mut bytes, i32::from(item.kind) - i32::from(before.kind));
    if lists == Lists::Corners {
        bytes.push(item.corners);
    }
    bytes
}

/// `items` with the neighbours that are one face made one item, of the corners of both.
fn together(items: Vec<Item>) -> Vec<Item> {
    let mut merged: Vec<Item> = Vec::with_capacity(items.len());
    for item in items {
        match merged.last_mut() {
            Some(last)
                if (last.whose, last.numbers, last.kind)
                    == (item.whose, item.numbers, item.kind) =>
            {
                last.corners |= item.corners;
            }
            _ => merged.push(item),
        }
    }
    merged
}

/// The runs of `items` (sorted, each face once), none longer than `most_chars`, as few as that
/// allows.
fn pack(items: Vec<Item>, lists: Lists, most_chars: usize) -> Result<Vec<String>, String> {
    // One face's corners are one item. They mostly come one after the other, so they are
    // brought together before the sort as well as after it: the sort is of faces, not corners.
    let mut merged = together(items);
    merged.sort_unstable();
    let merged = together(merged);
    let mut runs = Vec::new();
    // The run being filled: whose it is, its head, its bytes, its last item and its count.
    let mut open: Option<(Whose, String, Vec<u8>, Item, usize)> = None;
    for item in &merged {
        if let Some((whose, head, bytes, before, count)) = &mut open
            && *whose == item.whose
            && *count < MOST_RUN_FACES
        {
            let next = item_bytes(item, before, lists);
            if head.len() + ((bytes.len() + next.len()) * 8).div_ceil(6) <= most_chars {
                bytes.extend_from_slice(&next);
                *before = *item;
                *count += 1;
                continue;
            }
        }
        if let Some((_, head, bytes, ..)) = open.take() {
            runs.push(head + &base64(&bytes));
        }
        let head = head_of(item.whose, lists)?;
        let zero = Item {
            whose: item.whose,
            numbers: [0; 3],
            kind: 0,
            corners: 0,
        };
        let bytes = item_bytes(item, &zero, lists);
        if head.len() + (bytes.len() * 8).div_ceil(6) > most_chars {
            return Err(format!(
                "a list of faces needs texts of more than {most_chars} characters"
            ));
        }
        open = Some((item.whose, head, bytes, *item, 1));
    }
    if let Some((_, head, bytes, ..)) = open {
        runs.push(head + &base64(&bytes));
    }
    Ok(runs)
}

/// `faces` as runs of at most `most_chars` characters each, as few as that allows. The order of
/// the faces is not kept (a run is in the order that makes it short) and a face named twice is
/// held once. Refused: a face named by its place along the road, a made face whose centre is not
/// in whole hundredths of a metre.
pub fn pack_faces(faces: &[FaceRef], most_chars: usize) -> Result<Vec<String>, String> {
    let items = faces
        .iter()
        .map(|f| item_of(f, 0))
        .collect::<Result<Vec<_>, _>>()?;
    pack(items, Lists::Faces, most_chars)
}

/// `corners` (a face and its corner, 0 to 3) as runs, as `pack_faces` makes them of faces: the
/// corners of one face are held together.
pub fn pack_corners(
    corners: &[(FaceRef, usize)],
    most_chars: usize,
) -> Result<Vec<String>, String> {
    let items = corners
        .iter()
        .map(|(face, corner)| {
            if *corner > 3 {
                return Err(format!("corner {corner} is not 0 to 3"));
            }
            item_of(face, 1 << corner)
        })
        .collect::<Result<Vec<_>, _>>()?;
    pack(items, Lists::Corners, most_chars)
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
    use crate::join_edit::{ANY_KIND, Side};

    fn stage(stage: u32, face: u32, kind: u16) -> FaceRef {
        FaceRef::of(&FaceKey::Stage { stage, face, kind })
    }

    fn made(at: [f64; 3], kind: u16) -> FaceRef {
        FaceRef::of(&FaceKey::Centre { at, kind })
    }

    /// A field of builder land: `n` faces, 4 m apart, in rows of 50.
    fn land(n: usize) -> Vec<FaceRef> {
        (0..n)
            .map(|i| {
                let (row, column) = ((i / 50) as f64, (i % 50) as f64);
                made(
                    [
                        -1234.56 + column * 4.0,
                        31.07 + row * 0.25,
                        880.02 + row * 4.0,
                    ],
                    7,
                )
            })
            .collect()
    }

    fn sorted(mut keys: Vec<FaceKey>) -> Vec<FaceKey> {
        keys.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
        keys
    }

    #[test]
    fn faces_of_stages_and_made_faces_come_back_each_once_from_runs_within_the_length() {
        let mut faces = land(300);
        faces.extend((0..200).map(|n| stage(41, 5000 + n * 3, ANY_KIND)));
        faces.extend((0..40).map(|n| stage(46, n, 3)));
        faces.push(stage(41, 5000, ANY_KIND)); // named twice
        let runs = pack_faces(&faces, 250).unwrap();
        assert!(runs.iter().all(|r| r.len() <= 250 && is_run(r)), "{runs:?}");
        let back: Vec<FaceKey> = runs.iter().flat_map(|r| unpack_faces(r).unwrap()).collect();
        assert_eq!(back.len(), 540);
        assert_eq!(count(&runs), 540);
        let mut wanted: Vec<FaceKey> = faces.iter().map(|f| f.key().unwrap()).collect();
        wanted.pop();
        assert_eq!(sorted(back), sorted(wanted));
        // A run is of one stage or of made faces.
        assert!(runs.iter().any(|r| r.starts_with("stage 41 faces ")));
        assert!(runs.iter().any(|r| r.starts_with("stage 46 faces ")));
        assert!(runs.iter().any(|r| r.starts_with("made faces ")));
    }

    #[test]
    fn thousands_of_faces_are_a_few_dozen_texts() {
        // A selection of the builder's land: about seven bytes a face.
        let runs = pack_faces(&land(4000), 250).unwrap();
        assert!(runs.len() <= 4000 / 20, "{}", runs.len());
        // Faces of a stage that follow each other: two bytes a face.
        let row: Vec<FaceRef> = (0..4000).map(|n| stage(41, 100 + n, ANY_KIND)).collect();
        let runs = pack_faces(&row, 250).unwrap();
        assert!(runs.len() <= 4000 / 80, "{}", runs.len());
    }

    #[test]
    fn the_corners_of_a_face_are_held_together_and_come_back_from_0_up() {
        let a = made([10.0, 2.5, -3.25], 4);
        let b = stage(42, 9, ANY_KIND);
        let corners = vec![
            (a.clone(), 3),
            (b.clone(), 1),
            (a.clone(), 0),
            (a.clone(), 3),
            (b.clone(), 2),
        ];
        let runs = pack_corners(&corners, 250).unwrap();
        assert_eq!(runs.len(), 2);
        let back: Vec<CornerKey> = runs
            .iter()
            .flat_map(|r| unpack_corners(r).unwrap())
            .collect();
        let (a, b) = (a.key().unwrap(), b.key().unwrap());
        let corner = |face, corner| CornerKey { face, corner };
        assert_eq!(
            back,
            [corner(b, 1), corner(b, 2), corner(a, 0), corner(a, 3)]
        );
        assert!(pack_corners(&[(stage(41, 1, 3), 4)], 250).is_err());
        // A run of the one is not read as the other.
        assert!(unpack_faces(&runs[0]).is_err());
        let faces = pack_faces(&[stage(41, 1, 3)], 250).unwrap();
        assert!(unpack_corners(&faces[0]).is_err());
    }

    #[test]
    fn a_face_that_a_list_cannot_hold_is_refused_by_name() {
        let piece = FaceRef::of(&FaceKey::Piece {
            at: 12.5,
            side: Side::Left,
            out: 3.0,
            up: 1.0,
            kind: 3,
        });
        assert!(pack_faces(&[piece], 250).unwrap_err().contains("road"));
        let fine = made([1.005, 0.0, 0.0], 3);
        assert!(pack_faces(&[fine], 250).unwrap_err().contains("hundredths"));
        let far = made([40_000.0, 0.0, 0.0], 3);
        assert!(pack_faces(&[far], 250).is_err());
        // A text too short for one face.
        assert!(pack_faces(&[made([1.0, 2.0, 3.0], 3)], 12).is_err());
        assert!(pack_faces(&[], 250).unwrap().is_empty());
    }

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
