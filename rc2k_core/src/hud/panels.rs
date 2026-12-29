//! The HUD's time panels: a time in hundredths made six digits, each a rectangle of the HUD's
//! sprite sheet (`HudBlock.rects[0].left`, 0x10 bytes a rectangle), and the rules the three layouts
//! share: the clock and lap panels' rectangles, the times with their leading digits left out, the
//! stage panel's number and the needle's sign.

/// The six digits are the time's remainder by this (an hour in hundredths: minutes go up to 59).
pub(crate) const WRAP: u32 = 0x57E40;
/// The longest time the lap panel shows, 9:59:59 in hundredths; a longer one shows as this.
pub const LONG_CAP: u32 = 10 * WRAP - 100;
/// The divisions after it: tens of minutes, minutes, tens of seconds, seconds, tenths;
/// what is left is the hundredths.
pub(crate) const DIVISORS: [u32; 5] = [60000, 6000, 1000, 100, 10];

/// A time's digits (`HudBlock.digits[0]` ..): its size (negatives wrap) by `WRAP`, then by
/// `DIVISORS`; each plus `base` (the first digit's rectangle).
pub fn time_digits(value: u32, base: u32) -> [u32; 6] {
    let mut r = if (value as i32) < 0 {
        value.wrapping_neg()
    } else {
        value
    };
    r %= WRAP;
    let mut d = [0u32; 6];
    for (n, k) in DIVISORS.into_iter().enumerate() {
        d[n] = r / k + base;
        r %= k;
    }
    d[5] = r + base;
    d
}

#[cfg(test)]
/// The tenths' digit, 10 and the hundredths' digit the divisions leave.
pub(crate) fn division_leftovers(d: &[u32; 6]) -> [u32; 3] {
    [d[4], 10, d[5]]
}

/// The sign of a time: `minus` for a negative one (signed), else `plus`.
pub fn sign(value: u32, plus: u32, minus: u32) -> u32 {
    if (value as i32) < 0 { minus } else { plus }
}

/// The rectangles of the clock panel: the sign (0x22 plus, 0x23 minus), the digits 1 .. 5
/// (from 0x18) with the colons 0x24 and 0x25 between.
pub const CLOCK_BASE: u32 = 0x18;
pub fn clock_rects(value: u32) -> [u32; 8] {
    let d = time_digits(value, CLOCK_BASE);
    let s = sign(value, 0x22, 0x23);
    [s, d[1], 0x24, d[2], d[3], 0x25, d[4], d[5]]
}

/// The clock panel's sprites as (rectangle, x) pairs, the first `count` of the eight, for the
/// eight slots `xs` of its M:SS.hh form. From ten minutes on the tens of minutes need a place
/// the form has none for, so the time shows as MM:SS, hundredths dropped, the six sprites
/// centred on the span of the eight. The digits' width is the first slot's step, the colon's the
/// third's.
pub fn clock_sprites(value: u32, xs: [u32; 8]) -> ([(u32, u32); 8], usize) {
    let d = time_digits(value, CLOCK_BASE);
    let mut out = [(0, 0); 8];
    if d[0] == CLOCK_BASE {
        for (slot, rect) in clock_rects(value).into_iter().enumerate() {
            out[slot] = (rect, xs[slot]);
        }
        return (out, 8);
    }
    let rects = [sign(value, 0x22, 0x23), d[0], d[1], 0x24, d[2], d[3]];
    let (digit, colon) = (xs[1] - xs[0], xs[3] - xs[2]);
    let widths = [digit, digit, digit, colon, digit, digit];
    let span = xs[7] + digit - xs[0];
    let mut x = xs[0] + (span - widths.iter().sum::<u32>()) / 2;
    for slot in 0..6 {
        out[slot] = (rects[slot], x);
        x += widths[slot];
    }
    (out, 6)
}

/// The rectangles of the lap panel: the six digits (from 0xC) with 0x16 and 0x17 between;
/// its sign is 0 or 1 (kept, not drawn).
pub const LAP_BASE: u32 = 0xC;
pub fn lap_rects(value: u32) -> [u32; 8] {
    let d = time_digits(value, LAP_BASE);
    [d[0], d[1], 0x16, d[2], d[3], 0x17, d[4], d[5]]
}

