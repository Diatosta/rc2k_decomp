//! A checked draw list as filled shapes and texts in screen pixels: every command put where its
//! anchor, the view and the player's style say, cut to its clips and to the view's part of the
//! screen. Each shape is one convex polygon with one colour; the game turns them into triangles.
//! A text is kept whole, with the area it is cut to (`text::TextRun`).
//!
//! Angles are in radians, 0 along +x and growing towards +y (clockwise on the screen).

use super::text::{GameFont, TextRun, font_bytes};
use super::view::{PxRect, Style, ViewBox};
use crate::math::portable;
use rc2k_program::draw::{
    Anchor, Blend, DrawCmd, HAnchor, Point, RectF, Rgba, VAnchor, arc_vertices,
};

/// The most points a shape has: a polygon's 16, plus one for each side a clip can add.
pub const MOST_POINTS: usize = 16 + 4;

/// One convex shape of one colour.
#[derive(Clone, Debug, PartialEq)]
pub struct Fill {
    pub blend: Blend,
    pub colour: Rgba,
    /// The corners in screen pixels, in order (3 to `MOST_POINTS`).
    pub points: Vec<[f32; 2]>,
}

/// What the list asked for that the game does not draw yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NotDrawn {
    pub sprites: u32,
}

/// A list as shapes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shapes {
    pub fills: Vec<Fill>,
    /// The texts, in the order of the list; the game draws them over the fills.
    pub texts: Vec<TextRun>,
    pub not_drawn: NotDrawn,
}

/// The points of `rect`, clockwise from its corner.
fn rect_points(rect: &RectF) -> [Point; 4] {
    [
        Point {
            x: rect.x,
            y: rect.y,
        },
        Point {
            x: rect.x + rect.w,
            y: rect.y,
        },
        Point {
            x: rect.x + rect.w,
            y: rect.y + rect.h,
        },
        Point {
            x: rect.x,
            y: rect.y + rect.h,
        },
    ]
}

/// A shape smaller than this (square pixels) is a line or a point: not drawn.
const MIN_AREA: f32 = 1e-4;

/// The area of a polygon (the shoelace sum), whichever way round it goes.
fn area(points: &[[f32; 2]]) -> f32 {
    let twice: f32 = (0..points.len())
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % points.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    twice.abs() / 2.0
}

/// `points` cut to `clip` (Sutherland-Hodgman: a convex shape stays one). Fewer than three points
/// is nothing.
pub fn clip_to(points: &[[f32; 2]], clip: &PxRect) -> Vec<[f32; 2]> {
    // Each edge: which side is in, as the axis, the limit and whether the limit is a minimum.
    let edges: [(usize, f32, bool); 4] = [
        (0, clip.x, true),
        (0, clip.right(), false),
        (1, clip.y, true),
        (1, clip.bottom(), false),
    ];
    let mut shape = points.to_vec();
    for (axis, limit, minimum) in edges {
        let inside = |p: &[f32; 2]| {
            if minimum {
                p[axis] >= limit
            } else {
                p[axis] <= limit
            }
        };
        let mut next = Vec::with_capacity(shape.len() + 2);
        for (i, from) in shape.iter().enumerate() {
            let to = &shape[(i + 1) % shape.len()];
            let (a, b) = (inside(from), inside(to));
            if a {
                next.push(*from);
            }
            if a != b {
                let t = (limit - from[axis]) / (to[axis] - from[axis]);
                let mut cut = [
                    from[0] + (to[0] - from[0]) * t,
                    from[1] + (to[1] - from[1]) * t,
                ];
                cut[axis] = limit;
                next.push(cut);
            }
        }
        shape = next;
        if shape.len() < 3 {
            return Vec::new();
        }
    }
    shape
}

struct Builder<'a> {
    view: &'a ViewBox,
    style: &'a Style,
    anchor: Anchor,
    blend: Blend,
    /// The areas drawing is held to, the part first; `None` is an empty one.
    clips: Vec<Option<PxRect>>,
    out: Shapes,
}

