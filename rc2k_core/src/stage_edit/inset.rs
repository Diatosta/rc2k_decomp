//! The editors' second view: a small picture of the scene in a corner of the view, perspective while
//! the main view is orthographic and the other way round. It looks at the same spot the main view
//! does (the chosen road point, the selection, else what the main view looks at) from its own
//! direction and distance, which the mouse over it changes.
//!
//! This module holds the rules: where the picture sits (a corner of the free part of the display,
//! a share of its width, the display's shape), how a drag of its corner changes the size and a
//! drag of its header the corner, and where its eye is for a spot, a direction and a distance. The
//! editor draws it (`editor::inset`) and the scene draws the second pass with what `Pass` says.
//!
//! One figure carries the size of what is seen: a distance in metres. A perspective eye is that
//! far from the spot; an orthographic view shows as much ground as a perspective eye that far away
//! would (the scene's projection divides by it). So the two kinds swap places without changing
//! what is seen.

use super::ortho::Ortho;

/// The nearest and the farthest the inset's eye (or its equivalent) is from the spot, metres.
pub const LEAST_DISTANCE: f64 = 4.0;
pub const MOST_DISTANCE: f64 = 2000.0;
/// The distance the perspective inset starts at, and the direction it looks from: a little above
/// the horizon, from the south-west.
pub const FIRST_DISTANCE: f64 = 45.0;
pub const FIRST_PITCH: f64 = -0.55;
pub const FIRST_YAW: f64 = 0.6;
/// The most the inset looks down or up: the top view's pitch, a little short of straight.
pub const MOST_PITCH: f64 = super::ortho::STRAIGHT_PITCH;
/// What a notch of the wheel does to the distance (a share), and how far a drag turns the picture:
/// radians for a window pixel.
pub const NOTCH_DISTANCE: f64 = 1.2;
pub const TURN_PER_PIXEL: f64 = 0.008;

/// The share of the free width the picture takes: its range, the first value and a button's step.
pub const LEAST_SHARE: f32 = 0.15;
pub const MOST_SHARE: f32 = 0.6;
pub const FIRST_SHARE: f32 = 0.3;
pub const SHARE_STEP: f32 = 0.05;
/// The space between the picture and the edges of the free part, in window pixels at a font of 13.
pub const MARGIN: f32 = 6.0;

/// A corner of the free part of the display.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Corner {
    TopLeft,
    #[default]
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    pub const ALL: [Corner; 4] = [
        Corner::TopLeft,
        Corner::TopRight,
        Corner::BottomRight,
        Corner::BottomLeft,
    ];

    /// The corner after this one, clockwise.
    pub fn next(self) -> Corner {
        let n = Self::ALL.iter().position(|&c| c == self).unwrap_or(0);
        Self::ALL[(n + 1) % Self::ALL.len()]
    }

    /// The name the settings file and the window say it by.
    pub fn name(self) -> &'static str {
        match self {
            Corner::TopLeft => "top-left",
            Corner::TopRight => "top-right",
            Corner::BottomLeft => "bottom-left",
            Corner::BottomRight => "bottom-right",
        }
    }

    pub fn from_name(name: &str) -> Option<Corner> {
        Self::ALL.into_iter().find(|c| c.name() == name)
    }

    fn right(self) -> bool {
        matches!(self, Corner::TopRight | Corner::BottomRight)
    }

    fn bottom(self) -> bool {
        matches!(self, Corner::BottomLeft | Corner::BottomRight)
    }
}

/// A rectangle of the window's pixels.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    pub fn centre(&self) -> [f32; 2] {
        [self.x + self.width / 2.0, self.y + self.height / 2.0]
    }

    pub fn contains(&self, at: [f32; 2]) -> bool {
        at[0] >= self.x && at[0] < self.right() && at[1] >= self.y && at[1] < self.bottom()
    }
}

/// Where the picture is: a corner of the free part of the display and how much of its width it takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dock {
    pub corner: Corner,
    pub share: f32,
}

impl Default for Dock {
    fn default() -> Self {
        Self {
            corner: Corner::default(),
            share: FIRST_SHARE,
        }
    }
}

