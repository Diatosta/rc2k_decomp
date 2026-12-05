//! The world drawing an editor handler returns for `editor.overlay`, checked whole before anything
//! looks at it, and how long a drawing stays good.
//!
//! Every number is held to its limit and refused with its reason, never clamped: a coordinate that
//! is not finite or lies outside the course, a width or size out of range, a polygon with too few
//! or too many corners, a text that may not be shown, more commands or vertices than the caps. The
//! checked drawing holds absolute places (the origin and the offset added in `f64`), so what the
//! game projects does not depend on the order of the commands.

use super::super::interface::text::check_text;
use super::super::interface::{open_block, read_record, too_many};
use crate::programs::Refusal;
use crate::stage_edit::view::Projection;
use rc2k_program::editor::event::EditorEvent;
use rc2k_program::editor::mode::{
    CHANGE_COURSE, CHANGE_DOCUMENT, CHANGE_SELECTION, OverlayValidity,
};
use rc2k_program::editor::overlay3::{MarkerShape, Overlay3Cmd};
use rc2k_program::limits::*;
use rc2k_program::tags::interface as tag;

/// A checked primitive: places in metres, as the course has them.
#[derive(Clone, Debug, PartialEq)]
pub enum Prim {
    Line {
        a: [f64; 3],
        b: [f64; 3],
        width: u8,
        rgba: [u8; 4],
    },
    Poly {
        points: Vec<[f64; 3]>,
        rgba: [u8; 4],
        filled: bool,
    },
    Marker {
        at: [f64; 3],
        shape: MarkerShape,
        size: u8,
        rgba: [u8; 4],
    },
    Label {
        at: [f64; 3],
        text: String,
        rgba: [u8; 4],
    },
}

/// A checked drawing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overlay3 {
    pub prims: Vec<Prim>,
    /// How many vertices the primitives have in all (a line two, a polygon its corners, a marker
    /// or a label one).
    pub vertices: usize,
}

fn finite_within(what: &str, v: f64) -> Result<f64, Refusal> {
    if v.is_finite() && v.abs() <= MAX_OVERLAY_METRES {
        Ok(v)
    } else {
        Err(Refusal::new(format!(
            "has {what} {v}, not a number within {MAX_OVERLAY_METRES} m of the course's origin"
        )))
    }
}

/// Checks the reply of `editor.overlay`.
pub fn decode_overlay(bytes: &[u8]) -> Result<Overlay3, Refusal> {
    let limit = EditorEvent::Overlay.limits().output_bytes;
    let block = open_block(bytes, limit, tag::EDITOR_OVERLAY_TAGS)?;
    if block.len() > MAX_OVERLAY_COMMANDS {
        return Err(too_many("drawing commands", MAX_OVERLAY_COMMANDS));
    }
    let mut origin = [0.0f64; 3];
    let mut out = Overlay3::default();
    for record in block.records() {
        let command = read_record(record.tag, record.data, 1, |f| {
            Overlay3Cmd::read(record.tag, f)
        })?;
        match command {
            Overlay3Cmd::Origin(o) => {
                for (k, v) in o.iter().enumerate() {
                    origin[k] = finite_within("an origin of", *v)?;
                }
            }
            Overlay3Cmd::Line { a, b, width, rgba } => {
                if !(1..=MAX_OVERLAY_LINE_PX).contains(&width) {
                    return Err(Refusal::new(format!(
                        "has a line {width} pixels wide, not 1 to {MAX_OVERLAY_LINE_PX}"
                    )));
                }
                let (a, b) = (place(origin, a)?, place(origin, b)?);
                out.prims.push(Prim::Line { a, b, width, rgba });
                out.vertices += 2;
            }
            Overlay3Cmd::Poly {
                points,
                rgba,
                filled,
            } => {
                if !(3..=MAX_OVERLAY_POLY_POINTS).contains(&points.len()) {
                    return Err(Refusal::new(format!(
                        "has a polygon of {} corners, not 3 to {MAX_OVERLAY_POLY_POINTS}",
                        points.len()
                    )));
                }
                let points = points
                    .into_iter()
                    .map(|p| place(origin, p))
                    .collect::<Result<Vec<_>, _>>()?;
                out.vertices += points.len();
                out.prims.push(Prim::Poly {
                    points,
                    rgba,
                    filled,
                });
            }
            Overlay3Cmd::Marker {
                at,
                shape,
                size,
                rgba,
            } => {
                if !(1..=MAX_OVERLAY_MARKER_PX).contains(&size) {
                    return Err(Refusal::new(format!(
                        "has a marker {size} pixels big, not 1 to {MAX_OVERLAY_MARKER_PX}"
                    )));
                }
                out.prims.push(Prim::Marker {
                    at: place(origin, at)?,
                    shape,
                    size,
                    rgba,
                });
                out.vertices += 1;
            }
            Overlay3Cmd::Label { at, text, rgba } => {
                check_text("label", &text, MAX_OVERLAY_LABEL_CHARS, false, false)?;
                out.prims.push(Prim::Label {
                    at: place(origin, at)?,
                    text,
                    rgba,
                });
                out.vertices += 1;
            }
        }
        if out.vertices > MAX_OVERLAY_VERTICES {
            return Err(too_many("vertices", MAX_OVERLAY_VERTICES));
        }
    }
    Ok(out)
}