impl Builder<'_> {
    fn px(&self, p: Point) -> [f32; 2] {
        self.view.to_pixels(self.anchor, self.style, p.x, p.y)
    }

    /// The area drawing is held to now: the part, and every clip.
    fn clip(&self) -> Option<PxRect> {
        self.clips.last().copied().flatten()
    }

    fn fill(&mut self, colour: Rgba, points: Vec<[f32; 2]>) {
        if colour[3] == 0 {
            return;
        }
        let Some(clip) = self.clip() else {
            return;
        };
        let points = clip_to(&points, &clip);
        if points.len() >= 3 && area(&points) > MIN_AREA {
            self.out.fills.push(Fill {
                blend: self.blend,
                colour,
                points,
            });
        }
    }

    fn command(&mut self, command: &DrawCmd) {
        match command {
            DrawCmd::Anchor(a) => self.anchor = *a,
            DrawCmd::Blend(b) => self.blend = *b,
            DrawCmd::Rect { rect, color } => {
                let points = rect_points(rect).map(|p| self.px(p)).to_vec();
                self.fill(*color, points);
            }
            DrawCmd::Line {
                from,
                to,
                width,
                color,
            } => {
                let (a, b) = (self.px(*from), self.px(*to));
                let half = self.view.length(self.style, *width) / 2.0;
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let length = (dx * dx + dy * dy).sqrt();
                if length > 0.0 && half > 0.0 {
                    let (nx, ny) = (-dy / length * half, dx / length * half);
                    self.fill(
                        *color,
                        vec![
                            [a[0] + nx, a[1] + ny],
                            [b[0] + nx, b[1] + ny],
                            [b[0] - nx, b[1] - ny],
                            [a[0] - nx, a[1] - ny],
                        ],
                    );
                }
            }
            DrawCmd::Poly { points, color } => {
                let points = points.iter().map(|p| self.px(*p)).collect();
                self.fill(*color, points);
            }
            DrawCmd::Arc {
                centre,
                r0,
                r1,
                a0,
                a1,
                color,
            } => self.arc(*centre, *r0, *r1, *a0, *a1, *color),
            DrawCmd::Sprite { .. } => self.out.not_drawn.sprites += 1,
            DrawCmd::Text {
                font,
                text,
                at,
                size,
                align,
                color,
            } => self.text(*font, text, *at, *size, *align, *color),
            DrawCmd::Clip(rect) => {
                let corners = rect_points(rect).map(|p| self.px(p));
                let (mut low, mut high) = (corners[0], corners[0]);
                for c in &corners {
                    low = [low[0].min(c[0]), low[1].min(c[1])];
                    high = [high[0].max(c[0]), high[1].max(c[1])];
                }
                let asked = PxRect {
                    x: low[0],
                    y: low[1],
                    w: high[0] - low[0],
                    h: high[1] - low[1],
                };
                // An empty clip is kept as an empty one: nothing is drawn inside it.
                let now = self.clip().and_then(|c| c.meet(&asked));
                self.clips.push(now);
            }
            DrawCmd::EndClip => {
                // The decoder checked that clips nest; the part's own entry stays.
                if self.clips.len() > 1 {
                    self.clips.pop();
                }
            }
            DrawCmd::Meta { .. } => {}
        }
    }

    fn text(
        &mut self,
        font: u8,
        text: &str,
        at: Point,
        size: f32,
        align: rc2k_program::draw::TextAlign,
        colour: Rgba,
    ) {
        let (Some(font), Some(clip)) = (GameFont::of_number(font), self.clip()) else {
            return;
        };
        let height = self.view.length(self.style, size);
        if colour[3] == 0 || text.is_empty() || height <= 0.0 {
            return;
        }
        self.out.texts.push(TextRun {
            font,
            text: font_bytes(text),
            at: self.px(at),
            height,
            align,
            colour,
            clip,
        });
    }

    fn arc(&mut self, centre: Point, r0: f32, r1: f32, a0: f32, a1: f32, colour: Rgba) {
        let Some(vertices) = arc_vertices(a0, a1) else {
            return;
        };
        let steps = (vertices / 2 - 1).max(1);
        let c = self.px(centre);
        let (inner, outer) = (
            self.view.length(self.style, r0),
            self.view.length(self.style, r1),
        );
        let at = |radius: f32, step: u32| {
            let angle = f64::from(a0)
                + (f64::from(a1) - f64::from(a0)) * f64::from(step) / f64::from(steps);
            let (sin, cos) = portable::sin_cos(angle);
            [c[0] + radius * cos as f32, c[1] + radius * sin as f32]
        };
        if outer <= 0.0 {
            return;
        }
        for step in 0..steps {
            let points = if inner <= 0.0 {
                vec![c, at(outer, step), at(outer, step + 1)]
            } else {
                vec![
                    at(outer, step),
                    at(outer, step + 1),
                    at(inner, step + 1),
                    at(inner, step),
                ]
            };
            self.fill(colour, points);
        }
    }
}

