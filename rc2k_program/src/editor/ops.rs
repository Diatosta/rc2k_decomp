//! What an editor mode's handler answers with: ops, the changes it asks the game to make.
//!
//! The handlers of the events that answer what the player did (opening the mode, a tool, a
//! command, a popup menu's pick, an edit taken over, a widget of a panel section) return a list
//! of [`Op`]s. The game checks the whole list first, then applies it in order: either every op is
//! done, or (when one is refused) none is, the call fails and the status bar says why. An op acts
//! only on the mode's documents and the editor's view: it cannot name a file, another mod, a race
//! or a setting.
//!
//! An op that changes the document ([`Op::Add`], [`Op::Replace`], [`Op::Remove`], [`Op::Move`]) is
//! one step of the editor's undo; an [`Op::Group`] makes its ops one step together. A list holds
//! at most [`MAX_EDITOR_OPS`] ops, a group counting itself and each of its ops.
//!
//! ```
//! use rc2k_program::editor::ops::Op;
//!
//! /// Two entries added as one step of undo, and a line on the status bar.
//! fn added(kind: u16, first: Vec<u8>, second: Vec<u8>) -> Vec<Op> {
//!     vec![
//!         Op::Group {
//!             label: "add two markers".into(),
//!             ops: vec![Op::Add { kind, payload: first }, Op::Add { kind, payload: second }],
//!         },
//!         Op::Status { text: "two markers added".into(), refused: false },
//!     ]
//! }
//! # assert_eq!(added(1, vec![], vec![]).len(), 2);
//! ```

use crate::block::{BlockError, BlockWriter, Fields};
#[cfg(doc)]
use crate::limits::*;
use crate::tags::interface as tag;
use crate::wire::Out;
use alloc::string::String;
use alloc::vec::Vec;

/// What an [`Op::Select`] picks, in place of what was picked. At most
/// [`MAX_EDITOR_SELECTION`] items.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Selection {
    /// Faces of the course, by number. A face the course does not have refuses the list.
    Faces(Vec<u32>),
    /// Corner places, each a place in course units within
    /// [`MAX_EDITOR_COORDINATE`] either way.
    Places(Vec<[i32; 3]>),
    /// Entries of the document, by id, chosen in the editor's list of entries. An id the
    /// document does not have refuses the list.
    Entries(Vec<u32>),
}

/// An item of a popup menu ([`Op::Popup`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PopupItem {
    /// The item's words, 1 to [`MAX_LABEL_CHARS`] characters.
    pub label: String,
    /// The program's number for the item, once in the menu:
    /// [`MenuPickIn::token`](super::calls::MenuPickIn::token) when the player picks it.
    pub token: u32,
}

impl PopupItem {
    /// The item `label`, told back as `token` when it is picked.
    pub fn new(label: impl Into<String>, token: u32) -> PopupItem {
        PopupItem {
            label: label.into(),
            token,
        }
    }
}

/// A change an editor mode's handler asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Op {
    /// Adds an entry to the end of the document that keeps its kind. The game gives it its id.
    Add {
        /// The entry's kind ([`EntryKind::id`](super::entry::EntryKind::id)), one of the mode's.
        kind: u16,
        /// The values of its fields ([`encode_payload`](super::entry::encode_payload)), at most
        /// [`MAX_ENTRY_PAYLOAD_BYTES`]; checked against the kind.
        payload: Vec<u8>,
    },
    /// Puts a new payload in an entry's place; its kind stays.
    Replace {
        /// The entry's id.
        id: u32,
        /// The new values of its fields, as [`Op::Add`]'s.
        payload: Vec<u8>,
    },
    /// Takes an entry out of its document.
    Remove {
        /// The entry's id.
        id: u32,
    },
    /// Moves an entry to another place in the document's order.
    Move {
        /// The entry's id.
        id: u32,
        /// Its new place, from 0; less than the document's count of entries.
        position: u32,
    },
    /// Ops that are one step of undo together. Not empty, and not holding a group; at most
    /// [`MAX_EDITOR_GROUP_BYTES`] of ops.
    Group {
        /// The step's name in the editor's history, 1 to [`MAX_LABEL_CHARS`] characters.
        label: String,
        /// The ops.
        ops: Vec<Op>,
    },
    /// Picks faces, corner places or entries in place of what is picked.
    Select(Selection),
    /// Moves the editor's camera to look at a place, in course units within
    /// [`MAX_EDITOR_COORDINATE`] either way.
    FocusCamera([i32; 3]),
    /// A line on the editor's status bar.
    Status {
        /// The words, 1 to [`MAX_EDITOR_STATUS_CHARS`] characters, one line.
        text: String,
        /// Whether the line says something was refused (it is shown as a refusal).
        refused: bool,
    },
    /// A menu at the mouse. The item the player picks is told to
    /// [`EditorMode::menu_pick`](crate::handlers::EditorMode::menu_pick), which a mode that shows
    /// menus must give a function.
    Popup {
        /// The items, 1 to [`MAX_EDITOR_POPUP_ITEMS`], each token once.
        items: Vec<PopupItem>,
    },
    /// Hides faces in the editor's view for the session, as the editor's own H does: the course
    /// is not changed.
    Hide {
        /// The faces, by number, at most [`MAX_EDITOR_SELECTION`].
        faces: Vec<u32>,
    },
}

