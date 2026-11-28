//! The game's key codes: what `input::take_key` gives and what the per-key state tables
//! (`keys_down`, `keys_now`, `keys_pressed`) are indexed by. A PC keyboard's scan codes
//! (1 .. 0x58), and 0x60 .. 0x7A for the extended keys (arrows, the editing block, the right-hand
//! modifiers, the Windows keys and the menu key). 0 is no key.

/// What `take_key` gives when no key was pressed.
pub const NO_KEY: u8 = 0;
/// The escape key.
pub const ESCAPE: u8 = 0x01;
/// 1 on the number row; 2 .. 9 follow.
pub const DIGIT_1: u8 = 0x02;
/// 9 on the number row.
pub const DIGIT_9: u8 = 0x0A;
/// 0 on the number row.
pub const DIGIT_0: u8 = 0x0B;
pub const MINUS: u8 = 0x0C;
pub const EQUALS: u8 = 0x0D;
pub const BACKSPACE: u8 = 0x0E;
pub const TAB: u8 = 0x0F;
pub const Q: u8 = 0x10;
pub const W: u8 = 0x11;
pub const E: u8 = 0x12;
pub const R: u8 = 0x13;
pub const T: u8 = 0x14;
pub const Y: u8 = 0x15;
pub const U: u8 = 0x16;
pub const I: u8 = 0x17;
pub const O: u8 = 0x18;
pub const P: u8 = 0x19;
pub const LEFT_BRACKET: u8 = 0x1A;
pub const RIGHT_BRACKET: u8 = 0x1B;
/// The main Enter key.
pub const ENTER: u8 = 0x1C;
pub const LEFT_CTRL: u8 = 0x1D;
pub const A: u8 = 0x1E;
pub const S: u8 = 0x1F;
pub const D: u8 = 0x20;
pub const F: u8 = 0x21;
pub const G: u8 = 0x22;
pub const H: u8 = 0x23;
pub const J: u8 = 0x24;
pub const K: u8 = 0x25;
pub const L: u8 = 0x26;
pub const SEMICOLON: u8 = 0x27;
pub const APOSTROPHE: u8 = 0x28;
pub const GRAVE: u8 = 0x29;
pub const LEFT_SHIFT: u8 = 0x2A;
pub const BACKSLASH: u8 = 0x2B;
pub const Z: u8 = 0x2C;
pub const X: u8 = 0x2D;
pub const C: u8 = 0x2E;
pub const V: u8 = 0x2F;
pub const B: u8 = 0x30;
pub const N: u8 = 0x31;
pub const M: u8 = 0x32;
pub const COMMA: u8 = 0x33;
pub const PERIOD: u8 = 0x34;
pub const SLASH: u8 = 0x35;
pub const RIGHT_SHIFT: u8 = 0x36;
pub const PAD_MULTIPLY: u8 = 0x37;
pub const LEFT_ALT: u8 = 0x38;
pub const SPACE: u8 = 0x39;
pub const CAPS_LOCK: u8 = 0x3A;
pub const F1: u8 = 0x3B;
pub const F2: u8 = 0x3C;
pub const F3: u8 = 0x3D;
pub const F4: u8 = 0x3E;
pub const F5: u8 = 0x3F;
pub const F6: u8 = 0x40;
pub const F7: u8 = 0x41;
pub const F8: u8 = 0x42;
pub const F9: u8 = 0x43;
pub const F10: u8 = 0x44;
pub const NUM_LOCK: u8 = 0x45;
pub const SCROLL_LOCK: u8 = 0x46;
pub const PAD_7: u8 = 0x47;
pub const PAD_8: u8 = 0x48;
pub const PAD_9: u8 = 0x49;
pub const PAD_MINUS: u8 = 0x4A;
pub const PAD_4: u8 = 0x4B;
pub const PAD_5: u8 = 0x4C;
pub const PAD_6: u8 = 0x4D;
pub const PAD_PLUS: u8 = 0x4E;
pub const PAD_1: u8 = 0x4F;
pub const PAD_2: u8 = 0x50;
pub const PAD_3: u8 = 0x51;
pub const PAD_0: u8 = 0x52;
pub const PAD_PERIOD: u8 = 0x53;
/// Print Screen (SysRq).
pub const PRINT_SCREEN: u8 = 0x54;
/// The extra key beside the left shift key.
pub const BESIDE_LEFT_SHIFT: u8 = 0x56;
pub const F11: u8 = 0x57;
pub const F12: u8 = 0x58;
pub const PAD_ENTER: u8 = 0x60;
pub const RIGHT_CTRL: u8 = 0x61;
pub const PAD_DIVIDE: u8 = 0x62;
/// The right Alt key (AltGr).
pub const RIGHT_ALT: u8 = 0x64;
pub const HOME: u8 = 0x65;
pub const UP: u8 = 0x66;
pub const PAGE_UP: u8 = 0x67;
pub const LEFT: u8 = 0x68;
pub const RIGHT: u8 = 0x69;
pub const END: u8 = 0x6A;
pub const DOWN: u8 = 0x6B;
pub const PAGE_DOWN: u8 = 0x6C;
pub const INSERT: u8 = 0x6D;
pub const DELETE: u8 = 0x6E;
pub const LEFT_WINDOWS: u8 = 0x78;
pub const RIGHT_WINDOWS: u8 = 0x79;
/// The context-menu key.
pub const MENU: u8 = 0x7A;
