#![no_main]

use rc2k_core::programs::interface::registration::decode_registrations;
use rc2k_program::kind::Kind;
use rc2k_program::limits::{MAX_REGISTRATIONS, MAX_RESOURCES};
use std::collections::HashSet;

// Any bytes a program returns from its start-up are refused or give registrations inside the limits,
// of the kind's own events, with no handler number twice.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    if let Ok(got) = decode_registrations(data, Kind::Interface) {
        assert!(got.registrations.len() <= MAX_REGISTRATIONS);
        assert!(got.resources.len() <= MAX_RESOURCES);
        assert!(got.registrations.iter().all(|r| r.event.belongs_to(Kind::Interface)));
        let handlers: HashSet<u32> = got.registrations.iter().map(|r| r.handler).collect();
        assert_eq!(handlers.len(), got.registrations.len());
    }
});
