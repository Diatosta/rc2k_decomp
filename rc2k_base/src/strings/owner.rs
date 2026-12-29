//! The strings' owned state: the text buffer, the keyboard tables, the language and the lexicon in
//! one struct, handed by reference to the code that uses them.

use std::cell::{Ref, RefCell, RefMut};

use crate::memory::plain_buffer::PlainBuffer;
use crate::strings::format_seal_code::SEAL_TEXT_LEN;
use crate::strings::lexicon_memory::{EMPTY_MESSAGE_LEN, LexiconMemory, WORK_LEN};
use crate::strings::locale::{LOCALE_INIT, LOCALE_LEN, PLAIN_LETTERS_INIT};
use crate::strings::string_table::LEXICON_ROOM;
use crate::strings::text_buffer::TextBuffer;

/// The text buffer and the font blend mode.
pub struct Text {
    pub buffer: TextBuffer,
    /// The seal code's text (`format_seal_code`).
    pub seal_text: PlainBuffer<SEAL_TEXT_LEN>,
}

impl Default for Text {
    fn default() -> Self {
        Self::new()
    }
}

impl Text {
    pub const fn new() -> Self {
        Text {
            buffer: TextBuffer::new(),
            seal_text: PlainBuffer::new([0; SEAL_TEXT_LEN]),
        }
    }
}

/// The language and keyboard tables.
pub struct Language {
    /// The `.loc` file's 0x30 bytes.
    pub locale: PlainBuffer<LOCALE_LEN>,
    /// The plain-letters table.
    pub plain_letters: PlainBuffer<256>,
    /// The built-in own texts of the language (`language::own_texts`); none: English.
    pub own: std::sync::RwLock<Option<&'static rc2k_core::strings::own::File>>,
}

impl Default for Language {
    fn default() -> Self {
        Self::new()
    }
}

impl Language {
    pub const fn new() -> Self {
        Language {
            locale: PlainBuffer::new(LOCALE_INIT),
            plain_letters: PlainBuffer::new(PLAIN_LETTERS_INIT),
            own: std::sync::RwLock::new(None),
        }
    }
}

/// The lexicon compiler's memory.
pub struct Lexicon {
    /// The work variables.
    pub work: PlainBuffer<WORK_LEN>,
    pub memory: LexiconMemory,
    /// The record all empty messages share.
    pub empty_message: PlainBuffer<EMPTY_MESSAGE_LEN>,
    /// The lexicon's room: where `language::compile_lexicon` puts the table.
    pub room: PlainBuffer<LEXICON_ROOM>,
    /// The finished table as the core reads it: a copy of the room, made once its bytes are written
    /// (`string_table::publish`). Readers never see the room itself, so a text being looked up
    /// cannot meet a language being loaded.
    pub published: std::sync::RwLock<Option<&'static [u8]>>,
}

impl Default for Lexicon {
    fn default() -> Self {
        Self::new()
    }
}

impl Lexicon {
    pub const fn new() -> Self {
        Lexicon {
            work: PlainBuffer::new([0; WORK_LEN]),
            memory: LexiconMemory::new(),
            empty_message: PlainBuffer::new([0; EMPTY_MESSAGE_LEN]),
            room: PlainBuffer::new([0; LEXICON_ROOM]),
            published: std::sync::RwLock::new(None),
        }
    }
}

/// The number of drivers that can have another name.
pub const DRIVERS: usize = 180;
/// The driver names' block: a pointer a driver (`NAMES_LEN` bytes), then the pool of names: room
/// for every driver's name at its full length with its end mark (the original's block held about
/// 130 such names, and a file with more ended the game as it started).
pub const NAMES_LEN: usize = DRIVERS * 4;
pub const POOL_ROOM: usize = DRIVERS * (rc2k_core::files::settings::NAME_MAX + 1);
/// The names block's length.
pub(super) const NAMES_SIZE: usize = NAMES_LEN + POOL_ROOM;

/// The driver names' work areas (`settings::read_driver_names`).
pub struct Drivers {
    /// The key, made in place (8 bytes).
    pub key: PlainBuffer<8>,
    pub names: PlainBuffer<NAMES_SIZE>,
}

impl Default for Drivers {
    fn default() -> Self {
        Self::new()
    }
}

impl Drivers {
    pub const fn new() -> Self {
        Drivers {
            key: PlainBuffer::new(*b"name000\0"),
            names: PlainBuffer::new([0; NAMES_SIZE]),
        }
    }
}

/// The strings' own settings, plain values the game's thread alone reads and writes (each borrow
/// lasts one statement).
#[derive(Clone, rc2k_derive::PlainRecord)]
pub struct StringsSettings {
    /// The font blend mode (the setting `textflashmode`): 0 = no palette is made, 2 = eased. Starts
    /// at 3.
    pub blend_mode: u32,
    /// 1 = a time is always written with its hours (0 at the start); the network's lobby sets it
    /// for a while.
    pub show_hours: u32,
    /// 0 = imperial (Fahrenheit, miles) and non-zero = metric (0 at the start). Set by the language
    /// (`language::load_language`) and player 1's choice (`menu::take_player1_units`, `menu::options_loop`).
    pub units: u32,
    /// 1 or more (signed) to recompile on the numpad plus key: a `var\ral.cfg` setting, 0 unless set.
    pub recompile_level: u32,
}

pub struct Strings {
    pub settings: RefCell<StringsSettings>,
    pub text: Text,
    pub language: Language,
    pub lexicon: Lexicon,
    pub drivers: Drivers,
}

impl Default for Strings {
    fn default() -> Self {
        Self::new()
    }
}

impl Strings {
    /// The state at start-up: every store in its first state.
    pub const fn new() -> Self {
        Self {
            settings: RefCell::new(StringsSettings {
                blend_mode: 3,
                show_hours: 0,
                units: 0,
                recompile_level: 0,
            }),
            text: Text::new(),
            language: Language::new(),
            lexicon: Lexicon::new(),
            drivers: Drivers::new(),
        }
    }
}

impl Strings {
    /// The settings, to read: no write borrow may be held.
    pub fn settings(&self) -> Ref<'_, StringsSettings> {
        self.settings.borrow()
    }

    /// The settings, to write: no other borrow may be held.
    pub fn settings_mut(&self) -> RefMut<'_, StringsSettings> {
        self.settings.borrow_mut()
    }
}
