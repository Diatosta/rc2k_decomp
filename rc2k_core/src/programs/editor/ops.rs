//! The ops an editor handler returns for an event.

use super::super::interface::text::check_text;
use super::super::interface::{open_block, read_record, too_many};
use crate::programs::Refusal;
use rc2k_program::editor::event::EditorEvent;
use rc2k_program::editor::ops::{Op, Selection};
use rc2k_program::limits::*;
use rc2k_program::tags::interface as tag;
use std::collections::HashSet;

/// Checks the reply to `event`: a block of ops. Refused: any op from an event that takes none,
/// more than `MAX_EDITOR_OPS` (a group counts its ops), a group of more bytes than
/// `MAX_EDITOR_GROUP_BYTES`, a payload, text, selection or place outside its limits.
pub fn decode_ops(event: EditorEvent, bytes: &[u8]) -> Result<Vec<Op>, Refusal> {
    let block = open_block(bytes, event.limits().output_bytes, tag::EDITOR_OPS_TAGS)?;
    if !event.may_return_ops() && !block.is_empty() {
        return Err(Refusal::new(format!(
            "has {} ops, but {} takes none",
            block.len(),
            event.name()
        )));
    }
    let mut ops = Vec::new();
    let mut weight = 0;
    for data in block.all(tag::OUT_EDITOR_OP) {
        if data.len() > MAX_EDITOR_GROUP_BYTES {
            return Err(Refusal::new(format!(
                "has an op of {} bytes, more than the {MAX_EDITOR_GROUP_BYTES} allowed",
                data.len()
            )));
        }
        let op = read_record(tag::OUT_EDITOR_OP, data, 1, Op::read)?;
        weight += op.weight();
        if weight > MAX_EDITOR_OPS {
            return Err(too_many("ops", MAX_EDITOR_OPS));
        }
        check_op(&op)?;
        ops.push(op);
    }
    Ok(ops)
}

/// Checks one op by itself (what it names is checked when it is applied, against the document and
/// the course as they are then).
pub fn check_op(op: &Op) -> Result<(), Refusal> {
    match op {
        Op::Add { payload, .. } | Op::Replace { payload, .. } => {
            if payload.len() > MAX_ENTRY_PAYLOAD_BYTES {
                return Err(Refusal::new(format!(
                    "has an entry of {} bytes, more than the {MAX_ENTRY_PAYLOAD_BYTES} allowed",
                    payload.len()
                )));
            }
        }
        Op::Remove { .. } | Op::Move { .. } => {}
        Op::Group { label, ops } => {
            check_text("group label", label, MAX_LABEL_CHARS, false, false)?;
            if ops.is_empty() {
                return Err(Refusal::new("has an empty group of ops"));
            }
            ops.iter().try_for_each(check_op)?;
        }
        Op::Select(selection) => check_selection(selection)?,
        Op::FocusCamera(place) => check_place(place)?,
        Op::Status { text, .. } => {
            check_text("status", text, MAX_EDITOR_STATUS_CHARS, false, false)?;
        }
        Op::Popup { items } => {
            if items.is_empty() || items.len() > MAX_EDITOR_POPUP_ITEMS {
                return Err(Refusal::new(format!(
                    "has a popup of {} items, not 1 to {MAX_EDITOR_POPUP_ITEMS}",
                    items.len()
                )));
            }
            let mut tokens = HashSet::new();
            for item in items {
                check_text("popup item", &item.label, MAX_LABEL_CHARS, false, false)?;
                if !tokens.insert(item.token) {
                    return Err(Refusal::new(format!(
                        "has a popup with the token {} twice",
                        item.token
                    )));
                }
            }
        }
        Op::Hide { faces } => too_long("faces to hide", faces.len())?,
    }
    Ok(())
}

fn too_long(what: &str, n: usize) -> Result<(), Refusal> {
    if n > MAX_EDITOR_SELECTION {
        return Err(too_many(what, MAX_EDITOR_SELECTION));
    }
    Ok(())
}

fn check_selection(selection: &Selection) -> Result<(), Refusal> {
    match selection {
        Selection::Faces(v) | Selection::Entries(v) => too_long("items to select", v.len()),
        Selection::Places(places) => {
            too_long("places to select", places.len())?;
            places.iter().try_for_each(check_place)
        }
    }
}

