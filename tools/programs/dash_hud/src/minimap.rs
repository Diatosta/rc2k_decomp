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

    let mut drawing = vec![
        // The game keeps its map to the bottom right corner of the view: so do we.
        DrawCmd::Anchor(Anchor {
            h: HAnchor::Right,
            v: VAnchor::Bottom,
        }),
        // A dark disc under the route: an arc from the centre (inner radius 0) all the way round.
        DrawCmd::Arc {
            centre: CENTRE,
            r0: 0.0,
            r1: RADIUS,
            a0: 0.0,
            a1: TAU,
            color: BACKGROUND,
        },
    ];

    // From here to `EndClip`, the game draws only what is inside the map's circle: a line or a
    // dot that crosses the circle is cut there.
    drawing.push(DrawCmd::ClipCircle {
        centre: CENTRE,
        radius: RADIUS,
    });

    // The route: a line from each point to the next. When more points are on the round map
    // than a drawing has room for, every second (or third, ...) one is used.
    let near = map
        .route
        .iter()
        .filter(|place| reaches_map(on_screen(&turned, place.x, place.y), ROAD_WIDTH))
        .count();
    let step = near.div_ceil(MOST_ROUTE_LINES).max(1);
    let mut lines = 0;
    let mut index = 0;
    while index + step < map.route.len() && lines < MOST_ROUTE_LINES {
        let from = on_screen(&turned, map.route[index].x, map.route[index].y);
        let to = on_screen(
            &turned,
            map.route[index + step].x,
            map.route[index + step].y,
        );
        // A line is drawn when either of its ends is on the map: the clip cuts off what of it
        // lies outside. A line with both ends outside is left out, to keep the drawing small.
        if reaches_map(from, ROAD_WIDTH) || reaches_map(to, ROAD_WIDTH) {
            drawing.push(road(from, to));
            lines += 1;
        }
        index += step;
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
}
