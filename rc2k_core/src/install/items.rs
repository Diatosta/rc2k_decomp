//! The installer's page items under the keys: which item is lit, where the next edit is, and what
//! a key does to a page's highlighted item.

use super::flow::Answer;
use crate::input::key_meaning::KeyMeaning;

/// Whether the highlighted (unmarked) item is lit: an edit being edited
/// (`editing`: its record's bit 0, `None` for any other kind) always, any other while the clock's
/// bit 3 (frame clock less move clock) is clear.
pub fn lit(editing: Option<bool>, clock: u32) -> bool {
    editing == Some(true) || clock & 8 == 0
}

/// From `from` on, the first of `count` items that is an edit (`is_edit`, asked in order): its
/// number and true; else the number the search stopped at and false when `count` (unsigned) is
/// reached (the highlight then goes back to 0). The item `from` itself is looked at whatever its
/// number.
pub fn next_edit(from: u32, count: u32, is_edit: impl Fn(u32) -> bool) -> (u32, bool) {
    let mut choice = from;
    loop {
        if is_edit(choice) {
            return (choice, true);
        }
        choice = choice.wrapping_add(1);
        if count <= choice {
            return (choice, false);
        }
    }
}

/// A key on a page's item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKey {
    /// The up arrow.
    Up,
    /// The down arrow.
    Down,
    /// The left arrow.
    Left,
    /// The right arrow.
    Right,
    /// 1 .. 9 on the number row.
    Number,
}

/// What a key on a page's highlighted item does (`install::page_key`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageKey {
    /// The arrows and the number keys: the item's helpers.
    Item(ItemKey),
    /// Enter: the item is entered (`EnterWay`).
    Enter,
    /// Escape: the page is left with the answer back.
    Escape,
    /// Any other key (a screenshot for `input::frame::SCREENSHOT_KEY`).
    Other,
}

/// A key's way: `None` for no key or one of 0x80 and above.
pub fn page_key(key: u8) -> Option<PageKey> {
    if key == 0 || key & 0x80 != 0 {
        return None;
    }
    Some(match KeyMeaning::of(key) {
        KeyMeaning::Up => PageKey::Item(ItemKey::Up),
        KeyMeaning::Down => PageKey::Item(ItemKey::Down),
        KeyMeaning::Left => PageKey::Item(ItemKey::Left),
        KeyMeaning::Right => PageKey::Item(ItemKey::Right),
        KeyMeaning::Digit => PageKey::Item(ItemKey::Number),
        KeyMeaning::Enter => PageKey::Enter,
        KeyMeaning::Escape => PageKey::Escape,
        _ => PageKey::Other,
    })
}

/// A key on the folder page: with bit 3 of the key's second byte set (an edit's key), Escape
/// leaves with the answer back, Enter with the answer to go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderKey {
    /// Bit 0x800 clear (the folder not being edited): nothing.
    NotEdited,
    /// Escape.
    Back,
    /// Enter.
    On,
    /// Any other key: nothing.
    Other,
}

impl FolderKey {
    pub fn of(key: u32) -> FolderKey {
        if key & 0x800 == 0 {
            return FolderKey::NotEdited;
        }
        match KeyMeaning::of(key as u8) {
            KeyMeaning::Escape => FolderKey::Back,
            KeyMeaning::Enter => FolderKey::On,
            _ => FolderKey::Other,
        }
    }

    /// The answer the page is left with, if it is.
    pub fn answer(self) -> Option<Answer> {
        match self {
            FolderKey::Back => Some(Answer::Back),
            FolderKey::On => Some(Answer::Next),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::scan_codes;

    #[test]
    fn page_keys() {
        assert_eq!(page_key(0), None);
        assert_eq!(page_key(0x9C), None);
        assert_eq!(page_key(scan_codes::UP), Some(PageKey::Item(ItemKey::Up)));
        assert_eq!(
            page_key(scan_codes::DIGIT_9),
            Some(PageKey::Item(ItemKey::Number))
        );
        assert_eq!(page_key(scan_codes::ESCAPE), Some(PageKey::Escape));
        assert_eq!(page_key(scan_codes::ENTER), Some(PageKey::Enter));
        assert_eq!(page_key(scan_codes::PAD_0), Some(PageKey::Other));
        assert_eq!(FolderKey::of(0x01), FolderKey::NotEdited);
        assert_eq!(FolderKey::of(0x801).answer(), Some(Answer::Back));
        assert_eq!(FolderKey::of(0x81C).answer(), Some(Answer::Next));
        assert_eq!(FolderKey::of(0x830), FolderKey::Other);
        assert_eq!(FolderKey::of(0x830).answer(), None);
    }

    #[test]
    fn lighting_and_edits() {
        assert!(lit(Some(true), 8));
        assert!(!lit(Some(false), 8));
        assert!(lit(None, 0x17));
        let edits = [false, false, true, false];
        assert_eq!(next_edit(0, 4, |n| edits[n as usize]), (2, true));
        assert_eq!(next_edit(3, 4, |n| edits[n as usize]), (4, false));
        assert_eq!(next_edit(3, 2, |n| edits[n as usize]), (4, false));
    }
}
