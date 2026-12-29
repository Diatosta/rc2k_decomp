//! The drawing a HUD piece's handler answers with: a list of [`DrawCmd`]s.
//!
//! A HUD piece ([`Event::HudFrame`](crate::event::Event::HudFrame)) does not draw on the
//! screen. Its handler returns a `Vec<DrawCmd>`, and the game checks the list and draws it:
//! shapes, texts and pictures, in the order of the list (a later command is drawn over an
//! earlier one). A text in one of the game's own fonts ([`Font::Game`]) is the exception: those
//! are drawn last, over everything else of the piece.
//!
//! # Units and anchors
//!
//! Every coordinate and size is in the view's **units**: the view is 600 units high and as
//! wide as its shape makes it (800 at 4:3; see [`HudView`](crate::hud::HudView)). x grows to
//! the right and y grows downwards.
//!
//! Coordinates are measured from an **anchor**: a corner, the middle of an edge or the centre
//! of the view. A list starts at the top left corner; [`DrawCmd::Anchor`] changes the anchor
//! for the commands after it. With the anchor at the right edge x is still positive to the
//! right, so a piece kept to the right edge draws at negative x: `x: -150.0` is 150 units left
//! of the right edge at every screen shape. The game also applies the player's own scale and
//! shift for the piece (the mod's HUD page) round the anchor.
//!
//! Angles are in radians, 0 along +x (to the right) and growing clockwise on the screen (a
//! quarter turn, about 1.571, points down).
//!
//! # A small drawing
//!
//! ```
//! use rc2k_program::draw::{Anchor, DrawCmd, Font, HAnchor, Point, RectF, TextAlign, VAnchor};
//!
//! let drawing = vec![
//!     // Measure what follows from the bottom right corner of the view.
//!     DrawCmd::Anchor(Anchor {
//!         h: HAnchor::Right,
//!         v: VAnchor::Bottom,
//!     }),
//!     // A dark box 120 by 40 units, 10 units in from the corner.
//!     DrawCmd::Rect {
//!         rect: RectF { x: -130.0, y: -50.0, w: 120.0, h: 40.0 },
//!         color: [0, 0, 0, 160],
//!     },
//!     // White words in it, in the game's font 1, the line 20 units high.
//!     DrawCmd::Text {
//!         font: Font::Game(1),
//!         text: "Hello".into(),
//!         at: Point { x: -70.0, y: -40.0 },
//!         size: 20.0,
//!         align: TextAlign::Centre,
//!         color: [255, 255, 255, 255],
//!     },
//! ];
//! assert_eq!(drawing.len(), 3);
//! ```
//!
//! # What the game refuses
//!
//! The game checks the whole list before it draws anything, and one wrong command refuses the
//! list (the piece is not drawn in that frame; see
//! [`Event::HudFrame`](crate::event::Event::HudFrame) for what a refused frame costs). Refused:
//! more than [`MAX_DRAW_COMMANDS`](crate::limits::MAX_DRAW_COMMANDS) commands or
//! [`MAX_HUD_OUTPUT_BYTES`](crate::limits::MAX_HUD_OUTPUT_BYTES) bytes; a drawing that costs
//! more than [`MAX_VERTICES_PER_VIEW`](crate::limits::MAX_VERTICES_PER_VIEW) vertices (each
//! command says what it costs); a number that is not finite or is past
//! [`MAX_COORDINATE`] either way; a negative size; and what
//! each command says of itself.

use crate::block::{BlockError, BlockWriter, Fields, RECORD_HEADER_BYTES};
use crate::hud::HudInputs;
use crate::limits::{ARC_STEPS_PER_TURN, MAX_COORDINATE};
use crate::picture::PictureRef;
use crate::tags::interface as tag;
use crate::wire::Out;
use alloc::string::String;
use alloc::vec::Vec;

/// Where the origin of the coordinates is, across the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum HAnchor {
    /// The view's left edge.
    Left = 0,
    /// The middle of the view's width.
    Centre = 1,
    /// The view's right edge.
    Right = 2,
}

/// Where the origin of the coordinates is, down the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum VAnchor {
    /// The view's top edge.
    Top = 0,
    /// The middle of the view's height.
    Middle = 1,
    /// The view's bottom edge.
    Bottom = 2,
}

/// The point of the view the coordinates are measured from ([`DrawCmd::Anchor`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchor {
    /// Where the origin is across the view.
    pub h: HAnchor,
    /// Where the origin is down the view.
    pub v: VAnchor,
}

/// How a shape or picture is mixed with what is under it ([`DrawCmd::Blend`]).
///
/// The list is closed, so that no drawing can hide the game's own warnings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Blend {
    /// By the colour's alpha: 255 covers, 0 leaves what is under. What a list starts with.
    Alpha = 0,
    /// Added to what is under, by the colour's alpha: light on the picture (a glow).
    Add = 1,
}

/// Which point of a line of text its `at` is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum TextAlign {
    /// `at` is the top left corner of the line: the text runs to the right of it.
    Left = 0,
    /// `at` is the middle of the line's top edge.
    Centre = 1,
    /// `at` is the top right corner: the text ends there.
    Right = 2,
}

