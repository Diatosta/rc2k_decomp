//! The map picture of a stage made from a road line: the game's packed map (`SQSM`: 128 x 128 tiles
//! of 16 x 16 pixels, only the tiles the route is near kept) with the route drawn on it, and the
//! places on it that the route's markers carry so that the game finds the car on the picture.
//!
//! The game puts a car on the map at the place of its last checkpoint plus its distance from that
//! checkpoint at a fixed scale, the map's x along the course's x and its y against the course's z.
//! The map here is that and nothing else: `MapFrame` is the one place a point of the course and a
//! pixel of the picture are tied together.

use super::EditError;
use super::top_view::{Raster, View};

/// The map's pixels for a metre of the course (the game's own scale).
pub const SCALE: f64 = 0.096;
/// Tiles along the packed map's table, pixels along a tile.
const SIDE: usize = 128;
const TILE: usize = 16;
/// Tiles kept around the route (the game draws a window of eight tiles around the car).
const MARGIN_TILES: i64 = 5;
/// The file's marker word and version.
const MAGIC: &[u8; 4] = b"SQSM";
const VERSION: u32 = 0x5_0000;
/// How far apart the stamps along the route are, in pixels.
const STAMP_STEP: f64 = 0.5;
/// The colours (red, green, blue): the paper, its grid, the route's edge and its body, the start,
/// a split, the finish.
const PAPER: [u8; 3] = [214, 222, 178];
const GRID: [u8; 3] = [196, 208, 160];
const EDGE: [u8; 3] = [96, 52, 12];
const BODY: [u8; 3] = [255, 168, 24];
const START: [u8; 3] = [40, 170, 60];
const SPLIT: [u8; 3] = [60, 100, 220];
const FINISH: [u8; 3] = [210, 30, 30];
/// The paper's grid lines are this many pixels apart.
const GRID_EVERY: usize = 64;

/// Which pixel of the picture a place of the course is: x along x, y against z.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapFrame {
    pub origin: [f64; 2],
}

impl MapFrame {
    /// The picture's pixel (x, y) of the place (x, z) of the course, in metres.
    pub fn pixel(&self, at: [f64; 2]) -> [f64; 2] {
        [
            self.origin[0] + at[0] * SCALE,
            self.origin[1] - at[1] * SCALE,
        ]
    }

    /// A place's map words, as a marker carries them: the pixel in quarters of a pixel.
    pub fn words(&self, at: [f64; 2]) -> [u16; 2] {
        let p = self.pixel(at);
        [quarters(p[0]), quarters(p[1])]
    }
}

fn quarters(pixel: f64) -> u16 {
    (pixel * 4.0).round().clamp(1.0, f64::from(u16::MAX)) as u16
}

/// What the picture shows: the route's places in the course's metres, in the order it is driven,
/// and the timed places among them (the first is the start, the last the finish).
pub struct RouteDrawn<'a> {
    pub route: &'a [[f64; 2]],
    pub timed: &'a [[f64; 2]],
}

/// The frame that puts the route in the table with a margin of tiles round it. Refused: a route
/// too wide for the table.
pub fn frame_for(route: &[[f64; 2]]) -> Result<MapFrame, EditError> {
    let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in route {
        for k in 0..2 {
            low[k] = low[k].min(p[k]);
            high[k] = high[k].max(p[k]);
        }
    }
    if route.is_empty() {
        return Err(EditError::new("a map of no route"));
    }
    let margin = (MARGIN_TILES as usize * TILE) as f64;
    let room = (SIDE * TILE) as f64 - 2.0 * margin;
    let (wide, tall) = ((high[0] - low[0]) * SCALE, (high[1] - low[1]) * SCALE);
    if wide > room || tall > room {
        return Err(EditError::new(format!(
            "the route spans {:.1} by {:.1} km: the map holds at most {:.1} km each way",
            (high[0] - low[0]) / 1000.0,
            (high[1] - low[1]) / 1000.0,
            room / SCALE / 1000.0
        )));
    }
    // The least x and the greatest z are the picture's left and top edges.
    Ok(MapFrame {
        origin: [margin - low[0] * SCALE, margin + high[1] * SCALE],
    })
}

