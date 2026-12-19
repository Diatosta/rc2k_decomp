//! The map: the route round the car, drawn as lines and turned so that the car points up, with
//! the other cars as dots, inside the game's own map ring.
//!
//! The players' cars are drawn in the colours the game's own HUD gives them; the computer's cars
//! are drawn too, unless the player turned off the mod's setting `show_computer_cars`.
//!
//! The map is round. The route and the dots are drawn inside a round clip
//! (`DrawCmd::ClipCircle`): the game cuts them at the circle, so a stretch of road slides in
//! under the ring as the car nears it.
//!
//! The piece is told the map of the stage (`HudInput::Map`): the route as a list of points and
//! where every car is, all in **map pixels** (a pixel of the game's big map is about ten metres
//! of ground). Nothing here is a picture of the mod: the drawing is shapes, and one picture of
//! the game's own HUD (the ring).

use rc2k_program::draw::{Anchor, DrawCmd, HAnchor, Point, RectF, VAnchor};
use rc2k_program::guest::Failure;
use rc2k_program::hud::{HudFrameIn, MapCar};
use rc2k_program::picture::{GamePicture, PictureRef};
use std::f32::consts::TAU;

/// Where the game draws its own map, in units from the bottom right corner of the view: its
/// left edge 158 units in from the right, its top 160 units above the bottom, 126 by 128 units.
/// x is negative because the place is to the left of the anchor.
const RING: RectF = RectF {
    x: -158.0,
    y: -160.0,
    w: 126.0,
    h: 128.0,
};
/// The middle of the map: where the viewed car is drawn.
const CENTRE: Point = Point {
    x: RING.x + RING.w / 2.0,
    y: RING.y + RING.h / 2.0,
};
/// How far from the middle the map reaches, in units: to the middle of the ring's rim, so that
/// the rim covers the map's edge.
const RADIUS: f32 = 61.0;
/// How wide the route's lines are, in units, and how wide a dot of another car is.
const ROAD_WIDTH: f32 = 3.0;
const DOT_SIDE: f32 = 5.0;
/// How many units a map pixel is drawn as: at 1, the map shows about 580 metres each way.
const UNITS_PER_MAP_PIXEL: f32 = 1.0;

/// A drawing may cost 512 vertices (`MAX_VERTICES_PER_VIEW`) and a line costs 4. The disc under
/// the route costs 98, so the route may have this many lines and leave room for the cars and
/// the ring.
const MOST_ROUTE_LINES: usize = 80;

const BACKGROUND: [u8; 4] = [16, 18, 24, 200];
const ROAD: [u8; 4] = [235, 235, 235, 255];
/// The colour of a computer's car. The game's own map shows only the players' cars, so it has
/// no colour for these: this one is the mod's.
const COMPUTER_CAR: [u8; 4] = [90, 170, 255, 255];

/// The id of the mod's switch "Show the computer's cars on the map" (mods/dash_hud/mod.toml).
const SHOW_COMPUTER_CARS: &str = "show_computer_cars";

/// The map as one view shows it: centred on a car and turned so that the car points up.
struct TurnedMap {
    /// The car's place on the map, in map pixels.
    car_x: f32,
    car_y: f32,
    /// The sine and cosine of the car's heading. They are worked out once for a drawing, not
    /// once for each point: a HUD call has few instructions to spend.
    sin: f32,
    cos: f32,
}

impl TurnedMap {
    fn round(car: &MapCar) -> TurnedMap {
        let (sin, cos) = car.heading.sin_cos();
        TurnedMap {
            car_x: car.x,
            car_y: car.y,
            sin,
            cos,
        }
    }
}

/// Where the map place (`x`, `y`) is drawn on `map`, in units from the anchor. The place may
/// be far off the round map: [`reaches_map`] says whether something drawn there shows.
fn on_screen(map: &TurnedMap, x: f32, y: f32) -> Point {
    // The place as seen from the car, in map pixels (the map has north up, y downwards).
    let (east, south) = (x - map.car_x, y - map.car_y);
    // Turn the map against the car's heading, so that what is ahead of the car is up.
    let right = east * map.cos + south * map.sin;
    let down = -east * map.sin + south * map.cos;
    Point {
        x: CENTRE.x + right * UNITS_PER_MAP_PIXEL,
        y: CENTRE.y + down * UNITS_PER_MAP_PIXEL,
    }
}

