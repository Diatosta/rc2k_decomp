//! What a mod's editor handler returns to change things: a list of ops, data the game checks and
//! applies. An op cannot name a path, a file, another mod, the race, a verb or a setting; the
//! document is the game's, and the program only asks.

use crate::block::{BlockError, BlockWriter, Fields};
use crate::tags::interface as tag;
use crate::wire::Out;
use alloc::string::String;
use alloc::vec::Vec;

/// What a `Select` op selects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Selection {
    Faces(Vec<u32>),
    /// Corner places: a place each (course units).
    Places(Vec<[i32; 3]>),
    /// Entries of the document, by id.
    Entries(Vec<u32>),
}

/// An item of a popup menu: what it says and the token the game returns when it is picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopupItem {
    pub label: String,
    pub token: u32,
}

/// An op.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    /// Adds an entry of a kind; the game numbers it.
    Add {
        kind: u16,
        payload: Vec<u8>,
    },
    /// Replaces an entry's payload.
    Replace {
        id: u32,
        payload: Vec<u8>,
    },
    Remove {
        id: u32,
    },
    /// Moves an entry to a place in the document's order.
    Move {
        id: u32,
        position: u32,
    },
    /// Ops that are one step of undo. A group does not hold a group.
    Group {
        label: String,
        ops: Vec<Op>,
    },
    Select(Selection),
    /// Looks at a place.
    FocusCamera([i32; 3]),
    /// A line for the status bar.
    Status {
        text: String,
        refused: bool,
    },
    /// A menu at the mouse; its pick comes back as an event.
    Popup {
        items: Vec<PopupItem>,
    },
    /// Hides faces for the session (the editor's own H).
    Hide {
        faces: Vec<u32>,
    },
}

impl Op {
    /// How many ops this is: a group is itself and its ops.
    pub fn weight(&self) -> usize {
        match self {
            Op::Group { ops, .. } => 1 + ops.len(),
            _ => 1,
        }
    }

    /// Whether the op changes the document.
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
pub fn ops_reply(ops: &[Op]) -> Result<Vec<u8>, BlockError> {
    let mut block = BlockWriter::new();
    for op in ops {
        let mut out = Out::new(1);
        op.write(&mut out);
        block.record_out(tag::OUT_EDITOR_OP, out)?;
    }
    Ok(block.finish())
}

/// The reply of `editor.doc_parse`: a block with a record for each entry.
pub fn entries_reply(entries: &[ParsedEntry]) -> Result<Vec<u8>, BlockError> {
    let mut block = BlockWriter::new();
    for entry in entries {
        let mut out = Out::new(1);
        entry.write(&mut out);
        block.record_out(tag::OUT_EDITOR_ENTRY, out)?;
    }
    Ok(block.finish())
}

/// The reply of `editor.doc_write`: a block with the document's text.
pub fn text_reply(text: &str) -> Result<Vec<u8>, BlockError> {
    let mut block = BlockWriter::new();
    let mut out = Out::new(1);
    out.blob(text.as_bytes());
    block.record_out(tag::OUT_EDITOR_TEXT, out)?;
    Ok(block.finish())
}

/// An entry a document's `parse` gives, and its `write` is given: the kind and the payload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedEntry {
    pub kind: u16,
    pub payload: Vec<u8>,
}

impl ParsedEntry {
    pub fn write(&self, out: &mut Out) {
        out.u16(self.kind).blob(&self.payload);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<ParsedEntry> {
        Some(ParsedEntry {
            kind: f.u16()?,
            payload: f.blob()?.to_vec(),
        })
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

    #[test]
    fn parsed_entries_round_trip() {
        let e = ParsedEntry {
            kind: 4,
            payload: vec![1, 2],
        };
        let mut out = Out::new(1);
        e.write(&mut out);
        let bytes = out.finish().unwrap();
        assert_eq!(
            ParsedEntry::read(&mut Rec::open(&bytes).unwrap().fields),
            Some(e)
        );
    }
}