/// A point, in units from the anchor: `x` to the right, `y` downwards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    /// Units to the right of the anchor (negative: to the left).
    pub x: f32,
    /// Units below the anchor (negative: above).
    pub y: f32,
}

/// A rectangle: its top left corner and its size, in units (or, for a picture's `part`, in the
/// picture's pixels).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RectF {
    /// The left edge.
    pub x: f32,
    /// The top edge.
    pub y: f32,
    /// The width, 0 or more.
    pub w: f32,
    /// The height, 0 or more.
    pub h: f32,
}

/// A colour: red, green, blue and alpha, each 0 to 255. Alpha 255 is solid and 0 is clear.
pub type Rgba = [u8; 4];

/// The font of a [`DrawCmd::Text`].
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Font {
    /// One of the game's own fonts, by number: 0 is the font of the race's messages in its own
    /// colours, 1 the same letters in a brighter palette. The game has
    /// [`GAME_FONTS`](crate::limits::GAME_FONTS) of them; another number refuses the drawing.
    /// They hold ASCII and the Latin-1 letters (in a Polish game the Polish letters too) and draw every letter as its capital; a text
    /// with another character is refused. The command's `color` tints the letters.
    /// Texts in these fonts are drawn after the rest of the piece, over it.
    Game(u8),
    /// A font file of the mod's own: a TrueType or OpenType file (`.ttf`, `.otf`) in the
    /// mod's `programs/` folder, by its path in the mod (`programs/digits.ttf`). The game reads
    /// and checks the file the first time a drawing names it (at most
    /// [`MAX_FONT_FILE_BYTES`](crate::limits::MAX_FONT_FILE_BYTES) bytes, and
    /// [`MAX_FONT_FILES`](crate::limits::MAX_FONT_FILES) font files to a mod) and draws the
    /// text with it, in the list's order like a shape. A character the font has no shape for
    /// is drawn as the font's own "missing" box. The letters are set one after the other by
    /// their advance widths (no kerning), and what a letter draws outside the line's box (left
    /// of the line's start, right of its end, above or below it) is not drawn;
    /// [`guest::text_box`](crate::guest::text_box) measures a text. A file that is not there or is not a font the
    /// game can read refuses the drawing, with the reason in the game's log.
    File(String),
}

/// Where a line of text in a font file of the mod lies and what its letters cover: the answer
/// of [`guest::text_box`](crate::guest::text_box).
///
/// A [`DrawCmd::Text`] puts a **line**: a box as high as the command's `size` (from the font's
/// ascender to its descender) and as wide as the letters' advance widths together. The letters
/// themselves cover less than the line (a digit leaves room above and below it) and need not
/// sit in its middle. The **ink box** is the smallest box round what the letters cover; to
/// centre a letter by eye, centre its ink box.
///
/// Every number is measured from the line's left end and top edge, x to the right and y
/// downwards. As [`guest::text_box`](crate::guest::text_box) answers them they are in **line
/// heights**: 1.0 is the height of the line, so they hold for every size.
/// [`TextBox::at_size`] turns them into units (for a [`DrawCmd::Text`] of that `size`) or
/// pixels (for a [`guest::text_pixels`](crate::guest::text_pixels) picture of that `height`).
///
/// ```
/// use rc2k_program::draw::TextBox;
///
/// // A digit of a font whose line is 12 parts high and whose digits are 8 parts wide: the
/// // digit covers the parts 1 to 7 across and 1 to 11 down.
/// let digit = TextBox {
///     width: 8.0 / 12.0,
///     left: 1.0 / 12.0,
///     top: 1.0 / 12.0,
///     right: 7.0 / 12.0,
///     bottom: 11.0 / 12.0,
/// };
/// // Drawn with `size: 36.0`, the line is 24 units wide and the ink starts 3 units in.
/// let drawn = digit.at_size(36.0);
/// assert_eq!((drawn.width, drawn.left, drawn.bottom), (24.0, 3.0, 33.0));
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextBox {
    /// The line's width: the sum of the letters' advance widths. This is the width
    /// [`TextAlign::Centre`] and [`TextAlign::Right`] align by, and the width of a
    /// [`guest::text_pixels`](crate::guest::text_pixels) picture.
    pub width: f32,
    /// The ink box's left edge, from the line's left end. Negative when the first letter
    /// reaches left of the line's start.
    pub left: f32,
    /// The ink box's top edge, from the line's top edge. Negative when a letter reaches above
    /// the line.
    pub top: f32,
    /// The ink box's right edge, from the line's left end. More than `width` when the last
    /// letter reaches past the line's end.
    pub right: f32,
    /// The ink box's bottom edge, from the line's top edge.
    pub bottom: f32,
}

impl TextBox {
    /// The same box for a line `size` high: every number multiplied by `size`. Give a
    /// [`DrawCmd::Text`]'s `size` for units, or a
    /// [`guest::text_pixels`](crate::guest::text_pixels) `height` for pixels.
    pub fn at_size(self, size: f32) -> TextBox {
        TextBox {
            width: self.width * size,
            left: self.left * size,
            top: self.top * size,
            right: self.right * size,
            bottom: self.bottom * size,
        }
    }

    /// How many bytes the game answers a box as: its five numbers, four bytes each.
    #[doc(hidden)]
    pub const BYTES: usize = 20;