/// Whether something `reach` units across, drawn with its middle at `at`, shows on the round
/// map: whether any of it is inside the circle.
fn reaches_map(at: Point, reach: f32) -> bool {
    let (right, down) = (at.x - CENTRE.x, at.y - CENTRE.y);
    let furthest = RADIUS + reach / 2.0;
    right * right + down * down <= furthest * furthest
}

/// How far from the car, in map pixels, a stretch of the route may pass and still show on the
/// round map: the map's radius and half the road's width.
const ROAD_REACH: f32 = (RADIUS + ROAD_WIDTH / 2.0) / UNITS_PER_MAP_PIXEL;

/// Whether the stretch of the route from map place `a` to `b` shows on the round map of the car
/// at (`car_x`, `car_y`): whether the point of the stretch nearest the car is within
/// [`ROAD_REACH`]. A stretch whose two ends are off the map may still cross it. Distances do
/// not change when the map is turned, so nothing is turned to know.
fn shows(car_x: f32, car_y: f32, a: Point, b: Point) -> bool {
    // Both ends as seen from the car.
    let (ax, ay) = (a.x - car_x, a.y - car_y);
    let (bx, by) = (b.x - car_x, b.y - car_y);
    // Most of a route is far from the car: a stretch with both ends past the same side of the
    // square round the map's circle is off the map, and is known to be at once.
    if (ax > ROAD_REACH && bx > ROAD_REACH)
        || (ax < -ROAD_REACH && bx < -ROAD_REACH)
        || (ay > ROAD_REACH && by > ROAD_REACH)
        || (ay < -ROAD_REACH && by < -ROAD_REACH)
    {
        return false;
    }
    passes_within_reach(ax, ay, bx, by)
}

