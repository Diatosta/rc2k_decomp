//! Each of a page's pieces measured into its width and height, by its role: a link's text or an
//! edit's label as its string in the font of its kind, an edit's field its width and its font's
//! height, a text its string and appended text. Refused: no pieces.

use crate::errors::{BadInput, Refused};
use crate::install::installer::{measure_string, measure_text, push_string_by_id, store_text};
use crate::install::lay_out_pieces::{Piece, item_of};
use crate::install::vars::InstallerPages;
use crate::strings::owner::Strings;
use rc2k_core::install::model::{Kind, PageDef};
use rc2k_core::install::pieces::{self, Way};

fn font_of(
    install: &crate::install::owner::Install,
    index: u32,
) -> Result<crate::gfx::typefaces::FontId, BadInput> {
    crate::install::vars::InstallerPages::font_of(install, index)
}

pub(super) fn measure_pieces(
    so: crate::strings::append_string_by_id::StringOwners<'static>,
    install: &'static crate::install::owner::Install,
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
            Way::String { font_kind } => {
                let font =
                    InstallerPages::kind_font(install, pieces::measure_colour_at(font_kind)) as u32;
                measure_string(so, piece.text as u32, font_of(install, font)?, left, gfx)?
            }
            Way::Edit => {
                let Kind::Edit(edit) = &item_of(def, piece)?.kind else {
                    return Err(BadInput("an edit piece of an item that is no edit").into());
                };
                let font_height =
                    InstallerPages::kind_font(install, 7 + 8 * u32::from(edit.font_kind)) as u32;
                (u32::from(edit.width), font_height)
            }
            Way::Text => {
                let Kind::Text {
                    font_kind,
                    ends_line,
                } = item_of(def, piece)?.kind
                else {
                    return Err(BadInput("a text piece of an item that is no text").into());
                };
                let mut text = Vec::new();
                push_string_by_id(so, &mut text, piece.text as u32);
                if ends_line {
                    crate::install::end_text_line::end_text_line(&mut text);
                }
                text.push(0);
                store_text(&strings.text.buffer.text, &text);
                let font =
                    InstallerPages::kind_font(install, pieces::measure_colour_at(font_kind as u32))
                        as u32;
                measure_text(font_of(install, font)?, &text, left, gfx)?
            }
        };
        piece.width = width;
        piece.height = high;
    }
    Ok(())
}