    /// The box as the game answers it: `width`, `left`, `top`, `right`, `bottom`, each a
    /// little-endian f32.
    #[doc(hidden)]
    pub fn to_bytes(self) -> [u8; TextBox::BYTES] {
        let mut bytes = [0; TextBox::BYTES];
        let numbers = [self.width, self.left, self.top, self.right, self.bottom];
        for (place, number) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(numbers) {
            place.copy_from_slice(&number.to_le_bytes());
        }
        bytes
    }

    /// The box of the bytes the game answered; none unless they are [`TextBox::BYTES`] bytes of
    /// finite numbers.
    #[doc(hidden)]
    pub fn from_bytes(bytes: &[u8]) -> Option<TextBox> {
        if bytes.len() != TextBox::BYTES {
            return None;
        }
        let number = |n: usize| {
            let at = n * 4;
            let value =
                f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
            value.is_finite().then_some(value)
        };
        Some(TextBox {
            width: number(0)?,
            left: number(1)?,
            top: number(2)?,
            right: number(3)?,
            bottom: number(4)?,
        })
    }
}

/// How long a drawing stays good: when the game asks the handler again
/// ([`DrawCmd::Meta`]).
///
/// Until then the game draws the same list each frame without calling the program, which is
/// what keeps a HUD piece cheap. A change of the view (its size, the player's options for the
/// piece) always asks again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Valid {
    /// For this frame only: the handler is called again for the next. What a list without a
    /// [`DrawCmd::Meta`] has.
    Every,
    /// Until the view, the player's options or the mods in force change.
    Static,
    /// Until one of these inputs changes for any car (the [`hud`](crate::hud) module's table
    /// says when each does). Only inputs the piece asked for may be named: another never
    /// changes for the piece, so the drawing is refused. An empty set is refused too.
    UntilChange(HudInputs),
    /// For this many frames, 1 to [`MAX_VALID_FRAMES`](crate::limits::MAX_VALID_FRAMES).
    Frames(u32),
}

