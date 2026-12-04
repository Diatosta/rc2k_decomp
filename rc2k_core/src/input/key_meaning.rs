//! What a key means to the text-entry and list screens (the installer's pages and edits, the
//! menus' name entry, the network screens): the one table of key codes the four read, each
//! keeping the meanings it uses and treating the rest as `Other`.

use super::scan_codes;

/// The meaning of a key code on those screens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyMeaning {
    /// Escape.
    Escape,
    /// The main Enter key.
    Enter,
    /// Delete.
    Delete,
    /// Backspace.
    Backspace,
    /// The up arrow.
    Up,
    /// The down arrow.
    Down,
    /// The left arrow.
    Left,
    /// The right arrow.
    Right,
    /// 1 .. 9 on the number row.
    Digit,
    /// Any other key (and no key).
    Other,
}

impl KeyMeaning {
    /// What the scan code `key` means.
    pub fn of(key: u8) -> KeyMeaning {
        match key {
            scan_codes::ESCAPE => KeyMeaning::Escape,
            scan_codes::ENTER => KeyMeaning::Enter,
            scan_codes::DELETE => KeyMeaning::Delete,
            scan_codes::BACKSPACE => KeyMeaning::Backspace,
            scan_codes::UP => KeyMeaning::Up,
            scan_codes::DOWN => KeyMeaning::Down,
            scan_codes::LEFT => KeyMeaning::Left,
            scan_codes::RIGHT => KeyMeaning::Right,
            scan_codes::DIGIT_1..=scan_codes::DIGIT_9 => KeyMeaning::Digit,
            _ => KeyMeaning::Other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meanings() {
        let of = KeyMeaning::of;
        assert_eq!(of(scan_codes::ESCAPE), KeyMeaning::Escape);
        assert_eq!(of(scan_codes::ENTER), KeyMeaning::Enter);
        assert_eq!(of(scan_codes::DELETE), KeyMeaning::Delete);
        assert_eq!(of(scan_codes::BACKSPACE), KeyMeaning::Backspace);
        assert_eq!(of(scan_codes::UP), KeyMeaning::Up);
        assert_eq!(of(scan_codes::DOWN), KeyMeaning::Down);
        assert_eq!(of(scan_codes::LEFT), KeyMeaning::Left);
        assert_eq!(of(scan_codes::RIGHT), KeyMeaning::Right);
    }

    #[test]
    fn digits_are_one_to_nine_only() {
        assert_eq!(KeyMeaning::of(scan_codes::DIGIT_1), KeyMeaning::Digit);
        assert_eq!(KeyMeaning::of(scan_codes::DIGIT_9), KeyMeaning::Digit);
        assert_eq!(KeyMeaning::of(scan_codes::DIGIT_0), KeyMeaning::Other);
        assert_eq!(KeyMeaning::of(scan_codes::PAD_ENTER), KeyMeaning::Other);
        assert_eq!(KeyMeaning::of(0), KeyMeaning::Other);
    }
}
