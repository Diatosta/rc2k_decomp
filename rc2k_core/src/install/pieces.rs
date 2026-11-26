//! What a page is drawn from: its pieces. Each item makes one piece (an edit two: its label and its
//! field), after the page's title. A piece is placed (`install::layout`), measured and drawn by
//! its role, in the font its item's marks give it.

use super::model::{Marks, TextKind};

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
    String { font_kind: TextKind },
    /// The edit item's field.
    Edit,
    /// The text item's text.
    Text,
}

impl Role {
    pub fn way(self) -> Way {
        match self {
            Role::Link => Way::String {
                font_kind: TextKind::Link,
            },
            Role::EditLabel => Way::String {
                font_kind: TextKind::Label,
            },
            Role::EditValue => Way::Edit,
            Role::Title | Role::Text => Way::Text,
        }
    }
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
        assert_eq!(
            Role::Link.way(),
            Way::String {
                font_kind: TextKind::Link
            }
        );
        assert_eq!(
            Role::EditLabel.way(),
            Way::String {
                font_kind: TextKind::Label
            }
        );
        assert_eq!(Role::EditValue.way(), Way::Edit);
        assert_eq!(Role::Title.way(), Way::Text);
        assert_eq!(Role::Text.way(), Way::Text);
    }

    #[test]
    fn the_caret_shows_in_a_lit_edit_that_is_being_edited() {
        let unusable = Marks {
            hidden: false,
            unusable: true,
        };
        assert!(caret(Marks::LIT, true, true));
        assert!(!caret(unusable, true, true));
        assert!(!caret(Marks::LIT, false, true));
        assert!(!caret(Marks::LIT, true, false));
    }
}