/// The lap panel's sprites as (rectangle, x) pairs, the first `count` of the eight, for the
/// eight slots `xs` of its MM:SS.hh form. A time of an hour or more (by its size, a negative one
/// as its opposite) shows as H:MM:SS, hundredths dropped, the seven sprites centred on the span
/// of the eight (`LONG_CAP` is the longest). The digits' width is the first slot's step, the
/// colons' the third's.
pub fn lap_sprites(value: u32, xs: [u32; 8]) -> ([(u32, u32); 8], usize) {
    let size = if (value as i32) < 0 {
        value.wrapping_neg()
    } else {
        value
    };
    let mut out = [(0, 0); 8];
    if size < WRAP {
        for (slot, rect) in lap_rects(value).into_iter().enumerate() {
            out[slot] = (rect, xs[slot]);
        }
        return (out, 8);
    }
    let size = size.min(LONG_CAP);
    let d = time_digits(size % WRAP, LAP_BASE);
    let hours = LAP_BASE + size / WRAP;
    let rects = [hours, 0x16, d[0], d[1], 0x16, d[2], d[3]];
    let (digit, colon) = (xs[1] - xs[0], xs[3] - xs[2]);
    let widths = [digit, colon, digit, digit, colon, digit, digit];
    let span = xs[7] + digit - xs[0];
    let mut x = xs[0] + (span - widths.iter().sum::<u32>()) / 2;
    for slot in 0..7 {
        out[slot] = (rects[slot], x);
        x += widths[slot];
    }
    (out, 7)
}

/// A time's last three digits (from 0xC) with its leading ones left out while they are 0
/// (`HudBlock.leading` set first, cleared at the first digit drawn): (the digit, its slot 0 ..
/// 2, whether it is drawn) in order. The last is always drawn.
pub fn leading_digits(value: u32) -> [(u32, usize, bool); 3] {
    let d = time_digits(value, LAP_BASE);
    let mut leading = true;
    let mut out = [(0, 0, true); 3];
    for (slot, digit) in [d[3], d[4]].into_iter().enumerate() {
        let drawn = !(leading && digit == LAP_BASE);
        if drawn {
            leading = false;
        }
        out[slot] = (digit, slot, drawn);
    }
    out[2] = (d[5], 2, true);
    out
}

#[cfg(test)]
/// Whether `HudBlock.leading` is left set after `leading_digits`: no digit but the last drawn.
pub(crate) fn leading_left(value: u32) -> bool {
    !leading_digits(value)[..2]
        .iter()
        .any(|&(_, _, drawn)| drawn)
}

/// How many of the game's cars have a small picture on its own sheet, the first ones.
pub const OF_GAME: u32 = 0x17;
/// The first car's rectangle; the others' follow it.
const FIRST_CAR_RECT: u32 = 0x29;

/// The rectangle of the game's small picture for car `number`, held (as a signed number) to the
/// cars that have one.
pub fn stage_rect(number: u32) -> u32 {
    (number as i32).clamp(0, OF_GAME as i32 - 1) as u32 + FIRST_CAR_RECT
}

/// The needle's sign by the record's needle field: its rectangle and
/// texture: 0x5E on 0xC0, or with the field set 0x60 on 0xC2.
pub fn needle_sign(field: u32) -> (u32, u32) {
    if field != 0 {
        (0x60, 0xC2)
    } else {
        (0x5E, 0xC0)
    }
}

