//! Pictures in a HUD drawing: which picture a [`DrawCmd::Picture`] draws, and the pixels a
//! program reads, paints and hands to the game.
//!
//! A HUD piece draws three sorts of picture, named by a [`PictureRef`]:
//!
//! - **a file of the mod** ([`PictureRef::File`]): a PNG in the mod's `programs/` folder. The
//!   game reads it once, the first time it is drawn, and keeps it;
//! - **a picture of the game's own HUD** ([`PictureRef::Game`], [`GamePicture`]): its dial, its
//!   map frame, its digits;
//! - **a picture the program made** ([`PictureRef::Made`]): pixels the program handed the game
//!   with [`guest::make_picture`], for a picture that depends on the race (a dial with the
//!   scale of the car in use).
//!
//! # Making a picture
//!
//! A made picture is a [`Pixels`]: a width, a height and four bytes for each pixel (red, green,
//! blue, alpha). A program builds one from nothing ([`Pixels::new`]) or starts from a PNG of the
//! mod ([`guest::read_picture`]), paints on it ([`Pixels::set_pixel`],
//! [`Pixels::blend_pixel`], [`Pixels::draw`]; words in a font of the mod with
//! [`guest::text_pixels`]) and hands it over:
//!
//! ```no_run
//! # #[cfg(feature = "guest")] {
//! use rc2k_program::guest;
//! use rc2k_program::picture::PictureRef;
//!
//! // The mod's own dial, as pixels.
//! let mut dial = guest::read_picture("programs/dial.png")?;
//! // A red dot in its middle.
//! let (x, y) = (dial.width as i32 / 2, dial.height as i32 / 2);
//! dial.set_pixel(x, y, [255, 0, 0, 255]);
//! // The game keeps the pixels and gives the picture's id.
//! let id = guest::make_picture(&dial)?;
//! // A drawing names it like any other picture.
//! let picture = PictureRef::Made(id);
//! # let _ = picture;
//! # }
//! # Ok::<(), rc2k_program::error::Error>(())
//! ```
//!
//! A program may make, replace ([`guest::replace_picture`]) and drop
//! ([`guest::drop_picture`]) pictures in any handler, during a race too. The id stays the same
//! when a picture is replaced, so the drawing does not change.
//!
//! # Limits
//!
//! - A picture, read or made, is at most [`MAX_PICTURE_SIDE`] pixels a side; a PNG file at most
//!   [`MAX_PICTURE_FILE_BYTES`] bytes.
//! - A mod holds at most [`MAX_PICTURES_HELD`] made pictures at once, of at most
//!   [`MAX_PICTURE_BYTES_HELD`] bytes of pixels together. Dropping a picture frees its room at
//!   once: a program may make and drop as many as it likes over time.
//! - A mod's drawings name at most [`MAX_PICTURE_FILES`] different PNG files and
//!   [`MAX_FONT_FILES`] font files.
//! - The game brings at most [`MAX_PICTURE_UPLOAD_BYTES_PER_FRAME`] bytes of new pixels to the
//!   screen's memory in one frame. A picture past that waits for the next frame (one picture
//!   always goes, however large): until then a replaced picture shows as it was and a new one
//!   is not drawn. Handing the same pixels again costs nothing: the game sees they did not
//!   change.
//! - The time a program spends painting counts as the handler's own
//!   ([`HUD_FUEL_PER_CALL`] in a HUD handler, with the piece's reserve of
//!   [`HUD_FUEL_RESERVE`] for a call that has more to do once in a while).
//!
//! A file of a mod is only data to the game. It is read with the checks of every picture the
//! game reads, and a file that is too large, is not a PNG or does not decode is refused in
//! words in the game's log (`rc2k.log`), with [`Error::BadArgument`] or [`Error::TooBig`] for
//! the program.
//!
//! [`DrawCmd::Picture`]: crate::draw::DrawCmd::Picture
//! [`guest::make_picture`]: crate::guest::make_picture
//! [`guest::replace_picture`]: crate::guest::replace_picture
//! [`guest::drop_picture`]: crate::guest::drop_picture
//! [`guest::read_picture`]: crate::guest::read_picture
//! [`guest::text_pixels`]: crate::guest::text_pixels
//! [`MAX_PICTURE_SIDE`]: crate::limits::MAX_PICTURE_SIDE
//! [`MAX_PICTURE_FILE_BYTES`]: crate::limits::MAX_PICTURE_FILE_BYTES
//! [`MAX_PICTURES_HELD`]: crate::limits::MAX_PICTURES_HELD
//! [`MAX_PICTURE_BYTES_HELD`]: crate::limits::MAX_PICTURE_BYTES_HELD
//! [`MAX_PICTURE_FILES`]: crate::limits::MAX_PICTURE_FILES
//! [`MAX_FONT_FILES`]: crate::limits::MAX_FONT_FILES
//! [`MAX_PICTURE_UPLOAD_BYTES_PER_FRAME`]: crate::limits::MAX_PICTURE_UPLOAD_BYTES_PER_FRAME
//! [`HUD_FUEL_PER_CALL`]: crate::limits::HUD_FUEL_PER_CALL
//! [`HUD_FUEL_RESERVE`]: crate::limits::HUD_FUEL_RESERVE
//! [`Error::BadArgument`]: crate::error::Error::BadArgument
//! [`Error::TooBig`]: crate::error::Error::TooBig

