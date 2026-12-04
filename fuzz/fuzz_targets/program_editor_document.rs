#![no_main]

use rc2k_core::stage_edit::document::{Document, Home, Schema};
use rc2k_program::block::Fields;
use rc2k_program::editor::entry::{EntryKind, Field, FieldType, Phase, Value, encode_payload};
use rc2k_program::editor::mode::{DocumentFormat, DocumentSpec, HostEdits, ModeSpec};
use rc2k_program::editor::ops::Op;
use rc2k_program::limits::*;

fn mode() -> ModeSpec {
    let field = |tag, key: &str, ty| Field {
        tag,
        key: key.into(),
        label: key.into(),
        ty,
        required: true,
    };
    let kind = |id, phase, document: &str, fields| EntryKind {
        id,
        name: format!("k{id}"),
        phase,
        document: document.into(),
        fields,
        face_refs: 0,
        max_entries: 40,
    };
    let doc = |name: &str| DocumentSpec {
        name: name.into(),
        template: format!("{name}/{{target}}.toml"),
        format: DocumentFormat::Text,
        max_bytes: 1000,
    };
    ModeSpec {
        id: "m:x".into(),
        label: "m".into(),
        help: String::new(),
        course_handler: 1,
        edit_handler: None,
        handler: 2,
        documents: vec![doc("a"), doc("b")],
        kinds: vec![
            kind(
                1,
                Phase::AfterBuild,
                "a",
                vec![field(1, "face", FieldType::FaceRef)],
            ),
            kind(
                2,
                Phase::BeforeBuild,
                "b",
                vec![field(1, "n", FieldType::Int { min: 0, max: 9 })],
            ),
        ],
        tools: vec![],
        commands: vec![],
        panels: vec![],
        overlays: vec![],
        host_edits: HostEdits(0),
    }
}

// Random ops, undo and redo on a document: the accounts always agree with the entries, a refused call
// changes nothing, and undoing everything and redoing it all gives the same entries.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let mut doc = Document::new(Schema::from_mode(&mode()).unwrap(), Home::Store);
    let mut f = Fields::new(data);
    while let Some(action) = f.u8() {
        match action % 4 {
            0 | 1 => {
                // Ops the wire could carry, as they come; the payloads of two kinds are made
                // valid half the time so that something is accepted.
                let mut ops = Vec::new();
                while ops.len() < 6 && f.u8().is_some_and(|more| more % 3 != 0) {
                    let Some(mut op) = Op::read(&mut f) else {
                        break;
                    };
                    if let Op::Add { kind, payload } = &mut op {
                        if f.u8().is_some_and(|b| b % 2 == 0) {
                            *kind = 1 + *kind % 2;
                            *payload = encode_payload(&[(
                                1,
                                if *kind == 1 {
                                    Value::Face(7)
                                } else {
                                    Value::Int(3)
                                },
                            )])
                            .unwrap();
                        }
                    }
                    ops.push(op);
                }
                let before = doc.entries().to_vec();
                let history = doc.history_len();
                if doc.apply_ops(&ops, &20u32).is_err() {
                    assert_eq!(doc.entries(), &before[..]);
                    assert_eq!(doc.history_len(), history);
                }
            }
            2 => {
                doc.undo();
            }
            _ => {
                doc.redo();
            }
        }
        let bytes: usize = doc.entries().iter().map(|e| e.payload.len()).sum();
        assert_eq!(doc.payload_bytes(), bytes);
        assert!(doc.len() <= MAX_DOCUMENT_ENTRIES);
        assert!(doc.history_len().0 <= MAX_DOCUMENT_HISTORY);
        assert!(doc.history_bytes() <= MAX_DOCUMENT_HISTORY_BYTES);
    }
    // The newest state, whatever was undone before: undoing back to the oldest and redoing
    // forward must meet it again.
    while doc.redo().is_some() {}
    let end = doc.entries().to_vec();
    while doc.undo().is_some() {}
    assert!(doc.history_len().0 == 0);
    while doc.redo().is_some() {}
    assert_eq!(doc.entries(), &end[..]);
});
