//! The fonts, 63 font objects of 0x20 bytes (`rc2k_core::strings::text::Font`). Their `palette`s
//! and `glyph_table`s are hung on by `gfx::build_fonts`; the drawing functions take a font by its
//! place (`FontId::addr`). The game's own fonts (the credits' and the race's ..) are a block of
//! `rest`'s. Which font is which is a reading of the callers: a font's `mode` says how it draws (0
//! at x as given, 2 centred, 3 right-aligned or fixed pitch, 4 measuring), its `line_height` the
//! size of the sheet it was built from (10, 21, 23, 27, 13).

use rc2k_core::strings::text::{Font, FontMode};
use std::cell::Cell;

/// The font objects' number.
pub const COUNT: usize = 63;

/// A font object (`rc2k_core::strings::text::Font`), changed in place.
pub struct FontObject(Cell<Font>);

impl FontObject {
    const fn new(mode: FontMode, line_height: i32, palette: u32) -> Self {
        Self::from_font(Font {
            first_char: 32,
            last_char: 255,
            mode,
            flags: rc2k_core::strings::text::FLAG_KERNING,
            spacing: 1,
            line_height,
            y_offset: 0,
            extended_spacing: 6,
            palette,
            glyph_table: 0,
            box_width: 0,
        })
    }

    /// The object made from a font record.
    pub const fn from_font(font: Font) -> Self {
        Self(Cell::new(font))
    }

    pub fn get(&self) -> Font {
        self.0.get()
    }

    pub fn set(&self, font: Font) {
        self.0.set(font);
    }

    /// Pixels from one line to the next, as the drawing sums take it.
    pub fn line_height(&self) -> u32 {
        self.get().line_height as u32
    }

    /// The palette (a counter in the measuring mode).
    pub fn palette(&self) -> u32 {
        self.get().palette
    }

    pub fn set_palette(&self, palette: u32) {
        self.update(|font| font.palette = palette);
    }

    pub fn set_glyph_table(&self, glyph_table: u32) {
        self.update(|font| font.glyph_table = glyph_table);
    }

    /// The box width lines are aligned in.
    pub fn set_box_width(&self, width: u32) {
        self.update(|font| font.box_width = width);
    }

    /// The font changed by `change` (read, changed, written back).
    pub fn update(&self, change: impl FnOnce(&mut Font)) {
        let mut font = self.get();
        change(&mut font);
        self.set(font);
    }
}

/// The font objects.
pub struct FontObjects {
    pub objects: [FontObject; COUNT],
    /// The font a highlighted menu item is drawn with (`text::blend_font`).
    pub blended: FontObject,
}

