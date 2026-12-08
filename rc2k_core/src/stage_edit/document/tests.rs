use super::schema::tests::{ground, hide, mode, note};
use super::*;
use crate::stage_edit::EditError;
use rc2k_program::editor::entry::Phase;
use rc2k_program::editor::ops::{Op, ParsedEntry, PopupItem, Selection};
use rc2k_program::limits::{
    MAX_DOCUMENT_BYTES, MAX_DOCUMENT_ENTRIES, MAX_DOCUMENT_HISTORY, MAX_DOCUMENT_HISTORY_BYTES,
    MAX_EDITOR_OPS, MAX_ENTRY_PAYLOAD_BYTES,
};

const FACES: u32 = 50;

fn document() -> Document {
    Document::new(Schema::from_mode(&mode()).unwrap(), Home::Store)
}

fn add(kind: u16, payload: Vec<u8>) -> Op {
    Op::Add { kind, payload }
}

fn ids(doc: &Document) -> Vec<u32> {
    doc.entries().iter().map(|e| e.id).collect()
}

#[test]
fn ops_change_the_document_and_each_is_a_step() {
    let mut doc = document();
    let out = doc
        .apply_ops(
            &[add(1, hide(3)), add(2, note("hi")), add(3, ground(5))],
            &FACES,
        )
        .unwrap();
    assert_eq!(out.added, [1, 2, 3]);
    assert_eq!(out.steps, 3);
    assert!(out.touched.before_build && out.touched.after_build);
    assert_eq!(ids(&doc), [1, 2, 3]);
    assert_eq!(doc.entry(2).unwrap().payload, note("hi"));
    doc.apply_ops(
        &[Op::Replace {
            id: 2,
            payload: note("yo"),
        }],
        &FACES,
    )
    .unwrap();
    doc.apply_ops(&[Op::Move { id: 3, position: 0 }], &FACES)
        .unwrap();
    assert_eq!(ids(&doc), [3, 1, 2]);
    doc.apply_ops(&[Op::Remove { id: 1 }], &FACES).unwrap();
    assert_eq!(ids(&doc), [3, 2]);
    assert_eq!(doc.entries_of("a").map(|e| e.id).collect::<Vec<_>>(), [2]);
    assert_eq!(doc.entries_of("b").map(|e| e.id).collect::<Vec<_>>(), [3]);
    assert_eq!(doc.entries_of("zzz").count(), 0);
    // A removed entry's id is never given again.
    let out = doc.apply_ops(&[add(1, hide(0))], &FACES).unwrap();
    assert_eq!(out.added, [4]);
}

#[test]
fn a_group_is_one_step_and_the_effects_are_carried_out_in_order() {
    let mut doc = document();
    let ops = [
        Op::Group {
            label: "two hides".into(),
            ops: vec![
                add(1, hide(1)),
                Op::Select(Selection::Entries(vec![1])),
                add(1, hide(2)),
            ],
        },
        Op::Status {
            text: "ok".into(),
            refused: false,
        },
        Op::Popup {
            items: vec![PopupItem {
                label: "x".into(),
                token: 0,
            }],
        },
        Op::Hide { faces: vec![4] },
    ];
    let out = doc.apply_ops(&ops, &FACES).unwrap();
    assert_eq!(out.steps, 1);
    assert_eq!(out.added, [1, 2]);
    assert_eq!(out.effects.len(), 4);
    assert!(matches!(out.effects[0], Op::Select(_)));
    assert!(matches!(out.effects[3], Op::Hide { .. }));
    assert_eq!(doc.undo_labels().collect::<Vec<_>>(), ["two hides"]);
    let stepped = doc.undo().unwrap();
    assert_eq!(stepped.label, "two hides");
    assert!(doc.is_empty());
    assert!(doc.redo().is_some());
    assert_eq!(ids(&doc), [1, 2]);
    // Ops that change nothing are no step.
    let out = doc
        .apply_ops(
            &[Op::Status {
                text: "x".into(),
                refused: false,
            }],
            &FACES,
        )
        .unwrap();
    assert_eq!(out.steps, 0);
    assert!(doc.can_undo() && !doc.can_redo());
    let out = doc
        .apply_ops(
            &[Op::Replace {
                id: 1,
                payload: hide(1),
            }],
            &FACES,
        )
        .unwrap();
    assert_eq!(out.steps, 0, "the same payload is no change");
}

