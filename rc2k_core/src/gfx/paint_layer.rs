//! What the game paints into a texture that has a big picture, as a layer over it: which texels the
//! game's copy has changed from its clean picture, and how they are drawn over the big picture.
//!
//! The game keeps writing into its own copy at the texture's size (mud on a car body, the
//! windscreen's drops, a page of the map): the copy is compared with the picture it was loaded as
//! (`baseline`) and the texels that differ become the layer. An `Exact` layer shows them as the game
//! painted them. A `Speckled` layer is for tints (mud): the game's texel is a tint of the clean one,
//! and the big picture, which has finer texels, shows it as specks of the tint's full colour over
//! only part of the texel's area, `cover` of it, so that the texel's mean is what the game painted.
//!
//! Pixels are bytes of 0xAARRGGBB (blue first), as the renderer holds them.

/// How a texture's painted texels are drawn over its big picture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PaintKind {
    /// As the game painted them.
    Exact,
    /// A tint spread over part of each texel's area as specks.
    Speckled,
}

/// A change of this much in one colour channel is a tint at full strength: the specks of a
/// texel changed by more cover all of it.
const FULL_TINT: i32 = 96;

/// The layer of a texture: for each texel its colour and how much of it the layer covers.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct PaintLayer {
    /// The texel's colour: the game's own where it painted (a speck's colour for `Speckled`), the
    /// clean picture's elsewhere.
    pub colour: Vec<u8>,
    /// How much of the texel is painted over, 0 ..= 255: one byte a texel.
    pub cover: Vec<u8>,
}

impl PaintLayer {
    /// Whether any texel is painted over.
    pub fn is_empty(&self) -> bool {
        self.cover.iter().all(|&c| c == 0)
    }
}

/// The layer of `copy` (the game's texture now) against `baseline` (the clean one), both bytes of
/// 0xAARRGGBB of the same size.
pub fn layer(copy: &[u8], baseline: &[u8], kind: PaintKind) -> PaintLayer {
    let texels = copy.len().min(baseline.len()) / 4;
    let mut layer = PaintLayer {
        colour: Vec::with_capacity(texels * 4),
        cover: Vec::with_capacity(texels),
    };
    for (now, was) in copy
        .as_chunks::<4>()
        .0
        .iter()
        .zip(baseline.as_chunks::<4>().0)
    {
        let (colour, cover) = match kind {
            PaintKind::Exact => (*now, if now != was { 255 } else { 0 }),
            PaintKind::Speckled => speck(now, was),
        };
        layer.colour.extend_from_slice(&colour);
        layer.cover.push(cover);
    }
    layer
}

