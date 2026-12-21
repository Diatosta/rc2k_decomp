//! A view's HUD units on the real screen.

use crate::hud::anchor::{self, BoxRatio, Keep};
use crate::hud::place::{Place, Placement};
use rc2k_program::draw::{Anchor, HAnchor, VAnchor};

/// How high a view is in HUD units: the base HUD's own layout height, so a mod's pieces and the
/// game's are drawn at the same size.
pub const UNITS_HIGH: f32 = 600.0;

/// A rectangle in screen pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PxRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl PxRect {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    /// The part both have; `None` when they do not meet.
    pub fn meet(&self, other: &PxRect) -> Option<PxRect> {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let (r, b) = (
            self.right().min(other.right()),
            self.bottom().min(other.bottom()),
        );
        (r > x && b > y).then_some(PxRect {
            x,
            y,
            w: r - x,
            h: b - y,
        })
    }
}

/// What the player chose for one piece: its size and where it lies against its anchor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// The factor on every coordinate and size, about the anchor (so an edge stays an edge).
    pub scale: f32,
    /// Shifts of the anchor, in HUD units.
    pub dx: f32,
    pub dy: f32,
}

impl Style {
    pub const PLAIN: Style = Style {
        scale: 1.0,
        dx: 0.0,
        dy: 0.0,
    };
}

/// A view's place on the screen and how its units map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewBox {
    /// The player's part of the screen (all of it for one player): nothing is drawn outside.
    pub part: PxRect,
    /// The box the HUD keeps to, in the usable area of the part: where unit (0, 0) lies.
    pub area: PxRect,
    /// Screen pixels to a unit.
    pub scale: f32,
    /// The view's size in units (what the program is told).
    pub units: (f32, f32),
    /// How far the safe area is in from the part's edges, in units (the widest side).
    pub safe_inset: f32,
}

impl ViewBox {
    /// The view of `part` (x, y, width, height in pixels) whose usable area is `usable` (x, y,
    /// width, height, from the part's corner: what a notch and rounded corners leave) with the
    /// HUD kept to `hud_box`. `None` for a part with no usable area.
    pub fn new(part: [u32; 4], usable: [u32; 4], hud_box: BoxRatio) -> Option<ViewBox> {
        let [px, py, pw, ph] = part;
        let [ux, uy, uw, uh] = usable;
        if uw == 0 || uh == 0 || ux.saturating_add(uw) > pw || uy.saturating_add(uh) > ph {
            return None;
        }
        let (left, box_width) = hud_box.area(uw, uh);
        if box_width == 0 {
            return None;
        }
        let scale = uh as f32 / UNITS_HIGH;
        let inset = ux.max(uy).max(pw - ux - uw).max(ph - uy - uh);
        Some(ViewBox {
            part: PxRect {
                x: px as f32,
                y: py as f32,
                w: pw as f32,
                h: ph as f32,
            },
            area: PxRect {
                x: (px + ux + left) as f32,
                y: (py + uy) as f32,
                w: box_width as f32,
                h: uh as f32,
            },
            scale,
            units: (box_width as f32 / scale, UNITS_HIGH),
            safe_inset: inset as f32 / scale,
        })
    }

    /// The part's rectangle (the whole screen for one player) in units from the view's own corner
    /// (unit 0, 0): left, top, width, height. The left and top are zero or less, as the part is at
    /// least as wide as the HUD's box and the usable area.
    pub fn screen_units(&self) -> [f32; 4] {
        [
            (self.part.x - self.area.x) / self.scale,
            (self.part.y - self.area.y) / self.scale,
            self.part.w / self.scale,
            self.part.h / self.scale,
        ]
    }

    /// Where the game's own progress bar's parts lie across the view, in units from the view's
    /// left edge: its first part's left edge and its last part's right edge, as the game's layout
    /// puts them in this view's box (`one_player`: the view is the whole screen of a single
    /// player's race, else a part of a split screen).
    pub fn bar_units(&self, one_player: bool) -> (f32, f32) {
        let (width, height) = (self.area.w as u32, self.area.h as u32);
        let placement = Placement::of(&Place {
            rule: Keep::Bar as u32,
            width,
            inset: [0, 0, width, height],
            hud_box: BoxRatio::Full,
            virtual_screen: (anchor::VIRTUAL_WIDTH, anchor::VIRTUAL_HEIGHT),
            marker_k: [1.0, 0.0],
            x_span: (0.0, 0.0),
            y_span: (0.0, 0.0),
            in_part: !one_player,
            one_player,
        });
        let (from, to) = anchor::BAR_WINDOW;
        (placement.x(from) / self.scale, placement.x(to) / self.scale)
    }

