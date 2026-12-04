#![no_main]

use rc2k_core::programs::editor::codec::{decode_entries, decode_text};
use rc2k_program::limits::*;

// Any bytes `doc_parse` or `doc_write` returns are refused or give entries and a text inside the limits.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let Some((&which, rest)) = data.split_first() else {
        return;
    };
    if which % 2 == 0 {
        if let Ok(entries) = decode_entries(rest) {
            assert!(entries.len() <= MAX_DOCUMENT_ENTRIES);
            assert!(
                entries
                    .iter()
                    .all(|e| e.payload.len() <= MAX_ENTRY_PAYLOAD_BYTES)
            );
        }
    } else if let Ok(text) = decode_text(rest, 4096) {
        assert!(text.len() <= 4096);
        assert!(!text.contains('\0'));
    }
});
