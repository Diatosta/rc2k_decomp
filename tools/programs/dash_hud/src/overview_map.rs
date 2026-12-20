//! The overview map: the whole course in the quarter of the screen that a race of three players
//! leaves free, as lines on a plate.
//!
//! The piece's view is that quarter (`frame.view`), so the plate covers the view and the course
//! is fitted into it with a margin. It is told the map (`HudInput::Map`): the route as points
//! in map pixels and where every car is. The route is the same all race long, the cars move
//! every frame.
//!
//! A drawing may cost 512 vertices (`MAX_VERTICES_PER_VIEW`) and a line costs 4: the route is
//! drawn with at most `MOST_ROUTE_LINES` lines (every second, third, ... point of a longer route)
//! and the cars take 4 each.

use rc2k_program::draw::{Anchor, DrawCmd, HAnchor, Point, RectF, VAnchor};
use rc2k_program::guest::Failure;
use rc2k_program::hud::{HudFrameIn, RaceMap};

/// The most lines the route is drawn with.
const MOST_ROUTE_LINES: usize = 100;
/// How much of the view's shorter side the course may fill, and how wide a line and a car are, in
/// units.
const FILL: f32 = 0.86;
const ROAD_WIDTH: f32 = 3.0;
const CAR_SIDE: f32 = 9.0;

const PLATE: [u8; 4] = [14, 18, 40, 255];
const ROAD: [u8; 4] = [200, 205, 220, 255];
/// The colour of a car the game gives no marker (the computer's); the game's own overview shows
/// the players' cars only.
const COMPUTER_CAR: [u8; 4] = [90, 170, 255, 255];
/// The id of the mod's switch "Show the computer's cars on the map" (mods/dash_hud/mod.toml).
const SHOW_COMPUTER_CARS: &str = "show_computer_cars";

/// The box round the route, in map pixels: its left and top, and its larger side (the course is
/// fitted as a square so that it keeps its shape).
struct Fit {
    left: f32,
    top: f32,
    side: f32,
}

impl Fit {
    /// The box round the route's points; none for a route of fewer than two points.
    fn of(route: &[Point]) -> Option<Fit> {
        let first = route.first()?;
        if route.len() < 2 {
            return None;
        }
        let (mut left, mut top, mut right, mut bottom) = (first.x, first.y, first.x, first.y);
        for p in route {
            left = left.min(p.x);
            top = top.min(p.y);
            right = right.max(p.x);
            bottom = bottom.max(p.y);
        }
        // A route that is a point has no size to fit: a map pixel stands in.
        let side = (right - left).max(bottom - top).max(1.0);
        // The middle of the box stays the middle of the square.
        Some(Fit {
            left: (left + right) / 2.0 - side / 2.0,
            top: (top + bottom) / 2.0 - side / 2.0,
            side,
        })
    }

    /// Where the map place (`x`, `y`) falls in a view `width` by `height` units, the course's
    /// square centred in it.
    fn place(&self, x: f32, y: f32, width: f32, height: f32) -> Point {
        let size = width.min(height) * FILL;
        let units_per_pixel = size / self.side;
        Point {
            x: (width - size) / 2.0 + (x - self.left) * units_per_pixel,
            y: (height - size) / 2.0 + (y - self.top) * units_per_pixel,
        }
    }
}

/// A line of the route between two places of the view, reaching half its width past both ends so
/// that two lines meeting at a bend leave no notch.
fn road(from: Point, to: Point) -> DrawCmd {
    let (across, down) = (to.x - from.x, to.y - from.y);
    let length = (across * across + down * down).sqrt();
    let (past_x, past_y) = if length > 0.0 {
        (
            across / length * ROAD_WIDTH / 2.0,
            down / length * ROAD_WIDTH / 2.0,
        )
    } else {
        (0.0, 0.0)
    };
    DrawCmd::Line {
        from: Point {
            x: from.x - past_x,
            y: from.y - past_y,
        },
        to: Point {
            x: to.x + past_x,
            y: to.y + past_y,
        },
        width: ROAD_WIDTH,
        color: ROAD,
    }
}