impl FontObjects {
    /// The font objects (the glyph tables and palettes come with `gfx::build_fonts`; the loading
    /// font's palette is the fonts block's palette sheet from the start).
    pub const fn new() -> Self {
        FontObjects {
            objects: [
                FontObject::new(FontMode::Measure, 10, 0),
                FontObject::new(FontMode::Centre, 10, 0),
                FontObject::new(FontMode::AtX, 10, 0),
                FontObject::new(FontMode::Right, 10, 0),
                FontObject::new(FontMode::Measure, 21, 0),
                FontObject::new(FontMode::Centre, 21, 0),
                FontObject::new(FontMode::AtX, 21, 0),
                FontObject::new(FontMode::Right, 21, 0),
                FontObject::new(FontMode::Centre, 21, 0),
                FontObject::new(FontMode::AtX, 21, 0),
                FontObject::new(FontMode::Right, 21, 0),
                FontObject::new(FontMode::Centre, 21, 0),
                FontObject::new(FontMode::AtX, 21, 0),
                FontObject::new(FontMode::Right, 21, 0),
                FontObject::new(FontMode::Centre, 21, 0),
                FontObject::new(FontMode::AtX, 21, 0),
                FontObject::new(FontMode::Right, 21, 0),
                FontObject::new(FontMode::Centre, 21, 0),
                FontObject::new(FontMode::AtX, 21, 0),
                FontObject::new(FontMode::Right, 21, 0),
                FontObject::new(FontMode::Measure, 23, 0),
                FontObject::new(FontMode::Centre, 23, 0),
                FontObject::new(FontMode::AtX, 23, 0),
                FontObject::new(FontMode::Right, 23, 0),
                FontObject::new(FontMode::Centre, 23, 0),
                FontObject::new(FontMode::AtX, 23, 0),
                FontObject::new(FontMode::Right, 23, 0),
                FontObject::new(FontMode::Centre, 23, 0),
                FontObject::new(FontMode::AtX, 23, 0),
                FontObject::new(FontMode::Right, 23, 0),
                FontObject::new(FontMode::Centre, 23, 0),
                FontObject::new(FontMode::AtX, 23, 0),
                FontObject::new(FontMode::Right, 23, 0),
                FontObject::new(FontMode::Centre, 23, 0),
                FontObject::new(FontMode::AtX, 23, 0),
                FontObject::new(FontMode::Right, 23, 0),
                FontObject::new(FontMode::Measure, 27, 0),
                FontObject::new(FontMode::Centre, 27, 0),
                FontObject::new(FontMode::AtX, 27, 0),
                FontObject::new(FontMode::Right, 27, 0),
                FontObject::new(FontMode::Centre, 27, 0),
                FontObject::new(FontMode::AtX, 27, 0),
                FontObject::new(FontMode::Right, 27, 0),
                FontObject::new(FontMode::Centre, 27, 0),
                FontObject::new(FontMode::AtX, 27, 0),
                FontObject::new(FontMode::Right, 27, 0),
                FontObject::new(FontMode::Centre, 27, 0),
                FontObject::new(FontMode::AtX, 27, 0),
                FontObject::new(FontMode::Right, 27, 0),
                FontObject::new(FontMode::Centre, 27, 0),
                FontObject::new(FontMode::AtX, 27, 0),
                FontObject::new(FontMode::Right, 27, 0),
                FontObject::new(FontMode::Centre, 27, 0),
                FontObject::new(FontMode::AtX, 27, 0),
                FontObject::new(FontMode::Right, 27, 0),
                FontObject::new(FontMode::AtX, 27, 0),
                FontObject::new(FontMode::Right, 27, crate::gfx::glyph_store::SHEET_PLACE),
                FontObject::new(FontMode::Centre, 13, 0),
                FontObject::new(FontMode::AtX, 13, 0),
                FontObject::new(FontMode::Right, 13, 0),
                FontObject::new(FontMode::Centre, 21, 0),
                FontObject::new(FontMode::AtX, 21, 0),
                FontObject::new(FontMode::Right, 21, 0),
            ],
            blended: FontObject::from_font(Font {
                first_char: 0x20,
                last_char: 0xFF,
                mode: FontMode::AtX,
                flags: rc2k_core::strings::text::FLAG_KERNING,
                spacing: 1,
                line_height: 0x1B,
                y_offset: 0,
                extended_spacing: 6,
                palette: 0,
                glyph_table: 0,
                box_width: 0,
            }),
        }
    }
}

/// A font of the block: its number (the object's place less the first's, in 0x20s).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FontId(usize);

impl FontId {
    /// Font number `number` of the block (a constant past the block fails to compile).
    pub const fn numbered(number: usize) -> Self {
        assert!(number < COUNT);
        Self(number)
    }

    /// Font number `number` of the block, if there is one.
    pub fn try_numbered(number: usize) -> Option<Self> {
        (number < COUNT).then_some(Self(number))
    }

    pub fn object(self, typefaces: &'static FontObjects) -> &'static FontObject {
        &typefaces.objects[self.0]
    }

    /// The font's number in the block, as the screens' core keeps a font in a work variable
    /// (`GameScreen::font_value`).
    pub const fn number(self) -> u32 {
        self.0 as u32
    }
}

/// A font the text functions draw and measure with: one of the block's, or the menus' blended font
/// (`FontObjects::blended`). Resolved to the object's cells in one place (`object`).
#[derive(Clone, Copy)]
pub enum FontRef {
    Typeface(FontId),
    /// The menus' blended font.
    Blended,
    /// One of the fonts of `gfx::fonts_store` (the race's: frame rate, tyre change, credits).
    Stored(&'static FontObject),
}

impl From<&'static FontObject> for FontRef {
    fn from(object: &'static FontObject) -> Self {
        FontRef::Stored(object)
    }
}

impl From<FontId> for FontRef {
    fn from(id: FontId) -> Self {
        FontRef::Typeface(id)
    }
}

impl FontRef {
    /// The font object.
    pub fn object(self, typefaces: &'static FontObjects) -> &'static FontObject {
        match self {
            FontRef::Typeface(id) => id.object(typefaces),
            FontRef::Blended => &typefaces.blended,
            FontRef::Stored(object) => object,
        }
    }

    pub fn is_blended(self) -> bool {
        matches!(self, FontRef::Blended)
    }
}

/// A font a table of the game's keeps (a menu item's): the object by number.
pub struct FontCell(Cell<FontId>);

impl FontCell {
    pub const fn new(font: FontId) -> Self {
        Self(Cell::new(font))
    }

    pub fn get(&self) -> FontId {
        self.0.get()
    }

    pub fn set(&self, font: FontId) {
        self.0.set(font);
    }
}

/// The fonts the callers name, by number (what each is for is a reading of its callers).
pub mod fonts {
    use super::FontId;

