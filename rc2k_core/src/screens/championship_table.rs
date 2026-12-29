//! The championship's standings table: the heads, the six rounds' flags and ten rows of the
//! championship history (0x78-byte entries): position, name, the six rounds' points ("-" for
//! below 0), the total, the nationality's and the car's sprites.

use crate::screens::best_scores::{car_glyph, flag_glyph};
use crate::screens::screen::Screen;
use crate::strings::format::{Pad, decimal};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    /// A position.
    Position,
    /// The rest.
    Text,
    /// The same two for the player's own rows.
    MarkedPosition,
    MarkedText,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    /// The position drawn.
    Position,
    /// The position after the last.
    End,
}

/// A history entry's row: own flag, nationality, car, name, the rounds' points, total and
/// position.
#[derive(Clone, Copy, Debug)]
pub struct Row<T> {
    pub mine: bool,
    pub nation: u32,
    pub car: u32,
    pub name: T,
    pub points: [i32; 6],
    pub total: u32,
    pub position: u32,
}

const ROUNDS_X: [i32; 6] = [0x19A, 0x1D0, 0x206, 0x23C, 0x272, 0x2A8];

/// What heads a round's column of points: the game's own sprite of the rally, or a picture laid
/// in the screen's background in its box (`round_head_box`), or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoundHead {
    Sprite(u32),
    /// A picture of the background, or no head: nothing is drawn.
    Laid,
}

/// The heads of the game's own championships: the six rallies' sprites, 0x90 .. 0x95 in event
/// mode 0x13, else 0x8A .. 0x8F.
pub fn game_heads(event_mode_13: bool) -> [RoundHead; 6] {
    let first = if event_mode_13 { 0x90 } else { 0x8A };
    std::array::from_fn(|n| RoundHead::Sprite(first + n as u32))
}

/// The box a head of round `n` (0 to 5) takes on the 800 by 600 screen: x, y, width and height,
/// where the game's sprites stand.
pub fn round_head_box(n: u32) -> (u32, u32, u32, u32) {
    (0x196 + 0x36 * n, 0x8C, 0x30, 0x60)
}

/// The first history entry, from entry 0 on, whose class and position match
/// (`fields(n)`); entry 0 is looked at before any end test, the others only if `first(n)` is not
/// -1. `None`: the end met first (fatal error 0x8070A7FA).
pub fn find_history(
    mut first: impl FnMut(u32) -> u32,
    mut fields: impl FnMut(u32) -> (u32, u32),
    class: u32,
    position: u32,
) -> Option<u32> {
    let mut n = 0;
    loop {
        if fields(n) == (class, position) {
            return Some(n);
        }
        n += 1;
        if first(n) == crate::menu::standings::ENTRIES_END {
            return None;
        }
    }
}

/// Where the name of the table's category stands.
const CATEGORY_AT: (i32, i32) = (0x9C, 0xBE);

/// The table: the heads (strings 0x484, 0x485, 0x4F9 at y 0xDC), the rounds' heads (`heads`: the
/// game's are `game_heads`), the name of the `category` the table is of (none for a class of the
/// game) over the column of names, then the rows from `first`, 0x19 apart from y 0xF0.
pub fn championship_table<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    first: u32,
    heads: &[RoundHead; 6],
    category: Option<&[u8]>,
    rows: &[Row<S::Text>],
) -> Result<(), S::Error> {
    for (id, x, font) in [
        (0x484u32, 0x73, Font::Position),
        (0x485, 0x9C, Font::Text),
        (0x4F9, 0x2DE, Font::Text),
    ] {
        s.string(font, id, x, 0xDC)?;
    }
    for (n, head) in (0..6i32).zip(heads) {
        if let RoundHead::Sprite(sprite) = *head {
            s.sprite(sprite, 0x196 + 0x36 * n, 0x8C)?;
        }
    }
    if let Some(category) = category {
        s.line(Font::Text, category, CATEGORY_AT.0, CATEGORY_AT.1)?;
    }
    s.keep(Work::Position, first);
    s.keep(Work::End, first.wrapping_add(10));
    let mut y = 0xF0;
    for (n, r) in (0u32..).zip(rows) {
        let (position_font, font) = if r.mine {
            (Font::MarkedPosition, Font::MarkedText)
        } else {
            (Font::Position, Font::Text)
        };
        y = s
            .line(position_font, &decimal(r.position, Pad::None), 0x73, y)?
            .y;
        y = s.text(font, r.name, 0x9C, y)?.y;
        for (&p, x) in r.points.iter().zip(ROUNDS_X) {
            let text = if p < 0 {
                b"-".to_vec()
            } else {
                decimal(p as u32, Pad::None)
            };
            y = s.line(font, &text, x, y)?.y;
        }
        let total = s.line(font, &decimal(r.total, Pad::None), 0x2DE, y)?;
        y = total.y;
        s.sprite(flag_glyph(r.nation), 0x7E, y)?;
        s.sprite(car_glyph(r.car), 0x154, y)?;
        y = y.wrapping_add(0x19);
        s.keep(Work::Position, first.wrapping_add(n + 1));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_search() {
        let table = [(5, 1, 3), (0, 0, 1), (0, 1, 1), (u32::MAX, 1, 2)];
        let first = |n: u32| table[n as usize].0;
        let fields = |n: u32| (table[n as usize].1, table[n as usize].2);
        assert_eq!(find_history(first, fields, 1, 3), Some(0));
        assert_eq!(find_history(first, fields, 1, 1), Some(2));
        // The end's own fields are never looked at.
        assert_eq!(find_history(first, fields, 1, 2), None);
    }
}
