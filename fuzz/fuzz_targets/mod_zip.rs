#![no_main]

// A mod's `.zip` as a player may be handed one: whatever the bytes, reading the end record, the
// directory and a file's head gives a value or a reason, and an entry the directory accepts keeps
// its data inside the archive (so no allocation follows a length the archive cannot hold).
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    use rc2k_core::mods::zip;
    let tail = &data[data.len().saturating_sub(zip::MOST_END_SEARCH)..];
    let Ok(end) = zip::find_end(tail, data.len() as u64) else {
        return;
    };
    let Some(directory) = data.get(end.directory_at as usize..(end.directory_at + end.directory_len) as usize)
    else {
        return;
    };
    let Ok(entries) = zip::directory(directory, &end) else {
        return;
    };
    for entry in entries {
        assert!(entry.header_at + zip::LOCAL_LEN as u64 + entry.packed_len <= end.directory_at);
        let Some(header) = data.get(entry.header_at as usize..) else {
            continue;
        };
        let Ok(skip) = zip::data_offset(header) else {
            continue;
        };
        let start = entry.header_at.saturating_add(skip) as usize;
        let Some(packed) = data.get(start..start.saturating_add(entry.packed_len as usize)) else {
            continue;
        };
        let _ = zip::unpack_head(&entry, packed, 4096);
        let _ = zip::unpack(&entry, packed);
    }
});
