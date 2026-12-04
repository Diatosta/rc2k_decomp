//! The map a course's stage page shows when the course is one a program built: the course's own
//! map (`rc2k_program::built::Map`, the table of tiles the program made for the whole course)
//! shrunk to fit the room the page gives its map, softly faded at its edge, with the two places
//! its start and finish markers go at. The page lays it over the game's map of the country in
//! place of the stage's own picture.

use rc2k_program::built::{Map, PIXEL_BYTES, TILE_PIXELS};

/// A map tile's side in pixels.
const TILE: usize = 16;
/// The share of the room the map's extent fills.
const FILL: f64 = 0.84;
/// The most a map is blown up.
const MOST_ZOOM: f64 = 2.0;
/// The most samples along a side of the box of the map one pixel of the picture averages.
const MOST_SAMPLES: usize = 6;
/// How far the picture's edge is softened, in pixels: a box blur of this radius over its shares
/// and colours.
const SOFTEN: usize = 3;
/// The share of the room's half width (and height) inside which the picture is whole: it fades
/// out from there to the room's edge.
const WHOLE_UNTIL: f64 = 0.72;

/// A picture of a course's map for the stage page.
#[derive(Clone, Debug, PartialEq)]
pub struct RoutePicture {
    pub width: usize,
    pub height: usize,
    /// The pixels as `0xRRGGBB`, row by row.
    pub pixels: Vec<u32>,
    /// How much of the picture each pixel is (0 where the course has no map).
    pub alpha: Vec<u8>,
    /// Where the markers of the start and of the finish go in the picture, when the map places
    /// those checkpoints.
    pub markers: Option<[(i32, i32); 2]>,
}

/// The tiles' extent in pixels: (left, top, right, bottom); none for a map without tiles.
fn extent(map: &Map) -> Option<(f64, f64, f64, f64)> {
    let width = map.width as usize;
    let mut found: Option<(usize, usize, usize, usize)> = None;
    for (n, &word) in map.words.iter().enumerate() {
        if word == 0 {
            continue;
        }
        let (x, y) = (n % width, n / width);
        found = Some(match found {
            None => (x, y, x, y),
            Some((l, t, r, b)) => (l.min(x), t.min(y), r.max(x), b.max(y)),
        });
    }
    let (l, t, r, b) = found?;
    Some((
        (l * TILE) as f64,
        (t * TILE) as f64,
        ((r + 1) * TILE) as f64,
        ((b + 1) * TILE) as f64,
    ))
}

/// The map's colour at pixel (`x`, `y`) of its table: none where no tile is.
fn colour_at(map: &Map, x: f64, y: f64) -> Option<[u8; 3]> {
    if x < 0.0 || y < 0.0 {
        return None;
    }
    let (px, py) = (x as usize, y as usize);
    let (tx, ty) = (px / TILE, py / TILE);
    if tx >= map.width as usize || ty >= map.height as usize {
        return None;
    }
    let word = *map.words.get(ty * map.width as usize + tx)?;
    let place = (word as usize).checked_sub(1)?;
    let at = place * TILE_PIXELS + (py % TILE) * TILE + px % TILE;
    let bytes = map.pixels.get(at * PIXEL_BYTES..(at + 1) * PIXEL_BYTES)?;
    // Black is what a stage's map leaves round its edge: no map there.
    (bytes != [0, 0, 0]).then(|| [bytes[0], bytes[1], bytes[2]])
}

/// How much of the picture is shown at (`x`, `y`) of a room of `width` by `height`: 1 inside the
/// ellipse's whole part, fading to 0 at its edge.
fn fade(x: usize, y: usize, width: usize, height: usize) -> f64 {
    let nx = (x as f64 + 0.5) / width as f64 * 2.0 - 1.0;
    let ny = (y as f64 + 0.5) / height as f64 * 2.0 - 1.0;
    let d = (nx * nx + ny * ny).sqrt();
    if d <= WHOLE_UNTIL {
        1.0
    } else if d >= 1.0 {
        0.0
    } else {
        let t = (1.0 - d) / (1.0 - WHOLE_UNTIL);
        t * t * (3.0 - 2.0 * t)
    }
}

