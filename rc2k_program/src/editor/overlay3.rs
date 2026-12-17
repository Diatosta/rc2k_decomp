//! An overlay's drawing: what [`EditorMode::overlay`](crate::handlers::EditorMode::overlay) is
//! given and what it answers.
//!
//! A drawing is a list of [`Overlay3Cmd`]s in drawing order, in the course's own space, in
//! **metres** (x, y up, z; a course unit is 1/65 536 of a metre). The game draws it over the course
//! in the editor's view, under the editor's windows, each frame until it is no longer good
//! ([`OverlayValidity`](super::mode::OverlayValidity)).
//!
//! [`Overlay3Cmd::Origin`] sets the place every coordinate after it is an offset from, in full
//! precision, so that the offsets stay small numbers. Colours are red, green, blue and alpha, 0 to
//! 255 each, drawn with their alpha.
//!
//! The game checks the whole drawing before it draws any of it, and refuses (the call fails) a
//! coordinate that is not a finite number or lies more than [`MAX_OVERLAY_METRES`] from 0, a
//! width, size or count out of its range, a text that is not plain, and more than
//! [`MAX_OVERLAY_COMMANDS`] commands or [`MAX_OVERLAY_VERTICES`] vertices (a line counts 2, a
//! polygon its corners, a marker or a label 1).
//!
//! ```
//! use rc2k_program::editor::overlay3::{MarkerShape, Overlay3Cmd};
//!
//! /// A pole 3 m tall at a place given in metres, with a red diamond on top and a name.
//! fn pole(at: [f64; 3], name: &str) -> Vec<Overlay3Cmd> {
//!     let red = [255, 40, 40, 255];
//!     vec![
//!         // Every place below is from here.
//!         Overlay3Cmd::Origin(at),
//!         Overlay3Cmd::Line { a: [0.0, 0.0, 0.0], b: [0.0, 3.0, 0.0], width: 2, rgba: red },
//!         Overlay3Cmd::Marker { at: [0.0, 3.0, 0.0], shape: MarkerShape::Diamond, size: 10, rgba: red },
//!         Overlay3Cmd::Label { at: [0.0, 3.5, 0.0], text: name.into(), rgba: [255, 255, 255, 255] },
//!     ]
//! }
//! # assert_eq!(pole([1.0, 2.0, 3.0], "Start").len(), 4);
//! ```

use crate::block::{BlockError, BlockWriter, Fields};
#[cfg(doc)]
use crate::limits::*;
use crate::tags::interface as tag;
use crate::wire::Out;
use alloc::string::String;
use alloc::vec::Vec;

/// The shape of an [`Overlay3Cmd::Marker`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum MarkerShape {
    /// An x.
    Cross,
    /// A square.
    Square,
    /// A circle.
    Circle,
    /// A square on its corner.
    Diamond,
}

impl MarkerShape {
    /// The shape's code.
    #[doc(hidden)]
    pub const fn code(self) -> u8 {
        match self {
            MarkerShape::Cross => 0,
            MarkerShape::Square => 1,
            MarkerShape::Circle => 2,
            MarkerShape::Diamond => 3,
        }
    }

    /// The shape of a code.
    #[doc(hidden)]
    pub const fn from_code(code: u8) -> Option<MarkerShape> {
        match code {
            0 => Some(MarkerShape::Cross),
            1 => Some(MarkerShape::Square),
            2 => Some(MarkerShape::Circle),
            3 => Some(MarkerShape::Diamond),
            _ => None,
        }
    }
}

/// A command of an overlay's drawing. Places are offsets in metres from the last
/// [`Overlay3Cmd::Origin`] (from 0 before the first).
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Overlay3Cmd {
    /// The place, in metres on the course, that the places of the commands after it are offsets
    /// from.
    Origin([f64; 3]),
    /// A line between two places.
    Line {
        /// One end.
        a: [f32; 3],
        /// The other end.
        b: [f32; 3],
        /// How wide, in screen pixels: 1 to [`MAX_OVERLAY_LINE_PX`].
        width: u8,
        /// Its colour.
        rgba: [u8; 4],
    },
    /// A polygon: its outline, or filled.
    Poly {
        /// The corners in order, 3 to [`MAX_OVERLAY_POLY_POINTS`].
        points: Vec<[f32; 3]>,
        /// Its colour.
        rgba: [u8; 4],
        /// Whether it is filled; else only its outline is drawn.
        filled: bool,
    },
    /// A shape about a place, the same size on the screen however far it is.
    Marker {
        /// The place.
        at: [f32; 3],
        /// The shape.
        shape: MarkerShape,
        /// How big, in screen pixels: 1 to [`MAX_OVERLAY_MARKER_PX`].
        size: u8,
        /// Its colour.
        rgba: [u8; 4],
    },
    /// A line of text at a place.
    Label {
        /// The place.
        at: [f32; 3],
        /// The words: plain text, one line, at most [`MAX_OVERLAY_LABEL_CHARS`] characters.
        text: String,
        /// Its colour.
        rgba: [u8; 4],
    },
}