use crate::block::Fields;
use crate::draw::Rgba;
use crate::limits::MAX_PICTURE_SIDE;
use crate::wire::Out;
use alloc::string::String;
use alloc::vec::Vec;

/// The bytes of one pixel: red, green, blue, alpha.
pub const BYTES_PER_PIXEL: usize = 4;

/// The id of a picture a program made ([`guest::make_picture`](crate::guest::make_picture)).
///
/// The game gives it; a program keeps it to draw the picture ([`PictureRef::Made`]), to replace
/// its pixels and to drop it. An id means nothing after its picture is dropped or the program
/// is started anew (a program's `init` runs again: it makes its pictures again).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PictureId(pub(crate) u32);

impl PictureId {
    /// The id as the number the game and a program write to each other.
    #[doc(hidden)]
    pub const fn number(self) -> u32 {
        self.0
    }

    /// The id a written number stands for.
    #[doc(hidden)]
    pub const fn from_number(number: u32) -> PictureId {
        PictureId(number)
    }
}

/// A picture of the game's own HUD, for [`PictureRef::Game`].
///
/// The sizes are the pictures' own, in pixels of the game's HUD sheets; a
/// [`DrawCmd::Picture`](crate::draw::DrawCmd::Picture) whose `rect` has the same numbers as
/// units draws the picture at the size the game draws it with one player on the screen.
///
/// | Picture | Pixels (w by h) | Is |
/// | --- | --- | --- |
/// | [`RevDial`](GamePicture::RevDial) | 128 by 128 | the face of the rev counter |
/// | [`RevDialLow`](GamePicture::RevDialLow) | 128 by 128 | the face the game gives a car whose engine tops at 7000 revs a minute or less |
/// | [`MapFrame`](GamePicture::MapFrame) | 126 by 128 | the ring round the map |
/// | [`MapMarker`](GamePicture::MapMarker) | 14 by 14 | the round marker of another car on the map (white: tint it) |
/// | [`Map`](GamePicture::Map) | 128 by 128 | the map round the viewed car, north up ([`RaceMap::window`](crate::hud::RaceMap::window) says which part of the map it is) |
/// | [`GearFrame`](GamePicture::GearFrame) | 46 by 60 | the frame the gear sits in |
/// | [`Gear`](GamePicture::Gear) | 30 by 44 | the red digit or letter of a gear |
/// | [`Stopwatch`](GamePicture::Stopwatch) | 24 by 34 | the stopwatch beside the stage time |
/// | [`Digit`](GamePicture::Digit) | 19 by 15 | a digit of the stage time and the speed |
/// | [`DigitColon`](GamePicture::DigitColon), [`DigitPoint`](GamePicture::DigitPoint) | 8 by 15 | the `:` and the `.` of the stage time |
/// | [`PaceNote`](GamePicture::PaceNote) | 32 to 56 by 58 | the sign of a pace note |
///
/// The game's needle is not a picture: the game draws it as a white shape. A piece that wants
/// one draws a [`DrawCmd::Poly`](crate::draw::DrawCmd::Poly) or a turned picture of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum GamePicture {
    /// The face of the rev counter: the dial most cars have.
    RevDial,
    /// The other face of the rev counter, which the game gives a car whose engine tops at 7000
    /// revs a minute or less.
    RevDialLow,
    /// The ring round the map.
    MapFrame,
    /// The small round marker the map shows for another car. It is white: the picture
    /// command's `color` gives it its colour.
    MapMarker,
    /// The map round the car this view follows, as the game's round map shows it but square and
    /// with north up. [`RaceMap::window`](crate::hud::RaceMap::window) says which part of the
    /// map it holds (ask for [`HudInput::Map`](crate::hud::HudInput::Map)). Only in a piece
    /// that is `per_player` or drawn for one player; nothing is drawn when the view has no map.
    Map,
    /// The frame the gear sits in. Its window (the opening the gear shows in) is where the
    /// game puts the gear's own picture ([`GamePicture::Gear`], 30 by 44): 8 pixels in from the
    /// frame's left edge and 8 down from its top. Drawn at its own size, a pixel of the
    /// picture is a unit.
    GearFrame,
    /// The digit or letter of a gear: -1 is `R`, 0 is `N`, 1 to 7 the digits. Another number
    /// refuses the drawing.
    Gear(i8),
    /// The stopwatch beside the stage time.
    Stopwatch,
    /// A digit of the stage time and of the speed, 0 to 9. Another number refuses the drawing.
    Digit(u8),
    /// The `:` of the stage time.
    DigitColon,
    /// The `.` of the stage time.
    DigitPoint,
    /// The sign of a pace note, by its number 0 to 15, as [`CarState::notes`] gives it (8 to 15
    /// are the mirror images of 0 to 7: the same bend the other way). Another number refuses
    /// the drawing.
    ///
    /// [`CarState::notes`]: crate::hud::CarState::notes
    PaceNote(u8),
}

