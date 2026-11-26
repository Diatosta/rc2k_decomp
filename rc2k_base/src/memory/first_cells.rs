//! Builders for the first values of the race block's stores: arrays of dwords from a text, as
//! constants.

/// The dwords of a text, zero-padded to `N` dwords: the bytes in the game's order.
pub const fn words_of_text<const N: usize>(text: &[u8]) -> [u32; N] {
    assert!(text.len() <= 4 * N);
    let mut out = [0u32; N];
    let mut k = 0;
    while k < N {
        let mut word = [0u8; 4];
        let mut b = 0;
        while b < 4 && 4 * k + b < text.len() {
            word[b] = text[4 * k + b];
            b += 1;
        }
        out[k] = u32::from_le_bytes(word);
        k += 1;
    }
    out
}
