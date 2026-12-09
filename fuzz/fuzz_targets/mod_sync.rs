#![no_main]

// What a host sends a machine that lacks its mods: the offer, a mod's bundle, and the pieces a
// machine puts together. Whatever the bytes, each gives a value or a reason and the machine
// keeps within its limits.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    use rc2k_core::net::mod_sync::{Offer, Receiving, decode_bundle};
    let _ = Offer::decode(data);
    let _ = decode_bundle(data);
    let mut receiving = Receiving::default();
    receiving.ask(&["a".to_owned(), "b".to_owned()]);
    for chunk in data.chunks(9) {
        if chunk.len() < 9 {
            break;
        }
        let total = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], 0]);
        let offset = u32::from_le_bytes([chunk[3], chunk[4], chunk[5], 0]);
        let id = if chunk[6] & 1 == 0 { "a" } else { "b" };
        let _ = receiving.piece(id, total, offset, &chunk[7..]);
        let _ = receiving.take(id);
    }
});