const GAME_REV_DIAL: u8 = 0;
const GAME_REV_DIAL_LOW: u8 = 1;
const GAME_MAP_FRAME: u8 = 2;
const GAME_MAP_MARKER: u8 = 3;
const GAME_MAP: u8 = 4;
const GAME_GEAR_FRAME: u8 = 5;
const GAME_GEAR: u8 = 6;
const GAME_STOPWATCH: u8 = 7;
const GAME_DIGIT: u8 = 8;
const GAME_DIGIT_COLON: u8 = 9;
const GAME_DIGIT_POINT: u8 = 10;
const GAME_PACE_NOTE: u8 = 11;

/// The lowest and highest gear [`GamePicture::Gear`] has a picture for.
pub const GEAR_PICTURES: core::ops::RangeInclusive<i8> = -1..=7;
/// How many signs [`GamePicture::PaceNote`] has.
pub const PACE_NOTE_PICTURES: u8 = 16;

impl GamePicture {
    /// Whether the picture's number is one the game has a picture for (a gear from -1 to 7, a
    /// digit below 10, a pace note below 16). The game refuses a drawing that names another.
    pub fn is_valid(&self) -> bool {
        match self {
            GamePicture::Gear(gear) => GEAR_PICTURES.contains(gear),
            GamePicture::Digit(digit) => *digit < 10,
            GamePicture::PaceNote(note) => *note < PACE_NOTE_PICTURES,
            _ => true,
        }
    }

    fn write(&self, out: &mut Out) {
        let (code, number) = match self {
            GamePicture::RevDial => (GAME_REV_DIAL, 0),
            GamePicture::RevDialLow => (GAME_REV_DIAL_LOW, 0),
            GamePicture::MapFrame => (GAME_MAP_FRAME, 0),
            GamePicture::MapMarker => (GAME_MAP_MARKER, 0),
            GamePicture::Map => (GAME_MAP, 0),
            GamePicture::GearFrame => (GAME_GEAR_FRAME, 0),
            GamePicture::Gear(gear) => (GAME_GEAR, *gear as u8),
            GamePicture::Stopwatch => (GAME_STOPWATCH, 0),
            GamePicture::Digit(digit) => (GAME_DIGIT, *digit),
            GamePicture::DigitColon => (GAME_DIGIT_COLON, 0),
            GamePicture::DigitPoint => (GAME_DIGIT_POINT, 0),
            GamePicture::PaceNote(note) => (GAME_PACE_NOTE, *note),
        };
        out.u8(code).u8(number);
    }

