//! The draw list a HUD handler returns: commands in HUD units, placed against an anchor of the
//! view, so the game does the wide-screen and split-screen arithmetic and the program never learns
//! the real resolution. One command is one record; the order of the records is the order of
//! drawing.

use crate::block::{BlockError, BlockWriter, Fields};
use crate::limits::{ARC_STEPS_PER_TURN, MAX_COORDINATE};
use crate::tags::interface as tag;
use crate::wire::Out;
use alloc::string::String;
use alloc::vec::Vec;

/// Where the origin of the coordinates is, across.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum HAnchor {
    Left = 0,
    Centre = 1,
    Right = 2,
}

/// Where the origin is, down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum VAnchor {
    Top = 0,
    Middle = 1,
    Bottom = 2,
}

/// The origin: a point of the view (or of the player's part of it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub h: HAnchor,
    pub v: VAnchor,
}

/// How what follows is blended: a closed list, so nothing can hide the game's own warnings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Blend {
    Alpha = 0,
    Add = 1,
}

/// Where a text's x is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum TextAlign {
    Left = 0,
    Centre = 1,
    Right = 2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

/// A rectangle: its corner and size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Red, green, blue, alpha.
pub type Rgba = [u8; 4];

/// How long a draw list is good for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Valid {
    /// Called again at every frame.
    Every,
    /// Until the options, the view's size or the mod set change.
    Static,
    /// Until a snapshot field in the mask (`hud::INPUT_*`) changes.
    UntilChange(u32),
    /// For this many frames.
    Frames(u32),
}

/// A sprite is mirrored across or down.
pub const FLIP_X: u8 = 1;
pub const FLIP_Y: u8 = 2;

/// A command.
#[derive(Clone, Debug, PartialEq)]
pub enum DrawCmd {
    /// What the coordinates that follow are measured from.
    Anchor(Anchor),
    Blend(Blend),
    Rect {
        rect: RectF,
        color: Rgba,
    },
    Line {
        from: Point,
        to: Point,
        width: f32,
        color: Rgba,
    },
    /// A convex polygon.
    Poly {
        points: Vec<Point>,
        color: Rgba,
    },
    /// A ring segment (a gauge): the centre, the inner and outer radius, the angles in radians.
    Arc {
        centre: Point,
        r0: f32,
        r1: f32,
        a0: f32,
        a1: f32,
        color: Rgba,
    },
    /// Part of a picture of the program's list, by its number.
    Sprite {
        picture: u8,
        src: RectF,
        dst: RectF,
        tint: Rgba,
        flip: u8,
    },
    /// A line of text in one of the game's fonts: `at` is the point of the line's top the text
    /// is aligned to, `size` the height of the line in units.
    Text {
        font: u8,
        text: String,
        at: Point,
        size: f32,
        align: TextAlign,
        color: Rgba,
    },
    /// Everything up to the matching `EndClip` is cut to the rectangle.
    Clip(RectF),
    EndClip,
    /// What the engine needs to know about the list; at most one.
    Meta {
        valid: Valid,
        /// The program asks to be called every this many frames.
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

impl DrawCmd {
    /// The record tag the command is output under.
    pub fn tag(&self) -> u16 {
        match self {
            DrawCmd::Anchor(_) => tag::OUT_DRAW_ANCHOR,
            DrawCmd::Blend(_) => tag::OUT_DRAW_BLEND,
            DrawCmd::Rect { .. } => tag::OUT_DRAW_RECT,
            DrawCmd::Line { .. } => tag::OUT_DRAW_LINE,
            DrawCmd::Poly { .. } => tag::OUT_DRAW_POLY,
            DrawCmd::Arc { .. } => tag::OUT_DRAW_ARC,
            DrawCmd::Sprite { .. } => tag::OUT_DRAW_SPRITE,
            DrawCmd::Text { .. } => tag::OUT_DRAW_TEXT,
            DrawCmd::Clip(_) => tag::OUT_DRAW_CLIP,
            DrawCmd::EndClip => tag::OUT_DRAW_END_CLIP,
            DrawCmd::Meta { .. } => tag::OUT_DRAW_META,
        }
    }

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
            DrawCmd::Sprite {
                picture,
                src,
                dst,
                tint,
                flip,
            } => {
                out.u8(*picture);
                write_rect(out, src);
                write_rect(out, dst);
                write_color(out, tint);
                out.u8(*flip);
            }
            DrawCmd::Text {
                font,
                text,
                at,
                size,
                align,
                color,
            } => {
                out.u8(*font).text(text);
                write_point(out, at);
                out.f32(*size).u8(*align as u8);
                write_color(out, color);
            }
            DrawCmd::Clip(rect) => write_rect(out, rect),
            DrawCmd::EndClip => {}
            DrawCmd::Meta {
                valid,
                rate_divisor,
            } => {
                match valid {
                    Valid::Every => out.u8(VALID_EVERY).u32(0),
                    Valid::Static => out.u8(VALID_STATIC).u32(0),
                    Valid::UntilChange(mask) => out.u8(VALID_UNTIL_CHANGE).u32(*mask),
                    Valid::Frames(n) => out.u8(VALID_FRAMES).u32(*n),
                };
                out.u8(*rate_divisor);
            }
        }
    }

    /// Reads the command a record of `record_tag` holds. Floats are as they came: whether they
    /// are finite and in range is for the checks of the game's side.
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
            tag::OUT_DRAW_SPRITE => DrawCmd::Sprite {
                picture: f.u8()?,
                src: read_rect(f)?,
                dst: read_rect(f)?,
                tint: read_color(f)?,
                flip: f.u8()?,
            },
            tag::OUT_DRAW_TEXT => DrawCmd::Text {
                font: f.u8()?,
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
            tag::OUT_DRAW_CLIP => DrawCmd::Clip(read_rect(f)?),
            tag::OUT_DRAW_END_CLIP => DrawCmd::EndClip,
            tag::OUT_DRAW_META => {
                let kind = f.u8()?;
                let n = f.u32()?;
                let valid = match (kind, n) {
                    (VALID_EVERY, 0) => Valid::Every,
                    (VALID_STATIC, 0) => Valid::Static,
                    (VALID_UNTIL_CHANGE, mask) => Valid::UntilChange(mask),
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
pub fn write_draw_list(commands: &[DrawCmd], block: &mut BlockWriter) -> Result<(), BlockError> {
    let mut out = Out::new(1);
    for command in commands {
        out.reset(1);
        command.write(&mut out);
        block.record(command.tag(), out.bytes()?)?;
    }
    Ok(())
}

/// The vertices a ring segment costs: two a step, one step more than the steps it is cut into. The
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
            DrawCmd::Sprite {
                picture: 3,
                src: rect(),
                dst: rect(),
                tint: [255; 4],
                flip: FLIP_X | FLIP_Y,
            },
            DrawCmd::Text {
                font: 1,
                text: "Damage".into(),
                at: p(4.0, 5.0),
                size: 14.0,
                align: TextAlign::Centre,
                color: [7; 4],
            },
            DrawCmd::Clip(rect()),
            DrawCmd::EndClip,
            DrawCmd::Meta {
                valid: Valid::UntilChange(0b101),
                rate_divisor: 2,
            },
        ]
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
        let mut listed = tag::DRAW_TAGS.to_vec();
        tags.sort();
        listed.sort();
        assert_eq!(tags, listed, "every draw tag has a command");
    }

    #[test]
    fn validity_round_trips() {
        for valid in [
            Valid::Every,
            Valid::Static,
            Valid::UntilChange(7),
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