impl Dock {
    /// The share made one that is allowed (a figure that is not a number is the first one).
    pub fn clamped(share: f32) -> f32 {
        if share.is_finite() {
            share.clamp(LEAST_SHARE, MOST_SHARE)
        } else {
            FIRST_SHARE
        }
    }

    /// The picture's rectangle in `free`: as wide as the share of it, of the display's shape
    /// (`aspect`, the display's height over its width: the scene is drawn at that shape, so that its
    /// field of view is the main view's), against `corner` with `margin` of room, and never larger
    /// than `free` less the margins.
    pub fn rect(&self, free: Rect, aspect: f32, margin: f32) -> Rect {
        let room = [
            (free.width - 2.0 * margin).max(1.0),
            (free.height - 2.0 * margin).max(1.0),
        ];
        let aspect = if aspect.is_finite() && aspect > 0.0 {
            aspect
        } else {
            0.75
        };
        let mut width = free.width * Self::clamped(self.share);
        if width * aspect > room[1] {
            width = room[1] / aspect;
        }
        width = width.min(room[0]).max(1.0);
        let height = width * aspect;
        let x = if self.corner.right() {
            free.right() - margin - width
        } else {
            free.x + margin
        };
        let y = if self.corner.bottom() {
            free.bottom() - margin - height
        } else {
            free.y + margin
        };
        Rect::new(x, y, width, height)
    }

    /// The dock with the share moved by `steps` of `SHARE_STEP`.
    pub fn stepped(self, steps: i32) -> Self {
        Self {
            share: Self::clamped(self.share + SHARE_STEP * steps as f32),
            ..self
        }
    }

    /// The dock after the picture's free corner (the one away from its own) was dragged to `to`:
    /// the width becomes the distance across, as a share of `free`.
    pub fn dragged_to(self, free: Rect, margin: f32, to: [f32; 2]) -> Self {
        let across = if self.corner.right() {
            free.right() - margin - to[0]
        } else {
            to[0] - (free.x + margin)
        };
        Self {
            share: Self::clamped(across / free.width.max(1.0)),
            ..self
        }
    }

    /// The dock with its corner the one of `free` nearest `to`: where a dragged header was let go.
    pub fn dropped_at(self, free: Rect, to: [f32; 2]) -> Self {
        let [cx, cy] = free.centre();
        let corner = match (to[0] >= cx, to[1] >= cy) {
            (false, false) => Corner::TopLeft,
            (true, false) => Corner::TopRight,
            (false, true) => Corner::BottomLeft,
            (true, true) => Corner::BottomRight,
        };
        Self { corner, ..self }
    }

    /// The point of `rect` that is the picture's free corner, to hold with the mouse to resize it.
    pub fn handle(&self, rect: &Rect) -> [f32; 2] {
        [
            if self.corner.right() {
                rect.x
            } else {
                rect.right()
            },
            if self.corner.bottom() {
                rect.y
            } else {
                rect.bottom()
            },
        ]
    }
}

/// A rectangle as shares of the display, which the scene (whose picture is the display's, stretched)
/// is told: the display's pixels turn into the game's by the same two factors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shares {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Shares {
    /// `rect` of a display of `display` pixels as shares.
    pub fn of(rect: Rect, display: [f32; 2]) -> Self {
        let [w, h] = [display[0].max(1.0), display[1].max(1.0)];
        Self {
            x: rect.x / w,
            y: rect.y / h,
            width: rect.width / w,
            height: rect.height / h,
        }
    }

    /// The rectangle in a screen of `screen` pixels: whole pixels, the left and the width even (the
    /// scene's rows are drawn in pairs), at least 2 pixels each way and inside the screen.
    pub fn in_pixels(&self, screen: [u32; 2]) -> [u32; 4] {
        let [sw, sh] = screen;
        let width =
            ((f64::from(self.width) * f64::from(sw)).round() as u32).clamp(2, sw.max(2)) & !1;
        let height = (f64::from(self.height) * f64::from(sh)).round() as u32;
        let height = height.clamp(2, sh.max(2));
        let x =
            ((f64::from(self.x) * f64::from(sw)).round() as u32).min(sw.saturating_sub(width)) & !1;
        let y = ((f64::from(self.y) * f64::from(sh)).round() as u32).min(sh.saturating_sub(height));
        [x, y, width, height]
    }
}

