#![no_main]

// A mod's picture (a PNG or a PCX that stands for one of the game's) as an author may make it:
// whatever the bytes, the head's checks and the decoding give a picture or a reason, and a
// picture decoded is the size its head says. The size is held small here so a run stays quick;
// the limits themselves are the tests'.
libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    use rc2k_core::gfx::big_picture::{
        PNG_HEADER_BYTES, check_png_header, decode, has_alpha, size_of,
    };
    let _ = has_alpha(data);
    if let Some(head) = data.get(..PNG_HEADER_BYTES) {
        let _ = check_png_header(head);
    }
    let Ok((width, height)) = size_of(data) else {
        let _ = decode(data);
        return;
    };
    if u64::from(width) * u64::from(height) > 1 << 20 {
        return;
    }
    if let Ok(picture) = decode(data) {
        assert_eq!((picture.width, picture.height), (width, height));
        assert_eq!(picture.pixels.len() as u64, u64::from(width) * u64::from(height));
    }
});
