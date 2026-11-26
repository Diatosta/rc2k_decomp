//! A page's pieces made from its items: the title, then for each item not hidden: a link a piece,
//! an edit a label and a field, a text one piece (`PageDef::lay_out`). Places and sizes are zero.

use crate::errors::{BadInput, Refused};
use crate::install::vars::InstallerPages;
use rc2k_core::install::model::{Item, Kind, Owner, PageDef};

/// A piece of the page being shown: it names the item it was made from.
pub type Piece = rc2k_core::install::layout::Piece<Owner>;

/// The item a piece was made from; a piece made from none is refused.
pub(super) fn item_of<'a>(def: &'a PageDef, piece: &Piece) -> Result<&'a Item, BadInput> {
    piece
        .item
        .map(|owner| def.owner_item(owner))
        .ok_or(BadInput("a piece made from no item"))
}

pub(super) fn lay_out_pieces(
    install: &'static crate::install::owner::Install,
    def: &PageDef,
) -> Result<Vec<Piece>, Refused> {
    // The pieces of a page are placed one under the other, each centred. The font table gives
    // a text a place of its own (a label's column, a choice's row, an edge) by a byte that is 0
    // for every font the pages' texts use.
    for item in &def.items {
        if let Kind::Text { font_kind, .. } = item.kind
            && InstallerPages::kind_font(install, 4 + 8 * u32::from(font_kind)) != 0
        {
            return Err(BadInput("a text whose font places it in a column or at an edge").into());
        }
    }
    Ok(def.lay_out())
}