/// The picture's edge softened: a box blur of `SOFTEN` pixels over each pixel's share, and over
/// its colour (weighted by the share) to give the blank the edge is softened into the colour of the
/// map beside it.
fn soften(pixels: &mut [u32], alpha: &mut [u8], width: usize, height: usize) {
    // The sums of share and of share-weighted channels at each pixel, blurred along rows, then columns.
    let mut cells: Vec<[u32; 4]> = (0..width * height)
        .map(|n| {
            let (a, p) = (u32::from(alpha[n]), pixels[n]);
            [a, a * (p >> 16 & 0xFF), a * (p >> 8 & 0xFF), a * (p & 0xFF)]
        })
        .collect();
    // Rows first (lines of `width` cells a step of 1 apart), then columns.
    for (lines, length, line_step, step) in [(height, width, width, 1), (width, height, 1, width)] {
        let source = cells.clone();
        for line in 0..lines {
            for at in 0..length {
                let mut sum = [0u32; 4];
                for k in at.saturating_sub(SOFTEN)..=(at + SOFTEN).min(length - 1) {
                    for (s, v) in sum.iter_mut().zip(source[line * line_step + k * step]) {
                        *s += v;
                    }
                }
                cells[line * line_step + at * step] = sum.map(|s| s / (2 * SOFTEN + 1) as u32);
            }
        }
    }
    for (n, [a, r, g, b]) in cells.into_iter().enumerate() {
        // The map keeps its own colours; only the blank it is softened into takes those of the map
        // beside it.
        if alpha[n] == 0 && a != 0 {
            pixels[n] = (r / a).min(255) << 16 | (g / a).min(255) << 8 | (b / a).min(255);
        }
        alpha[n] = a.min(255) as u8;
    }
}