/// The place an offset from `origin` is, held to the course's range.
fn place(origin: [f64; 3], offset: [f32; 3]) -> Result<[f64; 3], Refusal> {
    let mut at = [0.0; 3];
    for k in 0..3 {
        let o = f64::from(offset[k]);
        finite_within("an offset of", o)?;
        at[k] = finite_within("a place of", origin[k] + o)?;
    }
    Ok(at)
}

/// What a drawing was made at and what it may depend on: the editor's counts of changes and the
/// camera's place in metres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stamp {
    pub course: u32,
    pub document: u32,
    pub selection: u32,
    pub camera: [f64; 3],
}

/// Whether a drawing made at `drawn` is still good at `now` for an overlay with `valid`. The
/// course and the document changing end every drawing but one of an `UntilChange` that does not
/// name them; the camera ends a `Camera` one by going further than its radius.
pub fn still_good(valid: OverlayValidity, drawn: &Stamp, now: &Stamp) -> bool {
    let course = drawn.course == now.course;
    let document = drawn.document == now.document;
    match valid {
        OverlayValidity::Static => course && document,
        OverlayValidity::UntilChange(mask) => {
            (mask & CHANGE_COURSE == 0 || course)
                && (mask & CHANGE_DOCUMENT == 0 || document)
                && (mask & CHANGE_SELECTION == 0 || drawn.selection == now.selection)
        }
        OverlayValidity::Camera(radius) => {
            let moved: f64 = (0..3)
                .map(|k| (drawn.camera[k] - now.camera[k]).powi(2))
                .sum::<f64>()
                .sqrt();
            course && document && moved <= f64::from(radius)
        }
        OverlayValidity::Every => false,
    }
}

/// A primitive on the screen, in pixels of the game's screen.
#[derive(Clone, Debug, PartialEq)]
pub enum Drawn {
    Line {
        a: [f64; 2],
        b: [f64; 2],
        /// Where the ends are in the course, in metres: a short line is a part of a mark (a pole),
        /// and is faded and hidden behind the scene as the mark's marker and label are (`is_mark`).
        world: [[f64; 3]; 2],
        width: u8,
        rgba: [u8; 4],
    },
    /// A polygon's outline as segments (each cut at the near plane by itself), or its fill (the
    /// polygon cut at the plane; the fill is meant for convex polygons).
    Outline {
        segments: Vec<([f64; 2], [f64; 2])>,
        rgba: [u8; 4],
    },
    Fill {
        corners: Vec<[f64; 2]>,
        rgba: [u8; 4],
    },
    Marker {
        at: [f64; 2],
        /// Where the marker is in the course, in metres: the editor hides a marker behind the scene
        /// and fades it with its distance, as a label.
        world: [f64; 3],
        shape: MarkerShape,
        size: u8,
        rgba: [u8; 4],
    },
    Label {
        at: [f64; 2],
        /// Where the label is anchored in the course, in metres: the editor hides a label behind
        /// the scene and fades it with its distance.
        world: [f64; 3],
        text: String,
        rgba: [u8; 4],
    },
}

/// The longest line, in metres, that is taken for a part of a mark (a pole under a marker) and
/// not for a stretch of an outline: it is faded and hidden behind the scene as a marker is.
pub const MARK_LINE_METRES: f64 = 5.0;

/// Whether a line with ends at `world` (metres) is short enough to be a part of a mark.
pub fn is_mark_line(world: &[[f64; 3]; 2]) -> bool {
    let square: f64 = (0..3).map(|k| (world[0][k] - world[1][k]).powi(2)).sum();
    square <= MARK_LINE_METRES * MARK_LINE_METRES
}

/// A label or marker is as it was drawn within this many metres of the eye.
pub const LABEL_FULL_METRES: f64 = 60.0;
/// A label or marker is gone beyond this many metres from the eye.
pub const LABEL_GONE_METRES: f64 = 240.0;

