//! The pace notes' rules: a place on the line is a checkpoint and one of its face's eight
//! slots; a note runs from a code in 1 ..= 0x63 other than 'b' to the next 'b' or 'd'.

use crate::Invalid;

/// A note's end that is not joined to the next ('b').
pub const B: u32 = 0x62;
/// A corner ('c'): its code is worked out by `corner`.
pub const C: u32 = 0x63;
/// A note's end ('d').
pub const D: u32 = 0x64;
/// The text's joint between notes (')').
pub const JOIN: u8 = 0x29;

/// The slots a checkpoint's face has.
pub const SLOTS: u32 = 8;

/// Where in a route marker's face each of its slots is, in slot order.
pub const SLOT_PLACES: [usize; SLOTS as usize] = [0x28, 0x29, 0x2A, 0x2B, 0x19, 0x1A, 0x1B, 0x20];

/// Where the face's code for `slot` is. Refused past slot 7.
pub(crate) fn code_place(
    face: u32,
    slot: u32,
    offset: impl FnOnce(u32) -> u32,
) -> Result<u32, Invalid> {
    if slot >= SLOTS {
        return Err(Invalid("a pace note slot past 7"));
    }
    Ok(offset(slot).wrapping_add(face))
}

/// The next (slot, checkpoint): at slot 8 or more it wraps to 0 and the checkpoint advances.
pub(crate) fn next_slot(slot: u32, checkpoint: u32) -> (u32, u32) {
    let slot = slot.wrapping_add(1);
    if slot >= SLOTS {
        (0, checkpoint.wrapping_add(1))
    } else {
        (slot, checkpoint)
    }
}

/// The last distance word (41 words, 0 ..= 40).
pub(crate) const MOST_TENS: u32 = 40;

/// The word index for a distance (16.16) in tens, at most 40.
pub(crate) fn distance_tens(distance: u32) -> u32 {
    ((distance >> 16) / 10).min(MOST_TENS)
}

/// Whether a code starts a note.
pub(crate) fn starts_note(code: u32) -> bool {
    code != 0 && code != B && code < D
}

/// Whether a code ends a note.
pub(crate) fn ends_note(code: u32) -> bool {
    code == B || code == D
}

/// Whether a code takes the place of a joint just written ('/', '<', '4' .. '8').
pub(crate) fn replaces_join(code: u8) -> bool {
    code == 0x2F || code == 0x3C || (0x34..=0x38).contains(&code)
}

/// A corner's code and the sums left from working it out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Corner {
    pub code: u32,
    /// 8 added for a note of 0x780000 or longer, 0x10 added for turning one way.
    pub flags: u32,
    /// The note's length, at least 0x3C0000.
    pub length: u32,
    /// The division's remainder.
    pub remainder: u32,
}

/// The last place (a checkpoint and a slot) of the checkpoints the tables have room for.
const LAST_PLACE: u32 = crate::race::checkpoints::MOST_CHECKS * SLOTS - 1;

/// The checkpoint a corner's turn is measured from: the next note's start less one, held to
/// 0 ..= `LAST_PLACE`, as a checkpoint (>> 3). (A bound below the tables' room would measure
/// every corner of a long course past it from the one checkpoint at the bound.)
pub(crate) fn corner_start(start: u32) -> u32 {
    let mut s = start.wrapping_sub(1);
    if (s as i32) < 0 {
        s = 0;
    }
    if (s.wrapping_sub(LAST_PLACE) as i32) >= 0 {
        s = LAST_PLACE;
    }
    s >> 3
}

/// A corner from the note's length and its turn (the angle at its end less that at
/// `corner_start`): turn x 60 over the length (at least 0x3C0000), graded at 0xCCC, 0x1998,
/// 0x2664 and 0x3330. Sign tests wrap.
pub fn corner(length: u32, turn: u32) -> Corner {
    let mut flags = 0u32;
    if (length.wrapping_sub(0x78_0000) as i32) >= 0 {
        flags += 8;
    }
    let length = if (length.wrapping_sub(0x3C_0000) as i32) < 0 {
        0x3C_0000
    } else {
        length
    };
    if (turn as i32) >= 0 {
        flags += 0x10;
    }
    let size = if (turn as i32) < 0 {
        turn.wrapping_neg()
    } else {
        turn
    };
    let product = size as u64 * 60;
    // The length is 0x3C0000 or more, or past 0x80000000: the quotient fits.
    let quotient = (product / length as u64) as u32;
    let grade = match quotient {
        q if q > 0x3330 => 5,
        q if q > 0x2664 => 4,
        q if q > 0x1998 => 3,
        q if q > 0xCCC => 2,
        _ => 1,
    };
    Corner {
        code: grade + flags,
        flags,
        length,
        remainder: (product % length as u64) as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_places() {
        assert_eq!(code_place(0x100, 3, |s| s * 4), Ok(0x10C));
        assert_eq!(code_place(4, 7, |_| u32::MAX), Ok(3));
        assert!(code_place(0, 8, |_| unreachable!()).is_err());
    }

    #[test]
    fn places_and_words() {
        assert_eq!(next_slot(6, 3), (7, 3));
        assert_eq!(next_slot(7, 3), (0, 4));
        assert_eq!(next_slot(u32::MAX, 3), (0, 3));
        assert_eq!(next_slot(9, u32::MAX), (0, 0));
        assert_eq!(distance_tens(23 << 16), 2);
        assert_eq!(distance_tens(u32::MAX), 40);
        assert!(starts_note(0x61) && !starts_note(B) && !starts_note(0) && !starts_note(D));
        assert!(ends_note(B) && ends_note(D) && !ends_note(C));
        assert!(replaces_join(b'5') && !replaces_join(b'9'));
    }

    #[test]
    fn corners() {
        assert_eq!(corner_start(0), 0);
        assert_eq!(corner_start(0x20), 3);
        assert_eq!(corner_start(0x20_0000), LAST_PLACE >> 3);
        // A corner of a course longer than 12 500 checkpoints is measured from its own start.
        assert_eq!(corner_start(14_000 << 3), 14_000 - 1);
        assert_eq!(LAST_PLACE >> 3, crate::race::checkpoints::MOST_CHECKS - 1);
        let c = corner(0x10_0000, 0x1000);
        assert_eq!((c.length, c.flags), (0x3C_0000, 0x10));
        assert_eq!(c.code, 1 + 0x10);
        let c = corner(0x78_0000, (-0x60_0000i32) as u32);
        // 0x600000 x 60 / 0x780000 = 48: grade 1.
        assert_eq!((c.flags, c.code, c.remainder), (8, 9, 0));
        let c = corner(0x3C_0000, 0x3400_0000);
        assert_eq!(c.code, 5 + 0x10);
    }
}
