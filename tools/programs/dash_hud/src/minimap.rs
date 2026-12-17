//! The map: the route round the car, drawn as lines and turned so that the car points up, with
//! the other cars as dots, inside the game's own map ring.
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
/// How far from the middle the map reaches, in units (inside the ring's rim).
const RADIUS: f32 = 56.0;
/// How many units a map pixel is drawn as: at 1, the map shows about 580 metres each way.
const UNITS_PER_MAP_PIXEL: f32 = 1.0;

/// A drawing may cost 512 vertices (`MAX_VERTICES_PER_VIEW`) and a line costs 4. The disc under
/// the route costs 98, so the route may have this many lines and leave room for the cars and
/// the ring.
const MOST_ROUTE_LINES: usize = 80;

const BACKGROUND: [u8; 4] = [16, 18, 24, 200];
const ROAD: [u8; 4] = [235, 235, 235, 255];
const OTHER_CAR: [u8; 4] = [90, 170, 255, 255];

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

/// Where the map place (`x`, `y`) is drawn on `map`. `None` when the place is off the round map.
fn on_screen(map: &TurnedMap, x: f32, y: f32) -> Option<Point> {
    // The place as seen from the car, in map pixels (the map has north up, y downwards).
    let (east, south) = (x - map.car_x, y - map.car_y);
    // Turn the map against the car's heading, so that what is ahead of the car is up.
    let right = east * map.cos + south * map.sin;
    let down = -east * map.sin + south * map.cos;
    let (right, down) = (right * UNITS_PER_MAP_PIXEL, down * UNITS_PER_MAP_PIXEL);
    if right * right + down * down > RADIUS * RADIUS {
        return None;
    }
    Some(Point {
        x: CENTRE.x + right,
        y: CENTRE.y + down,
    })
}

/// A small square dot of `color` with its middle at `at`.
fn dot(at: Point, color: [u8; 4]) -> DrawCmd {
    const HALF: f32 = 2.5;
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

    // The route: a line from each point to the next, for the points that are on the round map.
    // When more of them are near than a drawing has room for, every second (or third, ...) one
    // is used.
    let near = map
        .route
        .iter()
        .filter(|place| on_screen(&turned, place.x, place.y).is_some())
        .count();
    let step = near.div_ceil(MOST_ROUTE_LINES).max(1);
    let mut lines = 0;
    let mut index = 0;
    while index + step < map.route.len() && lines < MOST_ROUTE_LINES {
        let (from, to) = (&map.route[index], &map.route[index + step]);
        if let (Some(from), Some(to)) = (
            on_screen(&turned, from.x, from.y),
            on_screen(&turned, to.x, to.y),
        ) {
            drawing.push(DrawCmd::Line {
                from,
                to,
                width: 3.0,
                color: ROAD,
            });
            lines += 1;
        }
        index += step;
    }

    // The other cars that are near, as dots.
    for car in &map.cars {
        if car.slot != own.slot
            && let Some(at) = on_screen(&turned, car.x, car.y)
        {
            drawing.push(dot(at, OTHER_CAR));
        }
    }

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
        let ahead = on_screen(&north, 100.0, 90.0).unwrap();
        assert!((ahead.x - CENTRE.x).abs() < 1e-3 && (ahead.y - (CENTRE.y - 10.0)).abs() < 1e-3);
        // The same car pointing east: what is east of it is up, what is north of it is left.
        let east = TurnedMap::round(&MapCar::new(0, 100.0, 100.0, FRAC_PI_2));
        let ahead = on_screen(&east, 110.0, 100.0).unwrap();
        assert!((ahead.x - CENTRE.x).abs() < 1e-3 && (ahead.y - (CENTRE.y - 10.0)).abs() < 1e-3);
        let left = on_screen(&east, 100.0, 90.0).unwrap();
        assert!((left.x - (CENTRE.x - 10.0)).abs() < 1e-3 && (left.y - CENTRE.y).abs() < 1e-3);
    }

    #[test]
    fn a_place_off_the_round_map_is_not_drawn() {
        let car = TurnedMap::round(&MapCar::new(0, 100.0, 100.0, 0.0));
        assert!(on_screen(&car, 100.0, 100.0 - RADIUS + 1.0).is_some());
        assert!(on_screen(&car, 100.0, 100.0 - RADIUS - 1.0).is_none());
        assert!(on_screen(&car, 900.0, 900.0).is_none());
    }
}
