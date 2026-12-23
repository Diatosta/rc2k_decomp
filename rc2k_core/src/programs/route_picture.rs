//! The map a course's stage page shows when the course is one a program built: the course's own
//! map (`rc2k_program::built::Map`, the table of tiles the program made for the whole course)
//! made as large as it can be in the room the page gives its map, turned where a turn lets it be
//! larger, softly faded at its edge (`route_fit`), with the two places its start and finish
//! markers go at. The page lays it over the game's map of the country in place of the stage's own
//! picture.

use super::route_fit::{Source, lay};
use rc2k_program::built::{Map, MapPlace, PIXEL_BYTES, TILE_PIXELS};

/// A map tile's side in pixels.
const TILE: usize = 16;
/// The room, in pixels, the course's map is first made to fit: larger than the page's (the map is
/// laid turned and shrunk to the room there), so that it is never made larger than it was drawn.
pub const SOURCE_ROOM: (usize, usize) = (640, 640);
/// Half the side of a marker's sprite, in pixels: a marker is drawn from its corner, so the corner of
/// one centred on a place is this far up and left of it.
pub const MARKER_HALF: i32 = 23;
/// The most a pixel's three components may add up to for the pixel to be no map: what a stage's map
/// leaves round its edge.
const BLACK: u32 = 36;

/// A picture of a course's map for the stage page.
#[derive(Clone, Debug, PartialEq)]
pub struct RoutePicture {
    pub width: usize,
    pub height: usize,
    /// The pixels as `0xRRGGBB`, row by row.
    pub pixels: Vec<u32>,
    /// How much of the picture each pixel is (0 where the course has no map).
    pub alpha: Vec<u8>,
    /// Where the markers' sprites are drawn (their corners) for the start and for the finish to lie
    /// on the course's ends in the picture, when the map places those checkpoints.
    pub markers: Option<[(i32, i32); 2]>,
}

/// The map's pixel at (`x`, `y`) of its table: none where no tile is, or where the map is black.
fn pixel_at(map: &Map, x: usize, y: usize) -> Option<[u8; 3]> {
    let (tx, ty) = (x / TILE, y / TILE);
    if tx >= map.width as usize || ty >= map.height as usize {
        return None;
    }
    let word = *map.words.get(ty * map.width as usize + tx)?;
    let place = (word as usize).checked_sub(1)?;
    let at = place * TILE_PIXELS + (y % TILE) * TILE + x % TILE;
    let bytes = map.pixels.get(at * PIXEL_BYTES..(at + 1) * PIXEL_BYTES)?;
    let pixel = [bytes[0], bytes[1], bytes[2]];
    (pixel.iter().map(|&c| u32::from(c)).sum::<u32>() > BLACK).then_some(pixel)
}

/// The tiles' extent in tiles: (left, top, right, bottom), the last two past the last tile; none
/// for a map without tiles.
fn extent(map: &Map) -> Option<(usize, usize, usize, usize)> {
    let width = map.width as usize;
    let mut found: Option<(usize, usize, usize, usize)> = None;
    for (n, &word) in map.words.iter().enumerate() {
        if word == 0 {
            continue;
        }
        let (x, y) = (n % width, n / width);
        found = Some(match found {
            None => (x, y, x + 1, y + 1),
            Some((l, t, r, b)) => (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1)),
        });
    }
    found
}

/// The checkpoint's place in the table's pixels.
fn place_of(place: &MapPlace) -> (f64, f64) {
    (f64::from(place.x) / 4.0, f64::from(place.y) / 4.0)
}

/// The course's whole map as one picture, shrunk to fit `room` (never made larger than itself):
/// each pixel the average of the map's pixels it covers, with the share of them that are map. None:
/// no tile.
fn source_of(map: &Map, room: (usize, usize)) -> Option<Source> {
    let (tx0, ty0, tx1, ty1) = extent(map)?;
    if room.0 == 0 || room.1 == 0 {
        return None;
    }
    let (x0, y0, x1, y1) = (tx0 * TILE, ty0 * TILE, tx1 * TILE, ty1 * TILE);
    let (bw, bh) = ((x1 - x0) as f64, (y1 - y0) as f64);
    let scale = (room.0 as f64 / bw).min(room.1 as f64 / bh).min(1.0);
    let (width, height) = (
        ((bw * scale).ceil() as usize).max(1),
        ((bh * scale).ceil() as usize).max(1),
    );
    let mut rgb = Vec::with_capacity(width * height);
    let mut coverage = Vec::with_capacity(width * height);
    for oy in 0..height {
        let (sy0, sy1) = (
            y0 + (oy as f64 / scale) as usize,
            (y0 + ((oy + 1) as f64 / scale).ceil() as usize).min(y1),
        );
        for ox in 0..width {
            let (sx0, sx1) = (
                x0 + (ox as f64 / scale) as usize,
                (x0 + ((ox + 1) as f64 / scale).ceil() as usize).min(x1),
            );
            let (mut sum, mut seen, mut all) = ([0u32; 3], 0u32, 0u32);
            for y in sy0..sy1.max(sy0 + 1) {
                for x in sx0..sx1.max(sx0 + 1) {
                    all += 1;
                    let Some(p) = pixel_at(map, x, y) else {
                        continue;
                    };
                    seen += 1;
                    for (s, v) in sum.iter_mut().zip(p) {
                        *s += u32::from(v);
                    }
                }
            }
            if seen == 0 {
                rgb.push([0, 0, 0]);
                coverage.push(0);
            } else {
                rgb.push(sum.map(|c| ((c + seen / 2) / seen) as u8));
                coverage.push(((seen * 255 + all / 2) / all) as u8);
            }
        }
    }
    // The first and last checkpoints the map places are the start and the finish.
    let end = |place: &MapPlace| {
        let (x, y) = place_of(place);
        ((x - x0 as f64) * scale, (y - y0 as f64) * scale)
    };
    // A map that places no checkpoint has ends nobody shows (`render` gives no markers then).
    let middle = (width as f64 / 2.0, height as f64 / 2.0);
    let at = |place: Option<&MapPlace>| place.map_or(middle, end);
    Some(Source {
        width,
        height,
        rgb,
        coverage,
        start: at(map.places.iter().min_by_key(|p| p.checkpoint)),
        finish: at(map.places.iter().max_by_key(|p| p.checkpoint)),
    })
}