pub(super) fn check_place(place: &[i32; 3]) -> Result<(), Refusal> {
    if place
        .iter()
        .any(|c| c.unsigned_abs() > MAX_EDITOR_COORDINATE.unsigned_abs())
    {
        return Err(Refusal::new(format!(
            "names the place {place:?}, past the course's numbers ({MAX_EDITOR_COORDINATE} either way)"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::editor::ops::{PopupItem, ops_reply};

    fn add() -> Op {
        Op::Add {
            kind: 1,
            payload: vec![1, 2],
        }
    }

    #[test]
    fn good_ops_pass_and_keep_their_order() {
        let ops = vec![
            add(),
            Op::Group {
                label: "merge".into(),
                ops: vec![Op::Remove { id: 1 }, add()],
            },
            Op::Select(Selection::Faces(vec![1])),
            Op::Status {
                text: "done".into(),
                refused: false,
            },
            Op::Popup {
                items: vec![PopupItem {
                    label: "a".into(),
                    token: 1,
                }],
            },
        ];
        assert_eq!(
            decode_ops(EditorEvent::Tool, &ops_reply(&ops).unwrap()).unwrap(),
            ops
        );
        assert!(
            decode_ops(EditorEvent::Tool, &ops_reply(&[]).unwrap())
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn an_event_that_takes_no_ops_refuses_them() {
        let bytes = ops_reply(&[add()]).unwrap();
        for event in EditorEvent::ALL {
            assert_eq!(
                decode_ops(event, &bytes).is_ok(),
                event.may_return_ops(),
                "{}",
                event.name()
            );
        }
        assert!(decode_ops(EditorEvent::Overlay, &ops_reply(&[]).unwrap()).is_ok());
    }

    #[test]
    fn counts_sizes_and_numbers_are_held_to_their_limits() {
        let many = |n: usize| vec![Op::Remove { id: 1 }; n];
        let reply = |ops: &[Op]| ops_reply(ops).unwrap();
        assert!(decode_ops(EditorEvent::Tool, &reply(&many(MAX_EDITOR_OPS))).is_ok());
        assert!(decode_ops(EditorEvent::Tool, &reply(&many(MAX_EDITOR_OPS + 1))).is_err());
        // A group counts itself and its ops.
        let group = |n| Op::Group {
            label: "g".into(),
            ops: many(n),
        };
        assert!(decode_ops(EditorEvent::Tool, &reply(&[group(MAX_EDITOR_OPS - 1)])).is_ok());
        assert!(decode_ops(EditorEvent::Tool, &reply(&[group(MAX_EDITOR_OPS)])).is_err());
        let bad = [
            Op::Add {
                kind: 1,
                payload: vec![0; MAX_ENTRY_PAYLOAD_BYTES + 1],
            },
            Op::Group {
                label: "g".into(),
                ops: vec![],
            },
            Op::Group {
                label: String::new(),
                ops: many(1),
            },
            Op::Group {
                label: "g".into(),
                ops: vec![Op::Add {
                    kind: 1,
                    payload: vec![0; 5000],
                }],
            },
            Op::Select(Selection::Faces(vec![0; MAX_EDITOR_SELECTION + 1])),
            Op::Select(Selection::Places(vec![[i32::MIN, 0, 0]])),
            Op::FocusCamera([0, 0, i32::MIN]),
            Op::Status {
                text: String::new(),
                refused: false,
            },
            Op::Status {
                text: "x".repeat(MAX_EDITOR_STATUS_CHARS + 1),
                refused: false,
            },
            Op::Status {
                text: "a\u{202E}".into(),
                refused: false,
            },
            Op::Popup { items: vec![] },
            Op::Popup {
                items: (0..17)
                    .map(|n| PopupItem {
                        label: "a".into(),
                        token: n,
                    })
                    .collect(),
            },
            Op::Popup {
                items: vec![
                    PopupItem {
                        label: "a".into(),
                        token: 1
                    };
                    2
                ],
            },
            Op::Hide {
                faces: vec![0; MAX_EDITOR_SELECTION + 1],
            },
        ];
        for op in bad {
            assert!(
                decode_ops(EditorEvent::Tool, &reply(std::slice::from_ref(&op))).is_err(),
                "{op:?}"
            );
        }
        let edge = [
            Op::FocusCamera([MAX_EDITOR_COORDINATE, -MAX_EDITOR_COORDINATE, 0]),
            Op::Select(Selection::Places(vec![[
                -MAX_EDITOR_COORDINATE,
                0,
                MAX_EDITOR_COORDINATE,
            ]])),
            Op::Select(Selection::Faces(vec![0; MAX_EDITOR_SELECTION])),
            Op::Hide {
                faces: vec![0; MAX_EDITOR_SELECTION],
            },
        ];
        for op in edge {
            assert!(
                decode_ops(EditorEvent::Tool, &reply(std::slice::from_ref(&op))).is_ok(),
                "{op:?}"
            );
        }
    }

    #[test]
    fn another_tag_or_a_bad_record_is_refused() {
        use rc2k_program::block::BlockWriter;
        let mut w = BlockWriter::new();
        w.record(tag::OUT_ACTION, &[1, 0]).unwrap();
        assert!(decode_ops(EditorEvent::Tool, &w.finish()).is_err());
        let mut w = BlockWriter::new();
        w.record(tag::OUT_EDITOR_OP, &[1, 0, 99]).unwrap();
        assert!(decode_ops(EditorEvent::Tool, &w.finish()).is_err());
        let mut w = BlockWriter::new();
        w.record(tag::OUT_EDITOR_OP, &[1, 0, 2, 1, 0, 0, 0, 7])
            .unwrap();
        assert!(
            decode_ops(EditorEvent::Tool, &w.finish()).is_err(),
            "bytes left over"
        );
    }
}
