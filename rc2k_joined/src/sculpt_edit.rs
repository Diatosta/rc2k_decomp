//! The editor's Sculpt tool in a course a program builds: a stroke raised or lowered ground, and
//! the entry keeps what it did as the places of the points it moved and how far each went up or down
//! (course units), so that the entries rebuild the same ground whatever else the course holds.
//!
//! A place is named by hundredths of a metre (`key_of`, the same figure for a point of the course
//! as for the point the editor moved), and every point of the course at that place goes up or down
//! together, so the faces that meet there stay joined. The entry's text is the moves' numbers
//! (`encode`): each place as its distance from the one before, each distance a number of as many
//! bytes as it needs, the bytes as URL-safe base64.

use super::course::{CourseImage, UNIT};
use std::collections::HashMap;
use std::hash::BuildHasherDefault;

/// A place in hundredths of a metre: x, height, z.
pub type Key = [i32; 3];

/// A place the stroke moved ground at, and how far up (down: negative) it moved it, in units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SculptMove {
    pub key: Key,
    pub dy: i32,
}

/// The most characters of the text of one entry (the document's fields hold 250 each).
pub const MOST_CHARS: usize = 3000;
/// The most places one entry holds (a text of `MOST_CHARS` holds fewer).
pub const MOST_MOVES: usize = MOST_CHARS;
/// The most hundredths of a metre a place may lie from the origin: the course's own range.
const MOST_KEY: i32 = 3_000_000;

/// The hundredths of a metre nearest `units`.
fn hundredths(units: i32) -> i32 {
    (i64::from(units) * 100 + i64::from(UNIT) / 2).div_euclid(i64::from(UNIT)) as i32
}

/// The key of a point of the course.
pub fn key_of(point: [i32; 3]) -> Key {
    point.map(hundredths)
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

pub(crate) fn read_number(bytes: &mut impl Iterator<Item = u8>) -> Result<i32, String> {
    let mut n: u32 = 0;
    for shift in (0..35).step_by(7) {
        let byte = bytes.next().ok_or("the text ends inside a number")?;
        let part = u32::from(byte & 0x7F);
        if shift == 28 && part > 0xF {
            return Err("a number is longer than 32 bits".to_owned());
        }
        n |= part << shift;
        if byte & 0x80 == 0 {
            return Ok(((n >> 1) as i32) ^ -((n & 1) as i32));
        }
    }
    Err("a number is longer than 32 bits".to_owned())
}

pub(crate) fn unbase64(text: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let mut word = 0u32;
    let mut bits = 0;
    for c in text.bytes() {
        let value = ALPHABET
            .iter()
            .position(|&a| a == c)
            .ok_or_else(|| format!("`{}` is not in the text of a sculpt entry", char::from(c)))?;
        word = word << 6 | value as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((word >> bits) as u8);
            word &= (1 << bits) - 1;
        }
    }
    Ok(out)
}

/// The moves a text holds. Refused: a character that is not base64's, a number cut short or longer
/// than 32 bits, more than `MOST_MOVES` places, a place out of the course's range.
pub fn decode(text: &str) -> Result<Vec<SculptMove>, String> {
    let bytes = unbase64(text)?;
    let mut iter = bytes.into_iter().peekable();
    let mut moves = Vec::new();
    let mut before = [0i32; 3];
    while iter.peek().is_some() {
        if moves.len() == MOST_MOVES {
            return Err(format!("a sculpt entry holds {MOST_MOVES} places at most"));
        }
        let mut key = [0; 3];
        for k in 0..3 {
            key[k] = before[k].wrapping_add(read_number(&mut iter)?);
            if key[k].abs() > MOST_KEY {
                return Err("a sculpted place is outside the course".to_owned());
            }
        }
        let dy = read_number(&mut iter)?;
        moves.push(SculptMove { key, dy });
        before = key;
    }
    Ok(moves)
}

type PlaceMap = HashMap<Key, i32, BuildHasherDefault<std::collections::hash_map::DefaultHasher>>;

/// The moves put on `image`: every point at a place of a move goes up (down) by its distance.
/// Returns how many points moved.
pub fn apply(image: &mut CourseImage, moves: &[SculptMove]) -> usize {
    let mut by_place = PlaceMap::default();
    for m in moves {
        by_place.entry(m.key).or_insert(m.dy);
    }
    // Most of a course's points are far from the stroke: only those inside the box round the places
    // (a metre wider) are looked up.
    let reach = |axis: usize| {
        let low = moves.iter().map(|m| m.key[axis]).min().unwrap_or(0);
        let high = moves.iter().map(|m| m.key[axis]).max().unwrap_or(0);
        let margin = i64::from(UNIT);
        let units = |k: i32| i64::from(k) * i64::from(UNIT) / 100;
        (units(low) - margin, units(high) + margin)
    };
    let (box_x, box_z) = (reach(0), reach(2));
    let mut moved = 0;
    for point in &mut image.points {
        let (x, z) = (i64::from(point[0]), i64::from(point[2]));
        if x < box_x.0 || x > box_x.1 || z < box_z.0 || z > box_z.1 {
            continue;
        }
        if let Some(&dy) = by_place.get(&key_of(*point)) {
            point[1] = point[1].saturating_add(dy);
            moved += 1;
        }
    }
    moved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_that_is_not_one_is_refused() {
        assert!(decode("ab cd").is_err(), "a space");
        assert!(decode("A").unwrap().is_empty(), "six bits are no byte");
        assert!(decode("_").unwrap().is_empty());
        // A number that goes on past 32 bits.
        assert!(decode("____________").is_err());
        // A number cut short: one byte with its continuation bit set.
        assert!(decode("gA").is_err());
    }

    #[test]
    fn every_point_at_a_place_goes_up_together() {
        let mut image = crate::course::tests::straight(1, 0, 0);
        image.points = vec![
            [UNIT, 2 * UNIT, 3 * UNIT],
            // The same place as the first, a point of its own.
            [UNIT, 2 * UNIT, 3 * UNIT],
            // Another height at the same x and z: a place of its own.
            [UNIT, 7 * UNIT, 3 * UNIT],
            [5 * UNIT, 0, 0],
        ];
        let list = [SculptMove {
            key: key_of(image.points[0]),
            dy: UNIT / 2,
        }];
        assert_eq!(apply(&mut image, &list), 2);
        assert_eq!(image.points[0][1], 2 * UNIT + UNIT / 2);
        assert_eq!(image.points[1][1], 2 * UNIT + UNIT / 2);
        assert_eq!(image.points[2][1], 7 * UNIT);
        assert_eq!(image.points[3], [5 * UNIT, 0, 0]);
    }
}