/// One command of a drawing. The [module](self) says how a list of them is drawn.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum DrawCmd {
    /// The coordinates of the commands after this one are measured from this point of the
    /// view. Costs no vertices.
    Anchor(Anchor),
    /// The shapes and pictures after this one are mixed with what is under them this way.
    /// Costs no vertices.
    Blend(Blend),
    /// A filled rectangle. Costs 4 vertices.
    Rect {
        /// The rectangle, in units.
        rect: RectF,
        /// Its colour.
        color: Rgba,
    },
    /// A straight line. Costs 4 vertices.
    Line {
        /// One end, in units.
        from: Point,
        /// The other end.
        to: Point,
        /// How thick the line is, in units.
        width: f32,
        /// Its colour.
        color: Rgba,
    },
    /// A filled convex polygon. Costs a vertex for each point. Refused: fewer than
    /// [`MIN_POLY_POINTS`](crate::limits::MIN_POLY_POINTS) or more than
    /// [`MAX_POLY_POINTS`](crate::limits::MAX_POLY_POINTS) points, a polygon that is not convex
    /// (a dent, a crossing, a point twice).
    Poly {
        /// The corners in order, either way round, in units.
        points: Vec<Point>,
        /// Its colour.
        color: Rgba,
    },
    /// A part of a ring (a gauge's arc): everything between the two radii from angle `a0` to
    /// `a1`. Costs 2 vertices for each step of the arc and 2 more
    /// ([`ARC_STEPS_PER_TURN`] steps to a full turn).
    /// Refused: `r0` larger than `r1`.
    Arc {
        /// The ring's centre, in units.
        centre: Point,
        /// The inner radius, in units (0 for a pie slice).
        r0: f32,
        /// The outer radius.
        r1: f32,
        /// The angle the arc begins at, in radians (0 to the right, growing clockwise).
        a0: f32,
        /// The angle it ends at.
        a1: f32,
        /// Its colour.
        color: Rgba,
    },
    /// A line of text. Costs 4 vertices for each character. Refused: more than
    /// [`MAX_DRAW_TEXT_CHARS`](crate::limits::MAX_DRAW_TEXT_CHARS) characters, a size outside
    /// [`MIN_TEXT_SIZE`](crate::limits::MIN_TEXT_SIZE) to
    /// [`MAX_TEXT_SIZE`](crate::limits::MAX_TEXT_SIZE), control characters, and what [`Font`]
    /// says of each kind of font.
    Text {
        /// The font: one of the game's, or a font file of the mod.
        font: Font,
        /// The words: one line. A text that starts with `text:` is a key of the mod's
        /// language files and is shown in the player's language.
        text: String,
        /// The point of the line's top edge the text is aligned to (`align`), in units.
        at: Point,
        /// The height of the line, in units.
        size: f32,
        /// Whether `at` is the left end, the middle or the right end of the line.
        align: TextAlign,
        /// The colour of the letters.
        color: Rgba,
    },
    /// A picture: a PNG of the mod, one of the game's own HUD pictures or a picture the
    /// program made ([`PictureRef`]), or a part of it, stretched over a rectangle and turned.
    /// Costs 4 vertices.
    ///
    /// A needle on a dial is a picture of a needle pointing one way, turned about the dial's
    /// centre:
    ///
    /// ```
    /// use rc2k_program::draw::{DrawCmd, Point, RectF};
    /// use rc2k_program::picture::PictureRef;
    ///
    /// // The dial's centre, in units from the anchor.
    /// let centre = Point { x: 100.0, y: 500.0 };
    /// let needle = DrawCmd::Picture {
    ///     picture: PictureRef::File("programs/needle.png".into()),
    ///     // The needle as it lies before it is turned: 60 units long and 8 thick, from the
    ///     // centre to the right.
    ///     rect: RectF { x: 100.0, y: 496.0, w: 60.0, h: 8.0 },
    ///     // The whole picture.
    ///     part: None,
    ///     // Turned half a turn about the centre: it now points left.
    ///     turn: core::f32::consts::PI,
    ///     pivot: centre,
    ///     // Its own colours.
    ///     color: [255, 255, 255, 255],
    /// };
    /// # let _ = needle;
    /// ```
    ///
    /// Refused: a file that is not a `.png` path of the mod's `programs/` folder, is not
    /// there or does not read as a picture; a [`GamePicture`](crate::picture::GamePicture)
    /// whose number the game has no picture for; a made picture the program does not hold; a
    /// `part` that is not inside the picture; more picture files than
    /// [`MAX_PICTURE_FILES`](crate::limits::MAX_PICTURE_FILES).
    Picture {
        /// Which picture.
        picture: PictureRef,
        /// Where the picture goes before it is turned, in units: it is stretched to fill the
        /// rectangle.
        rect: RectF,
        /// The part of the picture to show, in the picture's own pixels from its top left
        /// corner; `None` for the whole picture. For a sheet of several small pictures in one
        /// file.
        part: Option<RectF>,
        /// How far the picture is turned about `pivot`, in radians, clockwise on the screen;
        /// 0 for a picture that is not turned.
        turn: f32,
        /// The point the picture is turned about, in units from the anchor (not from the
        /// picture's corner). It may lie outside `rect`. Not used when `turn` is 0.
        pivot: Point,
        /// The colour the picture's pixels are multiplied by: `[255, 255, 255, 255]` draws it
        /// as it is, a lower alpha makes it see-through, a colour tints it (a white picture
        /// takes the colour whole).
        color: Rgba,
    },
    /// The commands up to the matching [`DrawCmd::EndClip`] are cut to this rectangle (in
    /// units): what falls outside is not drawn. Clips nest, at most
    /// [`MAX_CLIP_DEPTH`](crate::limits::MAX_CLIP_DEPTH) deep ([`DrawCmd::ClipCircle`] counts
    /// too), and a clip inside another shows only what is inside both. Costs no vertices.
    Clip(RectF),
    /// The commands up to the matching [`DrawCmd::EndClip`] are cut to this circle: what falls
    /// outside is not drawn, and a shape, a picture or a line that crosses the circle's edge is
    /// cut at the edge. For a round map or a round gauge whose contents move under its rim.
    /// Nests with [`DrawCmd::Clip`] and counts towards the same depth. Costs no vertices.
    ///
    /// A route drawn inside a round map 100 units across, in the bottom right corner of the
    /// view:
    ///
    /// ```
    /// use rc2k_program::draw::{Anchor, DrawCmd, HAnchor, Point, VAnchor};
    ///
    /// // The middle of the map, in units from the bottom right corner.
    /// let centre = Point { x: -70.0, y: -70.0 };
    /// let drawing = vec![
    ///     DrawCmd::Anchor(Anchor { h: HAnchor::Right, v: VAnchor::Bottom }),
    ///     // From here on, only what is within 50 units of the centre is drawn.
    ///     DrawCmd::ClipCircle { centre, radius: 50.0 },
    ///     // A road that runs off the map: it is cut where it meets the circle.
    ///     DrawCmd::Line {
    ///         from: centre,
    ///         to: Point { x: -70.0, y: -300.0 },
    ///         width: 3.0,
    ///         color: [255, 255, 255, 255],
    ///     },
    ///     // The circle ends here: what follows is drawn whole again.
    ///     DrawCmd::EndClip,
    /// ];
    /// # let _ = drawing;
    /// ```
    ///
    /// The cut edge is as sharp as a shape's own edge; draw a ring over it (a
    /// [`DrawCmd::Arc`] or a picture) for a clean rim.
    ///
    /// Refused: a text in one of the game's own fonts ([`Font::Game`]) between this command
    /// and its [`DrawCmd::EndClip`], since those texts are drawn last and cannot be cut to a
    /// circle. A text in a font file of the mod ([`Font::File`]) is cut like a picture.
    ClipCircle {
        /// The middle of the circle, in units from the anchor.
        centre: Point,
        /// The circle's radius, in units, 0 or more. With 0 nothing is drawn inside the clip.
        radius: f32,
    },
    /// Ends the last [`DrawCmd::Clip`] or [`DrawCmd::ClipCircle`] still open. Refused without
    /// one; a list that ends inside a clip is refused too.
    EndClip,
    /// How long the drawing stays good and how often the piece wants to be asked; at most one
    /// in a list, anywhere in it. Costs no vertices.
    Meta {
        /// When the game asks the handler again.
        valid: Valid,
        /// Ask at most every this many frames, 1 to
        /// [`MAX_RATE_DIVISOR`](crate::limits::MAX_RATE_DIVISOR): 2 draws the piece anew every
        /// second frame at most. 1 for no such limit.
        rate_divisor: u8,
    },
}