/// The shapes of `commands` on `view`, put by `style`. Sprites are counted, not drawn.
pub fn shapes_of(commands: &[DrawCmd], view: &ViewBox, style: &Style) -> Shapes {
    let mut builder = Builder {
        view,
        style,
        anchor: Anchor {
            h: HAnchor::Left,
            v: VAnchor::Top,
        },
        blend: Blend::Alpha,
        clips: vec![Some(view.part)],
        out: Shapes::default(),
    };
    for command in commands {
        builder.command(command);
    }
    builder.out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::anchor::BoxRatio;

    fn view() -> ViewBox {
        ViewBox::new([0, 0, 800, 600], [0, 0, 800, 600], BoxRatio::Full).unwrap()
    }

    fn rect(x: f32, y: f32, w: f32, h: f32) -> RectF {
        RectF { x, y, w, h }
    }

    #[test]
    fn a_rect_is_a_shape_where_its_anchor_puts_it() {
        let list = [
            DrawCmd::Anchor(Anchor {
                h: HAnchor::Right,
                v: VAnchor::Bottom,
            }),
            DrawCmd::Rect {
                rect: rect(-100.0, -50.0, 40.0, 20.0),
                color: [1, 2, 3, 255],
            },
        ];
        let shapes = shapes_of(&list, &view(), &Style::PLAIN);
        assert_eq!(shapes.fills.len(), 1);
        assert_eq!(
            shapes.fills[0].points,
            [
                [700.0, 550.0],
                [740.0, 550.0],
                [740.0, 570.0],
                [700.0, 570.0]
            ]
        );
        assert_eq!(shapes.fills[0].colour, [1, 2, 3, 255]);
    }

    #[test]
    fn a_shape_is_cut_to_the_part_and_to_clips() {
        let part = ViewBox::new([400, 0, 400, 300], [0, 0, 400, 300], BoxRatio::Full).unwrap();
        // Half out of the left edge of the part.
        let list = [DrawCmd::Rect {
            rect: rect(-40.0, 10.0, 80.0, 10.0),
            color: [0, 0, 0, 255],
        }];
        let cut = shapes_of(&list, &part, &Style::PLAIN);
        let xs: Vec<f32> = cut.fills[0].points.iter().map(|p| p[0]).collect();
        assert!(xs.iter().all(|&x| x >= 400.0), "{xs:?}");
        // A clip, and the shape fully outside it.
        let list = [
            DrawCmd::Clip(rect(0.0, 0.0, 50.0, 50.0)),
            DrawCmd::Rect {
                rect: rect(40.0, 0.0, 100.0, 10.0),
                color: [0, 0, 0, 255],
            },
            DrawCmd::Rect {
                rect: rect(60.0, 0.0, 10.0, 10.0),
                color: [0, 0, 0, 255],
            },
            DrawCmd::EndClip,
            DrawCmd::Rect {
                rect: rect(60.0, 0.0, 10.0, 10.0),
                color: [0, 0, 0, 255],
            },
        ];
        let shapes = shapes_of(&list, &view(), &Style::PLAIN);
        assert_eq!(shapes.fills.len(), 2);
        assert_eq!(
            shapes.fills[0]
                .points
                .iter()
                .map(|p| p[0])
                .fold(0.0, f32::max),
            50.0
        );
    }

    #[test]
    fn nested_clips_meet_and_an_empty_one_hides_what_is_in_it() {
        let list = [
            DrawCmd::Clip(rect(0.0, 0.0, 100.0, 100.0)),
            DrawCmd::Clip(rect(200.0, 0.0, 100.0, 100.0)),
            DrawCmd::Rect {
                rect: rect(0.0, 0.0, 400.0, 400.0),
                color: [0, 0, 0, 255],
            },
            DrawCmd::EndClip,
            DrawCmd::Rect {
                rect: rect(0.0, 0.0, 400.0, 400.0),
                color: [9, 0, 0, 255],
            },
            DrawCmd::EndClip,
        ];
        let shapes = shapes_of(&list, &view(), &Style::PLAIN);
        assert_eq!(shapes.fills.len(), 1);
        assert_eq!(shapes.fills[0].colour[0], 9);
        assert_eq!(shapes.fills[0].points[2], [100.0, 100.0]);
    }

    #[test]
    fn a_line_is_a_quad_of_its_width_and_an_arc_a_ring_of_quads() {
        let line = [DrawCmd::Line {
            from: Point { x: 10.0, y: 10.0 },
            to: Point { x: 110.0, y: 10.0 },
            width: 4.0,
            color: [0, 0, 0, 255],
        }];
        let shapes = shapes_of(&line, &view(), &Style::PLAIN);
        let ys: Vec<f32> = shapes.fills[0].points.iter().map(|p| p[1]).collect();
        assert_eq!(ys.iter().cloned().fold(f32::MAX, f32::min), 8.0);
        assert_eq!(ys.iter().cloned().fold(f32::MIN, f32::max), 12.0);
        let arc = [DrawCmd::Arc {
            centre: Point { x: 200.0, y: 200.0 },
            r0: 20.0,
            r1: 30.0,
            a0: 0.0,
            a1: core::f32::consts::PI,
            color: [0, 0, 0, 255],
        }];
        let ring = shapes_of(&arc, &view(), &Style::PLAIN);
        assert_eq!(ring.fills.len(), 24);
        assert!(ring.fills.iter().all(|f| f.points.len() == 4));
        // The half ring lies below the centre (angles grow towards +y).
        assert!(
            ring.fills
                .iter()
                .flat_map(|f| &f.points)
                .all(|p| p[1] >= 199.9)
        );
        // With no inner radius the ring is a disc of fans.
        let disc = [DrawCmd::Arc {
            centre: Point { x: 200.0, y: 200.0 },
            r0: 0.0,
            r1: 30.0,
            a0: 0.0,
            a1: core::f32::consts::TAU,
            color: [0, 0, 0, 255],
        }];
        let fans = shapes_of(&disc, &view(), &Style::PLAIN);
        assert_eq!(fans.fills.len(), 48);
        assert!(fans.fills.iter().all(|f| f.points.len() == 3));
    }

    #[test]
    fn invisible_and_empty_things_make_no_shape_and_sprites_are_counted() {
        let list = [
            DrawCmd::Rect {
                rect: rect(0.0, 0.0, 10.0, 10.0),
                color: [1, 1, 1, 0],
            },
            DrawCmd::Rect {
                rect: rect(0.0, 0.0, 0.0, 10.0),
                color: [1, 1, 1, 255],
            },
            DrawCmd::Line {
                from: Point { x: 1.0, y: 1.0 },
                to: Point { x: 1.0, y: 1.0 },
                width: 3.0,
                color: [1, 1, 1, 255],
            },
            DrawCmd::Sprite {
                picture: 0,
                src: rect(0.0, 0.0, 1.0, 1.0),
                dst: rect(0.0, 0.0, 1.0, 1.0),
                tint: [255; 4],
                flip: 0,
            },
            DrawCmd::Text {
                font: 0,
                text: "x".into(),
                at: Point { x: 0.0, y: 0.0 },
                size: 10.0,
                align: rc2k_program::draw::TextAlign::Left,
                color: [255, 255, 255, 0],
            },
            DrawCmd::Meta {
                valid: rc2k_program::draw::Valid::Static,
                rate_divisor: 1,
            },
        ];
        let shapes = shapes_of(&list, &view(), &Style::PLAIN);
        assert!(shapes.fills.is_empty());
        assert!(shapes.texts.is_empty());
        assert_eq!(shapes.not_drawn, NotDrawn { sprites: 1 });
    }

    #[test]
    fn a_text_is_put_by_its_anchor_style_and_clips() {
        let text = |at_x: f32| DrawCmd::Text {
            font: 1,
            text: "Hi 5".into(),
            at: Point { x: at_x, y: 10.0 },
            size: 20.0,
            align: rc2k_program::draw::TextAlign::Centre,
            color: [9, 8, 7, 200],
        };
        let list = [
            DrawCmd::Anchor(Anchor {
                h: HAnchor::Right,
                v: VAnchor::Top,
            }),
            text(-50.0),
            DrawCmd::Clip(rect(-100.0, 0.0, 30.0, 100.0)),
            text(-10.0),
            DrawCmd::EndClip,
        ];
        let style = Style {
            scale: 2.0,
            dx: 0.0,
            dy: 4.0,
        };
        let shapes = shapes_of(&list, &view(), &style);
        assert!(shapes.fills.is_empty());
        assert_eq!(shapes.texts.len(), 2);
        let run = &shapes.texts[0];
        assert_eq!(run.text, b"HI 5");
        assert_eq!(run.font, GameFont::Bright);
        assert_eq!(run.at, [700.0, 24.0]);
        assert_eq!(run.height, 40.0);
        assert_eq!(run.colour, [9, 8, 7, 200]);
        assert_eq!(run.clip.w, 800.0);
        // The second lies in a clip: x from 600 to 660.
        let clipped = &shapes.texts[1];
        assert_eq!((clipped.clip.x, clipped.clip.w), (600.0, 60.0));
        // A clip with nothing in it hides its texts.
        let hidden = shapes_of(
            &[
                DrawCmd::Clip(rect(0.0, 0.0, 10.0, 10.0)),
                DrawCmd::Clip(rect(50.0, 50.0, 10.0, 10.0)),
                text(0.0),
            ],
            &view(),
            &Style::PLAIN,
        );
        assert!(hidden.texts.is_empty());
    }

    #[test]
    fn the_blend_and_the_style_apply() {
        let list = [
            DrawCmd::Blend(Blend::Add),
            DrawCmd::Rect {
                rect: rect(10.0, 10.0, 10.0, 10.0),
                color: [1, 1, 1, 255],
            },
        ];
        let style = Style {
            scale: 2.0,
            dx: 5.0,
            dy: 0.0,
        };
        let shapes = shapes_of(&list, &view(), &style);
        assert_eq!(shapes.fills[0].blend, Blend::Add);
        assert_eq!(shapes.fills[0].points[0], [25.0, 20.0]);
        assert_eq!(shapes.fills[0].points[2], [45.0, 40.0]);
    }
}