    fn read(f: &mut Fields<'_>) -> Option<GamePicture> {
        let (code, number) = (f.u8()?, f.u8()?);
        Some(match code {
            GAME_REV_DIAL => GamePicture::RevDial,
            GAME_REV_DIAL_LOW => GamePicture::RevDialLow,
            GAME_MAP_FRAME => GamePicture::MapFrame,
            GAME_MAP_MARKER => GamePicture::MapMarker,
            GAME_MAP => GamePicture::Map,
            GAME_GEAR_FRAME => GamePicture::GearFrame,
            GAME_GEAR => GamePicture::Gear(number as i8),
            GAME_STOPWATCH => GamePicture::Stopwatch,
            GAME_DIGIT => GamePicture::Digit(number),
            GAME_DIGIT_COLON => GamePicture::DigitColon,
            GAME_DIGIT_POINT => GamePicture::DigitPoint,
            GAME_PACE_NOTE => GamePicture::PaceNote(number),
            _ => return None,
        })
    }
}

/// Which picture a [`DrawCmd::Picture`](crate::draw::DrawCmd::Picture) draws.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum PictureRef {
    /// A PNG file of the mod's `programs/` folder, by its path in the mod
    /// (`programs/dial.png`; lower-case letters, digits and `_ - .`, with `/` between
    /// folders). The game reads it the first time a drawing names it, with the checks of the
    /// [module](self), and keeps it: a file is read once, not once a frame. A drawing that
    /// names a file that is not there or is no picture is refused, with the reason in the log.
    File(String),
    /// One of the game's own HUD pictures.
    Game(GamePicture),
    /// A picture the program made. A drawing that names an id the program does not hold (never
    /// made, or dropped) is refused.
    Made(PictureId),
}

const REF_FILE: u8 = 0;
const REF_GAME: u8 = 1;
const REF_MADE: u8 = 2;

impl PictureRef {
    pub(crate) fn write(&self, out: &mut Out) {
        match self {
            PictureRef::File(file) => {
                out.u8(REF_FILE).text(file);
            }
            PictureRef::Game(picture) => {
                out.u8(REF_GAME);
                picture.write(out);
            }
            PictureRef::Made(id) => {
                out.u8(REF_MADE).u32(id.0);
            }
        }
    }

    pub(crate) fn read(f: &mut Fields<'_>) -> Option<PictureRef> {
        Some(match f.u8()? {
            REF_FILE => PictureRef::File(String::from(f.text()?)),
            REF_GAME => PictureRef::Game(GamePicture::read(f)?),
            REF_MADE => PictureRef::Made(PictureId(f.u32()?)),
            _ => return None,
        })
    }
}

/// A picture as pixels in a program's memory: what a program reads, paints and hands to the
/// game.
///
/// The pixels are in rows from the top, each row from the left, four bytes a pixel: red,
/// green, blue and alpha (0 clear, 255 solid), so `rgba` is `width * height * 4` bytes long and
/// the pixel at (x, y) begins at `(y * width + x) * 4`. Colours are not multiplied by their
/// alpha.
///
/// ```
/// use rc2k_program::picture::Pixels;
///
/// // 4 by 2 pixels, all clear.
/// let mut picture = Pixels::new(4, 2);
/// // The top left pixel solid red.
/// picture.set_pixel(0, 0, [255, 0, 0, 255]);
/// // Half-clear white over it: the pixel is now pink and still solid.
/// picture.blend_pixel(0, 0, [255, 255, 255, 128]);
/// assert_eq!(picture.pixel(0, 0), Some([255, 128, 128, 255]));
/// // A place outside the picture has no pixel, and painting there does nothing.
/// picture.set_pixel(9, 9, [0, 0, 0, 255]);
/// assert_eq!(picture.pixel(9, 9), None);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pixels {
    /// The picture's width in pixels, 1 to [`MAX_PICTURE_SIDE`] for a picture the game takes.
    pub width: u32,
    /// The picture's height in pixels, 1 to [`MAX_PICTURE_SIDE`].
    pub height: u32,
    /// The pixels: `width * height * 4` bytes.
    pub rgba: Vec<u8>,
}

