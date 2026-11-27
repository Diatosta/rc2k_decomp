//! A page's pieces (`PageDef::lay_out` makes them from its items: the title, then for each item
//! not hidden a link a piece, an edit a label and a field, a text one piece; places and sizes
//! zero), measured into a width and a height by their role, and placed box by box.

use crate::errors::{BadInput, Refused};
use crate::install::installer::{measure_string, measure_text, push_string_by_id, store_text};
use crate::install::page_fonts::{FIELD_HEIGHT, MEASURING_FONT};
use crate::strings::owner::Strings;
use rc2k_core::install::layout;
use rc2k_core::install::model::{BoxId, Item, Kind, Owner, PageDef, box_area};
use rc2k_core::install::pieces::Way;

/// A piece of the page being shown: it names the item it was made from.
pub type Piece = layout::Piece<Owner>;

/// The item a piece was made from; a piece made from none is refused.
pub(super) fn item_of<'a>(def: &'a PageDef, piece: &Piece) -> Result<&'a Item, BadInput> {
    piece
        .item
        .map(|owner| def.owner_item(owner))
        .ok_or(BadInput("a piece made from no item"))
}

/// A line feed and a NUL added to the text being built: the end of a text item's line.
pub(super) fn end_text_line(out: &mut Vec<u8>) {
    out.extend_from_slice(b"\n\0");
}

/// Each of a page's pieces measured into its width and height, by its role: a link's text or an
/// edit's label as its string in the font of its kind, an edit's field its width and its font's
/// height, a text its string and appended text. Refused: no pieces.
pub(super) fn measure_pieces(
    so: crate::strings::append_string_by_id::StringOwners<'static>,
    def: &PageDef,
    laid: &mut [Piece],
    strings: &'static Strings,
    gfx: &'static crate::gfx::owner::Gfx,
) -> Result<(), Refused> {
    let count = laid.len() as u32;
    if count == 0 {
        return Err(BadInput("a page of no pieces").into());
    }
    for (k, piece) in (0..).zip(laid.iter_mut()) {
        // The pieces left count as the x the measures start at.
        let left = count - k;
        let (width, high) = match piece.role.way() {
            Way::String { .. } => measure_string(so, piece.text as u32, MEASURING_FONT, left, gfx)?,
            Way::Edit => {
                let Kind::Edit(edit) = &item_of(def, piece)?.kind else {
                    return Err(BadInput("an edit piece of an item that is no edit").into());
                };
                (u32::from(edit.width), FIELD_HEIGHT)
            }
            Way::Text => {
                let Kind::Text { ends_line, .. } = item_of(def, piece)?.kind else {
                    return Err(BadInput("a text piece of an item that is no text").into());
                };
                let mut text = Vec::new();
                push_string_by_id(so, &mut text, piece.text as u32);
                if ends_line {
                    end_text_line(&mut text);
                }
                text.push(0);
                store_text(&strings.text.buffer.text, &text);
                measure_text(MEASURING_FONT, &text, left, gfx)?
            }
        };
        piece.width = width;
        piece.height = high;
    }
    Ok(())
}

/// A page's pieces placed, box by box: the pieces in a row whose items share a box are placed
/// together. Refused: no pieces.
pub(super) fn place_pieces(def: &PageDef, pieces: &mut [Piece]) -> Result<(), Refused> {
    let mut boxes = Vec::with_capacity(pieces.len());
    for piece in pieces.iter() {
        // A box's number, 0 for the page's own.
        boxes.push(
            item_of(def, piece)?
                .box_id
                .map_or(0, |id| u32::from(id) + 1),
        );
    }
    let rows = layout::rows(pieces.len() as u32, |k| boxes[k as usize])?;
    for (first, count, the_box) in rows {
        let id = the_box.checked_sub(1).map(|id| id as u8);
        place_row(pieces, first, count, id)?;
    }
    Ok(())
}

/// The pieces of one box of a page placed in it: labels in a column as wide as the widest,
/// choices after their label and each other 10 pixels apart, wrapped where they would pass the
/// box's width, the rest centred (or at 0 / the right edge by the piece's kind bits); then the
/// whole centred across and down in the box (by an even number of pixels down in the title's
/// box). `first` the first piece, `count` the pieces, `the_box` the box.
fn place_row(pieces: &mut [Piece], first: u32, count: u32, the_box: BoxId) -> Result<(), Refused> {
    let range = first as usize..first as usize + count as usize;
    let Some(row) = pieces.get_mut(range) else {
        return Err(BadInput("a row of pieces past the page's pieces").into());
    };
    let (area, title) = box_area(the_box);
    layout::place_row(row, area, title)?;
    Ok(())
}