/// How much of a label's colour shows at a distance (0 .. 1): all of it near, fading out to
/// nothing between the two limits.
pub fn label_fade(metres: f64) -> f64 {
    ((LABEL_GONE_METRES - metres) / (LABEL_GONE_METRES - LABEL_FULL_METRES)).clamp(0.0, 1.0)
}

impl Overlay3 {
    /// The drawing on the screen through `view`, in drawing order; what is wholly behind the eye
    /// is left out, what crosses the near plane is cut there.
    pub fn project(&self, view: &Projection) -> Vec<Drawn> {
        let units = |p: &[f64; 3]| p.map(|m| m * f64::from(crate::stage_edit::image::UNIT));
        let mut drawn = Vec::with_capacity(self.prims.len());
        for prim in &self.prims {
            match prim {
                Prim::Line { a, b, width, rgba } => {
                    if let Some((screen_a, screen_b)) =
                        view.project_segment_units(units(a), units(b))
                    {
                        drawn.push(Drawn::Line {
                            a: screen_a,
                            b: screen_b,
                            world: [*a, *b],
                            width: *width,
                            rgba: *rgba,
                        });
                    }
                }
                Prim::Poly {
                    points,
                    rgba,
                    filled: false,
                } => {
                    let segments: Vec<_> = (0..points.len())
                        .filter_map(|k| {
                            let next = &points[(k + 1) % points.len()];
                            view.project_segment_units(units(&points[k]), units(next))
                        })
                        .collect();
                    if !segments.is_empty() {
                        drawn.push(Drawn::Outline {
                            segments,
                            rgba: *rgba,
                        });
                    }
                }
                Prim::Poly {
                    points,
                    rgba,
                    filled: true,
                } => {
                    let corners =
                        view.project_polygon_units(&points.iter().map(units).collect::<Vec<_>>());
                    if !corners.is_empty() {
                        drawn.push(Drawn::Fill {
                            corners,
                            rgba: *rgba,
                        });
                    }
                }
                Prim::Marker {
                    at,
                    shape,
                    size,
                    rgba,
                } => {
                    let world = *at;
                    if let Some(at) = view.project_units(units(&world)) {
                        drawn.push(Drawn::Marker {
                            at,
                            world,
                            shape: *shape,
                            size: *size,
                            rgba: *rgba,
                        });
                    }
                }
                Prim::Label { at, text, rgba } => {
                    let world = *at;
                    if let Some(at) = view.project_units(units(at)) {
                        drawn.push(Drawn::Label {
                            at,
                            world,
                            text: text.clone(),
                            rgba: *rgba,
                        });
                    }
                }
            }
        }
        drawn
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::block::BlockWriter;
    use rc2k_program::editor::overlay3::overlay_reply;

    fn line(a: [f32; 3], b: [f32; 3]) -> Overlay3Cmd {
        Overlay3Cmd::Line {
            a,
            b,
            width: 2,
            rgba: [255, 0, 0, 255],
        }
    }

    fn decode(commands: &[Overlay3Cmd]) -> Result<Overlay3, Refusal> {
        decode_overlay(&overlay_reply(commands).unwrap())
    }

    #[test]
    fn the_origin_is_added_to_the_offsets_in_double_precision() {
        let got = decode(&[
            Overlay3Cmd::Origin([30_000.0, 100.0, -20_000.0]),
            line([0.25, 1.0, 0.0], [0.5, 1.0, 0.0]),
            Overlay3Cmd::Origin([0.0; 3]),
            Overlay3Cmd::Marker {
                at: [1.0, 2.0, 3.0],
                shape: MarkerShape::Cross,
                size: 6,
                rgba: [0; 4],
            },
        ])
        .unwrap();
        assert_eq!(got.vertices, 3);
        let Prim::Line { a, b, .. } = &got.prims[0] else {
            panic!()
        };
        assert_eq!(*a, [30_000.25, 101.0, -20_000.0]);
        assert_eq!(*b, [30_000.5, 101.0, -20_000.0]);
        assert!(matches!(&got.prims[1], Prim::Marker { at, .. } if *at == [1.0, 2.0, 3.0]));
    }

    #[test]
    fn what_is_out_of_range_or_not_a_number_is_refused() {
        let bad = |c: Overlay3Cmd| decode(&[c]).is_err();
        assert!(bad(Overlay3Cmd::Origin([f64::NAN, 0.0, 0.0])));
        assert!(bad(Overlay3Cmd::Origin([
            0.0,
            MAX_OVERLAY_METRES + 1.0,
            0.0
        ])));
        assert!(bad(line([f32::NAN, 0.0, 0.0], [0.0; 3])));
        assert!(bad(line([0.0; 3], [f32::INFINITY, 0.0, 0.0])));
        assert!(bad(line([0.0; 3], [40_000.0, 0.0, 0.0])));
        // The offset is fine, the sum is not.
        assert!(
            decode(&[
                Overlay3Cmd::Origin([30_000.0, 0.0, 0.0]),
                line([0.0; 3], [5000.0, 0.0, 0.0]),
            ])
            .is_err()
        );
        for width in [0, MAX_OVERLAY_LINE_PX + 1] {
            assert!(bad(Overlay3Cmd::Line {
                a: [0.0; 3],
                b: [1.0; 3],
                width,
                rgba: [0; 4],
            }));
        }
        for size in [0, MAX_OVERLAY_MARKER_PX + 1] {
            assert!(bad(Overlay3Cmd::Marker {
                at: [0.0; 3],
                shape: MarkerShape::Square,
                size,
                rgba: [0; 4],
            }));
        }
        for corners in [2, MAX_OVERLAY_POLY_POINTS + 1] {
            assert!(bad(Overlay3Cmd::Poly {
                points: vec![[0.0; 3]; corners],
                rgba: [0; 4],
                filled: false,
            }));
        }
        for text in [
            "",
            "a\u{202e}b",
            "a\nb",
            &"x".repeat(MAX_OVERLAY_LABEL_CHARS + 1),
        ] {
            assert!(bad(Overlay3Cmd::Label {
                at: [0.0; 3],
                text: text.to_owned(),
                rgba: [0; 4],
            }));
        }
        assert!(!bad(Overlay3Cmd::Label {
            at: [0.0; 3],
            text: "x".repeat(MAX_OVERLAY_LABEL_CHARS),
            rgba: [0; 4],
        }));
    }

    #[test]
    fn a_short_line_is_a_part_of_a_mark_and_a_long_one_is_not() {
        assert!(is_mark_line(&[[0.0, 0.0, 0.0], [0.0, 1.5, 0.0]]));
        assert!(!is_mark_line(&[[0.0, 0.0, 0.0], [30.0, 0.0, 0.0]]));
    }

    #[test]
    fn the_command_and_vertex_caps_hold_to_the_last_one() {
        let one = line([0.0; 3], [1.0; 3]);
        assert!(decode(&vec![one.clone(); MAX_OVERLAY_COMMANDS]).is_ok());
        assert!(decode(&vec![one; MAX_OVERLAY_COMMANDS + 1]).is_err());
        // Polygons of 16 corners: 1000 of them are exactly 16 000 vertices, one more is refused.
        let poly = Overlay3Cmd::Poly {
            points: vec![[1.0; 3]; MAX_OVERLAY_POLY_POINTS],
            rgba: [0; 4],
            filled: false,
        };
        let most = MAX_OVERLAY_VERTICES / MAX_OVERLAY_POLY_POINTS;
        assert_eq!(
            decode(&vec![poly.clone(); most]).unwrap().vertices,
            MAX_OVERLAY_VERTICES
        );
        let mut over = vec![poly; most];
        over.push(Overlay3Cmd::Marker {
            at: [0.0; 3],
            shape: MarkerShape::Circle,
            size: 3,
            rgba: [0; 4],
        });
        assert!(decode(&over).is_err());
    }

    #[test]
    fn a_label_is_whole_near_and_fades_out_with_distance() {
        assert_eq!(label_fade(0.0), 1.0);
        assert_eq!(label_fade(LABEL_FULL_METRES), 1.0);
        assert_eq!(label_fade(LABEL_GONE_METRES), 0.0);
        assert_eq!(label_fade(LABEL_GONE_METRES * 3.0), 0.0);
        let half = (LABEL_FULL_METRES + LABEL_GONE_METRES) / 2.0;
        assert!((label_fade(half) - 0.5).abs() < 1e-9);
    }

    #[test]
    fn whatever_the_bytes_are_the_decoder_never_panics_and_never_exceeds_the_caps() {
        // A deterministic spread of odd blocks: valid records with every byte flipped in turn, and
        // pseudo-random bytes.
        let base = overlay_reply(&[
            Overlay3Cmd::Origin([1.0, 2.0, 3.0]),
            line([0.0; 3], [1.0; 3]),
            Overlay3Cmd::Poly {
                points: vec![[0.0; 3], [1.0; 3], [2.0; 3]],
                rgba: [1; 4],
                filled: true,
            },
            Overlay3Cmd::Label {
                at: [0.0; 3],
                text: "x".into(),
                rgba: [1; 4],
            },
        ])
        .unwrap();
        let check = |bytes: &[u8]| {
            if let Ok(o) = decode_overlay(bytes) {
                assert!(o.vertices <= MAX_OVERLAY_VERTICES);
                assert!(o.prims.len() <= MAX_OVERLAY_COMMANDS);
            }
        };
        for at in 0..base.len() {
            for flip in [0x01u8, 0x80, 0xFF] {
                let mut bytes = base.clone();
                bytes[at] ^= flip;
                check(&bytes);
            }
            check(&base[..at]);
        }
        let mut state = 0x2545_F491_4F6C_DD1Du64;
        for _ in 0..2000 {
            let len = {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state % 200) as usize
            };
            let bytes: Vec<u8> = (0..len)
                .map(|_| {
                    state ^= state << 13;
                    state ^= state >> 7;
                    state ^= state << 17;
                    (state >> 24) as u8
                })
                .collect();
            check(&bytes);
        }
        // A record of a tag no drawing has.
        let mut w = BlockWriter::new();
        w.record(tag::OUT_EDITOR_OP, &[1, 0]).unwrap();
        assert!(decode_overlay(&w.finish()).is_err());
    }

