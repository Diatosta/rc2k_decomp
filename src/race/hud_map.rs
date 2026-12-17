//! The map of the stage as a mod's HUD piece is told of it (`rc2k_program::hud::RaceMap`): the
//! route as the course's checkpoints lie on the map, every car of the race on it, and the part of
//! the map a view's map picture holds. Read-only; nothing here moves a map.

use crate::race::checkpoints_store::{map_x_run_on, map_y_run_on};
use crate::race::owner::Race;
use rc2k_core::race::map::{BLITTED, PIXELS_PER_METRE, TILE, heading_radians, pixels, thinned};
use rc2k_program::draw::{Point, RectF};
use rc2k_program::hud::{MapCar, RaceMap};
use rc2k_program::limits::{MAX_HUD_CARS, MAX_MAP_ROUTE_POINTS};

/// The side of a view's map picture, in map pixels.
const WINDOW_SIDE: f32 = (BLITTED * TILE) as f32;

/// The route: the checkpoints' places on the map, at most `MAX_MAP_ROUTE_POINTS` of them.
fn route(race: &Race, checkpoints: usize) -> Vec<Point> {
    let table = race.checkpoints();
    thinned(checkpoints, MAX_MAP_ROUTE_POINTS)
        .into_iter()
        .map(|n| Point {
            x: pixels(map_x_run_on(table, n)),
            y: pixels(map_y_run_on(table, n)),
        })
        .collect()
}

/// The cars of the race that are on the course, each where it lies on the map.
fn cars(race: &Race) -> Vec<MapCar> {
    let count = (race.shared.view().race_cars as usize).clamp(1, MAX_HUD_CARS);
    (0..count)
        .filter_map(|n| {
            let work = race.shared.work();
            if !work.has_car_block(n) {
                return None;
            }
            let slot = work.block_number(n).ok()?;
            drop(work);
            let car = race.shared.race_car(n).ok()?;
            if !car.driver_kind.is_car() {
                return None;
            }
            let [x, y] = crate::race::map_scroll::map_position(race, &car).ok()?;
            Some(MapCar {
                slot: slot as u8,
                x: pixels(x),
                y: pixels(y),
                heading: heading_radians(car.car_heading),
            })
        })
        .collect()
}

/// The part of the map the map picture of the view of `player` holds, as it was last drawn; a
/// rectangle of no size while the view has no picture.
fn window(race: &Race, player: usize) -> RectF {
    let corner = race
        .frame
        .frame_work
        .borrow()
        .map_pictures
        .get(player)
        .copied()
        .flatten();
    match corner {
        Some([x, y]) => RectF {
            x: x as i32 as f32,
            y: y as i32 as f32,
            w: WINDOW_SIDE,
            h: WINDOW_SIDE,
        },
        None => RectF {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        },
    }
}

/// The map as the view of `player` is told of it; none for a course without checkpoints or
/// without what places a car on the map.
pub(crate) fn take(race: &Race, player: usize) -> Option<RaceMap> {
    let checkpoints = race.shared.vars().checkpoint_count as usize;
    if checkpoints < 2 || crate::race::map_scroll::scroll_refuses(race).is_err() {
        return None;
    }
    let (across, down) = race
        .course
        .stage
        .game_map
        .with(|map| map.side)
        .unwrap_or(rc2k_core::race::map::GAME_SIDE);
    let mut map = RaceMap::new(
        PIXELS_PER_METRE,
        (across * TILE) as f32,
        (down * TILE) as f32,
    );
    map.window = window(race, player);
    map.route = route(race, checkpoints);
    map.cars = cars(race);
    Some(map)
}
