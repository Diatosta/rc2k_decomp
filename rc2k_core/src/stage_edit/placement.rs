//! How a face's picture is placed on it. A drawn face's type byte (low three bits, its "order") says
//! which corner of the picture each of the face's four corners takes; the eight orders are the eight
//! ways of laying a square picture on a four-cornered face (four turns, each mirrored or not). The
//! picture's own corners are the texture entry's four (u, v) pairs, and an entry whose mapping byte is
//! above 0 takes its coordinates from the corners' world x and z instead (the order is then not
//! used). This module works out the new order a turn, a flip or "lay along" asks for, and the
//! changes of an entry's record (its mapping, its window onto the picture).
//!
//! A face's own axes: corner 0 to 1 is its "side", corner 0 to 2 its "down" (corner 3 opposite 0).

/// A texture's info record (a kind's record in the course info).
pub type Record = [u8; RECORD];

/// The bytes of a texture's info record.
pub const RECORD: usize = 0x80;
/// The byte of the record that says how the picture is laid: 0 by the face's corners, above 0 from
/// the corners' world x and z (the picture then does not turn with the face).
pub const MAPPING_AT: usize = 0x25;
/// The record with its mapping byte set (0 lays the picture by the face's corners, 1 .. 4 from the
/// world's x and z at 8, 16, 32 and 4 pixels a metre).
pub fn with_mapping(mut record: Record, mapping: u8) -> Record {
    record[MAPPING_AT] = mapping;
    record
}

/// The mapping byte that lays a picture from the world at about `pixels_per_metre` (the nearest of
/// the four scales the game has, by ratio), and the pixels a metre that it gives.
pub fn mapping_near(pixels_per_metre: f64) -> (u8, u32) {
    // (mapping & 3) + 2 is the shift of the coordinates: pixels a metre = 2 ^ shift.
    const SCALES: [(u8, u32); 4] = [(4, 4), (1, 8), (2, 16), (3, 32)];
    let wanted = pixels_per_metre.max(f64::MIN_POSITIVE);
    // The nearest by ratio: how many times larger or smaller, whichever is the larger.
    let apart = |s: &(u8, u32)| {
        let have = f64::from(s.1);
        (have / wanted).max(wanted / have)
    };
    SCALES
        .into_iter()
        .min_by(|a, b| apart(a).total_cmp(&apart(b)))
        .expect("four scales")
}

/// The pixels a metre of a record's world mapping (`None` when it has none).
pub fn pixels_per_metre(record: &Record) -> Option<u32> {
    let mapping = record[MAPPING_AT] as i8;
    (mapping > 0).then(|| 1 << ((mapping as u32 & 3) + 2))
}

/// The four (u, v) pairs of the record's corners: picture corners 0 to 3, 8.8 pixels each.
pub fn corners_of(record: &Record) -> [[u16; 2]; 4] {
    std::array::from_fn(|c| {
        [
            u16::from_le_bytes([record[4 * c], record[4 * c + 1]]),
            u16::from_le_bytes([record[4 * c + 2], record[4 * c + 3]]),
        ]
    })
}

/// The part of a texture page a picture lives in (its "place"): the bounding box of the window of
/// the kind's own record, as `[[least u, least v], [most u, most v]]` in 8.8 pixels.
pub type Place = [[u16; 2]; 2];

/// The page's coordinate that counts as its end: a place reaching it, from 0, is the whole page.
const PAGE_END_SLACK: u16 = 0xFF00;

/// The place of a window: the box round its four corners.
pub fn place_of(record: &Record) -> Place {
    let corners = corners_of(record);
    let low = |axis: usize| corners.iter().map(|c| c[axis]).min().unwrap_or(0);
    let high = |axis: usize| corners.iter().map(|c| c[axis]).max().unwrap_or(0);
    [[low(0), low(1)], [high(0), high(1)]]
}

/// Where a record keeps the picture's own place (the window every coordinate wraps in): four u16
/// (least u, least v, most u, most v), 8.8 pixels as the corners are. The game's own records never
/// have it (their bytes there are 0), and a record without it repeats its whole texture page.
pub const PLACE_AT: usize = 0x30;

/// The place a record says its picture wraps in, if it says one: a record whose four numbers do not
/// make a place (the most not above the least on both axes) has none.
pub fn own_place(record: &Record) -> Option<Place> {
    let word =
        |n: usize| u16::from_le_bytes([record[PLACE_AT + 2 * n], record[PLACE_AT + 2 * n + 1]]);
    let place = [[word(0), word(1)], [word(2), word(3)]];
    (place[1][0] > place[0][0] && place[1][1] > place[0][1]).then_some(place)
}

/// The record with its own place put (`None`: taken away, so that the picture repeats its page).
pub fn with_own_place(mut record: Record, place: Option<Place>) -> Record {
    let [[u0, v0], [u1, v1]] = place.unwrap_or_default();
    for (n, value) in [u0, v0, u1, v1].into_iter().enumerate() {
        record[PLACE_AT + 2 * n..PLACE_AT + 2 * n + 2].copy_from_slice(&value.to_le_bytes());
    }
    record
}

/// Where a record keeps which axes its picture repeats mirrored on (a u32 at `0x38`; always 0 in
/// the game's own records): each copy of the place is flipped against its neighbour on those axes,
/// so the picture's edges meet there whatever the picture is. A mirrored picture needs a place to
/// repeat in.
pub const MIRROR_AT: usize = 0x38;

/// An axis of the picture the repeat may be mirrored on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MirrorAxis {
    /// Along the picture's u: each copy flipped sideways ("Mirror across").
    Across = 0,
    /// Along the picture's v: each copy flipped up and down ("Mirror up/down").
    UpDown = 1,
}

