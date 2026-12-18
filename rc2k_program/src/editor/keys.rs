//! The keys a mode's tools and commands may take, and the ones the editor keeps for itself.
//!
//! A [`Key`] is a letter, a digit or a function key, with Shift, Ctrl and Alt as it needs. A key
//! the editor keeps ([`reserved_by`] says which and why) stops the program at its start, as does
//! one key on two tools or commands of a mode.
//!
//! ```
//! use rc2k_program::editor::keys::{CTRL, Key, KeyCode, reserved_by};
//!
//! // J alone, and Ctrl+K.
//! let put = Key::plain(b'J');
//! let rename = Key::with(KeyCode::Char(b'K'), CTRL);
//! assert_eq!(rename.name(), "Ctrl+K");
//! assert_eq!(reserved_by(&put), None);
//! // S alone is one of the editor's camera keys.
//! assert!(reserved_by(&Key::plain(b'S')).is_some());
//! ```

use crate::block::Fields;
use crate::wire::Out;

/// A key without its modifiers: a letter or a digit, or a function key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum KeyCode {
    /// A letter, as its upper-case ASCII byte (`b'J'`), or a digit (`b'7'`).
    Char(u8),
    /// F1 to F12.
    Function(u8),
}

/// The modifier bit of Shift, in [`Key::modifiers`] and in what a click or a command is told
/// ([`ClickIn::modifiers`](super::calls::ClickIn::modifiers)).
pub const SHIFT: u8 = 1;
/// The modifier bit of Ctrl.
pub const CTRL: u8 = 2;
/// The modifier bit of Alt.
pub const ALT: u8 = 4;
const ALL_MODIFIERS: u8 = SHIFT | CTRL | ALT;

/// A key with its modifiers: what a tool or a command is taken by. The key is pressed with exactly
/// these modifiers held.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    /// The key.
    pub code: KeyCode,
    /// The modifiers held: [`SHIFT`], [`CTRL`] and [`ALT`], or-ed together; 0 for none.
    pub modifiers: u8,
}

impl Key {
    /// The letter or digit `c` (`b'J'`, `b'7'`) with no modifier.
    pub const fn plain(c: u8) -> Key {
        Key {
            code: KeyCode::Char(c),
            modifiers: 0,
        }
    }

    /// The key `code` with the `modifiers` bits.
    pub const fn with(code: KeyCode, modifiers: u8) -> Key {
        Key { code, modifiers }
    }

    /// Whether the key is one a tool or a command may name: an upper-case letter, a digit or F1
    /// to F12, with no modifier bits but the three. Another key stops the program at its start.
    pub const fn is_valid(&self) -> bool {
        let code = match self.code {
            KeyCode::Char(c) => c.is_ascii_uppercase() || c.is_ascii_digit(),
            KeyCode::Function(n) => n >= 1 && n <= 12,
        };
        code && self.modifiers & !ALL_MODIFIERS == 0
    }

    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        match self.code {
            KeyCode::Char(c) => out.u8(0).u8(c),
            KeyCode::Function(n) => out.u8(1).u8(n),
        };
        out.u8(self.modifiers);
    }

    /// Reads a key; refused (`None`) when it is not a valid one.
    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<Key> {
        let kind = f.u8()?;
        let value = f.u8()?;
        let modifiers = f.u8()?;
        let code = match kind {
            0 => KeyCode::Char(value),
            1 => KeyCode::Function(value),
            _ => return None,
        };
        let key = Key { code, modifiers };
        key.is_valid().then_some(key)
    }

    /// What the key is called on the screen: `Ctrl+Shift+J`, `F4`.
    pub fn name(&self) -> alloc::string::String {
        use alloc::string::String;
        let mut name = String::new();
        for (bit, word) in [(CTRL, "Ctrl+"), (ALT, "Alt+"), (SHIFT, "Shift+")] {
            if self.modifiers & bit != 0 {
                name.push_str(word);
            }
        }
        match self.code {
            KeyCode::Char(c) => name.push(char::from(c)),
            KeyCode::Function(n) => {
                name.push('F');
                name.push_str(&alloc::format!("{n}"));
            }
        }
        name
    }
}