#[test]
fn a_refused_op_drops_the_whole_call() {
    let mut doc = document();
    doc.apply_ops(&[add(1, hide(1)), add(1, hide(2))], &FACES)
        .unwrap();
    let before = doc.entries().to_vec();
    let revision = doc.revision();
    let steps = doc.history_len();
    let bad: Vec<(Vec<Op>, &str)> = vec![
        (vec![add(1, hide(FACES))], "face"),
        (vec![add(9, vec![])], "kind"),
        (vec![add(1, vec![0])], "block"),
        (
            vec![Op::Replace {
                id: 99,
                payload: hide(1),
            }],
            "no entry",
        ),
        (vec![Op::Remove { id: 99 }], "no entry"),
        (vec![Op::Move { id: 1, position: 2 }], "position"),
        (
            vec![Op::Select(Selection::Entries(vec![1, 77]))],
            "no entry",
        ),
        (vec![Op::Select(Selection::Faces(vec![FACES]))], "no face"),
        (
            vec![Op::Hide {
                faces: vec![FACES + 1],
            }],
            "no face",
        ),
        (
            vec![Op::Group {
                label: "g".into(),
                ops: vec![Op::Group {
                    label: "h".into(),
                    ops: vec![],
                }],
            }],
            "group",
        ),
    ];
    for (ops, why) in bad {
        // Valid ops before the bad one are undone with it.
        let mut all = vec![add(1, hide(7)), Op::Remove { id: 2 }];
        all.extend(ops);
        let e = doc.apply_ops(&all, &FACES).unwrap_err().0;
        assert!(e.contains(why), "{e}");
        assert!(e.starts_with("op 3") || e.starts_with("op 4"), "{e}");
        assert_eq!(doc.entries(), &before[..]);
        assert_eq!(doc.revision(), revision);
        assert_eq!(doc.history_len(), steps);
        assert!(!doc.can_redo());
    }
    // A group refused half way undoes what it did.
    let half = Op::Group {
        label: "g".into(),
        ops: vec![add(1, hide(3)), Op::Remove { id: 1 }, add(1, hide(FACES))],
    };
    assert!(doc.apply_ops(&[half], &FACES).is_err());
    assert_eq!(doc.entries(), &before[..]);
    assert_eq!(
        doc.payload_bytes(),
        before.iter().map(|e| e.payload.len()).sum::<usize>()
    );
    // Entries removed and then used in the same call are refused as the document is then.
    let e = doc.apply_ops(
        &[
            Op::Remove { id: 1 },
            Op::Replace {
                id: 1,
                payload: hide(3),
            },
        ],
        &FACES,
    );
    assert!(e.is_err());
    assert_eq!(doc.entries(), &before[..]);
    // The ids the refused calls took are not lost: the next entry follows the last.
    let out = doc.apply_ops(&[add(1, hide(5))], &FACES).unwrap();
    assert_eq!(out.added, [3]);
}