/// A tinted texel as a speck colour and the share of the texel the specks cover: the tint's
/// change from the clean texel stretched out to as far as the tint goes at full cover, then the
/// cover that gives the texel's own mean back (as far as the colours allow).
fn speck(now: &[u8; 4], was: &[u8; 4]) -> ([u8; 4], u8) {
    let change = |channel: usize| i32::from(now[channel]) - i32::from(was[channel]);
    let changes = [change(0), change(1), change(2)];
    let largest = changes.iter().map(|c| c.abs()).max().unwrap_or(0);
    if largest == 0 {
        return (*was, 0);
    }
    // The cover the change asks for (a tenth of the tint's full strength, at least).
    let wanted = (largest as f32 / FULL_TINT as f32).clamp(0.02, 1.0);
    let mut colour = [0u8; 4];
    let mut along = 0.0f32;
    let mut length = 0.0f32;
    for channel in 0..3 {
        let reach = (changes[channel] as f32 / wanted).round() as i32;
        let speck = (i32::from(was[channel]) + reach).clamp(0, 255);
        colour[channel] = speck as u8;
        let out = (speck - i32::from(was[channel])) as f32;
        along += changes[channel] as f32 * out;
        length += out * out;
    }
    colour[3] = was[3];
    // The cover after the colours were held to the range.
    let cover = if length > 0.0 {
        (along / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (colour, (cover * 255.0).round() as u8)
}

/// The first and last rows (of `row_bytes` bytes each) where `now` differs from `before`; `None`
/// when they are the same. A `now` longer than `before` differs where it has more.
pub fn changed_rows(before: &[u8], now: &[u8], row_bytes: usize) -> Option<(usize, usize)> {
    if row_bytes == 0 {
        return None;
    }
    let rows = now.len().div_ceil(row_bytes);
    fn row(bytes: &[u8], y: usize, row_bytes: usize) -> &[u8] {
        let from = (y * row_bytes).min(bytes.len());
        &bytes[from..((y + 1) * row_bytes).min(bytes.len())]
    }
    let differs = |y: usize| row(before, y, row_bytes) != row(now, y, row_bytes);
    let first = (0..rows).find(|&y| differs(y))?;
    let last = (first..rows).rev().find(|&y| differs(y))?;
    Some((first, last))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GREEN: [u8; 4] = [0x20, 0x90, 0x30, 0xFF];

    #[test]
    fn a_texel_the_game_left_alone_is_not_covered() {
        let l = layer(&GREEN, &GREEN, PaintKind::Exact);
        assert!(l.is_empty());
        assert_eq!(l.colour, GREEN);
        let l = layer(&GREEN, &GREEN, PaintKind::Speckled);
        assert!(l.is_empty());
    }

    #[test]
    fn an_exact_layer_shows_a_painted_texel_whole() {
        let painted = [0x10, 0x20, 0x30, 0x40];
        let copy = [GREEN, painted].concat();
        let base = [GREEN, GREEN].concat();
        let l = layer(&copy, &base, PaintKind::Exact);
        assert_eq!(l.cover, [0, 255]);
        assert_eq!(&l.colour[4..], &painted);
    }

    #[test]
    fn a_tint_becomes_specks_that_give_its_mean_back() {
        // Mud brown pulled the green a third of the way.
        let mud = [0x20i32, 0x40, 0x60];
        let tinted: Vec<u8> = (0..3)
            .map(|c| (i32::from(GREEN[c]) + (mud[c] - i32::from(GREEN[c])) / 3) as u8)
            .chain([0xFF])
            .collect();
        let l = layer(&tinted, &GREEN, PaintKind::Speckled);
        let cover = f32::from(l.cover[0]) / 255.0;
        assert!(cover > 0.2 && cover < 1.0, "{cover}");
        for c in 0..3 {
            let mean = f32::from(GREEN[c]) * (1.0 - cover) + f32::from(l.colour[c]) * cover;
            assert!((mean - f32::from(tinted[c])).abs() < 2.0, "{c}: {mean}");
        }
        assert_eq!(l.colour[3], 0xFF);
    }

    #[test]
    fn a_full_tint_covers_the_texel_and_a_tiny_one_a_little() {
        let dark = [0x00, 0x00, 0x00, 0xFF];
        let full = [0xC0, 0xC0, 0xC0, 0xFF];
        let l = layer(&full, &dark, PaintKind::Speckled);
        assert_eq!((l.cover[0], &l.colour[..3]), (255, &full[..3]));
        let faint = [0x01, 0x01, 0x01, 0xFF];
        let l = layer(&faint, &dark, PaintKind::Speckled);
        assert!(l.cover[0] > 0 && l.cover[0] < 40, "{}", l.cover[0]);
    }

    #[test]
    fn specks_held_to_the_colour_range_keep_the_mean_by_covering_more() {
        let bright = [0xF0, 0xF0, 0xF0, 0xFF];
        let tinted = [0xF8, 0xF8, 0xF8, 0xFF];
        let l = layer(&tinted, &bright, PaintKind::Speckled);
        let cover = f32::from(l.cover[0]) / 255.0;
        let mean = 240.0 * (1.0 - cover) + f32::from(l.colour[0]) * cover;
        assert!((mean - 248.0).abs() < 2.0, "{mean}");
    }

    #[test]
    fn the_rows_that_changed() {
        let a = vec![0u8; 16];
        let mut b = a.clone();
        assert_eq!(changed_rows(&a, &b, 4), None);
        b[5] = 1;
        b[13] = 1;
        assert_eq!(changed_rows(&a, &b, 4), Some((1, 3)));
        b[5] = 0;
        assert_eq!(changed_rows(&a, &b, 4), Some((3, 3)));
        assert_eq!(changed_rows(&[], &b, 4), Some((0, 3)));
    }
}