// The function keys the game's own windows use, F2, which the editor puts the cursor in the
// chosen road point's box with, F3, which shows the editor's second view (Shift+F3 swaps it with
// the main view), and F4, which opens the editor's outliner.
const RESERVED_FUNCTION_KEYS: [u8; 8] = [1, 2, 3, 4, 9, 10, 11, 12];
// The function keys the editor's workspaces take.
const WORKSPACE_FUNCTION_KEYS: [u8; 4] = [5, 6, 7, 8];
/// The letters the editor keeps when pressed alone or with Shift: its own keys (select, move, camera, grab and its axes, hide, the
/// gaps, the overlaps and the overlays shown, ...), with no modifier but Shift. L lays the
/// reference picture from above, F frames the picked faces (the camera goes in front of them) and
/// K opens the texture browser.
pub const RESERVED_LETTERS: &[u8] = b"WASDQECMRTNGHXYZVBOILFK";
/// The digits the editor keeps when pressed alone or with Shift: its own tool keys (Move, Face,
/// Object, Lines, Sculpt).
pub const RESERVED_DIGITS: &[u8] = b"12345";
/// The letters the editor keeps with Ctrl (save, undo, redo, close, find, copy a picture, extrude,
/// duplicate).
/// Ctrl+0 (the interface at its usual size) is kept too: the other interface keys (Ctrl and plus or
/// minus) are not keys a mod can name. Nor can a mod name the command palette's key (Ctrl+Space):
/// `KeyCode` has letters, digits and function keys only.
/// Ctrl+J (merge) is not one: like P, the editor gives it to a mode that has a command on it.
pub const RESERVED_CTRL_LETTERS: &[u8] = b"SZYWFTED";