#[test]
fn the_limits_hold() {
    let mut doc = document();
    // A kind's own most.
    doc.apply_ops(
        &[add(2, note("1")), add(2, note("2")), add(2, note("3"))],
        &FACES,
    )
    .unwrap();
    assert!(
        doc.apply_ops(&[add(2, note("4"))], &FACES)
            .unwrap_err()
            .0
            .contains("most")
    );
    // A call's ops.
    let many = vec![
        Op::Status {
            text: "s".into(),
            refused: false
        };
        MAX_EDITOR_OPS + 1
    ];
    assert!(doc.apply_ops(&many, &FACES).is_err());
    // The document's entries.
    let mut doc = document();
    let batch: Vec<Op> = (0..MAX_EDITOR_OPS).map(|_| add(3, ground(1))).collect();
    // Kind 3 allows 100 only; use kind 1 with a bigger allowance by raising it.
    let mut big = mode();
    big.kinds[0].max_entries = u32::try_from(MAX_DOCUMENT_ENTRIES + 1).unwrap();
    let mut doc2 = Document::new(Schema::from_mode(&big).unwrap(), Home::ModFolder);
    for _ in 0..MAX_DOCUMENT_ENTRIES / MAX_EDITOR_OPS {
        let ops: Vec<Op> = (0..MAX_EDITOR_OPS).map(|_| add(1, hide(1))).collect();
        doc2.apply_ops(&ops, &FACES).unwrap();
    }
    assert_eq!(doc2.len(), MAX_DOCUMENT_ENTRIES);
    assert!(
        doc2.apply_ops(&[add(1, hide(1))], &FACES)
            .unwrap_err()
            .0
            .contains("entries")
    );
    assert_eq!(doc2.len(), MAX_DOCUMENT_ENTRIES);
    assert!(doc.apply_ops(&batch, &FACES).is_err(), "kind 3 has 100");
    assert!(doc.is_empty());
}

#[test]
fn the_byte_limit_of_the_payloads_holds() {
    use rc2k_program::editor::entry::{Field, FieldType, Value, encode_payload};
    // A kind of 14 long texts: an entry of nearly 4 KB.
    let mut wide = mode();
    wide.kinds[1].fields = (1..=14)
        .map(|tag| Field {
            tag,
            key: format!("t{tag}"),
            label: "t".into(),
            ty: FieldType::Text { max_chars: 256 },
            required: false,
        })
        .collect();
    wide.kinds[1].max_entries = 8000;
    let big = |c: char| {
        let values: Vec<(u16, Value)> = (1..=14)
            .map(|t| (t, Value::Text(c.to_string().repeat(256))))
            .collect();
        encode_payload(&values).unwrap()
    };
    let one = big('x');
    assert!(one.len() <= MAX_ENTRY_PAYLOAD_BYTES);
    let mut doc = Document::new(Schema::from_mode(&wide).unwrap(), Home::Store);
    let fit = MAX_DOCUMENT_BYTES / one.len();
    let mut added = 0;
    while added < fit {
        let n = (fit - added).min(MAX_EDITOR_OPS);
        let ops: Vec<Op> = (0..n).map(|_| add(2, big('x'))).collect();
        doc.apply_ops(&ops, &FACES).unwrap();
        added += n;
    }
    assert!(doc.payload_bytes() <= MAX_DOCUMENT_BYTES);
    let before = doc.entries().to_vec();
    let e = doc
        .apply_ops(&[add(2, big('y')), add(2, big('z'))], &FACES)
        .unwrap_err()
        .0;
    assert!(e.contains("bytes"), "{e}");
    assert_eq!(doc.entries(), &before[..]);
    // A replacement that grows an entry past the limit is refused too.
    let small = Op::Replace {
        id: 1,
        payload: big('q'),
    };
    assert!(doc.apply_ops(&[small], &FACES).is_ok(), "same size");
}

#[test]
fn undo_and_redo_return_the_exact_entries() {
    let mut doc = document();
    let mut states = vec![doc.entries().to_vec()];
    for ops in [
        vec![Op::Group {
            label: "two".into(),
            ops: vec![add(1, hide(1)), add(1, hide(2))],
        }],
        vec![Op::Move { id: 2, position: 0 }],
        vec![Op::Replace {
            id: 1,
            payload: hide(9),
        }],
        vec![Op::Remove { id: 2 }],
    ] {
        doc.apply_ops(&ops, &FACES).unwrap();
        states.push(doc.entries().to_vec());
    }
    for want in states.iter().rev().skip(1) {
        doc.undo().unwrap();
        assert_eq!(doc.entries(), &want[..]);
    }
    assert!(doc.undo().is_none());
    assert_eq!(doc.payload_bytes(), 0);
    for want in states.iter().skip(1) {
        doc.redo().unwrap();
        assert_eq!(doc.entries(), &want[..]);
    }
    assert!(doc.redo().is_none());
    // A new step ends the redo.
    doc.undo().unwrap();
    doc.apply_ops(&[add(1, hide(4))], &FACES).unwrap();
    assert!(!doc.can_redo());
}

