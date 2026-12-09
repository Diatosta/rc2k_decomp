#![no_main]

// A file's name inside a mod, a replay's or saved game's list of mods, and the head of a mod's
// picture, sound or model: whatever the bytes, each check gives a value or a reason. A name
// that is a key is the same key again.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    use rc2k_core::mods::{looks, overlay, record};
    if let Some(key) = overlay::key(data) {
        assert_eq!(overlay::key(key.as_bytes()), Some(key));
    }
    if let Ok(name) = std::str::from_utf8(data) {
        let _ = overlay::checked_key(name);
    }
    let _ = record::from_bytes(data);
    let Some((&kind, rest)) = data.split_first() else {
        return;
    };
    let key = ["files/a/tx.pcx", "files/a/tx.png", "files/s.wav", "files/m.ro3"][usize::from(kind) % 4];
    let _ = looks::check(key, rest);
});
