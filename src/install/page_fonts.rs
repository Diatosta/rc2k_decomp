//! The fonts the installer's pages are set in: for each kind of text (`TextKind`) the font it is
//! drawn in by the item's marks; and the one font every width is measured in.

use crate::errors::BadInput;
use crate::gfx::typefaces::{FontId, fonts};
use rc2k_core::install::model::{Marks, TextKind};

/// The height of an edit's field, in pixels.
pub const FIELD_HEIGHT: u32 = 0x1E;

/// The fonts a kind of text is drawn in, by the item's marks in the order of `Marks::shade`:
/// plain, hidden, not to be chosen, lit. A hidden item is not drawn, so it has none.
const fn kind_fonts(kind: TextKind) -> [Option<FontId>; 4] {
    match kind {
        TextKind::Link | TextKind::Label => [
            Some(fonts::TITLE),
            None,
            Some(fonts::INSTALLER_UNUSABLE),
            Some(fonts::CAPTION_B),
        ],
        TextKind::Title => [
            Some(fonts::TITLE),
            None,
            Some(fonts::TITLE),
            Some(fonts::TITLE),
        ],
        TextKind::Heading => [
            Some(fonts::CAPTION_A),
            None,
            Some(fonts::CAPTION_A),
            Some(fonts::CAPTION_A),
        ],
        TextKind::Note => [
            Some(fonts::CAPTION_B),
            None,
            Some(fonts::CAPTION_B),
            Some(fonts::CAPTION_B),
        ],
        TextKind::Field => [
            Some(fonts::TITLE),
            None,
            Some(fonts::TITLE),
            Some(fonts::TITLE),
        ],
    }
}

/// The font a piece of `kind` is drawn in with `marks`. Refused: a hidden piece, which is not
/// drawn.
pub fn drawing_font(kind: TextKind, marks: Marks) -> Result<FontId, BadInput> {
    kind_fonts(kind)[marks.shade() as usize].ok_or(BadInput("a font of a piece that is not drawn"))
}

/// The font every piece's width is measured in, whatever its kind.
pub const MEASURING_FONT: FontId = fonts::MEASURE;

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [TextKind; 6] = [
        TextKind::Link,
        TextKind::Label,
        TextKind::Title,
        TextKind::Heading,
        TextKind::Note,
        TextKind::Field,
    ];

    #[test]
    fn a_link_is_drawn_in_the_font_its_marks_give() {
        assert_eq!(
            drawing_font(TextKind::Link, Marks::NONE).unwrap(),
            fonts::TITLE
        );
        assert_eq!(
            drawing_font(TextKind::Link, Marks::LIT).unwrap(),
            fonts::CAPTION_B
        );
        let unusable = Marks {
            hidden: false,
            unusable: true,
        };
        assert_eq!(
            drawing_font(TextKind::Link, unusable).unwrap(),
            fonts::INSTALLER_UNUSABLE
        );
    }

    #[test]
    fn a_hidden_piece_has_no_font() {
        let hidden = Marks {
            hidden: true,
            unusable: false,
        };
        for kind in KINDS {
            assert!(drawing_font(kind, hidden).is_err());
        }
    }
}