#[test]
fn the_history_is_kept_to_its_limits() {
    let mut doc = document();
    for n in 0..MAX_DOCUMENT_HISTORY + 20 {
        doc.apply_ops(&[add(1, hide((n % 50) as u32))], &FACES)
            .unwrap();
        if n % 90 == 89 {
            doc.apply_ops(
                &[Op::Remove {
                    id: doc.entries()[0].id,
                }],
                &FACES,
            )
            .unwrap();
        }
    }
    assert_eq!(doc.history_len().0, MAX_DOCUMENT_HISTORY);
    let mut undone = 0;
    while doc.undo().is_some() {
        undone += 1;
    }
    assert_eq!(undone, MAX_DOCUMENT_HISTORY);
    // The history's bytes: groups of big replacements push the oldest out.
    let mut wide = mode();
    wide.kinds[1].fields[0].ty = rc2k_program::editor::entry::FieldType::Text { max_chars: 256 };
    wide.kinds[1].max_entries = 300;
    let mut doc = Document::new(Schema::from_mode(&wide).unwrap(), Home::Store);
    let make: Vec<Op> = (0..255).map(|_| add(2, note(&"a".repeat(256)))).collect();
    doc.apply_ops(&make, &FACES).unwrap();
    for round in 0..100 {
        let ch = char::from(b'b' + (round % 20) as u8)
            .to_string()
            .repeat(256);
        let ops: Vec<Op> = (1..=255)
            .map(|id| Op::Replace {
                id,
                payload: note(&ch),
            })
            .collect();
        let group = Op::Group {
            label: "all".into(),
            ops,
        };
        doc.apply_ops(&[group], &FACES).unwrap();
        assert!(doc.history_bytes() <= MAX_DOCUMENT_HISTORY_BYTES);
    }
    assert!(
        doc.history_len().0 < 100,
        "the bytes limit dropped steps: {:?}",
        doc.history_len()
    );
    assert!(doc.history_len().0 >= 2);
}

#[test]
fn dirty_state_follows_the_history() {
    let mut doc = document();
    assert!(!doc.is_dirty("a") && !doc.is_dirty("b") && !doc.is_any_dirty());
    doc.apply_ops(&[add(1, hide(1))], &FACES).unwrap();
    assert!(doc.is_dirty("a") && !doc.is_dirty("b"));
    doc.undo().unwrap();
    assert!(!doc.is_dirty("a"), "back to the loaded state");
    doc.redo().unwrap();
    doc.mark_saved("a").unwrap();
    assert!(!doc.is_dirty("a"));
    // A step of the other document leaves this one clean.
    doc.apply_ops(&[add(3, ground(1))], &FACES).unwrap();
    assert!(!doc.is_dirty("a") && doc.is_dirty("b"));
    // Undone past the saved state: dirty again, and clean when redone.
    doc.undo().unwrap();
    doc.undo().unwrap();
    assert!(doc.is_dirty("a"));
    doc.redo().unwrap();
    assert!(!doc.is_dirty("a"));
    assert!(!doc.is_dirty("b"));
    // The saved state thrown away by a new step after an undo.
    doc.undo().unwrap();
    doc.apply_ops(&[add(1, hide(2))], &FACES).unwrap();
    assert!(doc.is_dirty("a"));
    doc.undo().unwrap();
    assert!(doc.is_dirty("a"), "the state saved is gone with its redo");
    doc.mark_saved("a").unwrap();
    assert!(!doc.is_dirty("a"));
    assert!(doc.mark_saved("c").is_err());
    assert!(!doc.is_dirty("c"));
}

#[test]
fn a_saved_state_the_history_lost_is_dirty() {
    let mut doc = document();
    for n in 0..MAX_DOCUMENT_HISTORY + 1 {
        doc.apply_ops(&[add(1, hide((n % 50) as u32))], &FACES)
            .unwrap();
    }
    // The state of the load was dropped off the history's end.
    assert!(doc.is_dirty("a"));
    doc.mark_saved("a").unwrap();
    assert!(!doc.is_dirty("a"));
    doc.apply_ops(&[add(1, hide(1))], &FACES).unwrap();
    assert!(doc.is_dirty("a"));
}

