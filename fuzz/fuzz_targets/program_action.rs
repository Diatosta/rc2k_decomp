#![no_main]

use rc2k_core::programs::interface::action::decode_action;
use rc2k_program::event::Event;

// Any bytes a program returns for an event that takes a verb are refused or give a verb the event
// allows.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let Some((&which, rest)) = data.split_first() else {
        return;
    };
    let event = Event::ALL[usize::from(which) % Event::ALL.len()];
    if let Ok(action) = decode_action(rest, event) {
        assert!(action.verb().allowed(event.rights()));
    }
});
