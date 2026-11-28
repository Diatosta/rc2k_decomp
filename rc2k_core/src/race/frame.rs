//! The race's frame: the panel's fields, the course grid round the view, the sort entries and
//! the objects' bytes.

use crate::Invalid;
use crate::race::cars::DriverKind;

/// The dwords each view's colour buffer holds.
pub(crate) const COLOUR_BUFFER_DWORDS: u32 = 0x40;

/// The colour of a stretch not reached (the split colours' fill).
pub const SPLIT_UNREACHED: u32 = 0xC;
/// The colour of a split not above the one before.
pub(crate) const SPLIT_SLOWER: u32 = 8;
/// The colour of a split above the one before.
pub(crate) const SPLIT_FASTER: u32 = 4;

/// The split colours' refusal: a fill or a split count past the colour buffer.
pub fn check_split_colours(fill: u32, count: u32) -> Result<(), Invalid> {
    if fill > COLOUR_BUFFER_DWORDS || (count as i32 > 0 && count > COLOUR_BUFFER_DWORDS) {
        return Err(Invalid("a count past the colour buffer's 0x40 dwords"));
    }
    Ok(())
}

/// Each split's colour: `SPLIT_SLOWER` when not above the one before (0x63 before the first),
/// else `SPLIT_FASTER`.
pub fn split_colours(splits: &[u32]) -> Vec<u32> {
    let mut before = 0x63u32;
    splits
        .iter()
        .map(|&s| {
            let colour = if (before.wrapping_sub(s) as i32) < 0 {
                SPLIT_FASTER
            } else {
                SPLIT_SLOWER
            };
            before = s;
            colour
        })
        .collect()
}

/// What the panel's player fields are set to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelPlayers {
    /// Nothing.
    Kept,
    /// Two name fields unset (-1): one player.
    One,
    /// All four unset, then the two name fields the view blocks'.
    Two,
}

/// By the race's mode and (asked only in mode 0) the players.
pub fn panel_players(mode: u32, players: impl FnOnce() -> u32) -> PanelPlayers {
    if mode != 0 {
        PanelPlayers::Kept
    } else if players() == 1 {
        PanelPlayers::One
    } else {
        PanelPlayers::Two
    }
}

/// A neighbour's car number on the panel: none at the end of the field, else its number.
pub fn neighbour_number(at_end: bool, number: u32) -> Option<u32> {
    (!at_end).then_some(number)
}

/// A panel value a car keeps as a word, as an optional value (-1: none).
pub fn panel_value(word: u32) -> Option<u32> {
    (word != u32::MAX).then_some(word)
}

/// The marks one view shows on the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewMarks {
    /// 400 + the view's panel value.
    pub base: u32,
    /// The marks shown (at most 4; 0 when none).
    pub shown: u32,
    /// The first `shown` marks, each + 1; the rest 0.
    pub marks: [u32; 4],
}

/// The most marks a view shows.
pub(crate) const MOST_MARKS: u32 = 4;

/// The panel marks for one view: its value, count and marks (asked for `shown` only).
pub fn view_marks(offset: u32, count: u32, mark: impl Fn(u32) -> u32) -> ViewMarks {
    let shown = count.min(MOST_MARKS);
    let mut marks = [0u32; 4];
    for (k, m) in marks.iter_mut().enumerate().take(shown as usize) {
        *m = mark(k as u32).wrapping_add(1);
    }
    ViewMarks {
        base: 0x190u32.wrapping_add(offset),
        shown,
        marks,
    }
}

/// `value` held to `limit` (unsigned).
pub fn hold_to_limit(value: u32, limit: u32) -> u32 {
    value.min(limit)
}

/// The lamp count with bit 0 set when a car's lights are wanted.
pub fn lamps_wanted(lamps: u32, any_lit: bool) -> u32 {
    if any_lit { lamps | 1 } else { lamps }
}