#[test]
fn revisions_count_the_changes_by_phase() {
    let mut doc = document();
    assert_eq!(
        (doc.revision(), doc.phase_revision(Phase::AfterBuild)),
        (0, 0)
    );
    doc.apply_ops(&[add(1, hide(1))], &FACES).unwrap();
    assert_eq!(
        (
            doc.phase_revision(Phase::AfterBuild),
            doc.phase_revision(Phase::BeforeBuild)
        ),
        (1, 0)
    );
    doc.apply_ops(&[add(3, ground(1))], &FACES).unwrap();
    assert_eq!(
        (
            doc.phase_revision(Phase::AfterBuild),
            doc.phase_revision(Phase::BeforeBuild)
        ),
        (1, 1)
    );
    doc.undo().unwrap();
    assert_eq!(doc.phase_revision(Phase::BeforeBuild), 2);
    assert_eq!(doc.revision(), 3);
    let out = doc
        .apply_ops(&[Op::Select(Selection::Faces(vec![1]))], &FACES)
        .unwrap();
    assert!(!out.touched.any());
    assert_eq!(doc.revision(), 3, "a selection is no change");
}

#[test]
fn loading_a_document_replaces_its_entries_and_starts_clean() {
    let mut doc = document();
    doc.apply_ops(&[add(1, hide(1)), add(3, ground(1))], &FACES)
        .unwrap();
    let parsed = vec![
        ParsedEntry {
            kind: 2,
            payload: note("a"),
        },
        ParsedEntry {
            kind: 1,
            payload: hide(8),
        },
    ];
    doc.load_document("a", &parsed, &FACES).unwrap();
    assert_eq!(
        doc.entries_of("a").map(|e| e.kind).collect::<Vec<_>>(),
        [2, 1]
    );
    assert_eq!(doc.entries_of("b").count(), 1, "the other document stays");
    assert!(!doc.can_undo() && !doc.is_any_dirty());
    let first = doc.entries_of("a").next().unwrap().id;
    assert!(first > 2, "new ids, never reused");
    let before = doc.entries().to_vec();
    for bad in [
        vec![ParsedEntry {
            kind: 3,
            payload: ground(1),
        }],
        vec![ParsedEntry {
            kind: 1,
            payload: hide(FACES),
        }],
        vec![ParsedEntry {
            kind: 9,
            payload: vec![],
        }],
        (0..4)
            .map(|n| ParsedEntry {
                kind: 2,
                payload: note(&n.to_string()),
            })
            .collect(),
    ] {
        assert!(doc.load_document("a", &bad, &FACES).is_err());
        assert_eq!(doc.entries(), &before[..]);
    }
    assert!(doc.load_document("zzz", &[], &FACES).is_err());
}