fn write_rect(out: &mut Out, r: &RectF) {
    out.f32(r.x).f32(r.y).f32(r.w).f32(r.h);
}

fn read_rect(f: &mut Fields<'_>) -> Option<RectF> {
    Some(RectF {
        x: f.f32()?,
        y: f.f32()?,
        w: f.f32()?,
        h: f.f32()?,
    })
}

fn write_point(out: &mut Out, p: &Point) {
    out.f32(p.x).f32(p.y);
}

fn read_point(f: &mut Fields<'_>) -> Option<Point> {
    Some(Point {
        x: f.f32()?,
        y: f.f32()?,
    })
}

fn write_color(out: &mut Out, c: &Rgba) {
    for b in c {
        out.u8(*b);
    }
}

fn read_color(f: &mut Fields<'_>) -> Option<Rgba> {
    Some([f.u8()?, f.u8()?, f.u8()?, f.u8()?])
}

const VALID_EVERY: u8 = 0;
const VALID_STATIC: u8 = 1;
const VALID_UNTIL_CHANGE: u8 = 2;
const VALID_FRAMES: u8 = 3;

const FONT_GAME: u8 = 0;
const FONT_FILE: u8 = 1;

impl DrawCmd {
    /// The record tag the command is output under.
    #[doc(hidden)]
    pub fn tag(&self) -> u16 {
        match self {
            DrawCmd::Anchor(_) => tag::OUT_DRAW_ANCHOR,
            DrawCmd::Blend(_) => tag::OUT_DRAW_BLEND,
            DrawCmd::Rect { .. } => tag::OUT_DRAW_RECT,
            DrawCmd::Line { .. } => tag::OUT_DRAW_LINE,
            DrawCmd::Poly { .. } => tag::OUT_DRAW_POLY,
            DrawCmd::Arc { .. } => tag::OUT_DRAW_ARC,
            DrawCmd::Text { .. } => tag::OUT_DRAW_TEXT,
            DrawCmd::Picture { .. } => tag::OUT_DRAW_PICTURE,
            DrawCmd::Clip(_) => tag::OUT_DRAW_CLIP,
            DrawCmd::ClipCircle { .. } => tag::OUT_DRAW_CLIP_CIRCLE,
            DrawCmd::EndClip => tag::OUT_DRAW_END_CLIP,
            DrawCmd::Meta { .. } => tag::OUT_DRAW_META,
        }
    }

    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        match self {
            DrawCmd::Anchor(a) => {
                out.u8(a.h as u8).u8(a.v as u8);
            }
            DrawCmd::Blend(b) => {
                out.u8(*b as u8);
            }
            DrawCmd::Rect { rect, color } => {
                write_rect(out, rect);
                write_color(out, color);
            }
            DrawCmd::Line {
                from,
                to,
                width,
                color,
            } => {
                write_point(out, from);
                write_point(out, to);
                out.f32(*width);
                write_color(out, color);
            }
            DrawCmd::Poly { points, color } => {
                out.count(points.len());
                for p in points {
                    write_point(out, p);
                }
                write_color(out, color);
            }
            DrawCmd::Arc {
                centre,
                r0,
                r1,
                a0,
                a1,
                color,
            } => {
                write_point(out, centre);
                out.f32(*r0).f32(*r1).f32(*a0).f32(*a1);
                write_color(out, color);
            }
            DrawCmd::Text {
                font,
                text,
                at,
                size,
                align,
                color,
            } => {
                match font {
                    Font::Game(number) => out.u8(FONT_GAME).u8(*number),
                    Font::File(file) => out.u8(FONT_FILE).text(file),
                };
                out.text(text);
                write_point(out, at);
                out.f32(*size).u8(*align as u8);
                write_color(out, color);
            }
            DrawCmd::Picture {
                picture,
                rect,
                part,
                turn,
                pivot,
                color,
            } => {
                picture.write(out);
                write_rect(out, rect);
                match part {
                    None => {
                        out.bool(false);
                    }
                    Some(part) => {
                        out.bool(true);
                        write_rect(out, part);
                    }
                }
                out.f32(*turn);
                write_point(out, pivot);
                write_color(out, color);
            }
            DrawCmd::Clip(rect) => write_rect(out, rect),
            DrawCmd::ClipCircle { centre, radius } => {
                write_point(out, centre);
                out.f32(*radius);
            }
            DrawCmd::EndClip => {}
            DrawCmd::Meta {
                valid,
                rate_divisor,
            } => {
                match valid {
                    Valid::Every => out.u8(VALID_EVERY).u32(0),
                    Valid::Static => out.u8(VALID_STATIC).u32(0),
                    Valid::UntilChange(inputs) => out.u8(VALID_UNTIL_CHANGE).u32(inputs.bits()),
                    Valid::Frames(n) => out.u8(VALID_FRAMES).u32(*n),
                };
                out.u8(*rate_divisor);
            }
        }
    }

    /// Reads the command a record of `record_tag` holds. Floats are as they came: whether they
    /// are finite and in range is for the checks of the game's side.
    #[doc(hidden)]
    pub fn read(record_tag: u16, f: &mut Fields<'_>) -> Option<DrawCmd> {
        Some(match record_tag {
            tag::OUT_DRAW_ANCHOR => DrawCmd::Anchor(Anchor {
                h: match f.u8()? {
                    0 => HAnchor::Left,
                    1 => HAnchor::Centre,
                    2 => HAnchor::Right,
                    _ => return None,
                },
                v: match f.u8()? {
                    0 => VAnchor::Top,
                    1 => VAnchor::Middle,
                    2 => VAnchor::Bottom,
                    _ => return None,
                },
            }),
            tag::OUT_DRAW_BLEND => DrawCmd::Blend(match f.u8()? {
                0 => Blend::Alpha,
                1 => Blend::Add,
                _ => return None,
            }),
            tag::OUT_DRAW_RECT => DrawCmd::Rect {
                rect: read_rect(f)?,
                color: read_color(f)?,
            },
            tag::OUT_DRAW_LINE => DrawCmd::Line {
                from: read_point(f)?,
                to: read_point(f)?,
                width: f.f32()?,
                color: read_color(f)?,
            },
            tag::OUT_DRAW_POLY => {
                let n = usize::from(f.u16()?);
                let mut points = Vec::new();
                for _ in 0..n {
                    points.push(read_point(f)?);
                }
                DrawCmd::Poly {
                    points,
                    color: read_color(f)?,
                }
            }
            tag::OUT_DRAW_ARC => DrawCmd::Arc {
                centre: read_point(f)?,
                r0: f.f32()?,
                r1: f.f32()?,
                a0: f.f32()?,
                a1: f.f32()?,
                color: read_color(f)?,
            },
            tag::OUT_DRAW_TEXT => DrawCmd::Text {
                font: match f.u8()? {
                    FONT_GAME => Font::Game(f.u8()?),
                    FONT_FILE => Font::File(String::from(f.text()?)),
                    _ => return None,
                },
                text: String::from(f.text()?),
                at: read_point(f)?,
                size: f.f32()?,
                align: match f.u8()? {
                    0 => TextAlign::Left,
                    1 => TextAlign::Centre,
                    2 => TextAlign::Right,
                    _ => return None,
                },
                color: read_color(f)?,
            },
            tag::OUT_DRAW_PICTURE => DrawCmd::Picture {
                picture: PictureRef::read(f)?,
                rect: read_rect(f)?,
                part: if f.bool()? { Some(read_rect(f)?) } else { None },
                turn: f.f32()?,
                pivot: read_point(f)?,
                color: read_color(f)?,
            },
            tag::OUT_DRAW_CLIP => DrawCmd::Clip(read_rect(f)?),
            tag::OUT_DRAW_CLIP_CIRCLE => DrawCmd::ClipCircle {
                centre: read_point(f)?,
                radius: f.f32()?,
            },
            tag::OUT_DRAW_END_CLIP => DrawCmd::EndClip,
            tag::OUT_DRAW_META => {
                let kind = f.u8()?;
                let n = f.u32()?;
                let valid = match (kind, n) {
                    (VALID_EVERY, 0) => Valid::Every,
                    (VALID_STATIC, 0) => Valid::Static,
                    (VALID_UNTIL_CHANGE, bits) => Valid::UntilChange(HudInputs::from_bits(bits)?),
                    (VALID_FRAMES, n) => Valid::Frames(n),
                    _ => return None,
                };
                DrawCmd::Meta {
                    valid,
                    rate_divisor: f.u8()?,
                }
            }
            _ => return None,
        })
    }
}