/// Whether a race car's lights are wanted: its parts shown and its lights on.
pub fn car_lit(driver: DriverKind, lights: impl FnOnce() -> bool) -> bool {
    driver.is_car() && lights()
}

/// The keys past which a sort entry's first dword stays 0.
pub(crate) const SORT_KEY_LIMIT: u32 = 0x100_0000;

/// One sort entry: its first dword and the key (masked with 0x7FFFFFFF).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SortEntry {
    /// None: left 0 (a key of 0x1000000 or more).
    pub first: Option<u32>,
    pub key: u32,
}

/// The entry for `what` at `depth`: (depth << 16) | the key's low word, for a key below 0x1000000.
pub fn sort_entry(depth: u32, what: u32) -> SortEntry {
    let key = what & 0x7FFF_FFFF;
    SortEntry {
        first: (key < SORT_KEY_LIMIT).then_some((depth << 16) | (key & 0xFFFF)),
        key,
    }
}

/// The course grid's cells a side.
pub const GRID_SIDE: u32 = 32;
/// An empty cell.
pub const GRID_EMPTY: u32 = 0x0FFF_FFFF;

/// The grid's corner: the view's place (>> 21) less the half size.
pub fn grid_corner(view_x: u32, view_z: u32, half: u32) -> (u32, u32) {
    (
        (((view_x as i32) >> 21) as u32).wrapping_sub(half),
        (((view_z as i32) >> 21) as u32).wrapping_sub(half),
    )
}

/// A course record's place (two 11-bit cell numbers, -1 none).
pub fn record_cell(place: u32) -> Option<(u32, u32)> {
    (place != u32::MAX).then_some((place & 0x7FF, place >> 11 & 0x7FF))
}

/// The cell a record at (`x`, `z`) goes in, from the corner (& 0x7FF); None outside the span or
/// the grid of `side` cells a side.
pub fn grid_cell(x: u32, z: u32, corner: (u32, u32), span: u32, side: u32) -> Option<u32> {
    let column = x.wrapping_sub(corner.0) & 0x7FF;
    if column > span || column >= side {
        return None;
    }
    let row = z.wrapping_sub(corner.1) & 0x7FF;
    if row > span || row >= side {
        return None;
    }
    Some(row.wrapping_mul(side).wrapping_add(column))
}

/// The colour levels of a checkpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckpointColours {
    /// The face's colour byte's low nibble (0 read as 0x10).
    pub near: u32,
    /// Its high nibble.
    pub far: u32,
    /// The checkpoint's distance less the car's.
    pub distance: u32,
    /// The level used: near when twice the distance is below 0x40000000 (signed), far from
    /// 0xC0000000, else the larger.
    pub level: u32,
}

/// From the face's colour byte, the checkpoint's distance along the line and the car's.
pub fn checkpoint_colours(byte: u8, checkpoint: u32, car: u32) -> CheckpointColours {
    let nibble = |v: u32| if v == 0 { 0x10 } else { v };
    let near = nibble(byte as u32 & 0xF);
    let far = nibble(byte as u32 >> 4);
    let distance = checkpoint.wrapping_sub(car);
    let e = (distance as i32).wrapping_abs() as u32;
    let e = e.wrapping_add(e);
    let level = if (e.wrapping_sub(0x4000_0000) as i32) < 0 {
        near
    } else if (e.wrapping_sub(0xC000_0000) as i32) >= 0 {
        far
    } else {
        near.max(far)
    };
    CheckpointColours {
        near,
        far,
        distance,
        level,
    }
}