    /// The screen's pixel at `x`, `y` units from the `anchor`, put by `style`.
    pub fn to_pixels(&self, anchor: Anchor, style: &Style, x: f32, y: f32) -> [f32; 2] {
        let (w, h) = self.units;
        let origin_x = match anchor.h {
            HAnchor::Left => 0.0,
            HAnchor::Centre => w / 2.0,
            HAnchor::Right => w,
        };
        let origin_y = match anchor.v {
            VAnchor::Top => 0.0,
            VAnchor::Middle => h / 2.0,
            VAnchor::Bottom => h,
        };
        [
            self.area.x + (origin_x + style.dx + x * style.scale) * self.scale,
            self.area.y + (origin_y + style.dy + y * style.scale) * self.scale,
        ]
    }

    /// A length in units on the screen, put by `style`.
    pub fn length(&self, style: &Style, units: f32) -> f32 {
        units * style.scale * self.scale
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::limits::MAX_COORDINATE;

    fn anchor(h: HAnchor, v: VAnchor) -> Anchor {
        Anchor { h, v }
    }

    #[test]
    fn a_4_3_screen_is_800_by_600_units_and_a_wide_one_is_wider() {
        let four_three =
            ViewBox::new([0, 0, 1024, 768], [0, 0, 1024, 768], BoxRatio::Full).unwrap();
        assert_eq!(four_three.units, (800.0, 600.0));
        assert!((four_three.scale - 1.28).abs() < 1e-6);
        let wide = ViewBox::new([0, 0, 1920, 1080], [0, 0, 1920, 1080], BoxRatio::Full).unwrap();
        assert!((wide.units.0 - 1066.6667).abs() < 0.01);
        assert_eq!(wide.units.1, 600.0);
        // The player's 4:3 box on the same screen is the 4:3 view in the middle.
        let boxed =
            ViewBox::new([0, 0, 1920, 1080], [0, 0, 1920, 1080], BoxRatio::FourThree).unwrap();
        assert_eq!(boxed.units, (800.0, 600.0));
        assert_eq!(boxed.area.x, 240.0);
    }

    #[test]
    fn the_widest_screen_the_game_runs_on_is_within_a_drawings_coordinates() {
        // The size setting's widest and flattest screen: a piece stretching to its edges, from the
        // view's centre or its corner, names units a drawing may hold.
        let widest = ViewBox::new([0, 0, 16384, 240], [0, 0, 16384, 240], BoxRatio::Full).unwrap();
        let [left, _, width, _] = widest.screen_units();
        let from_centre = [
            left - widest.units.0 / 2.0,
            left + width - widest.units.0 / 2.0,
        ];
        for reach in [
            width,
            left.abs(),
            from_centre[0].abs(),
            from_centre[1].abs(),
        ] {
            assert!(reach <= MAX_COORDINATE, "{reach}");
        }
    }

    #[test]
    fn the_bar_takes_the_width_between_its_caps() {
        // 4:3: the layout itself.
        let four_three =
            ViewBox::new([0, 0, 1024, 768], [0, 0, 1024, 768], BoxRatio::Full).unwrap();
        let (left, right) = four_three.bar_units(true);
        assert!((left - 137.0).abs() < 1e-3 && (right - 687.0).abs() < 1e-3);
        // 16:9: the caps keep their size, the middle stretches (units 1066.67 across).
        let wide = ViewBox::new([0, 0, 1920, 1080], [0, 0, 1920, 1080], BoxRatio::Full).unwrap();
        let (left, right) = wide.bar_units(true);
        assert!((left - 137.0).abs() < 1e-3);
        assert!((right - (wide.units.0 - 113.0)).abs() < 1e-2);
        // A 21:9 box on a 32:9 window is a view of its own.
        let boxed = ViewBox::new(
            [0, 0, 3840, 1080],
            [0, 0, 3840, 1080],
            BoxRatio::TwentyOneNine,
        )
        .unwrap();
        let (left, right) = boxed.bar_units(true);
        assert!((left - 137.0).abs() < 1e-3);
        assert!((right - (boxed.units.0 - 113.0)).abs() < 1e-2);
        // A part of a split screen narrower than 4:3 has the layout across its width.
        let part = ViewBox::new([0, 0, 512, 768], [0, 0, 512, 768], BoxRatio::Full).unwrap();
        let (left, right) = part.bar_units(false);
        assert!((left - 137.0 * part.units.0 / 800.0).abs() < 1e-2);
        assert!((right - 687.0 * part.units.0 / 800.0).abs() < 1e-2);
    }

    #[test]
    fn anchors_keep_to_the_edges_and_the_middle_of_the_box() {
        let v = ViewBox::new([0, 0, 1920, 1080], [0, 0, 1920, 1080], BoxRatio::Full).unwrap();
        let plain = Style::PLAIN;
        assert_eq!(
            v.to_pixels(anchor(HAnchor::Left, VAnchor::Top), &plain, 0.0, 0.0),
            [0.0, 0.0]
        );
        let right = v.to_pixels(
            anchor(HAnchor::Right, VAnchor::Bottom),
            &plain,
            -10.0,
            -10.0,
        );
        assert!(
            (right[0] - (1920.0 - 18.0)).abs() < 1e-3 && (right[1] - (1080.0 - 18.0)).abs() < 1e-3
        );
        let middle = v.to_pixels(anchor(HAnchor::Centre, VAnchor::Middle), &plain, 0.0, 0.0);
        assert!((middle[0] - 960.0).abs() < 1e-2 && (middle[1] - 540.0).abs() < 1e-2);
    }

    #[test]
    fn the_screen_reaches_past_the_box_on_both_sides() {
        // A 4:3 box on 3840 x 1080: 1440 pixels wide from 1200, 1.8 pixels to a unit.
        let v = ViewBox::new([0, 0, 3840, 1080], [0, 0, 3840, 1080], BoxRatio::FourThree).unwrap();
        assert_eq!(v.units, (800.0, 600.0));
        let [left, top, width, height] = v.screen_units();
        assert!((left + 1200.0 / 1.8).abs() < 1e-3 && top == 0.0 && height == 600.0);
        assert!((left + width - (800.0 + 1200.0 / 1.8)).abs() < 1e-2);
        // The whole screen as the box: the screen is the view.
        let v = ViewBox::new([0, 0, 1920, 1080], [0, 0, 1920, 1080], BoxRatio::Full).unwrap();
        assert_eq!(v.screen_units()[0], 0.0);
        assert!((v.screen_units()[2] - v.units.0).abs() < 1e-3);
    }

    #[test]
    fn a_part_of_a_split_screen_is_a_screen_of_its_own() {
        // The second of four players on 1600 x 1200.
        let v = ViewBox::new([800, 0, 800, 600], [0, 0, 800, 600], BoxRatio::Full).unwrap();
        assert_eq!(v.units, (800.0, 600.0));
        let corner = v.to_pixels(anchor(HAnchor::Left, VAnchor::Top), &Style::PLAIN, 0.0, 0.0);
        assert_eq!(corner, [800.0, 0.0]);
        assert_eq!(v.part.right(), 1600.0);
    }

    #[test]
    fn the_players_style_scales_about_the_anchor_and_shifts_it() {
        let v = ViewBox::new([0, 0, 800, 600], [0, 0, 800, 600], BoxRatio::Full).unwrap();
        let style = Style {
            scale: 2.0,
            dx: -50.0,
            dy: 10.0,
        };
        let at = v.to_pixels(anchor(HAnchor::Right, VAnchor::Top), &style, -20.0, 5.0);
        assert_eq!(at, [800.0 - 50.0 - 40.0, 10.0 + 10.0]);
        assert_eq!(v.length(&style, 3.0), 6.0);
    }

    #[test]
    fn a_notch_moves_the_box_and_a_part_with_no_room_has_no_view() {
        let v = ViewBox::new([0, 0, 2000, 1000], [100, 0, 1800, 1000], BoxRatio::Full).unwrap();
        assert_eq!(v.area.x, 100.0);
        assert!((v.safe_inset - 60.0).abs() < 1e-3);
        assert!(ViewBox::new([0, 0, 100, 100], [0, 0, 0, 100], BoxRatio::Full).is_none());
        assert!(ViewBox::new([0, 0, 100, 100], [50, 0, 100, 100], BoxRatio::Full).is_none());
    }

    #[test]
    fn parts_meet_in_a_part_or_not_at_all() {
        let a = PxRect {
            x: 0.0,
            y: 0.0,
            w: 10.0,
            h: 10.0,
        };
        let b = PxRect {
            x: 5.0,
            y: 5.0,
            w: 10.0,
            h: 10.0,
        };
        assert_eq!(
            a.meet(&b),
            Some(PxRect {
                x: 5.0,
                y: 5.0,
                w: 5.0,
                h: 5.0
            })
        );
        assert_eq!(
            a.meet(&PxRect {
                x: 10.0,
                y: 0.0,
                w: 5.0,
                h: 5.0
            }),
            None
        );
    }
}