/// Adds to `drawing` the lines of the route, every `step`th point. A function of its own, not
/// written into the loop that calls it: the game counts a loop's instructions by its whole body
/// each time round.
#[inline(never)]
fn push_route(drawing: &mut Vec<DrawCmd>, map: &RaceMap, fit: &Fit, size: (f32, f32), step: usize) {
    let route = &map.route;
    let mut from = 0;
    while from + 1 < route.len() {
        // The last stretch ends at the route's last point, so the route reaches its finish.
        let to = (from + step).min(route.len() - 1);
        let (a, b) = (&route[from], &route[to]);
        drawing.push(road(
            fit.place(a.x, a.y, size.0, size.1),
            fit.place(b.x, b.y, size.0, size.1),
        ));
        from = to;
    }
}

/// The handler of the piece `overview_map`. It is told the map (`HudInput::Map`).
pub fn draw(frame: HudFrameIn) -> Result<Vec<DrawCmd>, Failure> {
    let Some(map) = &frame.map else {
        return Ok(Vec::new());
    };
    let Some(fit) = Fit::of(&map.route) else {
        return Ok(Vec::new());
    };
    let size = (frame.view.width, frame.view.height);
    let mut drawing = Vec::with_capacity(2 + MOST_ROUTE_LINES + map.cars.len());
    drawing.push(DrawCmd::Anchor(Anchor {
        h: HAnchor::Left,
        v: VAnchor::Top,
    }));
    drawing.push(DrawCmd::Rect {
        rect: RectF {
            x: 0.0,
            y: 0.0,
            w: size.0,
            h: size.1,
        },
        color: PLATE,
    });
    // Every `step`th point, as many as keeps the lines within the room a drawing has.
    let step = (map.route.len() - 1).div_ceil(MOST_ROUTE_LINES).max(1);
    push_route(&mut drawing, map, &fit, size, step);

    let show_computer_cars = frame.settings.switch(SHOW_COMPUTER_CARS).unwrap_or(true);
    for car in &map.cars {
        if !car.driver.is_human() && !show_computer_cars {
            continue;
        }
        let at = fit.place(car.x, car.y, size.0, size.1);
        drawing.push(DrawCmd::Rect {
            rect: RectF {
                x: at.x - CAR_SIDE / 2.0,
                y: at.y - CAR_SIDE / 2.0,
                w: CAR_SIDE,
                h: CAR_SIDE,
            },
            color: car.marker_color.unwrap_or(COMPUTER_CAR),
        });
    }
    Ok(drawing)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f32, y: f32) -> Point {
        Point { x, y }
    }

    #[test]
    fn the_course_is_fitted_as_a_square_in_the_middle_of_the_view() {
        // A course twice as wide as it is high, from (100, 50) to (300, 150).
        let fit = Fit::of(&[p(100.0, 50.0), p(300.0, 150.0)]).unwrap();
        assert_eq!(fit.side, 200.0);
        // The view is 400 by 300: the square is 258 units, centred.
        let size = 300.0 * FILL;
        let start = fit.place(100.0, 50.0, 400.0, 300.0);
        let end = fit.place(300.0, 150.0, 400.0, 300.0);
        assert!((end.x - start.x - size).abs() < 1e-3);
        // Half the square's side is empty above and below the course (it is half as high).
        assert!(((start.y + end.y) / 2.0 - 150.0).abs() < 1e-3);
        assert!(((start.x + end.x) / 2.0 - 200.0).abs() < 1e-3);
    }

    #[test]
    fn a_route_of_fewer_than_two_points_has_no_fit() {
        assert!(Fit::of(&[]).is_none());
        assert!(Fit::of(&[p(1.0, 1.0)]).is_none());
        assert!(Fit::of(&[p(1.0, 1.0), p(1.0, 1.0)]).is_some());
    }

    #[test]
    fn a_long_route_is_drawn_with_the_lines_there_is_room_for() {
        let mut map = RaceMap::new(0.096, 2048.0, 2048.0);
        map.route = (0..512).map(|n| p(n as f32, (n % 7) as f32)).collect();
        let fit = Fit::of(&map.route).unwrap();
        let step = (map.route.len() - 1).div_ceil(MOST_ROUTE_LINES).max(1);
        let mut drawing = Vec::new();
        push_route(&mut drawing, &map, &fit, (400.0, 300.0), step);
        assert!(drawing.len() <= MOST_ROUTE_LINES);
        // The last line ends at the route's last point.
        let DrawCmd::Line { to, .. } = drawing.last().unwrap() else {
            panic!();
        };
        let end = fit.place(511.0, 0.0, 400.0, 300.0);
        assert!((to.x - end.x).abs() < ROAD_WIDTH);
    }
}