impl Pixels {
    /// A picture of `width` by `height` pixels, every pixel clear (all four bytes 0).
    pub fn new(width: u32, height: u32) -> Pixels {
        Pixels {
            width,
            height,
            rgba: alloc::vec![0; width as usize * height as usize * BYTES_PER_PIXEL],
        }
    }

    /// Whether the game takes the picture: both sides from 1 to [`MAX_PICTURE_SIDE`], and
    /// `rgba` as long as they say.
    pub fn is_valid(&self) -> bool {
        (1..=MAX_PICTURE_SIDE).contains(&self.width)
            && (1..=MAX_PICTURE_SIDE).contains(&self.height)
            && self.rgba.len() == self.width as usize * self.height as usize * BYTES_PER_PIXEL
    }

    /// Where the pixel at (x, y) begins in `rgba`; `None` outside the picture.
    fn place(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = (u32::try_from(x).ok()?, u32::try_from(y).ok()?);
        if x >= self.width || y >= self.height {
            return None;
        }
        let at = (y as usize * self.width as usize + x as usize) * BYTES_PER_PIXEL;
        (at + BYTES_PER_PIXEL <= self.rgba.len()).then_some(at)
    }

    /// The pixel at (x, y), x from the left and y from the top; `None` outside the picture.
    pub fn pixel(&self, x: i32, y: i32) -> Option<Rgba> {
        let at = self.place(x, y)?;
        Some([
            self.rgba[at],
            self.rgba[at + 1],
            self.rgba[at + 2],
            self.rgba[at + 3],
        ])
    }

    /// Makes the pixel at (x, y) `color`, alpha and all. Outside the picture nothing happens.
    pub fn set_pixel(&mut self, x: i32, y: i32, color: Rgba) {
        if let Some(at) = self.place(x, y) {
            self.rgba[at..at + BYTES_PER_PIXEL].copy_from_slice(&color);
        }
    }

    /// Paints `color` over the pixel at (x, y) as paint goes over paper: a solid colour
    /// replaces the pixel, a clear one leaves it, one in between mixes by its alpha. Outside
    /// the picture nothing happens.
    pub fn blend_pixel(&mut self, x: i32, y: i32, color: Rgba) {
        if let Some(at) = self.place(x, y) {
            blend(&mut self.rgba[at..at + BYTES_PER_PIXEL], color);
        }
    }

    /// Paints the picture `other` over this one with its top left corner at (x, y), each pixel
    /// as [`blend_pixel`](Pixels::blend_pixel) does, its colour and alpha first multiplied by
    /// `tint` (`[255, 255, 255, 255]` paints it as it is). The part of `other` that falls
    /// outside is left out.
    ///
    /// This is how words from [`guest::text_pixels`](crate::guest::text_pixels), which are
    /// white, are painted in a colour.
    pub fn draw(&mut self, other: &Pixels, x: i32, y: i32, tint: Rgba) {
        if tint[3] == 0 {
            return;
        }
        // Only the part of `other` that lands on this picture is looked at, a row at a time.
        let (other_width, other_height) = (i64::from(other.width), i64::from(other.height));
        let (x, y) = (i64::from(x), i64::from(y));
        let first_column = (-x).max(0);
        let end_column = other_width.min(i64::from(self.width) - x);
        let first_row = (-y).max(0);
        let end_row = other_height.min(i64::from(self.height) - y);
        if first_column >= end_column {
            return;
        }
        let (row_from, row_to) = (first_column as usize, end_column as usize);
        for row in first_row..end_row {
            // The row's part in both pictures; pixels `rgba` does not hold (it is shorter than
            // the size says) are left out.
            let from = (row * other_width) as usize;
            let Some(over) = other
                .rgba
                .get((from + row_from) * BYTES_PER_PIXEL..(from + row_to) * BYTES_PER_PIXEL)
            else {
                break;
            };
            // Where the row's first pixel lands: inside this picture, by the ranges above.
            let under_from = ((y + row) * i64::from(self.width) + x + first_column) as usize;
            let Some(under) = self.rgba.get_mut(
                under_from * BYTES_PER_PIXEL..(under_from + row_to - row_from) * BYTES_PER_PIXEL,
            ) else {
                break;
            };
            // The clear pixels (most of a picture of words) are passed over, and each run of
            // pixels that are not is painted by a function of its own: the game counts a loop's
            // instructions by its whole body each time round, the branches not taken with them,
            // so the loop that looks for runs is kept short.
            let alphas = over.iter().skip(3).step_by(BYTES_PER_PIXEL);
            let mut run_start = None;
            for (column, &alpha) in alphas.enumerate() {
                match (alpha != 0, run_start) {
                    (true, None) => run_start = Some(column),
                    (false, Some(start)) => {
                        blend_run(under, over, start, column, tint);
                        run_start = None;
                    }
                    _ => {}
                }
            }
            if let Some(start) = run_start {
                blend_run(under, over, start, row_to - row_from, tint);
            }
        }
    }
}