/// The picture of `map` for a page area of `room` pixels. None for a map with no tile or one that does not fit the room; no markers for a map that places no checkpoint.
pub fn render(map: &Map, room: (usize, usize)) -> Option<RoutePicture> {
    let laid = lay(room, &source_of(map, SOURCE_ROOM)?).ok()?;
    Some(RoutePicture {
        width: room.0,
        height: room.1,
        pixels: laid.pixels,
        alpha: laid.alpha,
        markers: (!map.places.is_empty()).then(|| {
            [laid.spots.start, laid.spots.finish].map(|(x, y)| (x - MARKER_HALF, y - MARKER_HALF))
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A map of 8 by 8 tiles of which the left four of the top four rows are kept, a red and a
    /// green half, and the course's ends at the red half's left and the green's right.
    fn map() -> Map {
        let mut pixels = vec![0u8; 2 * TILE_PIXELS * PIXEL_BYTES];
        for p in 0..TILE_PIXELS {
            pixels[p * 3] = 200;
            pixels[(TILE_PIXELS + p) * 3 + 1] = 200;
        }
        let mut words = vec![0; 64];
        for ty in 0..4 {
            for tx in 0..4 {
                words[ty * 8 + tx] = 1 + u32::from(tx >= 2);
            }
        }
        Map {
            width: 8,
            height: 8,
            words,
            pixels,
            places: vec![
                MapPlace {
                    checkpoint: 9,
                    x: 4 * 60,
                    y: 4 * 32,
                },
                MapPlace {
                    checkpoint: 2,
                    x: 4 * 4,
                    y: 4 * 32,
                },
            ],
        }
    }

    #[test]
    fn the_kept_tiles_are_the_picture_and_the_rest_is_left_out() {
        assert_eq!(extent(&map()), Some((0, 0, 4, 4)));
        let source = source_of(&map(), SOURCE_ROOM).unwrap();
        assert_eq!((source.width, source.height), (64, 64));
        assert_eq!(source.rgb[10 * 64 + 10], [200, 0, 0]);
        assert_eq!(source.rgb[10 * 64 + 50], [0, 200, 0]);
        assert_eq!(source.coverage[10 * 64 + 10], 255);
    }

    #[test]
    fn the_ends_are_the_first_and_last_checkpoints_places() {
        let source = source_of(&map(), SOURCE_ROOM).unwrap();
        assert_eq!((source.start, source.finish), ((4.0, 32.0), (60.0, 32.0)));
    }

    #[test]
    fn the_picture_lies_in_the_room_with_the_markers_on_the_map() {
        let picture = render(&map(), (401, 502)).unwrap();
        assert_eq!((picture.width, picture.height), (401, 502));
        let [start, finish] = picture.markers.unwrap();
        let centre = |(x, y): (i32, i32)| (x + MARKER_HALF, y + MARKER_HALF);
        let (start, finish) = (centre(start), centre(finish));
        for (x, y) in [start, finish] {
            let at = y as usize * 401 + x as usize;
            assert!(picture.alpha[at] > 0, "{x} {y}");
        }
        // The start is the red end and the finish the green one, wherever the map was turned to.
        let colour = |(x, y): (i32, i32)| picture.pixels[y as usize * 401 + x as usize];
        assert!(colour(start) >> 16 > 100 && colour(finish) >> 8 & 0xFF > 100);
        let mut none = map();
        none.places.clear();
        assert_eq!(render(&none, (401, 502)).unwrap().markers, None);
    }

    #[test]
    fn a_map_with_no_tile_has_no_picture() {
        let mut empty = map();
        empty.words = vec![0; 64];
        assert_eq!(render(&empty, (401, 502)), None);
    }
}