/// Writes a draw list's records into a block.
#[doc(hidden)]
pub fn write_draw_list(commands: &[DrawCmd], block: &mut BlockWriter) -> Result<(), BlockError> {
    block.reserve(commands.len() * RECT_RECORD_BYTES);
    let mut out = Out::new(1);
    for command in commands {
        match command {
            DrawCmd::Rect { rect, color } => write_rect_record(rect, color, block),
            DrawCmd::Line {
                from,
                to,
                width,
                color,
            } => write_line_record(from, to, *width, color, block),
            _ => write_record(command, &mut out, block)?,
        }
    }
    Ok(())
}

/// A rectangle's contents: its version, four numbers and a colour.
const RECT_BYTES: usize = 2 + 16 + 4;
/// The bytes a [`DrawCmd::Rect`]'s record takes, its header with it: [`write_rect_record`] writes this
/// many each time.
#[doc(hidden)]
pub const RECT_RECORD_BYTES: usize = RECORD_HEADER_BYTES + RECT_BYTES;

// A command's record is written by a function of its own, not inlined into the loop over the
// list: the game's interpreter charges a loop the instructions of its whole body each time round,
// the branches not taken with them, and a call the whole of its function's straight-line code.
// A rectangle, the commonest command, has its own, which is short and writes its record at once.

