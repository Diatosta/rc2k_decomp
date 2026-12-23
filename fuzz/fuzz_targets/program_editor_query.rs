#![no_main]

use rc2k_core::programs::editor::queries::{Budget, DocumentEntries, EditorSnapshot, Revisions, answer};
use rc2k_core::stage_edit::image::{CourseImage, HEADER};
use rc2k_program::editor::query::{EditorQuery, EditorTopic, SelectionRecord};
use rc2k_program::limits::MAX_EDITOR_QUERY_BYTES_PER_CALL;
use rc2k_program::query::QueryArgs;
use std::sync::Arc;

// Whatever numbers and names a program asks an editor topic with, the arguments are refused or the
// answer is a block within the call's byte cap, and nothing panics.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let Some((&which, rest)) = data.split_first() else {
        return;
    };
    let topic = EditorTopic::ALL[usize::from(which) % EditorTopic::ALL.len()];
    let ints = rest
        .chunks_exact(4)
        .map(|c| i64::from(i32::from_le_bytes([c[0], c[1], c[2], c[3]])))
        .collect();
    let args = QueryArgs {
        ids: vec!["joins".to_owned()],
        ints,
    };
    let Ok(query) = EditorQuery::from_args(topic, &args) else {
        return;
    };
    let image = CourseImage {
        header: [0; HEADER],
        points: vec![[0, 0, 0], [65536, 0, 0], [0, 0, 65536], [65536, 0, 65536]],
        faces: Vec::new(),
    };
    let snapshot = EditorSnapshot {
        image: Arc::new(image),
        sources: vec!["fuzz".to_owned()],
        origins: Vec::new(),
        hidden: Default::default(),
        revisions: Revisions::default(),
        selection: SelectionRecord {
            faces: Vec::new(),
            places: Vec::new(),
            hover: None,
            tool: String::new(),
        },
        frame: None,
        documents: vec![DocumentEntries {
            name: "joins".to_owned(),
            entries: Vec::new(),
        }],
    };
    if let Ok(bytes) = answer(&query, &snapshot, &mut Budget::default()) {
        assert!(bytes.len() <= MAX_EDITOR_QUERY_BYTES_PER_CALL);
    }
});