/// The picture of `map` for a room of `room` pixels. None for a map with no tile.
pub fn render(map: &Map, room: (usize, usize)) -> Option<RoutePicture> {
    let (width, height) = room;
    let (left, top, right, bottom) = extent(map)?;
    let (centre_x, centre_y) = ((left + right) / 2.0, (top + bottom) / 2.0);
    let scale = (width as f64 * FILL / (right - left))
        .min(height as f64 * FILL / (bottom - top))
        .min(MOST_ZOOM);
    let samples = ((1.0 / scale).ceil() as usize).clamp(1, MOST_SAMPLES);
    let (half_x, half_y) = (width as f64 / 2.0, height as f64 / 2.0);
    let mut pixels = vec![0u32; width * height];
    let mut alpha = vec![0u8; width * height];
    for y in 0..height {
        for x in 0..width {
            let whole = fade(x, y, width, height);
            if whole == 0.0 {
                continue;
            }
            let (mut sum, mut hits) = ([0u32; 3], 0u32);
            for sy in 0..samples {
                for sx in 0..samples {
                    let at = |v: f64, half: f64, centre: f64, k: usize| {
                        centre + (v + (k as f64 + 0.5) / samples as f64 - half) / scale
                    };
                    if let Some(c) = colour_at(
                        map,
                        at(x as f64, half_x, centre_x, sx),
                        at(y as f64, half_y, centre_y, sy),
                    ) {
                        hits += 1;
                        for (s, v) in sum.iter_mut().zip(c) {
                            *s += u32::from(v);
                        }
                    }
                }
            }
            if hits == 0 {
                continue;
            }
            let [r, g, b] = sum.map(|s| s / hits);
            let covered = f64::from(hits) / (samples * samples) as f64;
            let place = y * width + x;
            pixels[place] = r << 16 | g << 8 | b;
            alpha[place] = (whole * covered * 255.0).round() as u8;
        }
    }
    soften(&mut pixels, &mut alpha, width, height);
    // The first and last checkpoints the map places are the start and the finish.
    let place_of = |checkpoint: &rc2k_program::built::MapPlace| {
        (
            (half_x + (f64::from(checkpoint.x) / 4.0 - centre_x) * scale).round() as i32,
            (half_y + (f64::from(checkpoint.y) / 4.0 - centre_y) * scale).round() as i32,
        )
    };
    let markers = match (
        map.places.iter().min_by_key(|p| p.checkpoint),
        map.places.iter().max_by_key(|p| p.checkpoint),
    ) {
        (Some(first), Some(last)) => Some([place_of(first), place_of(last)]),
        _ => None,
    };
    Some(RoutePicture {
        width,
        height,
        pixels,
        alpha,
        markers,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::built::MapPlace;

    /// A map of 4 by 2 tiles of which the two left ones of the top row are kept: one red, one
    /// green.
    fn map() -> Map {
        let mut pixels = vec![0u8; 2 * TILE_PIXELS * PIXEL_BYTES];
        for p in 0..TILE_PIXELS {
            pixels[p * 3] = 200;
            pixels[(TILE_PIXELS + p) * 3 + 1] = 200;
        }
        Map {
            width: 4,
            height: 2,
            words: vec![1, 2, 0, 0, 0, 0, 0, 0],
            pixels,
            places: vec![
                MapPlace {
                    checkpoint: 9,
                    x: 4 * 30,
                    y: 4 * 8,
                },
                MapPlace {
                    checkpoint: 2,
                    x: 4 * 2,
                    y: 4 * 8,
                },
            ],
        }
    }

    #[test]
    fn the_kept_tiles_fill_the_room_and_the_rest_is_left_out() {
        assert_eq!(extent(&map()), Some((0.0, 0.0, 32.0, 16.0)));
        let picture = render(&map(), (200, 100)).unwrap();
        assert_eq!((picture.width, picture.height), (200, 100));
        // The map is blown up to MOST_ZOOM: 64 by 32 pixels in the middle: red on the left half,
        // green on the right.
        let at = |x: usize, y: usize| (picture.pixels[y * 200 + x], picture.alpha[y * 200 + x]);
        assert_eq!(at(80, 50), (200 << 16, 255));
        assert_eq!(at(120, 50), (200 << 8, 255));
        // Outside the kept tiles nothing is laid, and nothing at the room's corner.
        assert_eq!(at(10, 50).1, 0);
        assert_eq!(at(0, 0).1, 0);
    }

    #[test]
    fn the_markers_go_where_the_first_and_last_places_lie() {
        let picture = render(&map(), (200, 100)).unwrap();
        // Checkpoint 2 (the first) is at pixel (2, 8) of the table: the room's middle is the table's
        // (16, 8), and the zoom 2, so it lies 28 pixels left of the middle.
        assert_eq!(picture.markers, Some([(72, 50), (128, 50)]));
        let mut none = map();
        none.places.clear();
        assert_eq!(render(&none, (200, 100)).unwrap().markers, None);
    }

    #[test]
    fn a_map_with_no_tile_has_no_picture() {
        let mut empty = map();
        empty.words = vec![0; 8];
        assert_eq!(render(&empty, (200, 100)), None);
    }

    #[test]
    fn a_large_map_is_shrunk_to_fit_and_averaged() {
        // 400 by 400 tiles of the red tile: the picture is wholly red inside the room's ellipse.
        let mut big = map();
        big.width = 400;
        big.height = 400;
        big.words = vec![1; 400 * 400];
        big.places.clear();
        let picture = render(&big, (100, 120)).unwrap();
        assert_eq!(picture.pixels[60 * 100 + 50], 200 << 16);
        assert_eq!(picture.alpha[60 * 100 + 50], 255);
    }
}