/// Writes the record of `DrawCmd::Rect { rect, color }` into `block`, as [`write_draw_list`]
/// does: for a program that writes its rectangles as it makes them, with no list between.
#[doc(hidden)]
#[inline(never)]
pub fn write_rect_record(rect: &RectF, color: &Rgba, block: &mut BlockWriter) {
    // The record's header, then what `DrawCmd::write` writes for a rectangle: the version, the
    // four numbers, the colour.
    let mut record = [0u8; RECT_RECORD_BYTES];
    record[..2].copy_from_slice(&tag::OUT_DRAW_RECT.to_le_bytes());
    record[2..6].copy_from_slice(&(RECT_BYTES as u32).to_le_bytes());
    record[6..8].copy_from_slice(&1u16.to_le_bytes());
    for (at, v) in [rect.x, rect.y, rect.w, rect.h].into_iter().enumerate() {
        record[8 + 4 * at..12 + 4 * at].copy_from_slice(&v.to_le_bytes());
    }
    record[24..].copy_from_slice(color);
    block.record_bytes(&record);
}

/// A line's contents: its version, its two ends, its width and a colour.
const LINE_BYTES: usize = 2 + 16 + 4 + 4;
/// The bytes a [`DrawCmd::Line`]'s record takes, its header with it.
const LINE_RECORD_BYTES: usize = RECORD_HEADER_BYTES + LINE_BYTES;

/// Writes the record of `DrawCmd::Line { from, to, width, color }` into `block`, as
/// [`write_draw_list`] does: a line, as common in a drawing as a rectangle (a route, a gauge's
/// marks), has a short function of its own too.
#[inline(never)]
fn write_line_record(from: &Point, to: &Point, width: f32, color: &Rgba, block: &mut BlockWriter) {
    // The record's header, then what `DrawCmd::write` writes for a line: the version, the two
    // ends, the width, the colour.
    let mut record = [0u8; LINE_RECORD_BYTES];
    record[..2].copy_from_slice(&tag::OUT_DRAW_LINE.to_le_bytes());
    record[2..6].copy_from_slice(&(LINE_BYTES as u32).to_le_bytes());
    record[6..8].copy_from_slice(&1u16.to_le_bytes());
    for (at, v) in [from.x, from.y, to.x, to.y, width].into_iter().enumerate() {
        record[8 + 4 * at..12 + 4 * at].copy_from_slice(&v.to_le_bytes());
    }
    record[28..].copy_from_slice(color);
    block.record_bytes(&record);
}

#[inline(never)]
fn write_record(
    command: &DrawCmd,
    out: &mut Out,
    block: &mut BlockWriter,
) -> Result<(), BlockError> {
    out.reset(1);
    command.write(out);
    block.record(command.tag(), out.bytes()?)?;
    Ok(())
}

