//! What a page is drawn from: its pieces. Each item makes one piece (an edit two: its label and its
//! field), after the page's title. A piece is placed (`install::layout`), measured and drawn by
//! its role, in the font its item's marks give it.

use super::model::Marks;

/// The font kind (the row of the installer's font table) of a link's text.
pub const LINK_FONT_KIND: u32 = 0;
/// The font kind of an edit's label.
pub const LABEL_FONT_KIND: u32 = 4;

/// Whose piece a piece is: the page's title's, or item `n`'s of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    Title,
    Item(u32),
}

/// What a piece shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The page's title, drawn as the text item of `Owner::Title`.
    Title,
    /// A link's text.
    Link,
    /// An edit's label: its string, before the field.
    EditLabel,
    /// An edit's field.
    EditValue,
    /// A text item.
    Text,
}

/// How a piece is measured and drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Its string, in the font of `font_kind`.
    String { font_kind: u32 },
    /// The edit item's field.
    Edit,
    /// The text item's text.
    Text,
}

impl Role {
    pub fn way(self) -> Way {
        match self {
            Role::Link => Way::String {
                font_kind: LINK_FONT_KIND,
            },
            Role::EditLabel => Way::String {
                font_kind: LABEL_FONT_KIND,
            },
            Role::EditValue => Way::Edit,
            Role::Title | Role::Text => Way::Text,
        }
    }
}

/// The colour byte (`InstallerPages.kind_fonts`, 8 a kind) of a piece in `marks` and `kind`.
pub fn colour_at(marks: Marks, kind: u32) -> u32 {
    marks.shade() + 8 * kind
}

/// The colour byte a piece is measured with: the font's at index 5 in the kind's eight.
pub fn measure_colour_at(kind: u32) -> u32 {
    5 + 8 * kind
}

/// Whether an edit is drawn with the caret after its text: lit, being edited and showing it.
pub fn caret(marks: Marks, editing: bool, shows_caret: bool) -> bool {
    marks == Marks::LIT && editing && shows_caret
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_roles_are_measured_and_drawn_their_ways() {
        assert_eq!(Role::Link.way(), Way::String { font_kind: 0 });
        assert_eq!(Role::EditLabel.way(), Way::String { font_kind: 4 });
        assert_eq!(Role::EditValue.way(), Way::Edit);
        assert_eq!(Role::Title.way(), Way::Text);
        assert_eq!(Role::Text.way(), Way::Text);
    }

    #[test]
    fn colours_and_the_caret() {
        let unusable = Marks {
            hidden: false,
            unusable: true,
        };
        assert_eq!(colour_at(Marks::NONE, 2), 16);
        assert_eq!(colour_at(unusable, 2), 18);
        assert_eq!(colour_at(Marks::LIT, 2), 19);
        assert_eq!(measure_colour_at(2), 21);
        assert!(caret(Marks::LIT, true, true));
        assert!(!caret(unusable, true, true));
        assert!(!caret(Marks::LIT, false, true));
        assert!(!caret(Marks::LIT, true, false));
    }
}