impl Op {
    /// How many ops this is: a group is itself and its ops.
    #[doc(hidden)]
    pub fn weight(&self) -> usize {
        match self {
            Op::Group { ops, .. } => 1 + ops.len(),
            _ => 1,
        }
    }

    /// Whether the op changes the document.
    #[doc(hidden)]
    pub fn changes_document(&self) -> bool {
        matches!(
            self,
            Op::Add { .. }
                | Op::Replace { .. }
                | Op::Remove { .. }
                | Op::Move { .. }
                | Op::Group { .. }
        )
    }

    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        match self {
            Op::Add { kind, payload } => {
                out.u8(0).u16(*kind).blob(payload);
            }
            Op::Replace { id, payload } => {
                out.u8(1).u32(*id).blob(payload);
            }
            Op::Remove { id } => {
                out.u8(2).u32(*id);
            }
            Op::Move { id, position } => {
                out.u8(3).u32(*id).u32(*position);
            }
            Op::Group { label, ops } => {
                out.u8(4).text(label).count(ops.len());
                for op in ops {
                    op.write(out);
                }
            }
            Op::Select(Selection::Faces(faces)) => {
                out.u8(5).u8(0).count(faces.len());
                for face in faces {
                    out.u32(*face);
                }
            }
            Op::Select(Selection::Places(places)) => {
                out.u8(5).u8(1).count(places.len());
                for [x, y, z] in places {
                    out.i32(*x).i32(*y).i32(*z);
                }
            }
            Op::Select(Selection::Entries(ids)) => {
                out.u8(5).u8(2).count(ids.len());
                for id in ids {
                    out.u32(*id);
                }
            }
            Op::FocusCamera([x, y, z]) => {
                out.u8(6).i32(*x).i32(*y).i32(*z);
            }
            Op::Status { text, refused } => {
                out.u8(7).text(text).bool(*refused);
            }
            Op::Popup { items } => {
                out.u8(8).count(items.len());
                for item in items {
                    out.text(&item.label).u32(item.token);
                }
            }
            Op::Hide { faces } => {
                out.u8(9).count(faces.len());
                for face in faces {
                    out.u32(*face);
                }
            }
        }
    }

    /// Reads an op; a group's ops are read the same way but may not be groups.
    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<Op> {
        Self::read_at(f, true)
    }

    fn read_at(f: &mut Fields<'_>, top: bool) -> Option<Op> {
        Some(match f.u8()? {
            0 => Op::Add {
                kind: f.u16()?,
                payload: f.blob()?.to_vec(),
            },
            1 => Op::Replace {
                id: f.u32()?,
                payload: f.blob()?.to_vec(),
            },
            2 => Op::Remove { id: f.u32()? },
            3 => Op::Move {
                id: f.u32()?,
                position: f.u32()?,
            },
            4 if top => {
                let label = String::from(f.text()?);
                let n = counted(f, 1)?;
                let mut ops = Vec::with_capacity(n);
                for _ in 0..n {
                    ops.push(Self::read_at(f, false)?);
                }
                Op::Group { label, ops }
            }
            5 => {
                let kind = f.u8()?;
                match kind {
                    0 | 2 => {
                        let n = counted(f, 4)?;
                        let mut v = Vec::with_capacity(n);
                        for _ in 0..n {
                            v.push(f.u32()?);
                        }
                        Op::Select(if kind == 0 {
                            Selection::Faces(v)
                        } else {
                            Selection::Entries(v)
                        })
                    }
                    1 => {
                        let n = counted(f, 12)?;
                        let mut v = Vec::with_capacity(n);
                        for _ in 0..n {
                            v.push([f.i32()?, f.i32()?, f.i32()?]);
                        }
                        Op::Select(Selection::Places(v))
                    }
                    _ => return None,
                }
            }
            6 => Op::FocusCamera([f.i32()?, f.i32()?, f.i32()?]),
            7 => Op::Status {
                text: String::from(f.text()?),
                refused: f.bool()?,
            },
            8 => {
                let n = counted(f, 6)?;
                let mut items = Vec::with_capacity(n);
                for _ in 0..n {
                    items.push(PopupItem {
                        label: String::from(f.text()?),
                        token: f.u32()?,
                    });
                }
                Op::Popup { items }
            }
            9 => {
                let n = counted(f, 4)?;
                let mut faces = Vec::with_capacity(n);
                for _ in 0..n {
                    faces.push(f.u32()?);
                }
                Op::Hide { faces }
            }
            _ => return None,
        })
    }
}