/// The vertices a [`DrawCmd::Arc`] costs: two a step, one step more than the steps it is cut into. The
/// steps follow from the angle: `ARC_STEPS_PER_TURN` to a turn, at least one. `None` for an angle
/// that is not a finite number.
pub fn arc_vertices(a0: f32, a1: f32) -> Option<u32> {
    let turns = (a1 - a0).abs() / (2.0 * core::f32::consts::PI);
    if !turns.is_finite() || turns > MAX_COORDINATE {
        return None;
    }
    let exact = turns * ARC_STEPS_PER_TURN as f32;
    // Rounded up by hand: `ceil` is not in `core`.
    let mut steps = exact as u32;
    if (steps as f32) < exact {
        steps += 1;
    }
    Some(2 * (steps.max(1) + 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::HudInput;
    use crate::wire::Rec;
    use alloc::vec;

    fn rect() -> RectF {
        RectF {
            x: 1.0,
            y: 2.0,
            w: 3.0,
            h: 4.0,
        }
    }

    pub(crate) fn all_commands() -> Vec<DrawCmd> {
        let p = |x, y| Point { x, y };
        vec![
            DrawCmd::Anchor(Anchor {
                h: HAnchor::Right,
                v: VAnchor::Bottom,
            }),
            DrawCmd::Blend(Blend::Add),
            DrawCmd::Rect {
                rect: rect(),
                color: [1, 2, 3, 4],
            },
            DrawCmd::Line {
                from: p(0.0, 1.0),
                to: p(5.0, 6.0),
                width: 2.0,
                color: [9; 4],
            },
            DrawCmd::Poly {
                points: vec![p(0.0, 0.0), p(1.0, 0.0), p(0.0, 1.0)],
                color: [255, 0, 0, 128],
            },
            DrawCmd::Arc {
                centre: p(10.0, 10.0),
                r0: 5.0,
                r1: 8.0,
                a0: 0.0,
                a1: 3.0,
                color: [0, 255, 0, 255],
            },
            DrawCmd::Text {
                font: Font::Game(1),
                text: "Damage".into(),
                at: p(4.0, 5.0),
                size: 14.0,
                align: TextAlign::Centre,
                color: [7; 4],
            },
            DrawCmd::Text {
                font: Font::File("programs/digits.ttf".into()),
                text: "8000".into(),
                at: p(4.0, 5.0),
                size: 14.0,
                align: TextAlign::Right,
                color: [7; 4],
            },
            DrawCmd::Picture {
                picture: PictureRef::File("programs/dial.png".into()),
                rect: rect(),
                part: Some(rect()),
                turn: 1.5,
                pivot: p(2.0, 3.0),
                color: [255, 255, 255, 128],
            },
            DrawCmd::Picture {
                picture: PictureRef::Game(crate::picture::GamePicture::Gear(-1)),
                rect: rect(),
                part: None,
                turn: 0.0,
                pivot: p(0.0, 0.0),
                color: [255; 4],
            },
            DrawCmd::Clip(rect()),
            DrawCmd::ClipCircle {
                centre: p(8.0, 9.0),
                radius: 30.0,
            },
            DrawCmd::EndClip,
            DrawCmd::Meta {
                valid: Valid::UntilChange(HudInputs::of(&[HudInput::Damage, HudInput::Times])),
                rate_divisor: 2,
            },
        ]
    }

    #[test]
    fn a_text_box_round_trips_as_bytes_and_scales_whole() {
        let measured = TextBox {
            width: 0.75,
            left: -0.05,
            top: 0.1,
            right: 0.8,
            bottom: 0.9,
        };
        assert_eq!(TextBox::from_bytes(&measured.to_bytes()), Some(measured));
        assert_eq!(TextBox::from_bytes(&measured.to_bytes()[1..]), None);
        let mut odd = measured.to_bytes();
        odd[4..8].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(TextBox::from_bytes(&odd), None);
        let drawn = measured.at_size(40.0);
        assert_eq!((drawn.width, drawn.left, drawn.top), (30.0, -2.0, 4.0));
        assert_eq!((drawn.right, drawn.bottom), (32.0, 36.0));
    }

    #[test]
    fn every_command_round_trips_under_its_tag() {
        let mut tags = Vec::new();
        for command in all_commands() {
            let mut out = Out::new(1);
            command.write(&mut out);
            let bytes = out.finish().unwrap();
            let mut rec = Rec::open(&bytes).unwrap();
            assert_eq!(
                DrawCmd::read(command.tag(), &mut rec.fields),
                Some(command.clone())
            );
            assert!(rec.ends(1));
            tags.push(command.tag());
        }
        tags.dedup();
        let mut listed = tag::DRAW_TAGS.to_vec();
        tags.sort();
        listed.sort();
        assert_eq!(tags, listed, "every draw tag has a command");
    }

    #[test]
    fn rectangles_and_lines_are_written_as_every_other_command_is() {
        // The two commands with records of their own writing are written byte for byte as the
        // other commands are: under their tag, the contents `DrawCmd::write` gives.
        let commands = [
            DrawCmd::Rect {
                rect: RectF {
                    x: 1.5,
                    y: -2.0,
                    w: 30.0,
                    h: 0.25,
                },
                color: [1, 2, 3, 4],
            },
            DrawCmd::Line {
                from: Point { x: -7.0, y: 8.5 },
                to: Point {
                    x: 100.0,
                    y: -0.125,
                },
                width: 3.0,
                color: [250, 251, 252, 253],
            },
        ];
        for command in commands {
            let mut fast = BlockWriter::new();
            write_draw_list(core::slice::from_ref(&command), &mut fast).unwrap();
            let mut plain = BlockWriter::new();
            write_record(&command, &mut Out::new(1), &mut plain).unwrap();
            assert_eq!(fast.finish(), plain.finish(), "{command:?}");
        }
    }

    #[test]
    fn validity_round_trips() {
        for valid in [
            Valid::Every,
            Valid::Static,
            Valid::UntilChange(HudInputs::of(&[HudInput::Speed])),
            Valid::Frames(30),
        ] {
            let command = DrawCmd::Meta {
                valid,
                rate_divisor: 1,
            };
            let mut out = Out::new(1);
            command.write(&mut out);
            let bytes = out.finish().unwrap();
            let mut rec = Rec::open(&bytes).unwrap();
            assert_eq!(
                DrawCmd::read(tag::OUT_DRAW_META, &mut rec.fields),
                Some(command)
            );
        }
    }

    #[test]
    fn truncated_commands_and_bad_codes_are_refused() {
        for command in all_commands() {
            let mut out = Out::new(1);
            command.write(&mut out);
            let bytes = out.finish().unwrap();
            for cut in 2..bytes.len() {
                let mut rec = Rec::open(&bytes[..cut]).unwrap();
                assert_eq!(DrawCmd::read(command.tag(), &mut rec.fields), None);
            }
        }
        let bad_anchor = [1, 0, 3, 0];
        let mut rec = Rec::open(&bad_anchor).unwrap();
        assert_eq!(DrawCmd::read(tag::OUT_DRAW_ANCHOR, &mut rec.fields), None);
        let mut rec = Rec::open(&[1, 0]).unwrap();
        assert_eq!(DrawCmd::read(0x0201, &mut rec.fields), None);
    }

    #[test]
    fn an_arc_costs_by_its_angle() {
        assert_eq!(arc_vertices(0.0, 0.0), Some(4));
        assert_eq!(arc_vertices(0.0, 2.0 * core::f32::consts::PI), Some(2 * 49));
        assert_eq!(arc_vertices(1.0, -1.0), arc_vertices(-1.0, 1.0));
        assert_eq!(arc_vertices(0.0, f32::NAN), None);
        assert_eq!(arc_vertices(0.0, f32::INFINITY), None);
        assert_eq!(arc_vertices(0.0, 1e30), None);
    }
}
