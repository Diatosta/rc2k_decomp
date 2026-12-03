#![no_main]

use rc2k_core::programs::interface::query::{check_query, decode_query_args};
use rc2k_program::event::Class;
use rc2k_program::limits::MAX_QUERY_ARGS;

// Any bytes a program passes as a query's arguments are refused or give a few plain ids and
// numbers; a query for a presentation-only topic is never answered to a play handler.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    if let Ok(args) = decode_query_args(data) {
        assert!(args.ids.len() <= MAX_QUERY_ARGS && args.ints.len() <= MAX_QUERY_ARGS);
    }
    if data.len() >= 9 {
        let topic = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
        let version = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
        let class = if data[8] & 1 == 0 {
            Class::Play
        } else {
            Class::Presentation
        };
        if let Ok(query) = check_query(topic, version, &data[9..], class) {
            assert!(query.topic.allowed_in(class));
            assert!(query.version >= 1 && query.version <= query.topic.latest_version());
        }
    }
});
