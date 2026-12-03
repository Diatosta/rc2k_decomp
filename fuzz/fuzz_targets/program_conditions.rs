#![no_main]

use rc2k_core::content::conditions::{Condition, MAX_NODES};

fn count(c: &Condition) -> usize {
    1 + match c {
        Condition::All(list) | Condition::Any(list) => list.iter().map(count).sum(),
        Condition::Not(c) => count(c),
        _ => 0,
    }
}

// Any text a mod's manifest holds as an unlock condition is refused or gives a tree inside the
// size limit.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        if let Ok(condition) = Condition::from_text(text) {
            assert!(count(&condition) <= MAX_NODES);
        }
    }
});
