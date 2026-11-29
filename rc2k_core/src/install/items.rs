//! The installer's page items under the keys: which item is lit, where the next edit is, and what
//! a key does to a page's highlighted item.

use crate::input::key_meaning::KeyMeaning;

/// Whether the highlighted (unmarked) item is lit: an edit being edited
/// (`editing`: its record's bit 0, `None` for any other kind) always, any other while the clock's
/// bit 3 (frame clock less move clock) is clear.
pub fn lit(editing: Option<bool>, clock: u32) -> bool {
    editing == Some(true) || clock & 8 == 0
}

/// From `from` on, the first of `count` items that is an edit (`is_edit`, asked in order), if
/// there is one. The item `from` itself is looked at whatever its number.
pub fn next_edit(from: usize, count: usize, is_edit: impl Fn(usize) -> bool) -> Option<usize> {
    let mut item = from;
    loop {
        if is_edit(item) {
            return Some(item);
        }
        item += 1;
        if count <= item {
            return None;
        }
    }
}

/// One of the arrow keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrow {
    Up,
    Down,
    Left,
    Right,
}

impl Arrow {
    /// The arrow the scan code `key` is, if it is one.
    pub fn of(key: u8) -> Option<Arrow> {
        match KeyMeaning::of(key) {
            KeyMeaning::Up => Some(Arrow::Up),
            KeyMeaning::Down => Some(Arrow::Down),
            KeyMeaning::Left => Some(Arrow::Left),
            KeyMeaning::Right => Some(Arrow::Right),
            _ => None,
        }
    }
}

/// A key pressed on a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// A key by its scan code.
    Scan(u8),
    /// A character typed (`input::typed_text`): it goes into an edit being edited, as the
    /// character itself.
    Typed(u8),
}

impl Key {
    /// The byte the key is looked up by: the scan code, or the character.
    pub fn code(self) -> u8 {
        match self {
            Key::Scan(code) | Key::Typed(code) => code,
        }
    }
}

/// What a key on a page's highlighted item does (`install::page_key`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageKey {
    /// An arrow: the page moves the highlight; the item does nothing.
    Arrow(Arrow),
    /// 1 .. 9 on the number row: nothing.
    Number,
    /// Enter: the item is entered.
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
        KeyMeaning::Up => PageKey::Arrow(Arrow::Up),
        KeyMeaning::Down => PageKey::Arrow(Arrow::Down),
        KeyMeaning::Left => PageKey::Arrow(Arrow::Left),
        KeyMeaning::Right => PageKey::Arrow(Arrow::Right),
        KeyMeaning::Digit => PageKey::Number,
        KeyMeaning::Enter => PageKey::Enter,
        KeyMeaning::Escape => PageKey::Escape,
        _ => PageKey::Other,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::scan_codes;

    #[test]
    fn page_keys() {
        assert_eq!(page_key(0), None);
        assert_eq!(page_key(0x9C), None);
        assert_eq!(page_key(scan_codes::UP), Some(PageKey::Arrow(Arrow::Up)));
        assert_eq!(page_key(scan_codes::DIGIT_9), Some(PageKey::Number));
        assert_eq!(page_key(scan_codes::ESCAPE), Some(PageKey::Escape));
        assert_eq!(page_key(scan_codes::ENTER), Some(PageKey::Enter));
        assert_eq!(page_key(scan_codes::PAD_0), Some(PageKey::Other));
        assert_eq!(Arrow::of(scan_codes::RIGHT), Some(Arrow::Right));
        assert_eq!(Arrow::of(scan_codes::ENTER), None);
        assert_eq!(Key::Scan(0x1C).code(), 0x1C);
        assert_eq!(Key::Typed(b'a').code(), b'a');
    }

    #[test]
    fn lighting_and_edits() {
        assert!(lit(Some(true), 8));
        assert!(!lit(Some(false), 8));
        assert!(lit(None, 0x17));
        let edits = [false, false, true, false];
        assert_eq!(next_edit(0, 4, |n| edits[n]), Some(2));
        assert_eq!(next_edit(3, 4, |n| edits[n]), None);
        assert_eq!(next_edit(3, 2, |n| edits[n]), None);
    }
}