/// Paints `color` over the pixel `under` (its four bytes) as [`Pixels::blend_pixel`] does.
fn blend(under: &mut [u8], color: Rgba) {
    let over = u32::from(color[3]);
    if over == 0 {
        return;
    }
    let under_alpha = u32::from(under[3]);
    // The alpha of both together, and each colour weighed by what shows of it (all in 255ths,
    // rounded).
    let shows_under = under_alpha * (255 - over) / 255;
    let alpha = over + shows_under;
    for channel in 0..3 {
        let mixed = (u32::from(color[channel]) * over
            + u32::from(under[channel]) * shows_under
            + alpha / 2)
            / alpha;
        under[channel] = mixed.min(255) as u8;
    }
    under[3] = alpha.min(255) as u8;
}

/// Paints the pixels `start` to `end` (not included) of the row `over` over those of the row
/// `under`, each multiplied by `tint` first, as [`Pixels::draw`] does.
#[inline(never)]
fn blend_run(under: &mut [u8], over: &[u8], start: usize, end: usize, tint: Rgba) {
    let scaled = |value: u8, by: u8| ((u32::from(value) * u32::from(by) + 127) / 255) as u8;
    let range = start * BYTES_PER_PIXEL..end * BYTES_PER_PIXEL;
    let (Some(under), Some(over)) = (under.get_mut(range.clone()), over.get(range)) else {
        return;
    };
    let (under, _) = under.as_chunks_mut::<BYTES_PER_PIXEL>();
    let (over, _) = over.as_chunks::<BYTES_PER_PIXEL>();
    for (under, over) in under.iter_mut().zip(over) {
        let color = [
            scaled(over[0], tint[0]),
            scaled(over[1], tint[1]),
            scaled(over[2], tint[2]),
            scaled(over[3], tint[3]),
        ];
        blend(under, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::Rec;

    #[test]
    fn every_picture_reference_round_trips() {
        let mut all = alloc::vec![
            PictureRef::File("programs/dial.png".into()),
            PictureRef::Made(PictureId(7)),
        ];
        for picture in [
            GamePicture::RevDial,
            GamePicture::RevDialLow,
            GamePicture::MapFrame,
            GamePicture::MapMarker,
            GamePicture::Map,
            GamePicture::GearFrame,
            GamePicture::Gear(-1),
            GamePicture::Gear(7),
            GamePicture::Stopwatch,
            GamePicture::Digit(9),
            GamePicture::DigitColon,
            GamePicture::DigitPoint,
            GamePicture::PaceNote(15),
        ] {
            assert!(picture.is_valid());
            all.push(PictureRef::Game(picture));
        }
        for picture in all {
            let mut out = Out::new(1);
            picture.write(&mut out);
            let bytes = out.finish().unwrap();
            let mut rec = Rec::open(&bytes).unwrap();
            assert_eq!(PictureRef::read(&mut rec.fields), Some(picture));
            assert!(rec.ends(1));
        }
        assert_eq!(
            PictureRef::read(&mut Rec::open(&[1, 0, 9]).unwrap().fields),
            None
        );
        assert_eq!(
            PictureRef::read(&mut Rec::open(&[1, 0, 1, 99, 0]).unwrap().fields),
            None
        );
    }

    #[test]
    fn numbers_the_game_has_no_picture_for_are_not_valid() {
        for picture in [
            GamePicture::Gear(-2),
            GamePicture::Gear(8),
            GamePicture::Digit(10),
            GamePicture::PaceNote(16),
        ] {
            assert!(!picture.is_valid(), "{picture:?}");
        }
    }

    #[test]
    fn painting_blends_by_alpha_and_stays_inside() {
        let mut picture = Pixels::new(2, 2);
        assert!(picture.is_valid());
        // Onto a clear pixel a half-clear colour keeps its colour and alpha.
        picture.blend_pixel(1, 1, [10, 20, 30, 128]);
        assert_eq!(picture.pixel(1, 1), Some([10, 20, 30, 128]));
        // A solid colour replaces, a clear one changes nothing.
        picture.blend_pixel(1, 1, [200, 100, 50, 255]);
        assert_eq!(picture.pixel(1, 1), Some([200, 100, 50, 255]));
        picture.blend_pixel(1, 1, [0, 0, 0, 0]);
        assert_eq!(picture.pixel(1, 1), Some([200, 100, 50, 255]));
        // Outside: nothing, and no panic at the far ends.
        for (x, y) in [(-1, 0), (0, -1), (2, 0), (0, 2), (i32::MAX, i32::MIN)] {
            picture.set_pixel(x, y, [1; 4]);
            picture.blend_pixel(x, y, [1; 4]);
            assert_eq!(picture.pixel(x, y), None);
        }
        // A picture whose bytes are short is not valid, and reading its pixels does not panic.
        let short = Pixels {
            width: 2,
            height: 2,
            rgba: alloc::vec![0; 5],
        };
        assert!(!short.is_valid());
        assert_eq!(short.pixel(1, 1), None);
        assert!(!Pixels::new(0, 4).is_valid());
        assert!(!Pixels::new(MAX_PICTURE_SIDE + 1, 1).is_valid());
    }

    #[test]
    fn a_picture_is_painted_over_another_with_a_tint() {
        let mut under = Pixels::new(3, 3);
        let mut over = Pixels::new(2, 2);
        over.set_pixel(0, 0, [255, 255, 255, 255]);
        over.set_pixel(1, 1, [255, 255, 255, 255]);
        // Red, at the bottom right corner: its second pixel falls outside.
        under.draw(&over, 2, 2, [255, 0, 0, 255]);
        assert_eq!(under.pixel(2, 2), Some([255, 0, 0, 255]));
        assert_eq!(under.pixel(1, 1), Some([0, 0, 0, 0]));
        under.draw(&over, -1, -1, [0, 255, 0, 255]);
        assert_eq!(under.pixel(0, 0), Some([0, 255, 0, 255]));
    }

    #[test]
    fn a_picture_painted_anywhere_is_painted_pixel_by_pixel() {
        // Painting a picture is painting each of its pixels, tinted, at its place: wherever it
        // lands, over an edge or a corner or wholly outside.
        let mut over = Pixels::new(5, 4);
        for (n, byte) in over.rgba.iter_mut().enumerate() {
            *byte = (n * 37 % 256) as u8;
        }
        let tint = [200, 120, 255, 180];
        let scaled = |value: u8, by: u8| ((u32::from(value) * u32::from(by) + 127) / 255) as u8;
        for (x, y) in [(0, 0), (-3, -2), (4, 5), (-6, 0), (7, 1), (2, -4), (1, 2)] {
            let mut under = Pixels::new(7, 6);
            for (n, byte) in under.rgba.iter_mut().enumerate() {
                *byte = (n * 11 % 256) as u8;
            }
            let mut expected = under.clone();
            for row in 0..4 {
                for column in 0..5 {
                    let p = over.pixel(column, row).unwrap();
                    let color = [
                        scaled(p[0], tint[0]),
                        scaled(p[1], tint[1]),
                        scaled(p[2], tint[2]),
                        scaled(p[3], tint[3]),
                    ];
                    expected.blend_pixel(x + column, y + row, color);
                }
            }
            under.draw(&over, x, y, tint);
            assert_eq!(under, expected, "at ({x}, {y})");
        }
    }
}
