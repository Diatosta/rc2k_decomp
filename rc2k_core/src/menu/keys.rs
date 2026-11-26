//! What a key means on a menu. The keys are the game's scan codes as `input::take_key` gives them.

use crate::input::frame::SCREENSHOT_KEY;
use crate::input::scan_codes;

/// What a key means to the screen loop (`handle_keys`' answers 1, 2, 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    /// Nothing for the caller to do.
    Nothing = 1,
    Escape = 2,
    Enter = 3,
}

/// What the last key looked at was, as the menus' sound variable keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuSound {
    /// Any key looked at that was not Enter.
    None,
    /// Enter was pressed: the highlighted item's action runs.
    Enter,
}

impl MenuSound {
    const NONE_CODE: u32 = 0x6F;
    const ENTER_CODE: u32 = 0x14D;

    /// The value the menus' sound variable holds.
    pub const fn code(self) -> u32 {
        match self {
            MenuSound::None => Self::NONE_CODE,
            MenuSound::Enter => Self::ENTER_CODE,
        }
    }

    pub const fn from_code(code: u32) -> MenuSound {
        if code == Self::ENTER_CODE {
            MenuSound::Enter
        } else {
            MenuSound::None
        }
    }
}

/// The menu's sound Enter plays.
pub const ENTER_CLICK: u32 = 2;

/// The key the menus ignore (a button standing in for "any key" sends it).
pub const IGNORED: u8 = scan_codes::LEFT_ALT;

/// The cheats' bit (bit 14) that lets the T key add time, and the time it adds to the service's
/// budget.
pub(crate) const ADD_TIME_BIT: u32 = 14;
pub const ADDED_TIME: u32 = 60;

/// A highlight move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Up,
    Down,
    Right,
    Left,
}

/// What a key does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// No key: nothing.
    NoKey,
    /// The ignored key (left Alt): nothing (after the yes / no handling).
    Ignored,
    /// Escape: `LoopFlags.leave_screen`, `DrawWork.escape_pressed` and `CaptionTables.left_by_key`
    /// 1; answer 2.
    Escape,
    /// Enter: the sound 0x14D, the key's time, the skip-name-entry flag from the key code's
    /// second byte, the click; answer 3.
    Enter,
    /// The key's time, then one of the four highlight moves.
    Move(Move),
    /// The key's time, then a screenshot (the screenshot key).
    Screenshot,
    /// The key's time, then `LoopFlags.toggle` turned over (the D key).
    Toggle,
    /// The key's time, then 60 added to the service's budget (the T key with the cheat).
    AddTime,
    /// The key's time only.
    Other,
}

/// The keys are not looked at while an item is edited (`MenuState.service_ui.box_shown` 1) or with
/// `ControlsScreen.learning` 1 (`keys_off` asked only when not editing).
pub fn keys_off(editing: bool, keys_off: impl FnOnce() -> u32) -> bool {
    editing || keys_off() == 1
}

/// The action of `key` (`cheats` asked only for the T key).
pub fn action(key: u8, cheats: impl FnOnce() -> u32) -> Action {
    match key {
        0 => Action::NoKey,
        IGNORED => Action::Ignored,
        scan_codes::ESCAPE => Action::Escape,
        scan_codes::ENTER => Action::Enter,
        scan_codes::UP => Action::Move(Move::Up),
        scan_codes::DOWN => Action::Move(Move::Down),
        scan_codes::RIGHT => Action::Move(Move::Right),
        scan_codes::LEFT => Action::Move(Move::Left),
        SCREENSHOT_KEY => Action::Screenshot,
        scan_codes::D => Action::Toggle,
        scan_codes::T if cheats() >> ADD_TIME_BIT & 1 != 0 => Action::AddTime,
        _ => Action::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions() {
        assert!(keys_off(true, || unreachable!()));
        assert!(keys_off(false, || 1));
        assert!(!keys_off(false, || 0));
        assert_eq!(action(0, || unreachable!()), Action::NoKey);
        assert_eq!(
            action(scan_codes::LEFT_ALT, || unreachable!()),
            Action::Ignored
        );
        assert_eq!(
            action(scan_codes::ESCAPE, || unreachable!()),
            Action::Escape
        );
        assert_eq!(action(scan_codes::ENTER, || unreachable!()), Action::Enter);
        assert_eq!(
            action(scan_codes::LEFT, || unreachable!()),
            Action::Move(Move::Left)
        );
        assert_eq!(action(scan_codes::T, || 1 << 14), Action::AddTime);
        assert_eq!(action(scan_codes::T, || !(1 << 14)), Action::Other);
        assert_eq!(action(scan_codes::B, || unreachable!()), Action::Other);
    }
}
