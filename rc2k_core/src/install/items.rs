//! The installer's page items under the keys: which item is lit, where the next edit is, and what
//! a key does to a page's highlighted item.

use super::flow::Answer;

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
    /// 0x66.
    Up,
    /// 0x6B.
    Down,
    /// 0x68.
    Left,
    /// 0x69.
    Right,
    /// 2 .. 0xA.
    Number,
}

/// What a key on a page's highlighted item does (`install::page_key`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageKey {
    /// The arrows and the number keys: the item's helpers.
    Item(ItemKey),
    /// Enter (key 0x1C): the item is entered (`EnterWay`).
    Enter,
    /// Escape (key 1): the page is left with the answer back.
    Escape,
    /// Any other key (a screenshot for `SCREENSHOT_KEY`).
    Other,
}

/// The key that takes a screenshot (with screenshots on).
pub const SCREENSHOT_KEY: u8 = 0x52;

/// A key's way: `None` for no key or one of 0x80 and above.
pub fn page_key(key: u8) -> Option<PageKey> {
    if key == 0 || key & 0x80 != 0 {
        return None;
    }
    Some(match key {
        0x66 => PageKey::Item(ItemKey::Up),
        0x6B => PageKey::Item(ItemKey::Down),
        0x68 => PageKey::Item(ItemKey::Left),
        0x69 => PageKey::Item(ItemKey::Right),
        2..=0xA => PageKey::Item(ItemKey::Number),
        0x1C => PageKey::Enter,
        1 => PageKey::Escape,
        _ => PageKey::Other,
    })
}

/// A key on the folder page: with bit 3 of the key's second byte set (an edit's key), Escape
/// leaves with the answer back, Enter with the answer to go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderKey {
    /// Bit 0x800 clear (the folder not being edited): nothing.
    NotEdited,
    /// Escape (key 1).
    Back,
    /// Enter (key 0x1C).
    On,
    /// Any other key: nothing.
    Other,
}

impl FolderKey {
    pub fn of(key: u32) -> FolderKey {
        if key & 0x800 == 0 {
            return FolderKey::NotEdited;
        }
        match key as u8 {
            1 => FolderKey::Back,
            0x1C => FolderKey::On,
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

    #[test]
    fn page_keys() {
        assert_eq!(page_key(0), None);
        assert_eq!(page_key(0x9C), None);
        assert_eq!(page_key(0x66), Some(PageKey::Item(ItemKey::Up)));
        assert_eq!(page_key(0xA), Some(PageKey::Item(ItemKey::Number)));
        assert_eq!(page_key(1), Some(PageKey::Escape));
        assert_eq!(page_key(0x1C), Some(PageKey::Enter));
        assert_eq!(page_key(0x52), Some(PageKey::Other));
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