/// An object's four bytes: its record's flag bits 0 and 1, its kind's byte, and its first
/// face's kind byte (with faces) or 0xFF.
pub fn object_bytes(flags: u8, kind: u32, face_kind: Option<u32>) -> [u8; 4] {
    [
        flags & 1,
        1,
        kind as u8,
        face_kind.map_or(0xFF, |k| k as u8),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits() {
        assert!(check_split_colours(0x41, 0).is_err());
        assert!(check_split_colours(0x40, 0x41).is_err());
        assert!(check_split_colours(0x40, 0x8000_0000).is_ok());
        assert_eq!(split_colours(&[0x63, 0x64, 3, 3]), [8, 4, 8, 8]);
        assert_eq!(split_colours(&[0x8000_0063]), [4]);
    }

    #[test]
    fn panel() {
        assert_eq!(panel_players(1, || unreachable!()), PanelPlayers::Kept);
        assert_eq!(panel_players(0, || 1), PanelPlayers::One);
        assert_eq!(panel_players(0, || 2), PanelPlayers::Two);
        assert_eq!(neighbour_number(true, 5), None);
        assert_eq!(neighbour_number(false, 5), Some(5));
        assert_eq!((panel_value(u32::MAX), panel_value(7)), (None, Some(7)));
        let m = view_marks(10, 6, |k| k * 10);
        assert_eq!((m.base, m.shown, m.marks), (410, 4, [1, 11, 21, 31]));
        assert_eq!(view_marks(0, 0, |_| unreachable!()).shown, 0);
        assert_eq!(hold_to_limit(11, 10), 10);
        assert_eq!(lamps_wanted(6, true), 7);
        assert!(
            car_lit(DriverKind::Player, || true) && !car_lit(DriverKind::Empty, || unreachable!())
        );
    }

    #[test]
    fn sorts_and_grid() {
        assert_eq!(
            sort_entry(3, 0x8000_1234),
            SortEntry {
                first: Some(0x3_1234),
                key: 0x1234
            }
        );
        assert_eq!(sort_entry(3, 0x0100_0000).first, None);
        assert_eq!(
            grid_corner(0x0060_0000, 0xFFE0_0000, 2),
            (1, (-3i32) as u32)
        );
        assert_eq!(record_cell(u32::MAX), None);
        assert_eq!(record_cell(5 | 7 << 11), Some((5, 7)));
        assert_eq!(grid_cell(5, 7, (4, 4), 4, GRID_SIDE), Some(3 * 32 + 1));
        assert_eq!(grid_cell(9, 7, (4, 4), 4, GRID_SIDE), None);
        assert_eq!(grid_cell(3, 7, (4, 4), 4, GRID_SIDE), None);
        // A span of 32 reaches the cells 0 ..= 32; the grid ends at 31.
        assert_eq!(grid_cell(36, 4, (4, 4), 32, GRID_SIDE), None);
        assert_eq!(grid_cell(4, 36, (4, 4), 32, GRID_SIDE), None);
        assert_eq!(grid_cell(36, 36, (4, 4), 32, GRID_SIDE), None);
        assert_eq!(grid_cell(35, 34, (4, 4), 32, GRID_SIDE), Some(30 * 32 + 31));
        assert_eq!(grid_cell(36, 34, (4, 4), 64, 64), Some(30 * 64 + 32));
        assert_eq!(grid_cell(68, 4, (4, 4), 64, 64), None);
        assert_eq!(grid_cell(36, 34, (4, 4), 32, GRID_SIDE), None);
    }

    #[test]
    fn colours_and_objects() {
        let c = checkpoint_colours(0x30, 10, 4);
        assert_eq!((c.near, c.far, c.distance, c.level), (0x10, 3, 6, 0x10));
        assert_eq!(checkpoint_colours(0x21, 0x3000_0000, 0).level, 2);
        // The sign tests leave the far level unreachable.
        assert_eq!(checkpoint_colours(0x21, 0x7000_0000, 0).level, 1);
        assert_eq!(checkpoint_colours(0x21, 0x2000_0000, 0).level, 2);
        assert_eq!(object_bytes(3, 0x1FF, None), [1, 1, 0xFF, 0xFF]);
        assert_eq!(object_bytes(2, 7, Some(9)), [0, 1, 7, 9]);
    }
}