/// The base of the scene's zoom (the whole screen's), and what a window of `width` pixels in a
/// screen of `screen_width` is given so that its field of view is the screen's.
pub const FULL_ZOOM: u32 = 0x100;

pub fn zoom_for(width: u32, screen_width: u32) -> u32 {
    if screen_width == 0 {
        return FULL_ZOOM;
    }
    ((u64::from(FULL_ZOOM) * u64::from(width) + u64::from(screen_width) / 2)
        / u64::from(screen_width))
    .max(1) as u32
}

/// The way the inset looks: the direction (yaw and pitch, radians as the editor's camera has
/// them) and the distance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub yaw: f64,
    pub pitch: f64,
    pub distance: f64,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            yaw: FIRST_YAW,
            pitch: FIRST_PITCH,
            distance: FIRST_DISTANCE,
        }
    }
}

/// The way the editor's camera looks along: x, y (up), z.
pub fn ahead(yaw: f64, pitch: f64) -> [f64; 3] {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    [sy * cp, sp, cy * cp]
}

impl Look {
    /// The distance made one that is allowed.
    pub fn clamped_distance(distance: f64) -> f64 {
        if distance.is_finite() {
            distance.clamp(LEAST_DISTANCE, MOST_DISTANCE)
        } else {
            FIRST_DISTANCE
        }
    }

    /// The look turned by a drag of `delta` window pixels (right turns it right, down looks down).
    pub fn turned(self, delta: [f32; 2]) -> Self {
        Self {
            yaw: self.yaw + f64::from(delta[0]) * TURN_PER_PIXEL,
            pitch: (self.pitch - f64::from(delta[1]) * TURN_PER_PIXEL)
                .clamp(-MOST_PITCH, MOST_PITCH),
            ..self
        }
    }

    /// The look nearer (`notches` > 0) or farther.
    pub fn zoomed(self, notches: i32) -> Self {
        Self {
            distance: Self::clamped_distance(self.distance * NOTCH_DISTANCE.powi(-notches)),
            ..self
        }
    }

    /// The eye's place for the spot `focus`: `back` metres behind it along the look (the distance for
    /// a perspective eye).
    pub fn eye(&self, focus: [f64; 3], back: f64) -> [f64; 3] {
        let a = ahead(self.yaw, self.pitch);
        std::array::from_fn(|k| focus[k] - a[k] * back)
    }
}

/// The orthographic inset when the main view is perspective: from straight above, turned to the
/// main view's heading.
pub fn top_look(yaw: f64, distance: f64) -> Look {
    Look {
        yaw,
        pitch: -MOST_PITCH,
        distance: Look::clamped_distance(distance),
    }
}

/// What the scene's second pass is told: the rectangle, the eye, and for an orthographic picture
/// the number its projection divides by (in metres; 0 for perspective).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pass {
    pub shares: Shares,
    pub place: [f64; 3],
    pub yaw: f64,
    pub pitch: f64,
    pub ortho_distance: f64,
}

/// The main view as the swap sees it: the camera, and the orthographic view it is when it is one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Main {
    pub place: [f64; 3],
    pub yaw: f64,
    pub pitch: f64,
    pub ortho: Option<Ortho>,
}

/// How the second view looks in each of its two kinds: the perspective one (while the main view is
/// orthographic) and the orthographic one (while it is perspective).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Looks {
    pub persp: Look,
    pub top: Look,
}