/// A disc of `radius` pixels at (x, y) in the pixels of a `width` x `height` buffer.
fn disc(buffer: &mut [[u8; 3]], size: [usize; 2], at: [f64; 2], radius: f64, colour: [u8; 3]) {
    let x0 = (at[0] - radius).floor().max(0.0) as usize;
    let x1 = ((at[0] + radius).ceil().max(0.0) as usize).min(size[0] - 1);
    let y0 = (at[1] - radius).floor().max(0.0) as usize;
    let y1 = ((at[1] + radius).ceil().max(0.0) as usize).min(size[1] - 1);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (dx, dy) = (x as f64 + 0.5 - at[0], y as f64 + 0.5 - at[1]);
            if dx * dx + dy * dy <= radius * radius {
                buffer[y * size[0] + x] = colour;
            }
        }
    }
}

/// The picture's pixels along the route, a stamp every `STAMP_STEP`.
fn stamps(frame: &MapFrame, route: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let pixels: Vec<[f64; 2]> = route.iter().map(|&p| frame.pixel(p)).collect();
    let mut out = Vec::new();
    for pair in pixels.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        let n = ((length / STAMP_STEP).ceil() as usize).max(1);
        for k in 0..n {
            let t = k as f64 / n as f64;
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    if let Some(&last) = pixels.last() {
        out.push(last);
    }
    out
}

/// The frame whose places and map words agree, found from route markers that carry map words:
/// each marker's place (x, z in metres) and its words (the pixel in quarters). The words are
/// rounded to a quarter pixel, so the frame is the mean of what each marker gives. None: no marker.
pub fn frame_from_markers(markers: &[([f64; 2], [u16; 2])]) -> Option<MapFrame> {
    if markers.is_empty() {
        return None;
    }
    let (mut x, mut y) = (0.0, 0.0);
    for (at, words) in markers {
        x += f64::from(words[0]) / 4.0 - at[0] * SCALE;
        y += f64::from(words[1]) / 4.0 + at[1] * SCALE;
    }
    let n = markers.len() as f64;
    Some(MapFrame {
        origin: [x / n, y / n],
    })
}

/// The packed map file of a route.
pub fn picture(frame: &MapFrame, drawn: &RouteDrawn) -> Result<Vec<u8>, EditError> {
    picture_of(frame, drawn, None)
}

/// The packed map file of a route over the stage's land: the faces seen from above (`top_view`)
/// where there are any, the paper where there are none, the side roads, and the route red with
/// its glow and its marks.
pub fn picture_with_land(
    frame: &MapFrame,
    drawn: &RouteDrawn,
    patches: &[super::top_view::Patch],
) -> Result<Vec<u8>, EditError> {
    picture_of(frame, drawn, Some(patches))
}

fn picture_of(
    frame: &MapFrame,
    drawn: &RouteDrawn,
    land: Option<&[super::top_view::Patch]>,
) -> Result<Vec<u8>, EditError> {
    let path = stamps(frame, drawn.route);
    // The tiles kept: those within the margin of a stamp.
    let mut kept = vec![false; SIDE * SIDE];
    for p in &path {
        let (tx, ty) = (
            (p[0] / TILE as f64).floor() as i64,
            (p[1] / TILE as f64).floor() as i64,
        );
        for y in ty - MARGIN_TILES..=ty + MARGIN_TILES {
            for x in tx - MARGIN_TILES..=tx + MARGIN_TILES {
                if (0..SIDE as i64).contains(&x) && (0..SIDE as i64).contains(&y) {
                    kept[y as usize * SIDE + x as usize] = true;
                }
            }
        }
    }
    let tiles: Vec<usize> = (0..SIDE * SIDE).filter(|&n| kept[n]).collect();
    if tiles.is_empty() {
        return Err(EditError::new("a map with no tile"));
    }
    // The pixels of the whole table, only those of the kept tiles written out. The table is
    // painted in a buffer as large as the kept tiles' box.
    let (mut low, mut high) = ([SIDE; 2], [0usize; 2]);
    for &n in &tiles {
        low = [low[0].min(n % SIDE), low[1].min(n / SIDE)];
        high = [high[0].max(n % SIDE), high[1].max(n / SIDE)];
    }
    let size = [(high[0] - low[0] + 1) * TILE, (high[1] - low[1] + 1) * TILE];
    let shift = [(low[0] * TILE) as f64, (low[1] * TILE) as f64];
    let mut raster = Raster::filled(size, PAPER);
    for y in 0..size[1] {
        for x in 0..size[0] {
            let (gx, gy) = (x + low[0] * TILE, y + low[1] * TILE);
            if gx % GRID_EVERY == 0 || gy % GRID_EVERY == 0 {
                raster.rgb[y * size[0] + x] = GRID;
            }
        }
    }
    let local = |p: [f64; 2]| [p[0] - shift[0], p[1] - shift[1]];
    if let Some(patches) = land {
        let view = View::of_frame(frame, shift);
        raster.patches(&view, patches);
        raster.route(&view, drawn.route, drawn.timed);
    } else {
        let buffer = &mut raster.rgb;
        for p in &path {
            disc(buffer, size, local(*p), 2.6, EDGE);
        }
        for p in &path {
            disc(buffer, size, local(*p), 1.7, BODY);
        }
    }
    let marks: Vec<([f64; 2], [u8; 3], f64)> = drawn
        .timed
        .iter()
        .enumerate()
        .map(|(k, &p)| {
            let (colour, radius) = if k == 0 {
                (START, 3.6)
            } else if k + 1 == drawn.timed.len() {
                (FINISH, 3.6)
            } else {
                (SPLIT, 2.6)
            };
            (frame.pixel(p), colour, radius)
        })
        .collect();
    if land.is_none() {
        for (p, colour, radius) in marks {
            disc(&mut raster.rgb, size, local(p), radius, colour);
        }
    }
    let buffer = raster.rgb;
    let mut file = Vec::with_capacity(16 + 2 * SIDE * SIDE + tiles.len() * TILE * TILE * 3);
    file.extend_from_slice(MAGIC);
    file.extend_from_slice(&0u32.to_le_bytes());
    file.extend_from_slice(&VERSION.to_le_bytes());
    file.extend_from_slice(&(tiles.len() as u32).to_le_bytes());
    let mut rank = vec![0u16; SIDE * SIDE];
    for (k, &n) in tiles.iter().enumerate() {
        rank[n] = (k + 1) as u16;
    }
    for word in &rank {
        file.extend_from_slice(&word.to_le_bytes());
    }
    for &n in &tiles {
        let (tx, ty) = ((n % SIDE - low[0]) * TILE, (n / SIDE - low[1]) * TILE);
        for y in 0..TILE {
            for x in 0..TILE {
                let [r, g, b] = buffer[(ty + y) * size[0] + tx + x];
                file.extend_from_slice(&[b, g, r]);
            }
        }
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route() -> Vec<[f64; 2]> {
        (0..40)
            .map(|k| [f64::from(k) * 8.0, f64::from(k) * 2.0])
            .collect()
    }

    #[test]
    fn the_frame_ties_x_along_x_and_y_against_z() {
        let frame = frame_for(&route()).unwrap();
        let a = frame.pixel([0.0, 0.0]);
        let b = frame.pixel([100.0, 0.0]);
        let c = frame.pixel([0.0, 100.0]);
        assert!((b[0] - a[0] - 100.0 * SCALE).abs() < 1e-9 && b[1] == a[1]);
        assert!((a[1] - c[1] - 100.0 * SCALE).abs() < 1e-9 && c[0] == a[0]);
    }

    #[test]
    fn the_route_is_inside_the_table_with_a_margin() {
        let frame = frame_for(&route()).unwrap();
        for p in route() {
            let px = frame.pixel(p);
            assert!(px[0] >= 80.0 && px[1] >= 80.0);
            assert!(px[0] <= 2048.0 - 80.0 && px[1] <= 2048.0 - 80.0);
        }
    }

    #[test]
    fn a_route_wider_than_the_table_is_refused() {
        let far = vec![[0.0, 0.0], [30_000.0, 0.0]];
        assert!(frame_for(&far).unwrap_err().0.contains("km"));
    }

    #[test]
    fn the_file_is_a_packed_map_with_the_tiles_of_the_route() {
        let frame = frame_for(&route()).unwrap();
        let timed = [route()[3], route()[36]];
        let file = picture(
            &frame,
            &RouteDrawn {
                route: &route(),
                timed: &timed,
            },
        )
        .unwrap();
        assert_eq!(&file[..4], b"SQSM");
        assert_eq!(
            u32::from_le_bytes(file[8..12].try_into().unwrap()),
            0x5_0000
        );
        let count = u32::from_le_bytes(file[12..16].try_into().unwrap()) as usize;
        assert_eq!(file.len(), 16 + 2 * 128 * 128 + count * 256 * 3);
        let words: Vec<u16> = file[16..16 + 2 * 128 * 128]
            .chunks(2)
            .map(|w| u16::from_le_bytes([w[0], w[1]]))
            .collect();
        assert_eq!(words.iter().filter(|&&w| w != 0).count(), count);
        assert_eq!(*words.iter().max().unwrap() as usize, count);
        // The tile of the first route point is kept and has the route's orange in it.
        let start = frame.pixel(route()[0]);
        let tile = (start[1] as usize / 16) * 128 + start[0] as usize / 16;
        let rank = words[tile] as usize;
        assert!(rank > 0);
        let at = 16 + 2 * 128 * 128 + (rank - 1) * 768;
        let has_orange = file[at..at + 768]
            .chunks(3)
            .any(|px| px == [BODY[2], BODY[1], BODY[0]] || px == [START[2], START[1], START[0]]);
        assert!(has_orange);
    }

    #[test]
    fn the_frame_is_found_again_from_the_markers_words() {
        let frame = frame_for(&route()).unwrap();
        let markers: Vec<_> = route()
            .into_iter()
            .step_by(7)
            .map(|p| (p, frame.words(p)))
            .collect();
        let found = frame_from_markers(&markers).unwrap();
        assert!((found.origin[0] - frame.origin[0]).abs() < 0.13);
        assert!((found.origin[1] - frame.origin[1]).abs() < 0.13);
        assert_eq!(frame_from_markers(&[]), None);
    }

    #[test]
    fn the_land_is_drawn_under_the_route_in_the_file() {
        use super::super::top_view::{Material, Patch, ROUTE};
        let frame = frame_for(&route()).unwrap();
        let land = Patch {
            corners: [
                [-50.0, -50.0],
                [400.0, -50.0],
                [-50.0, 150.0],
                [400.0, 150.0],
            ],
            count: 4,
            material: Material::Water,
            height: 0.0,
        };
        let timed = [route()[3], route()[36]];
        let file = picture_with_land(
            &frame,
            &RouteDrawn {
                route: &route(),
                timed: &timed,
            },
            &[land],
        )
        .unwrap();
        let tiles = &file[16 + 2 * 128 * 128..];
        let has = |c: [u8; 3]| tiles.chunks(3).any(|px| px == [c[2], c[1], c[0]]);
        assert!(has(Material::Water.colour()));
        assert!(has(ROUTE.body));
        assert!(has(PAPER));
    }

    #[test]
    fn a_marker_word_is_the_pixel_in_quarters() {
        let frame = MapFrame {
            origin: [100.0, 200.0],
        };
        assert_eq!(frame.words([0.0, 0.0]), [400, 800]);
    }
}