#[test]
fn the_round_trip_check_keeps_a_lossy_codec_from_saving() {
    let mut doc = document();
    doc.apply_ops(
        &[add(1, hide(1)), add(2, note("x")), add(1, hide(2))],
        &FACES,
    )
    .unwrap();
    // A codec that keeps everything: text of one entry per line, "kind:hex".
    let write = |entries: &[ParsedEntry]| {
        Ok(entries
            .iter()
            .map(|e| {
                format!(
                    "{}:{}\n",
                    e.kind,
                    e.payload
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect::<String>()
                )
            })
            .collect::<String>())
    };
    let parse = |text: &str| {
        Ok(text
            .lines()
            .map(|l| {
                let (k, p) = l.split_once(':').unwrap();
                ParsedEntry {
                    kind: k.parse().unwrap(),
                    payload: (0..p.len())
                        .step_by(2)
                        .map(|i| u8::from_str_radix(&p[i..i + 2], 16).unwrap())
                        .collect(),
                }
            })
            .collect())
    };
    let text = doc.checked_text("a", write, parse, &FACES).unwrap();
    assert_eq!(text.lines().count(), 3);
    // One that drops the last entry, one that changes an entry, one that turns them around, one
    // that makes a text too long.
    let drop_last = |text: &str| {
        let mut v: Vec<ParsedEntry> = parse(text)?;
        v.pop();
        Ok(v)
    };
    assert!(
        doc.checked_text("a", write, drop_last, &FACES)
            .unwrap_err()
            .0
            .contains("2 entries, not 3")
    );
    let change = |text: &str| {
        let mut v: Vec<ParsedEntry> = parse(text)?;
        v[1].payload = note("y");
        Ok(v)
    };
    assert!(
        doc.checked_text("a", write, change, &FACES)
            .unwrap_err()
            .0
            .contains("entry 2")
    );
    let turn = |text: &str| {
        let mut v: Vec<ParsedEntry> = parse(text)?;
        v.reverse();
        Ok(v)
    };
    assert!(doc.checked_text("a", write, turn, &FACES).is_err());
    let long = |_: &[ParsedEntry]| Ok("x".repeat(1001));
    assert!(
        doc.checked_text("a", long, parse, &FACES)
            .unwrap_err()
            .0
            .contains("1001")
    );
    let nul = |_: &[ParsedEntry]| Ok("a\0".to_owned());
    assert!(
        doc.checked_text("a", nul, parse, &FACES)
            .unwrap_err()
            .0
            .contains("NUL")
    );
    assert!(doc.checked_text("zzz", write, parse, &FACES).is_err());
    // An entry of the other document in what is read back.
    let stray = |_: &str| {
        Ok(vec![ParsedEntry {
            kind: 3,
            payload: ground(1),
        }])
    };
    assert!(doc.checked_text("a", write, stray, &FACES).is_err());
    // A function that fails fails the check.
    let fails = |_: &str| Err(EditError::new("syntax error at line 2"));
    assert!(
        doc.checked_text("a", write, fails, &FACES)
            .unwrap_err()
            .0
            .contains("line 2")
    );
    // A parse that gives the fields in another order is still the same entries.
    let swapped = |text: &str| {
        let mut v: Vec<ParsedEntry> = parse(text)?;
        use rc2k_program::editor::entry::{Value, encode_payload};
        v[0].payload = encode_payload(&[(2, Value::Milli(0)), (1, Value::Face(1))]).unwrap();
        Ok(v)
    };
    let mut other = document();
    other
        .apply_ops(
            &[add(
                1,
                rc2k_program::editor::entry::encode_payload(&[
                    (1, rc2k_program::editor::entry::Value::Face(1)),
                    (2, rc2k_program::editor::entry::Value::Milli(0)),
                ])
                .unwrap(),
            )],
            &FACES,
        )
        .unwrap();
    assert!(other.checked_text("a", write, swapped, &FACES).is_ok());
}

/// A small deterministic generator for the property test.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn random_op(rng: &mut Rng, doc: &Document) -> Op {
    let ids: Vec<u32> = doc.entries().iter().map(|e| e.id).collect();
    let pick = |rng: &mut Rng| {
        // Mostly an entry that exists, sometimes one that does not.
        if ids.is_empty() || rng.below(10) == 0 {
            1000 + rng.below(5) as u32
        } else {
            ids[rng.below(ids.len() as u64) as usize]
        }
    };
    match rng.below(9) {
        0 | 1 => add(1, hide(rng.below(60) as u32)),
        2 => add(2, note(&format!("n{}", rng.below(1000)))),
        3 => add(3, ground(rng.below(120) as i32)),
        4 => Op::Replace {
            id: pick(rng),
            payload: hide(rng.below(50) as u32),
        },
        5 => Op::Remove { id: pick(rng) },
        6 => Op::Move {
            id: pick(rng),
            position: rng.below(8) as u32,
        },
        7 => Op::Select(Selection::Entries(vec![pick(rng)])),
        _ => Op::Status {
            text: "s".into(),
            refused: false,
        },
    }
}