    #[test]
    fn a_drawing_stays_good_as_its_validity_says() {
        let at = Stamp {
            course: 1,
            document: 1,
            selection: 1,
            camera: [0.0; 3],
        };
        let moved = |dx: f64| Stamp {
            camera: [dx, 0.0, 0.0],
            ..at
        };
        let doc = Stamp { document: 2, ..at };
        let sel = Stamp { selection: 2, ..at };
        let course = Stamp { course: 2, ..at };
        assert!(still_good(OverlayValidity::Static, &at, &moved(5000.0)));
        assert!(still_good(OverlayValidity::Static, &at, &sel));
        assert!(!still_good(OverlayValidity::Static, &at, &doc));
        assert!(!still_good(OverlayValidity::Static, &at, &course));
        let only_selection = OverlayValidity::UntilChange(CHANGE_SELECTION);
        assert!(still_good(only_selection, &at, &doc));
        assert!(!still_good(only_selection, &at, &sel));
        let doc_and_course = OverlayValidity::UntilChange(CHANGE_DOCUMENT | CHANGE_COURSE);
        assert!(still_good(doc_and_course, &at, &sel));
        assert!(!still_good(doc_and_course, &at, &doc));
        assert!(!still_good(doc_and_course, &at, &course));
        assert!(still_good(OverlayValidity::UntilChange(0), &at, &course));
        let near = OverlayValidity::Camera(10);
        assert!(still_good(near, &at, &moved(10.0)));
        assert!(!still_good(near, &at, &moved(10.5)));
        assert!(!still_good(near, &at, &doc));
        assert!(!still_good(OverlayValidity::Every, &at, &at));
    }