#[cfg(test)]
/// A sprite's rectangle's offset in the sheet.
pub(crate) fn rect_offset(rect: u32) -> u32 {
    rect.wrapping_mul(0x10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panels() {
        // 1:23.45 (8345 hundredths).
        assert_eq!(time_digits(8345, 0), [0, 1, 2, 3, 4, 5]);
        assert_eq!(time_digits(8345u32.wrapping_neg(), 2), [2, 3, 4, 5, 6, 7]);
        assert_eq!(time_digits(WRAP + 7, 0), [0, 0, 0, 0, 0, 7]);
        assert_eq!(
            time_digits(0x8000_0000, 0),
            time_digits(0x8000_0000 % WRAP, 0)
        );
        assert_eq!(division_leftovers(&[0, 1, 2, 3, 4, 5]), [4, 10, 5]);
        let xs = [0x2E, 0x42, 0x56, 0x5E, 0x72, 0x86, 0x8E, 0xA2];
        // Under an hour: the eight sprites at their slots.
        let (s, n) = lap_sprites(WRAP - 1, xs);
        assert_eq!(n, 8);
        assert_eq!(s[0], (0xC + 5, 0x2E));
        assert_eq!(s[7], (0xC + 9, 0xA2));
        // 1:02:03.45 shows 1:02:03, centred (116 wide in the 136 of the span).
        let (s, n) = lap_sprites(WRAP + 2 * 6000 + 3 * 100 + 45, xs);
        assert_eq!(n, 7);
        let rects: Vec<u32> = s[..7].iter().map(|p| p.0).collect();
        assert_eq!(rects, [0xD, 0x16, 0xC, 0xE, 0x16, 0xC, 0xF]);
        assert_eq!(s[0].1, 0x2E + 10);
        assert_eq!(s[6].1 + 20, 0xA2 + 20 - 10);
        // The longest, and a negative one by its size.
        let (s, _) = lap_sprites(u32::MAX / 2, xs);
        let rects: Vec<u32> = s[..7].iter().map(|p| p.0).collect();
        assert_eq!(
            rects,
            [0xC + 9, 0x16, 0xC + 5, 0xC + 9, 0x16, 0xC + 5, 0xC + 9]
        );
        assert_eq!(
            lap_sprites((WRAP + 5).wrapping_neg(), xs),
            lap_sprites(WRAP + 5, xs)
        );
        assert_eq!(sign(u32::MAX, 0, 1), 1);
        assert_eq!(sign(5, 0x22, 0x23), 0x22);
        assert_eq!(
            clock_rects(8345),
            [0x22, 0x19, 0x24, 0x1A, 0x1B, 0x25, 0x1C, 0x1D]
        );
        // The clock: M:SS.hh up to 9:59.99, MM:SS from ten minutes.
        let cxs = [8, 0x16, 0x23, 0x2A, 0x38, 0x45, 0x4C, 0x5A];
        let (s, n) = clock_sprites(9 * 6000 + 59 * 100 + 99, cxs);
        assert_eq!(n, 8);
        assert_eq!(s[1], (CLOCK_BASE + 9, 0x16));
        assert_eq!(s[7], (CLOCK_BASE + 9, 0x5A));
        for (time, tens, mins, secs) in [
            (10 * 6000, 1, 0, 0),
            (10 * 6000 + 59 * 100 + 99, 1, 0, 59),
            (59 * 6000 + 59 * 100 + 99, 5, 9, 59),
        ] {
            let (s, n) = clock_sprites(time, cxs);
            assert_eq!(n, 6);
            let rects: Vec<u32> = s[..6].iter().map(|p| p.0).collect();
            assert_eq!(
                rects,
                [
                    0x22,
                    CLOCK_BASE + tens,
                    CLOCK_BASE + mins,
                    0x24,
                    CLOCK_BASE + secs / 10,
                    CLOCK_BASE + secs % 10
                ]
            );
            // Centred: 5 digits of 14 and a colon of 7 in the 96 of the span.
            assert_eq!(s[0].1, 8 + (96 - 77) / 2);
            assert_eq!(s[5].1 + 14, 8 + 96 - (96 - 77) / 2 - (96 - 77) % 2);
        }
        assert_eq!(
            clock_sprites((10u32 * 6000).wrapping_neg(), cxs).0[0].0,
            0x23
        );
        assert_eq!(
            lap_rects(8345),
            [0xC, 0xD, 0x16, 0xE, 0xF, 0x17, 0x10, 0x11]
        );
        assert_eq!(
            leading_digits(5),
            [(0xC, 0, false), (0xC, 1, false), (0x11, 2, true)]
        );
        assert!(leading_left(5));
        assert_eq!(
            leading_digits(105),
            [(0xD, 0, true), (0xC, 1, true), (0x11, 2, true)]
        );
        assert_eq!(
            leading_digits(45),
            [(0xC, 0, false), (0x10, 1, true), (0x11, 2, true)]
        );
        assert!(!leading_left(45));
        assert_eq!(stage_rect(0xFFFF_FFFE), 0x29);
        assert_eq!(stage_rect(0x40), 0x29 + 0x16);
        assert_eq!(stage_rect(3), 0x2C);
        assert_eq!(needle_sign(0), (0x5E, 0xC0));
        assert_eq!(needle_sign(2), (0x60, 0xC2));
        assert_eq!(rect_offset(0x5C), 0x5C0);
    }
}