impl MirrorAxis {
    /// The axis's bit of the record's dword at `MIRROR_AT`.
    fn bit(self) -> u8 {
        match self {
            MirrorAxis::Across => crate::race::faces::MIRROR_ACROSS as u8,
            MirrorAxis::UpDown => crate::race::faces::MIRROR_UP_DOWN as u8,
        }
    }
}

/// Whether the record's picture repeats mirrored on `axis`.
pub fn is_mirrored(record: &Record, axis: MirrorAxis) -> bool {
    record[MIRROR_AT] & axis.bit() != 0
}

/// The record with the mirrored repeat on `axis` switched on or off. Switching one on gives a
/// record with no place of its own the place `on_page` (the whole page when the picture fills it):
/// the picture repeats in that place, mirrored.
pub fn with_mirrored(mut record: Record, axis: MirrorAxis, on: bool, on_page: Place) -> Record {
    if on && own_place(&record).is_none() {
        let whole = fills_page(on_page);
        let place = if whole {
            [[0, 0], [0xFFFF, 0xFFFF]]
        } else {
            on_page
        };
        record = with_own_place(record, Some(place));
    }
    if on {
        record[MIRROR_AT] |= axis.bit();
    } else {
        record[MIRROR_AT] &= !axis.bit();
    }
    record
}

/// Whether `place` is the whole page: a picture there needs no place of its own.
pub fn fills_page(place: Place) -> bool {
    place[0] == [0, 0] && place[1][0] >= PAGE_END_SLACK && place[1][1] >= PAGE_END_SLACK
}

/// The record laid from above with the picture a part of its page (`on_page` is the place it has):
/// the record takes that place as its own, so that the picture repeats in it.
pub fn laid_from_above(record: Record, mapping: u8, on_page: Place) -> Record {
    let record = with_mapping(record, mapping);
    if fills_page(on_page) {
        record
    } else {
        with_own_place(record, Some(own_place(&record).unwrap_or(on_page)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_world_mapping_is_the_nearest_of_the_games_four() {
        assert_eq!(mapping_near(8.0), (1, 8));
        assert_eq!(mapping_near(16.0), (2, 16));
        assert_eq!(mapping_near(30.0), (3, 32));
        assert_eq!(mapping_near(3.0), (4, 4));
        assert_eq!(mapping_near(1000.0), (3, 32));
        let record = with_mapping([0; RECORD], 4);
        assert_eq!(pixels_per_metre(&record), Some(4));
        assert_eq!(pixels_per_metre(&[0; RECORD]), None);
    }

    #[test]
    fn a_page_laid_from_above_gets_the_place_only_when_it_is_a_part() {
        let part = [[0x4000, 0], [0x7FFF, 0x3FFF]];
        let whole = [[0, 0], [0xFFFF, 0xFFFF]];
        assert_eq!(
            own_place(&laid_from_above([0; RECORD], 1, part)),
            Some(part)
        );
        assert_eq!(own_place(&laid_from_above([0; RECORD], 1, whole)), None);
        assert_eq!(laid_from_above([0; RECORD], 1, whole)[MAPPING_AT], 1);
    }

    #[test]
    fn the_place_is_four_numbers_and_the_games_records_have_none() {
        let place = [[0x0100, 0x0200], [0x7FFF, 0x80FF]];
        let record = with_own_place([0; RECORD], Some(place));
        assert_eq!(own_place(&record), Some(place));
        assert_eq!(
            &record[PLACE_AT..PLACE_AT + 8],
            [0, 1, 0, 2, 0xFF, 0x7F, 0xFF, 0x80]
        );
        assert_eq!(own_place(&with_own_place(record, None)), None);
        assert_eq!(own_place(&[0; RECORD]), None);
        // Not a place: the most is not above the least.
        let flat = with_own_place([0; RECORD], Some([[5, 5], [5, 9]]));
        assert_eq!(own_place(&flat), None);
    }

    #[test]
    fn the_mirrored_repeat_takes_the_page_as_its_place_and_switches_off_again() {
        use MirrorAxis::{Across, UpDown};
        let plain: Record = [0; RECORD];
        assert!(!is_mirrored(&plain, Across) && !is_mirrored(&plain, UpDown));
        let page: Place = [[0, 0], [0xFFFF, 0xFFFF]];
        let on = with_mirrored(plain, Across, true, page);
        assert!(is_mirrored(&on, Across) && !is_mirrored(&on, UpDown));
        assert_eq!(own_place(&on), Some(page));
        // A picture that is a part of its page mirrors in that part.
        let part: Place = [[0x4000, 0x2000], [0x7FFF, 0x3FFF]];
        assert_eq!(
            own_place(&with_mirrored(plain, UpDown, true, part)),
            Some(part)
        );
        // A place of its own is kept.
        let own = with_own_place(plain, Some(part));
        assert_eq!(
            own_place(&with_mirrored(own, Across, true, page)),
            Some(part)
        );
        // The axes are independent.
        let both = with_mirrored(on, UpDown, true, page);
        assert!(is_mirrored(&both, Across) && is_mirrored(&both, UpDown));
        let only_up = with_mirrored(both, Across, false, page);
        assert!(!is_mirrored(&only_up, Across) && is_mirrored(&only_up, UpDown));
        // Off: the flag goes, nothing else.
        let off = with_mirrored(on, Across, false, page);
        assert!(!is_mirrored(&off, Across));
        assert_eq!(own_place(&off), Some(page));
        assert_eq!(off[MIRROR_AT + 1..], on[MIRROR_AT + 1..]);
    }
}