    /// The small number font (the volume settings' captions, the service area).
    pub const SMALL: FontId = FontId::numbered(1);
    /// Labels and descriptions (the service area, the lap time boxes).
    pub const LABEL: FontId = FontId::numbered(2);
    /// The wide notice font (the installer's and the front end's notices).
    pub const NOTICE: FontId = FontId::numbered(3);
    /// The chat lines.
    pub const CHAT_LINE: FontId = FontId::numbered(4);
    /// A marked (the player's) time.
    pub const MARKED_TIME: FontId = FontId::numbered(11);
    /// A marked name.
    pub const MARKED_NAME: FontId = FontId::numbered(12);
    /// A marked place.
    pub const MARKED_RANK: FontId = FontId::numbered(13);
    /// A time; the credits' centred lines.
    pub const TIME: FontId = FontId::numbered(14);
    /// A name, the plain body font; the chat's input line.
    pub const NAME: FontId = FontId::numbered(15);
    /// A place, a label.
    pub const RANK: FontId = FontId::numbered(16);
    /// The stage panel's heading.
    pub const HEADING: FontId = FontId::numbered(17);
    /// The class ranking's title.
    pub const RANKING_TITLE: FontId = FontId::numbered(18);
    /// The measuring font of the 23-high sheet (the lobby, the stage results).
    pub const MEASURE_23: FontId = FontId::numbered(20);
    /// The lit button font (the connections).
    pub const BUTTON_LIT: FontId = FontId::numbered(21);
    /// The lit centred item.
    pub const CENTRED_LIT: FontId = FontId::numbered(23);
    /// The heading font (the credits' second, the service area's, the lobby's).
    pub const HEADING_23: FontId = FontId::numbered(24);
    /// Values (the credits' fourth, the lobby's names).
    pub const VALUES: FontId = FontId::numbered(25);
    /// Labels, totals (the credits' third, the fastest time).
    pub const LABELS: FontId = FontId::numbered(26);
    /// The plain button font.
    pub const BUTTON: FontId = FontId::numbered(27);
    /// The plain centred item.
    pub const CENTRED_PLAIN: FontId = FontId::numbered(29);
    /// The ready marks.
    pub const READY: FontId = FontId::numbered(31);
    /// The dimmed button font.
    pub const BUTTON_DIM: FontId = FontId::numbered(33);
    /// The font the name editors measure with.
    pub const MEASURE: FontId = FontId::numbered(36);
    /// The installer's links that cannot be chosen.
    pub const INSTALLER_UNUSABLE: FontId = FontId::numbered(49);
    /// The caption font blended towards (`blend_font`).
    pub const CAPTION_B: FontId = FontId::numbered(37);
    /// The stage choice's second look.
    pub const STAGE_ITEM_B: FontId = FontId::numbered(39);
    /// The arcade button's pulse font.
    pub const ARCADE_BUTTON_PULSE: FontId = FontId::numbered(38);
    /// The arcade button font.
    pub const ARCADE_BUTTON: FontId = FontId::numbered(47);
    /// Titles (the credits' first, the leave question).
    pub const TITLE: FontId = FontId::numbered(40);
    /// The lists (names, settings).
    pub const LIST: FontId = FontId::numbered(41);
    /// The lists' size in the red of the marked fonts, drawn from the left (a program's marked list
    /// row).
    pub const LIST_MARKED: FontId = FontId::numbered(38);
    /// The plain item font (back for `enable_item`).
    pub const ITEM_PLAIN: FontId = FontId::numbered(42);
    /// The message box's and installer's text.
    pub const BOX_TEXT: FontId = FontId::numbered(43);
    /// The big heading (the installer's, the lobby's title).
    pub const HEAD: FontId = FontId::numbered(45);
    /// The caption font blended from.
    pub const CAPTION_A: FontId = FontId::numbered(46);
    /// The stage title.
    pub const STAGE_TITLE: FontId = FontId::numbered(48);
    /// The grey item font (`disable_item`).
    pub const ITEM_GREY: FontId = FontId::numbered(51);
    /// The loading font.
    pub const LOADING: FontId = FontId::numbered(56);
    /// The replay viewer's panel fonts.
    pub const PANEL_E: FontId = FontId::numbered(57);
    pub const PANEL_A: FontId = FontId::numbered(58);
    pub const PANEL_C: FontId = FontId::numbered(59);
    /// The sixth panel font (only its palette is set).
    pub const PANEL_F: FontId = FontId::numbered(60);
    pub const PANEL_B: FontId = FontId::numbered(61);
    pub const PANEL_D: FontId = FontId::numbered(62);
}
