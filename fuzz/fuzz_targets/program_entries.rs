#![no_main]

use rc2k_core::programs::interface::entries::decode_entries;
use rc2k_program::limits::MAX_ENTRIES_PER_CALL;

// Any bytes a program returns for a menu are refused or give entries inside the limits.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    if let Ok(out) = decode_entries(data) {
        assert!(out.add.len() <= MAX_ENTRIES_PER_CALL);
    }
});