fn place(out: &mut Out, p: &[f32; 3]) {
    out.f32(p[0]).f32(p[1]).f32(p[2]);
}

fn read_place(f: &mut Fields<'_>) -> Option<[f32; 3]> {
    Some([f.f32()?, f.f32()?, f.f32()?])
}

fn colour(out: &mut Out, c: &[u8; 4]) {
    out.u8(c[0]).u8(c[1]).u8(c[2]).u8(c[3]);
}

fn read_colour(f: &mut Fields<'_>) -> Option<[u8; 4]> {
    Some([f.u8()?, f.u8()?, f.u8()?, f.u8()?])
}

impl Overlay3Cmd {
    /// The record's tag.
    #[doc(hidden)]
    pub const fn tag(&self) -> u16 {
        match self {
            Overlay3Cmd::Origin(_) => tag::OUT_OVERLAY_ORIGIN,
            Overlay3Cmd::Line { .. } => tag::OUT_OVERLAY_LINE,
            Overlay3Cmd::Poly { .. } => tag::OUT_OVERLAY_POLY,
            Overlay3Cmd::Marker { .. } => tag::OUT_OVERLAY_MARKER,
            Overlay3Cmd::Label { .. } => tag::OUT_OVERLAY_LABEL,
        }
    }

    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        match self {
            Overlay3Cmd::Origin(o) => {
                out.u64(o[0].to_bits())
                    .u64(o[1].to_bits())
                    .u64(o[2].to_bits());
            }
            Overlay3Cmd::Line { a, b, width, rgba } => {
                place(out, a);
                place(out, b);
                out.u8(*width);
                colour(out, rgba);
            }
            Overlay3Cmd::Poly {
                points,
                rgba,
                filled,
            } => {
                out.count(points.len());
                for p in points {
                    place(out, p);
                }
                colour(out, rgba);
                out.bool(*filled);
            }
            Overlay3Cmd::Marker {
                at,
                shape,
                size,
                rgba,
            } => {
                place(out, at);
                out.u8(shape.code()).u8(*size);
                colour(out, rgba);
            }
            Overlay3Cmd::Label { at, text, rgba } => {
                place(out, at);
                out.text(text);
                colour(out, rgba);
            }
        }
    }

    /// Reads the command of the record with `tag`; `None` for a tag that is none or a record that
    /// is cut short or has a code that is none.
    #[doc(hidden)]
    pub fn read(record_tag: u16, f: &mut Fields<'_>) -> Option<Overlay3Cmd> {
        Some(match record_tag {
            tag::OUT_OVERLAY_ORIGIN => Overlay3Cmd::Origin([f.f64()?, f.f64()?, f.f64()?]),
            tag::OUT_OVERLAY_LINE => Overlay3Cmd::Line {
                a: read_place(f)?,
                b: read_place(f)?,
                width: f.u8()?,
                rgba: read_colour(f)?,
            },
            tag::OUT_OVERLAY_POLY => {
                let n = usize::from(f.u16()?);
                // A count that cannot fit in what is left reserves nothing.
                if n * 12 > f.left() {
                    return None;
                }
                let mut points = Vec::with_capacity(n);
                for _ in 0..n {
                    points.push(read_place(f)?);
                }
                Overlay3Cmd::Poly {
                    points,
                    rgba: read_colour(f)?,
                    filled: f.bool()?,
                }
            }
            tag::OUT_OVERLAY_MARKER => Overlay3Cmd::Marker {
                at: read_place(f)?,
                shape: MarkerShape::from_code(f.u8()?)?,
                size: f.u8()?,
                rgba: read_colour(f)?,
            },
            tag::OUT_OVERLAY_LABEL => Overlay3Cmd::Label {
                at: read_place(f)?,
                text: String::from(f.text()?),
                rgba: read_colour(f)?,
            },
            _ => return None,
        })
    }
}