/// What in the game keeps the key, in words ("the editor's own keys"), or `None` when a tool or a
/// command of a mode may take it. Besides the letters and digits above, the editor keeps every
/// function key (F1 to F4 and F9 to F12 for its windows, F5 to F8 for its workspaces), Ctrl+0,
/// Alt+H and Alt+A. P and Ctrl+J are the editor's too, but a mode that puts a command on one of
/// them has it while the mode is open.
pub fn reserved_by(key: &Key) -> Option<&'static str> {
    match key.code {
        KeyCode::Function(n) if WORKSPACE_FUNCTION_KEYS.contains(&n) => {
            Some("the editor's workspaces")
        }
        KeyCode::Function(n) => RESERVED_FUNCTION_KEYS.contains(&n).then_some(match n {
            2 => "the editor's point box",
            3 => "the editor's second view",
            4 => "the editor's outliner",
            _ => "the game's windows",
        }),
        KeyCode::Char(c) => {
            let ctrl = key.modifiers & CTRL != 0;
            let alt = key.modifiers & ALT != 0;
            if ctrl && RESERVED_CTRL_LETTERS.contains(&c) {
                Some("the editor's file and history keys")
            } else if ctrl && c == b'0' {
                Some("the editor's interface size keys")
            } else if alt && c == b'H' {
                Some("the editor's show-hidden key")
            } else if alt && c == b'A' {
                // Alt+A lets go of everything picked.
                Some("the editor's select-nothing key")
            } else if !ctrl && !alt && RESERVED_LETTERS.contains(&c) {
                Some("the editor's own keys")
            } else if !ctrl && !alt && RESERVED_DIGITS.contains(&c) {
                Some("the editor's tool keys")
            } else {
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_round_trip_and_bad_ones_are_refused() {
        for key in [
            Key::plain(b'J'),
            Key::with(KeyCode::Char(b'J'), CTRL),
            Key::with(KeyCode::Function(4), SHIFT | ALT),
            Key::plain(b'7'),
        ] {
            let mut out = Out::new(1);
            key.write(&mut out);
            let bytes = out.finish().unwrap();
            let mut rec = crate::wire::Rec::open(&bytes).unwrap();
            assert_eq!(Key::read(&mut rec.fields), Some(key));
        }
        for bad in [
            [0u8, b'a', 0],
            // The palette's key, Ctrl+Space, cannot be named.
            [0, b' ', 2],
            [0, b'-', 0],
            [0, b'A', 8],
            [1, 0, 0],
            [1, 13, 0],
            [2, 1, 0],
        ] {
            assert_eq!(Key::read(&mut Fields::new(&bad)), None, "{bad:?}");
        }
        assert_eq!(Key::read(&mut Fields::new(&[0, b'A'])), None);
    }

    #[test]
    fn the_editors_keys_are_reserved_and_the_rest_free() {
        assert!(reserved_by(&Key::plain(b'G')).is_some());
        assert!(reserved_by(&Key::with(KeyCode::Char(b'G'), SHIFT)).is_some());
        assert!(reserved_by(&Key::with(KeyCode::Char(b'S'), CTRL)).is_some());
        assert!(reserved_by(&Key::with(KeyCode::Char(b'H'), ALT)).is_some());
        assert!(reserved_by(&Key::with(KeyCode::Char(b'A'), ALT)).is_some());
        assert!(reserved_by(&Key::with(KeyCode::Char(b'A'), ALT | SHIFT)).is_some());
        assert!(reserved_by(&Key::with(KeyCode::Char(b'B'), ALT)).is_none());
        // L (the picture from above), F (frame) and K (the texture browser).
        for taken in *b"LFK" {
            assert!(reserved_by(&Key::plain(taken)).is_some(), "{taken}");
            assert!(reserved_by(&Key::with(KeyCode::Char(taken), SHIFT)).is_some());
        }
        assert!(reserved_by(&Key::plain(b'2')).is_some());
        assert!(reserved_by(&Key::plain(b'I')).is_some());
        assert!(reserved_by(&Key::with(KeyCode::Function(1), 0)).is_some());
        assert!(reserved_by(&Key::with(KeyCode::Function(2), 0)).is_some());
        assert!(reserved_by(&Key::with(KeyCode::Function(12), 0)).is_some());
        assert!(reserved_by(&Key::with(KeyCode::Function(3), 0)).is_some());
        assert!(reserved_by(&Key::with(KeyCode::Function(3), SHIFT)).is_some());
        assert!(reserved_by(&Key::with(KeyCode::Char(b'J'), CTRL)).is_none());
        assert!(reserved_by(&Key::plain(b'J')).is_none());
        // The Lines and Sculpt tools, the gaps, the overlaps, the overlays, Copy picture.
        for taken in *b"45VBO" {
            assert!(reserved_by(&Key::plain(taken)).is_some(), "{taken}");
        }
        assert!(reserved_by(&Key::with(KeyCode::Char(b'T'), CTRL)).is_some());
        assert!(reserved_by(&Key::with(KeyCode::Char(b'0'), CTRL)).is_some());
        assert!(reserved_by(&Key::with(KeyCode::Char(b'1'), CTRL)).is_none());
        assert!(reserved_by(&Key::plain(b'6')).is_none());
        assert!(reserved_by(&Key::plain(b'P')).is_none());
        assert!(reserved_by(&Key::with(KeyCode::Char(b'G'), CTRL)).is_none());
        assert_eq!(
            reserved_by(&Key::with(KeyCode::Function(3), 0)),
            Some("the editor's second view")
        );
        assert_eq!(
            reserved_by(&Key::with(KeyCode::Function(4), 0)),
            Some("the editor's outliner")
        );
        // F5 to F8 put workspaces on.
        for n in 5..=8 {
            assert_eq!(
                reserved_by(&Key::with(KeyCode::Function(n), 0)),
                Some("the editor's workspaces")
            );
        }
        assert_eq!(
            Key::with(KeyCode::Char(b'J'), CTRL | SHIFT).name(),
            "Ctrl+Shift+J"
        );
        assert_eq!(Key::with(KeyCode::Function(4), 0).name(), "F4");
    }
}