/// The two views swapped about the spot `focus`: the main view becomes what the second showed (its
/// eye and direction, or its orthographic view at its scale) and the second shows what the main
/// view showed, so that swapping again gives the first views back. `screen_scale` is the scene's
/// scale (an orthographic scale is it over a distance) and `eye_back` how far behind its target an
/// orthographic view's eye is put.
pub fn swapped(
    main: Main,
    looks: Looks,
    focus: [f64; 3],
    screen_scale: f64,
    eye_back: f64,
) -> (Main, Looks) {
    match main.ortho {
        Some(ortho) => {
            // The perspective picture becomes the main view.
            let distance =
                equivalent_distance(screen_scale, ortho.scale).unwrap_or(looks.top.distance);
            let persp = looks.persp;
            (
                Main {
                    place: persp.eye(focus, persp.distance),
                    yaw: persp.yaw,
                    pitch: persp.pitch,
                    ortho: None,
                },
                Looks {
                    top: Look {
                        yaw: main.yaw,
                        pitch: main.pitch,
                        distance,
                    },
                    ..looks
                },
            )
        }
        None => {
            // The orthographic picture becomes the main view, at its scale.
            let top = looks.top;
            let ortho = Ortho::new(focus, screen_scale / top.distance);
            let away = (0..3)
                .map(|k| (main.place[k] - focus[k]).powi(2))
                .sum::<f64>()
                .sqrt();
            (
                Main {
                    place: ortho.eye(top.yaw, top.pitch, eye_back),
                    yaw: top.yaw,
                    pitch: top.pitch,
                    ortho: Some(ortho),
                },
                Looks {
                    persp: Look {
                        yaw: main.yaw,
                        pitch: main.pitch,
                        distance: Look::clamped_distance(away),
                    },
                    ..looks
                },
            )
        }
    }
}