/// A count whose items, of `least` bytes each at least, could be in what is left.
fn counted(f: &mut Fields<'_>, least: usize) -> Option<usize> {
    let n = usize::from(f.u16()?);
    (n * least <= f.left()).then_some(n)
}

/// The reply of an editor event that takes ops: a block with a record for each op.
#[doc(hidden)]
pub fn ops_reply(ops: &[Op]) -> Result<Vec<u8>, BlockError> {
    let mut block = BlockWriter::new();
    for op in ops {
        let mut out = Out::new(1);
        op.write(&mut out);
        block.record_out(tag::OUT_EDITOR_OP, out)?;
    }
    Ok(block.finish())
}

/// An entry as the game reads it from a document's file: its kind and its payload.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ParsedEntry {
    /// The entry's kind.
    pub kind: u16,
    /// The values of its fields.
    pub payload: Vec<u8>,
}

impl ParsedEntry {
    /// An entry of `kind` with its payload.
    pub fn new(kind: u16, payload: Vec<u8>) -> ParsedEntry {
        ParsedEntry { kind, payload }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::Rec;
    use alloc::vec;

    fn all() -> Vec<Op> {
        vec![
            Op::Add {
                kind: 3,
                payload: vec![1, 2, 3],
            },
            Op::Replace {
                id: 9,
                payload: vec![],
            },
            Op::Remove { id: 4 },
            Op::Move { id: 4, position: 0 },
            Op::Group {
                label: "merge".into(),
                ops: vec![
                    Op::Remove { id: 1 },
                    Op::Add {
                        kind: 1,
                        payload: vec![9],
                    },
                ],
            },
            Op::Select(Selection::Faces(vec![1, 2])),
            Op::Select(Selection::Places(vec![[1, -2, 3]])),
            Op::Select(Selection::Entries(vec![7])),
            Op::FocusCamera([5, 6, 7]),
            Op::Status {
                text: "ok".into(),
                refused: true,
            },
            Op::Popup {
                items: vec![PopupItem {
                    label: "At first".into(),
                    token: 1,
                }],
            },
            Op::Hide { faces: vec![3] },
        ]
    }

    #[test]
    fn every_op_round_trips_and_every_cut_is_refused() {
        for op in all() {
            let mut out = Out::new(1);
            op.write(&mut out);
            let bytes = out.finish().unwrap();
            let mut rec = Rec::open(&bytes).unwrap();
            assert_eq!(Op::read(&mut rec.fields).as_ref(), Some(&op));
            assert!(rec.ends(1));
            for cut in 2..bytes.len() {
                let mut rec = Rec::open(&bytes[..cut]).unwrap();
                assert_eq!(Op::read(&mut rec.fields), None, "{op:?} cut at {cut}");
            }
        }
    }

    #[test]
    fn a_group_in_a_group_and_odd_codes_are_refused() {
        let mut out = Out::new(1);
        // A group holding a group.
        out.u8(4).text("a").count(1).u8(4).text("b").count(0);
        let bytes = out.finish().unwrap();
        assert_eq!(Op::read(&mut Rec::open(&bytes).unwrap().fields), None);
        for bad in [&[1u8, 0, 10][..], &[1, 0, 5, 3, 0, 0], &[1, 0, 7, 0, 0, 2]] {
            assert_eq!(Op::read(&mut Rec::open(bad).unwrap().fields), None);
        }
        // A count that cannot fit is refused before anything is reserved.
        let mut out = Out::new(1);
        out.u8(9).u16(60000);
        let bytes = out.finish().unwrap();
        assert_eq!(Op::read(&mut Rec::open(&bytes).unwrap().fields), None);
    }

    #[test]
    fn weights_and_what_changes_the_document() {
        let ops = all();
        assert_eq!(ops[4].weight(), 3);
        assert_eq!(ops[0].weight(), 1);
        assert_eq!(ops.iter().filter(|o| o.changes_document()).count(), 5);
    }
}
