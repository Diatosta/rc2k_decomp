#![no_main]

use rc2k_program::block::{Block, Fields};

// Any bytes are a block or are refused; reading the records and their fields never panics.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let Ok(block) = Block::parse(data) else {
        return;
    };
    let mut seen = 0usize;
    for record in block.records() {
        seen += 1;
        let mut fields = Fields::new(record.data);
        while fields.u8().is_some() || fields.u16().is_some() || fields.u64().is_some() {}
        let _ = block.optional(record.tag);
        let _ = block.required(record.tag);
    }
    assert_eq!(seen, block.len());
});