    #[test]
    fn a_drawing_is_projected_cut_at_the_near_plane_and_what_is_behind_is_left_out() {
        let mut m = [0f32; 16];
        (m[0], m[5], m[10]) = (1.0, 1.0, 1.0);
        let view = Projection::new(m, 100.0, [50.0, 40.0]);
        let got = decode(&[
            // Ahead, and behind.
            Overlay3Cmd::Marker {
                at: [0.0, 0.0, 4.0],
                shape: MarkerShape::Cross,
                size: 4,
                rgba: [1; 4],
            },
            Overlay3Cmd::Marker {
                at: [0.0, 0.0, -4.0],
                shape: MarkerShape::Cross,
                size: 4,
                rgba: [1; 4],
            },
            // A line through the plane is cut, a polygon through it keeps its part.
            line([0.0, 0.0, 4.0], [0.0, 0.0, -4.0]),
            Overlay3Cmd::Poly {
                points: vec![[0.0, 0.0, 4.0], [1.0, 0.0, 4.0], [0.0, 1.0, -4.0]],
                rgba: [1; 4],
                filled: true,
            },
            Overlay3Cmd::Poly {
                points: vec![[0.0, 0.0, -4.0], [1.0, 0.0, -4.0], [0.0, 1.0, -4.0]],
                rgba: [1; 4],
                filled: false,
            },
        ])
        .unwrap();
        let drawn = got.project(&view);
        assert_eq!(drawn.len(), 3, "{drawn:?}");
        assert!(matches!(drawn[0], Drawn::Marker { .. }));
        assert!(matches!(drawn[1], Drawn::Line { .. }));
        assert!(matches!(&drawn[2], Drawn::Fill { corners, .. } if corners.len() == 4));
    }
}
