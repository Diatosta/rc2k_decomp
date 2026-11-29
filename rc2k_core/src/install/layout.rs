//! A page's pieces placed in their boxes. A piece
//! holds its role and its item's marks, its string, the item it was made from, and its place and
//! size. A box: x, y, width, height. Compares are signed.

use super::model::Marks;
use super::pieces::Role;
use crate::Invalid;

/// One piece of a page. `I` names the item the piece was made from (`None` until it is set);
/// placing reads the size and sets x and y.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece<I> {
    pub role: Role,
    /// The item's marks.
    pub marks: Marks,
    /// The piece's string (a string id).
    pub text: u16,
    /// The item the piece was made from, or the title.
    pub item: Option<I>,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl<I> Piece<I> {
    /// A piece of `role` showing string `text`, with no place and no size.
    pub fn new(role: Role, marks: Marks, text: u16, item: I) -> Self {
        Self {
            role,
            marks,
            text,
            item: Some(item),
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        }
    }
}

/// A box of a page: `{x, y, width, height}`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

fn i(v: u32) -> i32 {
    v as i32
}

/// The pieces of one box placed in it: one under the other, each centred across the box, the
/// whole centred down in it (by an even number of pixels down in the title's box). Refused: no
/// pieces.
pub fn place_row<I>(pieces: &mut [Piece<I>], area: Area, title: bool) -> Result<(), Invalid> {
    if pieces.is_empty() {
        return Err(Invalid("a box of no pieces"));
    }
    let across = (i(area.width) >> 1) as u32;
    let mut height = 0u32;
    for p in pieces.iter_mut() {
        p.x = across;
        p.y = height;
        height = height.wrapping_add(p.height);
    }
    let mut down = (i(area.height.wrapping_sub(height)) >> 1) as u32;
    if title {
        down &= !1;
    }
    let down = down.wrapping_add(area.y);
    for p in pieces.iter_mut() {
        p.x = p.x.wrapping_add(area.x);
        p.y = p.y.wrapping_add(down);
    }
    Ok(())
}

/// A page's pieces in rows of the same box (`box_of`, asked of each piece in turn): each row's
/// first piece, its pieces and its box. Refused: a page of no pieces.
pub fn rows(count: u32, box_of: impl Fn(u32) -> u32) -> Result<Vec<(u32, u32, u32)>, Invalid> {
    if count == 0 {
        return Err(Invalid("a page of no pieces"));
    }
    let mut rows = Vec::new();
    let mut at = 0u32;
    while at < count {
        let the_box = box_of(at);
        let first = at;
        loop {
            at += 1;
            if at == count || box_of(at) != the_box {
                break;
            }
        }
        rows.push((first, at - first, the_box));
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(height: u32) -> Piece<()> {
        Piece {
            height,
            ..Piece::new(Role::Link, Marks::NONE, 0, ())
        }
    }

    #[test]
    fn a_row_is_stacked_and_centred() {
        let area = Area {
            x: 100,
            y: 50,
            width: 200,
            height: 100,
        };
        let mut pieces = [piece(10), piece(20), piece(5)];
        place_row(&mut pieces, area, false).unwrap();
        // 35 high in a box 100 high: 32 down, on the box's y of 50.
        assert_eq!(pieces.map(|p| p.x), [200, 200, 200]);
        assert_eq!(pieces.map(|p| p.y), [82, 92, 112]);
        // The title's box moves the whole down by an even number: 63 / 2 = 31 is made 30.
        let mut pieces = [piece(37)];
        let title = Area {
            height: 100,
            ..area
        };
        place_row(&mut pieces, title, true).unwrap();
        assert_eq!(pieces[0].y, 50 + 30);
        assert!(place_row::<()>(&mut [], area, false).is_err());
    }

    #[test]
    fn row_grouping() {
        let boxes = [0u32, 0, 7, 7, 0];
        assert_eq!(
            rows(5, |n| boxes[n as usize]),
            Ok(vec![(0, 2, 0), (2, 2, 7), (4, 1, 0)])
        );
        assert!(rows(0, |_| 0).is_err());
    }
}