/// Whether the stretch from (`ax`, `ay`) to (`bx`, `by`), as seen from the car, passes within
/// [`ROAD_REACH`] of it. A function of its own, called only for the stretches near the map: the
/// game counts a loop's instructions by its whole body each time round, the branches not taken
/// with them.
#[inline(never)]
fn passes_within_reach(ax: f32, ay: f32, bx: f32, by: f32) -> bool {
    let (dx, dy) = (bx - ax, by - ay);
    let length_squared = dx * dx + dy * dy;
    // How far along the stretch its nearest point to the car is, from 0 (at its first end) to
    // 1 (at its last).
    let along = if length_squared > 0.0 {
        (-(ax * dx + ay * dy) / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (nx, ny) = (ax + along * dx, ay + along * dy);
    nx * nx + ny * ny <= ROAD_REACH * ROAD_REACH
}

/// The stretches of `route` that show on the map of the car at (`car_x`, `car_y`) when every
/// `step`th point is used: the first [`MOST_ROUTE_LINES`] of them put in `kept` (each by its two
/// points' indices), and how many there are in all. The route's last point ends its last
/// stretch, so the route is drawn to its finish whatever the step.
fn shown_stretches(
    route: &[Point],
    step: usize,
    car_x: f32,
    car_y: f32,
    kept: &mut [(usize, usize); MOST_ROUTE_LINES],
) -> usize {
    let last = route.len().saturating_sub(1);
    let mut shown = 0;
    for from in (0..last).step_by(step) {
        let to = (from + step).min(last);
        if shows(car_x, car_y, route[from], route[to]) {
            if let Some(place) = kept.get_mut(shown) {
                *place = (from, to);
            }
            shown += 1;
        }
    }
    shown
}

/// A line of the route from `from` to `to`. It reaches half its width past both ends, so that
/// two lines that meet at a bend leave no notch on the bend's outer side.
fn road(from: Point, to: Point) -> DrawCmd {
    let (across, down) = (to.x - from.x, to.y - from.y);
    let length = (across * across + down * down).sqrt();
    // A line of no length has no direction to be made longer in.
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

/// Adds to `drawing` the line of the route from map place `from` to `to`. A function of its own,
/// not written into the loop that calls it: the game counts a loop's instructions by its whole
/// body each time round.
#[inline(never)]
fn push_road(drawing: &mut Vec<DrawCmd>, map: &TurnedMap, from: Point, to: Point) {
    // The clip cuts off what of the line lies outside the circle.
    drawing.push(road(
        on_screen(map, from.x, from.y),
        on_screen(map, to.x, to.y),
    ));
}

/// A small square dot of `color` with its middle at `at`.
fn dot(at: Point, color: [u8; 4]) -> DrawCmd {
    const HALF: f32 = DOT_SIDE / 2.0;
    DrawCmd::Rect {
        rect: RectF {
            x: at.x - HALF,
            y: at.y - HALF,
            w: 2.0 * HALF,
            h: 2.0 * HALF,
        },
        color,
    }
}

/// The handler of the piece `minimap`. It is told the map (`HudInput::Map`).
pub fn draw(frame: HudFrameIn) -> Result<Vec<DrawCmd>, Failure> {
    // The map, and on it the car this view follows. A stage without a map draws nothing.
    let Some(map) = &frame.map else {
        return Ok(Vec::new());
    };
    let Some(own) = map.cars.iter().find(|car| car.slot == frame.viewed) else {
        return Ok(Vec::new());
    };

    let turned = TurnedMap::round(own);

    // The commands: the anchor, the disc, the clip and its end, the ring, the route's lines and
    // a dot for each other car. The room for all of them is made at once: a list that grows a
    // little at a time pays for each growth.
    let mut drawing = Vec::with_capacity(5 + MOST_ROUTE_LINES + map.cars.len());
    // The game keeps its map to the bottom right corner of the view: so do we.
    drawing.push(DrawCmd::Anchor(Anchor {
        h: HAnchor::Right,
        v: VAnchor::Bottom,
    }));
    // A dark disc under the route: an arc from the centre (inner radius 0) all the way round.
    drawing.push(DrawCmd::Arc {
        centre: CENTRE,
        r0: 0.0,
        r1: RADIUS,
        a0: 0.0,
        a1: TAU,
        color: BACKGROUND,
    });

    // From here to `EndClip`, the game draws only what is inside the map's circle: a line or a
    // dot that crosses the circle is cut there.
    drawing.push(DrawCmd::ClipCircle {
        centre: CENTRE,
        radius: RADIUS,
    });

    // The route: a line from each point to the next, for each stretch that shows on the map.
    // When more stretches show than a drawing has room for, every second (or third, ...) point
    // is used. The points used are always the same ones for a step (every `step`th from the
    // start), so the route does not change shape from frame to frame as the car moves.
    let route = &map.route;
    let mut kept = [(0, 0); MOST_ROUTE_LINES];
    let mut step = 1;
    let shown = loop {
        let shown = shown_stretches(route, step, own.x, own.y, &mut kept);
        if shown <= MOST_ROUTE_LINES {
            break shown;
        }
        // At least one more each time, and at once as many as the count says is needed.
        step = (step + 1).max(step * shown.div_ceil(MOST_ROUTE_LINES));
    };
    for &(from, to) in &kept[..shown] {
        push_road(&mut drawing, &turned, route[from], route[to]);
    }

    // The player's choice on the mod's page: whether the computer's cars are shown. The
    // manifest's default (on) holds when the setting cannot be read.
    let show_computer_cars = frame.settings.switch(SHOW_COMPUTER_CARS).unwrap_or(true);

    // The other cars that are near, as dots. A dot at the map's edge is cut by the clip too.
    for car in &map.cars {
        if car.slot == own.slot {
            // The car this view follows is the ring's arrow, in the middle.
            continue;
        }
        // The players' cars (of this computer or of a network race) always show; the
        // computer's cars only while the switch is on.
        if !car.driver.is_human() && !show_computer_cars {
            continue;
        }
        // A player's car has the colour the game's own map gives it; a computer's car has none.
        let color = car.marker_color.unwrap_or(COMPUTER_CAR);
        let at = on_screen(&turned, car.x, car.y);
        if reaches_map(at, DOT_SIDE) {
            drawing.push(dot(at, color));
        }
    }

    // The end of the round clip: what follows is drawn whole.
    drawing.push(DrawCmd::EndClip);

    // Over it all, the ring of the game's own map: a picture of the game's HUD. It has the
    // arrow of the viewed car in its middle, pointing up (the map is turned, not the car).
    drawing.push(DrawCmd::Picture {
        picture: PictureRef::Game(GamePicture::MapFrame),
        rect: RING,
        part: None,
        turn: 0.0,
        pivot: CENTRE,
        color: [255, 255, 255, 255],
    });

    Ok(drawing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    #[test]
    fn what_is_ahead_of_the_car_is_drawn_above_the_middle() {
        // A car at map place (100, 100) pointing north: 10 map pixels north of it is straight up.
        let north = TurnedMap::round(&MapCar::new(0, 100.0, 100.0, 0.0));
        let ahead = on_screen(&north, 100.0, 90.0);
        assert!((ahead.x - CENTRE.x).abs() < 1e-3 && (ahead.y - (CENTRE.y - 10.0)).abs() < 1e-3);
        // The same car pointing east: what is east of it is up, what is north of it is left.
        let east = TurnedMap::round(&MapCar::new(0, 100.0, 100.0, FRAC_PI_2));
        let ahead = on_screen(&east, 110.0, 100.0);
        assert!((ahead.x - CENTRE.x).abs() < 1e-3 && (ahead.y - (CENTRE.y - 10.0)).abs() < 1e-3);
        let left = on_screen(&east, 100.0, 90.0);
        assert!((left.x - (CENTRE.x - 10.0)).abs() < 1e-3 && (left.y - CENTRE.y).abs() < 1e-3);
    }

    #[test]
    fn what_touches_the_round_map_is_drawn_and_what_is_off_it_is_not() {
        let car = TurnedMap::round(&MapCar::new(0, 100.0, 100.0, 0.0));
        let ahead_by = |map_pixels: f32| on_screen(&car, 100.0, 100.0 - map_pixels);
        assert!(reaches_map(ahead_by(RADIUS - 1.0), ROAD_WIDTH));
        // Just past the circle, a line's half width still reaches into it.
        assert!(reaches_map(ahead_by(RADIUS + 1.0), ROAD_WIDTH));
        assert!(!reaches_map(ahead_by(RADIUS + 2.0), ROAD_WIDTH));
        assert!(!reaches_map(on_screen(&car, 900.0, 900.0), ROAD_WIDTH));
    }

    #[test]
    fn a_road_line_reaches_half_its_width_past_both_ends() {
        let line = road(Point { x: 10.0, y: 20.0 }, Point { x: 10.0, y: 30.0 });
        let DrawCmd::Line {
            from, to, width, ..
        } = line
        else {
            panic!("{line:?}");
        };
        assert_eq!((from.x, from.y), (10.0, 20.0 - ROAD_WIDTH / 2.0));
        assert_eq!((to.x, to.y), (10.0, 30.0 + ROAD_WIDTH / 2.0));
        assert_eq!(width, ROAD_WIDTH);
    }

    #[test]
    fn a_stretch_that_crosses_the_map_shows_though_both_its_ends_are_off_it() {
        let p = |x: f32, y: f32| Point { x, y };
        // The car at (100, 100); the map reaches ROAD_REACH map pixels round it.
        let far = ROAD_REACH + 20.0;
        // Straight across the middle, both ends off the map.
        assert!(shows(
            100.0,
            100.0,
            p(100.0 - far, 100.0),
            p(100.0 + far, 100.0)
        ));
        // Across near the edge, inside the reach, and just past it.
        let near_edge = ROAD_REACH - 1.0;
        assert!(shows(
            100.0,
            100.0,
            p(100.0 - far, 100.0 + near_edge),
            p(100.0 + far, 100.0 + near_edge)
        ));
        let past_edge = ROAD_REACH + 1.0;
        assert!(!shows(
            100.0,
            100.0,
            p(100.0 - far, 100.0 + past_edge),
            p(100.0 + far, 100.0 + past_edge)
        ));
        // Both ends past the same side, and a stretch of no length on the map.
        assert!(!shows(
            100.0,
            100.0,
            p(100.0 + far, 0.0),
            p(100.0 + far, 200.0)
        ));
        assert!(shows(100.0, 100.0, p(110.0, 95.0), p(110.0, 95.0)));
    }

    #[test]
    fn the_route_is_kept_to_its_finish_and_to_the_room_a_drawing_has() {
        // A route of 10 points along a line through the car: at step 4 the stretches are 0-4, 4-8
        // and 8-9, the last ending at the route's last point.
        let route: Vec<Point> = (0..10)
            .map(|n| Point {
                x: 100.0 + n as f32,
                y: 100.0,
            })
            .collect();
        let mut kept = [(0, 0); MOST_ROUTE_LINES];
        assert_eq!(shown_stretches(&route, 4, 100.0, 100.0, &mut kept), 3);
        assert_eq!(&kept[..3], &[(0, 4), (4, 8), (8, 9)]);
        // A route of more stretches on the map than there is room for: all are counted, the
        // first MOST_ROUTE_LINES kept.
        let dense: Vec<Point> = (0..3 * MOST_ROUTE_LINES)
            .map(|n| Point {
                x: 100.0 + (n % 20) as f32,
                y: 100.0 + (n / 20) as f32,
            })
            .collect();
        let shown = shown_stretches(&dense, 1, 100.0, 100.0, &mut kept);
        assert_eq!(shown, dense.len() - 1);
        assert_eq!(
            kept[MOST_ROUTE_LINES - 1],
            (MOST_ROUTE_LINES - 1, MOST_ROUTE_LINES)
        );
    }
}