/// The distance an orthographic view of scale `scale` (window pixels for a metre) at a view scale of
/// `view_scale` shows as much ground as a perspective eye does, metres. (`None` where either
/// figure is not usable.)
pub fn equivalent_distance(view_scale: f64, scale: f64) -> Option<f64> {
    let d = view_scale / scale;
    (d.is_finite() && d > 0.0).then(|| Look::clamped_distance(d))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_PI_2;

    const FREE: Rect = Rect {
        x: 200.0,
        y: 40.0,
        width: 1000.0,
        height: 700.0,
    };

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn the_picture_sits_against_its_corner_in_the_displays_shape() {
        let dock = Dock {
            corner: Corner::TopRight,
            share: 0.3,
        };
        let r = dock.rect(FREE, 0.5625, 6.0);
        assert!(near(r.width, 300.0));
        assert!(near(r.height, 168.75));
        assert!(near(r.right(), FREE.right() - 6.0));
        assert!(near(r.y, FREE.y + 6.0));
        let left = Dock {
            corner: Corner::BottomLeft,
            ..dock
        }
        .rect(FREE, 0.5625, 6.0);
        assert!(near(left.x, FREE.x + 6.0));
        assert!(near(left.bottom(), FREE.bottom() - 6.0));
        assert_eq!(left.width, r.width);
    }

    #[test]
    fn a_picture_never_leaves_a_small_free_part() {
        // Too tall for the room: the width gives way.
        let narrow = Rect::new(0.0, 0.0, 1000.0, 100.0);
        let r = Dock {
            corner: Corner::TopLeft,
            share: MOST_SHARE,
        }
        .rect(narrow, 0.75, 6.0);
        assert!(r.height <= 100.0 - 12.0 + 1e-3, "{r:?}");
        assert!(near(r.height / r.width, 0.75));
        // An empty free part still gives a rectangle that can be drawn.
        let none = Dock::default().rect(Rect::default(), 0.75, 6.0);
        assert!(none.width >= 1.0 - 1e-3 && none.height >= 0.0);
        // A nonsense shape is the game's.
        let odd = Dock::default().rect(FREE, f32::NAN, 6.0);
        assert!(near(odd.height / odd.width, 0.75));
    }

    #[test]
    fn the_share_is_held_to_its_range() {
        assert_eq!(Dock::clamped(0.0), LEAST_SHARE);
        assert_eq!(Dock::clamped(9.0), MOST_SHARE);
        assert_eq!(Dock::clamped(f32::NAN), FIRST_SHARE);
        let d = Dock::default();
        assert!(near(d.stepped(1).share, FIRST_SHARE + SHARE_STEP));
        assert_eq!(d.stepped(-100).share, LEAST_SHARE);
        assert_eq!(d.stepped(100).share, MOST_SHARE);
    }

    #[test]
    fn dragging_the_free_corner_sets_the_width_from_the_docked_side() {
        let dock = Dock {
            corner: Corner::TopRight,
            share: 0.3,
        };
        // The free corner is the bottom-left one; dragged 400 pixels left of the right edge's margin.
        let to = [FREE.right() - 6.0 - 400.0, 300.0];
        assert!(near(dock.dragged_to(FREE, 6.0, to).share, 0.4));
        let left = Dock {
            corner: Corner::BottomLeft,
            share: 0.3,
        };
        let to = [FREE.x + 6.0 + 250.0, 100.0];
        assert!(near(left.dragged_to(FREE, 6.0, to).share, 0.25));
        // Dragged past the other side or onto the edge: the range holds.
        assert_eq!(left.dragged_to(FREE, 6.0, [0.0, 0.0]).share, LEAST_SHARE);
        assert_eq!(left.dragged_to(FREE, 6.0, [5000.0, 0.0]).share, MOST_SHARE);
        let r = dock.rect(FREE, 0.5, 6.0);
        let h = dock.handle(&r);
        assert!(near(h[0], r.x) && near(h[1], r.bottom()));
        let h = left.handle(&left.rect(FREE, 0.5, 6.0));
        let r = left.rect(FREE, 0.5, 6.0);
        assert!(near(h[0], r.right()) && near(h[1], r.y));
    }

    #[test]
    fn a_dropped_header_docks_in_the_nearest_corner() {
        let d = Dock::default();
        for (to, corner) in [
            ([250.0, 60.0], Corner::TopLeft),
            ([1150.0, 60.0], Corner::TopRight),
            ([250.0, 700.0], Corner::BottomLeft),
            ([1150.0, 700.0], Corner::BottomRight),
        ] {
            assert_eq!(d.dropped_at(FREE, to).corner, corner);
        }
        assert_eq!(d.dropped_at(FREE, [1150.0, 60.0]).share, d.share);
    }

    #[test]
    fn corners_go_round_and_have_names() {
        let mut c = Corner::TopLeft;
        let mut seen = Vec::new();
        for _ in 0..4 {
            seen.push(c);
            c = c.next();
        }
        assert_eq!(c, Corner::TopLeft);
        seen.dedup();
        assert_eq!(seen.len(), 4);
        for c in Corner::ALL {
            assert_eq!(Corner::from_name(c.name()), Some(c));
        }
        assert_eq!(Corner::from_name("middle"), None);
    }

    #[test]
    fn shares_turn_into_whole_even_pixels_inside_the_screen() {
        let rect = Rect::new(1900.0, 20.0, 600.0, 337.5);
        let s = Shares::of(rect, [2560.0, 1440.0]);
        let [x, y, w, h] = s.in_pixels([2560, 1440]);
        assert_eq!((x, y, w, h), (1900, 20, 600, 338));
        assert_eq!(x % 2, 0);
        assert_eq!(w % 2, 0);
        // A rectangle past the screen's edge is pulled back in.
        let out = Shares {
            x: 0.99,
            y: 0.99,
            width: 0.5,
            height: 0.5,
        };
        let [x, y, w, h] = out.in_pixels([800, 600]);
        assert!(x + w <= 800 && y + h <= 600, "{x} {y} {w} {h}");
        // A tiny one is still a window.
        let tiny = Shares {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        };
        assert_eq!(tiny.in_pixels([800, 600]), [0, 0, 2, 2]);
    }

    #[test]
    fn the_zoom_keeps_the_field_of_view_of_the_screen() {
        assert_eq!(zoom_for(2560, 2560), FULL_ZOOM);
        assert_eq!(zoom_for(1280, 2560), FULL_ZOOM / 2);
        assert_eq!(zoom_for(600, 2560), 60);
        assert_eq!(zoom_for(1, 1_000_000), 1);
        assert_eq!(zoom_for(5, 0), FULL_ZOOM);
    }

    #[test]
    fn a_drag_turns_the_look_and_the_wheel_changes_its_distance() {
        let look = Look::default();
        let right = look.turned([100.0, 0.0]);
        assert!((right.yaw - look.yaw - 0.8).abs() < 1e-9);
        assert_eq!(right.pitch, look.pitch);
        // Down looks down (the pitch goes more negative), and never past straight.
        let down = look.turned([0.0, 100.0]);
        assert!(down.pitch < look.pitch);
        assert_eq!(look.turned([0.0, 1e6]).pitch, -MOST_PITCH);
        assert_eq!(look.turned([0.0, -1e6]).pitch, MOST_PITCH);
        // A notch toward the spot is nearer; the range holds.
        assert!(look.zoomed(1).distance < look.distance);
        assert!(look.zoomed(-1).distance > look.distance);
        assert_eq!(look.zoomed(1000).distance, LEAST_DISTANCE);
        assert_eq!(look.zoomed(-1000).distance, MOST_DISTANCE);
        assert_eq!(Look::clamped_distance(f64::NAN), FIRST_DISTANCE);
    }

    #[test]
    fn the_eye_is_behind_the_spot_along_the_look() {
        let look = Look {
            yaw: 0.0,
            pitch: 0.0,
            distance: 10.0,
        };
        let eye = look.eye([5.0, 2.0, 7.0], 10.0);
        assert!((eye[0] - 5.0).abs() < 1e-9 && (eye[1] - 2.0).abs() < 1e-9);
        assert!((eye[2] + 3.0).abs() < 1e-9);
        // Looking down: the eye is above.
        let down = Look {
            pitch: -FRAC_PI_2 + 0.01,
            ..look
        };
        assert!(down.eye([0.0, 0.0, 0.0], 10.0)[1] > 9.9);
        // The default look is above the horizon, away from the spot.
        let first = Look::default().eye([0.0; 3], FIRST_DISTANCE);
        assert!(first[1] > 10.0);
    }

    #[test]
    fn the_top_look_is_straight_down_at_the_heading() {
        let top = top_look(1.2, 80.0);
        assert_eq!(top.yaw, 1.2);
        assert_eq!(top.pitch, -MOST_PITCH);
        assert_eq!(top.distance, 80.0);
        assert_eq!(top_look(0.0, 0.0).distance, LEAST_DISTANCE);
    }

    #[test]
    fn swapping_twice_gives_the_views_back() {
        let focus = [100.0, 12.0, -40.0];
        let ortho = Ortho::new(focus, 5.0);
        let main = Main {
            place: ortho.eye(0.3, -super::super::ortho::STRAIGHT_PITCH, 160.0),
            yaw: 0.3,
            pitch: -super::super::ortho::STRAIGHT_PITCH,
            ortho: Some(ortho),
        };
        let looks = Looks {
            persp: Look {
                yaw: 1.0,
                pitch: -0.4,
                distance: 30.0,
            },
            top: top_look(0.0, 70.0),
        };
        let (first, then) = swapped(main, looks, focus, 500.0, 160.0);
        // The main view is the perspective one now, at its eye, looking its way.
        assert_eq!(first.ortho, None);
        assert_eq!((first.yaw, first.pitch), (1.0, -0.4));
        let eye = looks.persp.eye(focus, 30.0);
        assert!((0..3).all(|k| (first.place[k] - eye[k]).abs() < 1e-9));
        // The second one shows what the main view showed: the same scale, as a distance.
        assert_eq!((then.top.yaw, then.top.pitch), (0.3, main.pitch));
        assert!((then.top.distance - 100.0).abs() < 1e-9);
        // Back again: the orthographic view is the first one, scale and all.
        let (back, again) = swapped(first, then, focus, 500.0, 160.0);
        let o = back.ortho.expect("orthographic again");
        assert!((o.scale - 5.0).abs() < 1e-9);
        assert_eq!(o.target, focus);
        assert_eq!((back.yaw, back.pitch), (0.3, main.pitch));
        assert!((0..3).all(|k| (back.place[k] - main.place[k]).abs() < 1e-9));
        // The perspective look is back as it was, its distance the eye's from the spot.
        assert!((again.persp.distance - 30.0).abs() < 1e-9);
        assert_eq!((again.persp.yaw, again.persp.pitch), (1.0, -0.4));
    }

    #[test]
    fn an_equivalent_distance_follows_the_scale() {
        assert_eq!(equivalent_distance(500.0, 5.0), Some(100.0));
        assert_eq!(equivalent_distance(500.0, 0.0), None);
        assert_eq!(equivalent_distance(500.0, f64::NAN), None);
        assert_eq!(equivalent_distance(500.0, 1e9), Some(LEAST_DISTANCE));
        assert_eq!(equivalent_distance(1e9, 1.0), Some(MOST_DISTANCE));
    }
}
