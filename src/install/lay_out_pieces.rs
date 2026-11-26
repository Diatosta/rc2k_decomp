//! A page's pieces made from its items: the title, then for each item not hidden: a link a piece,
//! an edit a label and a field, a text one piece (`PageDef::lay_out`). Places and sizes are zero.

use crate::errors::{BadInput, Refused};
use rc2k_core::install::model::{Item, Owner, PageDef};

/// A piece of the page being shown: it names the item it was made from.
pub type Piece = rc2k_core::install::layout::Piece<Owner>;

/// The item a piece was made from; a piece made from none is refused.
pub(super) fn item_of<'a>(def: &'a PageDef, piece: &Piece) -> Result<&'a Item, BadInput> {
    piece
        .item
        .map(|owner| def.owner_item(owner))
        .ok_or(BadInput("a piece made from no item"))
}

pub(super) fn lay_out_pieces(def: &PageDef) -> Result<Vec<Piece>, Refused> {
    // The pieces of a page are placed one under the other, each centred.
    Ok(def.lay_out())
}
