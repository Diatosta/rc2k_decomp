#![no_main]

use rc2k_core::programs::editor::codec::decode_entries;
use rc2k_program::limits::*;

// Any bytes `doc_parse` returns are refused or give entries inside the limits.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    if let Ok(entries) = decode_entries(data) {
        assert!(entries.len() <= MAX_DOCUMENT_ENTRIES);
        assert!(
            entries
                .iter()
                .all(|e| e.payload.len() <= MAX_ENTRY_PAYLOAD_BYTES)
        );
    }
});