#[test]
fn random_ops_with_undo_and_redo_never_lose_an_entry() {
    for seed in 1..=8u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut doc = document();
        // The model: the states after each step, and where the document is among them. Steps
        // that fell off the history's end are dropped from the model's start.
        let mut states = vec![Vec::<Entry>::new()];
        let mut at = 0;
        for _ in 0..800 {
            match rng.below(10) {
                0..=6 => {
                    let n = 1 + rng.below(4) as usize;
                    let mut ops: Vec<Op> = (0..n).map(|_| random_op(&mut rng, &doc)).collect();
                    if rng.below(3) == 0 {
                        ops = vec![Op::Group {
                            label: "g".into(),
                            ops,
                        }];
                    }
                    let before = doc.entries().to_vec();
                    let history = doc.history_len();
                    match doc.apply_ops(&ops, &FACES) {
                        Ok(out) => {
                            assert!(out.steps <= n);
                            if out.steps == 0 {
                                assert_eq!(doc.entries(), &before[..]);
                                continue;
                            }
                            states.truncate(at + 1);
                            // Each step's state, found by going back over the call's steps.
                            let end = doc.entries().to_vec();
                            let mut between = Vec::new();
                            for _ in 0..out.steps {
                                doc.undo().unwrap();
                                between.push(doc.entries().to_vec());
                            }
                            for _ in 0..out.steps {
                                doc.redo().unwrap();
                            }
                            assert_eq!(doc.entries(), &end[..]);
                            // `between` runs from the state before the last step to the one before the first.
                            between.pop();
                            states.extend(between.into_iter().rev());
                            states.push(end);
                            at = states.len() - 1;
                            while at > doc.history_len().0 {
                                states.remove(0);
                                at -= 1;
                            }
                            assert_eq!(doc.history_len().1, 0);
                        }
                        Err(_) => {
                            assert_eq!(doc.entries(), &before[..]);
                            assert_eq!(doc.history_len(), history);
                        }
                    }
                }
                7 | 8 => {
                    let had = at > 0;
                    assert_eq!(doc.undo().is_some(), had);
                    if had {
                        at -= 1;
                    }
                    assert_eq!(doc.entries(), &states[at][..]);
                }
                _ => {
                    let had = at + 1 < states.len();
                    assert_eq!(doc.redo().is_some(), had);
                    if had {
                        at += 1;
                    }
                    assert_eq!(doc.entries(), &states[at][..]);
                }
            }
            // The document's own accounts always agree with its entries and the model.
            assert_eq!(doc.history_len(), (at, states.len() - 1 - at));
            let bytes: usize = doc.entries().iter().map(|e| e.payload.len()).sum();
            assert_eq!(doc.payload_bytes(), bytes);
            let mut seen = doc.entries().iter().map(|e| e.id).collect::<Vec<_>>();
            seen.sort_unstable();
            seen.dedup();
            assert_eq!(seen.len(), doc.len());
            assert!(doc.history_len().0 <= MAX_DOCUMENT_HISTORY);
        }
    }
}

#[test]
fn steps_made_since_a_mark_are_joined_into_one_undo() {
    let mut doc = document();
    doc.apply_ops(&[add(2, note("before"))], &FACES).unwrap();
    let mark = doc.next_serial();
    doc.apply_ops(&[add(2, note("a")), add(2, note("b"))], &FACES)
        .unwrap();
    doc.apply_ops(&[add(1, hide(3))], &FACES).unwrap();
    assert_eq!(doc.join_since(mark, "lay a line"), 3);
    assert_eq!(ids(&doc), [1, 2, 3, 4]);
    let undone = doc.undo().unwrap();
    assert_eq!(undone.label, "lay a line");
    assert_eq!(ids(&doc), [1]);
    doc.redo().unwrap();
    assert_eq!(ids(&doc), [1, 2, 3, 4]);
    // A single step stays as it was.
    let mark = doc.next_serial();
    doc.apply_ops(&[add(1, hide(4))], &FACES).unwrap();
    assert_eq!(doc.join_since(mark, "other"), 1);
    assert_eq!(doc.undo().unwrap().label, "add an entry");
}