/// A reply of `editor.overlay`: a block with a record per command, in drawing order.
#[doc(hidden)]
pub fn overlay_reply(commands: &[Overlay3Cmd]) -> Result<Vec<u8>, BlockError> {
    let mut block = BlockWriter::new();
    for command in commands {
        let mut out = Out::new(1);
        command.write(&mut out);
        block.record_out(command.tag(), out)?;
    }
    Ok(block.finish())
}

/// What [`EditorMode::overlay`](crate::handlers::EditorMode::overlay) is given: which overlay to
/// draw, and the state the drawing is made for. The handler asks for the rest (faces, selection,
/// camera, the document's entries) with [`guest::editor_query`](crate::guest::editor_query).
///
/// The call may run [`EDITOR_FUEL_OVERLAY`] instructions and [`EDITOR_MILLIS_OVERLAY`]
/// milliseconds: a call that runs out of time skips that frame's drawing and is not held against
/// the handler.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct OverlayIn {
    /// The overlay's id ([`OverlaySpec::id`](super::mode::OverlaySpec::id)).
    pub id: String,
    /// The course's revision: a number that changes with each change of the course.
    pub course_revision: u32,
    /// The document's revision: a number that changes with each change of the document.
    pub document_revision: u32,
    /// The selection's revision: a number that changes with each change of the faces and corner
    /// places picked.
    pub selection_revision: u32,
}

impl OverlayIn {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.text(&self.id)
            .u32(self.course_revision)
            .u32(self.document_revision)
            .u32(self.selection_revision);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<OverlayIn> {
        Some(OverlayIn {
            id: String::from(f.text()?),
            course_revision: f.u32()?,
            document_revision: f.u32()?,
            selection_revision: f.u32()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::Block;
    use crate::wire::Rec;
    use alloc::vec;

    fn all() -> Vec<Overlay3Cmd> {
        vec![
            Overlay3Cmd::Origin([100.5, -2.0, 3000.25]),
            Overlay3Cmd::Line {
                a: [0.0, 1.0, 2.0],
                b: [3.0, 4.0, 5.0],
                width: 2,
                rgba: [1, 2, 3, 4],
            },
            Overlay3Cmd::Poly {
                points: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
                rgba: [255, 0, 0, 128],
                filled: true,
            },
            Overlay3Cmd::Marker {
                at: [1.0, 2.0, 3.0],
                shape: MarkerShape::Diamond,
                size: 9,
                rgba: [9, 8, 7, 6],
            },
            Overlay3Cmd::Label {
                at: [0.5, 0.5, 0.5],
                text: String::from("join 2"),
                rgba: [255; 4],
            },
        ]
    }

    #[test]
    fn every_command_round_trips() {
        let bytes = overlay_reply(&all()).unwrap();
        let block = Block::parse(&bytes).unwrap();
        let read: Vec<Overlay3Cmd> = block
            .records()
            .map(|r| {
                let mut rec = Rec::open(r.data).unwrap();
                let cmd = Overlay3Cmd::read(r.tag, &mut rec.fields).unwrap();
                assert!(rec.ends(1));
                cmd
            })
            .collect();
        assert_eq!(read, all());
    }

    #[test]
    fn a_cut_command_and_a_lying_count_read_as_nothing() {
        for cmd in all() {
            let mut out = Out::new(1);
            cmd.write(&mut out);
            let bytes = out.finish().unwrap();
            for cut in 2..bytes.len() {
                let mut f = Fields::new(&bytes[2..cut]);
                assert_eq!(
                    Overlay3Cmd::read(cmd.tag(), &mut f),
                    None,
                    "{cmd:?} cut {cut}"
                );
            }
        }
        // A polygon that says 60 000 corners over no bytes.
        let mut f = Fields::new(&[0x60, 0xEA]);
        assert_eq!(Overlay3Cmd::read(tag::OUT_OVERLAY_POLY, &mut f), None);
        assert_eq!(MarkerShape::from_code(4), None);
    }

    #[test]
    fn the_input_round_trips() {
        let input = OverlayIn {
            id: String::from("entries"),
            course_revision: 3,
            document_revision: 4,
            selection_revision: 5,
        };
        let mut out = Out::new(1);
        input.write(&mut out);
        let bytes = out.finish().unwrap();
        let mut f = Fields::new(&bytes[2..]);
        assert_eq!(OverlayIn::read(&mut f), Some(input));
        assert!(f.is_done());
    }
}
