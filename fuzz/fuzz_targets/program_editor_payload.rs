#![no_main]

use rc2k_core::stage_edit::document::Schema;
use rc2k_program::editor::entry::{
    EntryKind, Field, FieldType, Phase, decode_payload, encode_payload,
};
use rc2k_program::editor::mode::{DocumentFormat, DocumentSpec, HostEdits, ModeSpec};

fn schema() -> Schema {
    let types = [
        FieldType::Metres {
            min: -5000,
            max: 5000,
            decimals: 2,
        },
        FieldType::Int { min: 0, max: 9 },
        FieldType::Bool,
        FieldType::Text { max_chars: 8 },
        FieldType::Enum {
            options: vec!["a".into(), "b".into()],
        },
        FieldType::FaceRef,
        FieldType::CornerRef,
        FieldType::Place,
    ];
    let fields = types
        .into_iter()
        .enumerate()
        .map(|(n, ty)| Field {
            tag: n as u16 + 1,
            key: format!("f{n}"),
            label: "f".into(),
            ty,
            required: n == 0,
        })
        .collect();
    let mode = ModeSpec {
        id: "m:x".into(),
        label: "m".into(),
        help: String::new(),
        course_handler: 1,
        edit_handler: None,
        handler: 2,
        documents: vec![DocumentSpec {
            name: "d".into(),
            template: "d/{target}.toml".into(),
            format: DocumentFormat::Text,
            max_bytes: 1000,
        }],
        kinds: vec![EntryKind {
            id: 1,
            name: "k".into(),
            phase: Phase::AfterBuild,
            document: "d".into(),
            fields,
            face_refs: 0,
            max_entries: 10,
        }],
        tools: vec![],
        commands: vec![],
        panels: vec![],
        overlays: vec![],
        host_edits: HostEdits(0),
    };
    Schema::from_mode(&mode).unwrap()
}

// Any payload is refused or becomes the canonical one, which is its own canonical form and holds
// the same values.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let schema = schema();
    let Ok(canonical) = schema.validate(1, data, &1000u32) else {
        return;
    };
    assert_eq!(schema.validate(1, &canonical, &1000u32).unwrap(), canonical);
    let kind = schema.kind(1).unwrap();
    let values = decode_payload(kind, data).unwrap();
    assert_eq!(encode_payload(&values).unwrap(), canonical);
});
