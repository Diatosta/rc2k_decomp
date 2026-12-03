#![no_main]

use rc2k_core::programs::interface::entries::decode_entries;
use rc2k_program::limits::MAX_ENTRIES_PER_CALL;
use rc2k_program::menu::{Place, is_protected};

// Any bytes a program returns for a menu are refused or give entries inside the limits that never
// touch what the game keeps.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let Some((&which, rest)) = data.split_first() else {
        return;
    };
    let place = Place::ALL[usize::from(which) % Place::ALL.len()];
    if let Ok(out) = decode_entries(rest, place) {
        assert!(out.add.len() <= MAX_ENTRIES_PER_CALL);
        assert!(out.hide.len() <= MAX_ENTRIES_PER_CALL);
        assert!(out.replace.len() <= MAX_ENTRIES_PER_CALL);
        assert!(out.hide.iter().all(|k| !is_protected(place, k)));
        assert!(out.replace.iter().all(|r| !is_protected(place, &r.target)));
    }
});
