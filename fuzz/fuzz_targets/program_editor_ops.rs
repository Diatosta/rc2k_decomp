#![no_main]

use rc2k_core::programs::editor::ops::{check_op, decode_ops};
use rc2k_program::editor::event::EditorEvent;
use rc2k_program::limits::MAX_EDITOR_OPS;

// Any bytes an editor handler returns are refused or give ops inside the limits, and none from an
// event that may not return ops.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let Some((&which, rest)) = data.split_first() else {
        return;
    };
    let event = EditorEvent::ALL[usize::from(which) % EditorEvent::ALL.len()];
    if let Ok(ops) = decode_ops(event, rest) {
        assert!(event.may_return_ops() || ops.is_empty());
        assert!(ops.iter().map(|o| o.weight()).sum::<usize>() <= MAX_EDITOR_OPS);
        assert!(ops.iter().all(|o| check_op(o).is_ok()));
    }
});
