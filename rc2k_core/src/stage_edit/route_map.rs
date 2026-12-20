//! The map picture of a stage made from a road line: the game's packed map (`SQSM`: 128 x 128 tiles
//! of 16 x 16 pixels, only the tiles the route is near kept) with the route drawn on it, and the
//! places on it that the route's markers carry so that the game finds the car on the picture.
//!
//! The game puts a car on the map at the place of its last checkpoint plus its distance from that
//! checkpoint at a fixed scale, the map's x along the course's x and its y against the course's z.
//! The map here is that and nothing else: `MapFrame` is the one place a point of the course and a
//! pixel of the picture are tied together.

use super::EditError;
use super::map_art;
use super::top_view::{Raster, View};
use rc2k_program::built::{Map, MapPlace};

/// The map's pixels for a metre of the course (the game's own scale).
pub const SCALE: f64 = 0.096;
/// Tiles along the packed map's table, pixels along a tile.
const SIDE: usize = 128;
const TILE: usize = 16;
/// Tiles kept around the route (the game draws a window of eight tiles around the car).
const MARGIN_TILES: i64 = 5;
/// How far the land reaches round the route on the page's copy of the map, as a share of the
/// route's long side.
const PAGE_REACH: f64 = 0.12;
/// The fewest metres the page's copy of the map fits into its room along its longer side (the
/// route and the land round it): a route shorter than that is drawn as large as one this long,
/// so a short road fills much of the page and a very short one is not blown up to a few strokes.
const PAGE_LEAST_SPAN: f64 = 400.0;
/// How much wider the page's copy draws its lines: it is shrunk further on the page.
const PAGE_LINE_SCALE: f64 = 2.6;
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
    Ok(picture_of(frame, drawn, None)?.file)
}

/// The one map of a stage, drawn the same way at two scales, as the game's own maps are: the packed map
/// file the race's minimap scrolls over, and a table of tiles (the route's blob of land with the route's
/// two ends placed) that the stage page fits into its room (`programs::route_picture::render`).
pub struct Made {
    pub file: Vec<u8>,
    pub page: Map,
}

/// The map of a route over the stage's land: paper, water and woods from the faces seen from above
/// (`top_view`), the side roads yellow with a black casing, and the route red with a yellow glow.
pub fn picture_with_land(
    frame: &MapFrame,
    drawn: &RouteDrawn,
    land: &Land,
) -> Result<Made, EditError> {
    picture_of(frame, drawn, Some(land))
}

/// What the stage's land is drawn from: its faces (water, woods) and its side roads' lines (x, z in
/// metres).
pub struct Land<'a> {
    pub patches: &'a [super::top_view::Patch],
    pub roads: &'a [Vec<[f64; 2]>],
}

/// The tiles (table numbers) within `margin` tiles of a stamp of the route.
fn tiles_near(path: &[[f64; 2]], margin: i64) -> Vec<usize> {
    let mut kept = vec![false; SIDE * SIDE];
    for p in path {
        let (tx, ty) = (
            (p[0] / TILE as f64).floor() as i64,
            (p[1] / TILE as f64).floor() as i64,
        );
        for y in ty - margin..=ty + margin {
            for x in tx - margin..=tx + margin {
                if (0..SIDE as i64).contains(&x) && (0..SIDE as i64).contains(&y) {
                    kept[y as usize * SIDE + x as usize] = true;
                }
            }
        }
    }
    (0..SIDE * SIDE).filter(|&n| kept[n]).collect()
}

fn picture_of(
    frame: &MapFrame,
    drawn: &RouteDrawn,
    land: Option<&Land>,
) -> Result<Made, EditError> {
    let path = stamps(frame, drawn.route);
    // The tiles kept: those within the margin of a stamp.
    let tiles = tiles_near(&path, MARGIN_TILES);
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
    let local = |p: [f64; 2]| [p[0] - shift[0], p[1] - shift[1]];
    let mut raster = if let Some(land) = land {
        let view = View::of_frame(frame, shift);
        map_art::paint(
            size,
            &view,
            &map_art::Subject {
                patches: land.patches,
                roads: land.roads,
                route: drawn.route,
            },
            1.0,
            Some(map_art::GridLines {
                shift: [low[0] * TILE, low[1] * TILE],
                every: GRID_EVERY,
            }),
        )
    } else {
        let mut raster = Raster::filled(size, PAPER);
        for y in 0..size[1] {
            for x in 0..size[0] {
                let (gx, gy) = (x + low[0] * TILE, y + low[1] * TILE);
                if gx % GRID_EVERY == 0 || gy % GRID_EVERY == 0 {
                    raster.rgb[y * size[0] + x] = GRID;
                }
            }
        }
        raster
    };
    if land.is_none() {
        let buffer = &mut raster.rgb;
        for p in &path {
            disc(buffer, size, local(*p), 2.6, EDGE);
        }
        for p in &path {
            disc(buffer, size, local(*p), 1.7, BODY);
        }
        let marks = drawn.timed.iter().enumerate().map(|(k, &p)| {
            let (colour, radius) = if k == 0 {
                (START, 3.6)
            } else if k + 1 == drawn.timed.len() {
                (FINISH, 3.6)
            } else {
                (SPLIT, 2.6)
            };
            (frame.pixel(p), colour, radius)
        });
        for (p, colour, radius) in marks {
            disc(buffer, size, local(p), radius, colour);
        }
    }
    let buffer = raster.rgb;
    // A kept tile's pixels as blue, green, red.
    let tile_bytes = |n: usize| {
        let (tx, ty) = ((n % SIDE - low[0]) * TILE, (n / SIDE - low[1]) * TILE);
        let mut out = Vec::with_capacity(TILE * TILE * 3);
        for y in 0..TILE {
            for x in 0..TILE {
                out.extend_from_slice(&buffer[(ty + y) * size[0] + tx + x]);
            }
        }
        out
    };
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
        for p in tile_bytes(n).chunks(3) {
            file.extend_from_slice(&[p[2], p[1], p[0]]);
        }
    }
    let page = match land {
        Some(land) => page_map(drawn, land)?,
        None => Map::default(),
    };
    Ok(Made { file, page })
}

/// The page's copy of the map: the same art drawn at the scale that fits the route into the room
/// the page fits its maps from (a short route as large as one of `PAGE_LEAST_SPAN` metres), over the tiles within a blob's reach of the route, with the route's
/// two ends placed. The game's page maps are its minimap's art at another scale too.
fn page_map(drawn: &RouteDrawn, land: &Land) -> Result<Map, EditError> {
    let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in drawn.route.iter().chain(land.roads.iter().flatten()) {
        for k in 0..2 {
            low[k] = low[k].min(p[k]);
            high[k] = high[k].max(p[k]);
        }
    }
    if low[0] > high[0] {
        return Err(EditError::new("a map of no route"));
    }
    let (wide, tall) = ((high[0] - low[0]).max(1.0), (high[1] - low[1]).max(1.0));
    // The land reaches this far round the route, in metres.
    let reach = wide.max(tall) * PAGE_REACH;
    let room = crate::programs::route_picture::SOURCE_ROOM;
    let scale = (room.0 as f64 / (wide + 2.0 * reach).max(PAGE_LEAST_SPAN))
        .min(room.1 as f64 / (tall + 2.0 * reach).max(PAGE_LEAST_SPAN));
    let tiles = [
        (((wide + 2.0 * reach) * scale / TILE as f64).ceil() as usize).max(1),
        (((tall + 2.0 * reach) * scale / TILE as f64).ceil() as usize).max(1),
    ];
    let size = [tiles[0] * TILE, tiles[1] * TILE];
    let view = View {
        origin: [(reach - low[0]) * scale, (high[1] + reach) * scale],
        scale,
    };
    let raster = map_art::paint(
        size,
        &view,
        &map_art::Subject {
            patches: land.patches,
            roads: land.roads,
            route: drawn.route,
        },
        PAGE_LINE_SCALE,
        None,
    );
    // The tiles the land's blob holds: those whose middle is within the reach of the route.
    let mut path: Vec<[f64; 2]> = Vec::new();
    for line in std::iter::once(drawn.route).chain(land.roads.iter().map(Vec::as_slice)) {
        let pixels: Vec<[f64; 2]> = line.iter().map(|&p| view.pixel(p)).collect();
        for pair in pixels.windows(2) {
            let length =
                ((pair[1][0] - pair[0][0]).powi(2) + (pair[1][1] - pair[0][1]).powi(2)).sqrt();
            let n = ((length / TILE as f64).ceil() as usize).max(1);
            for k in 0..n {
                let t = k as f64 / n as f64;
                path.push([
                    pair[0][0] + (pair[1][0] - pair[0][0]) * t,
                    pair[0][1] + (pair[1][1] - pair[0][1]) * t,
                ]);
            }
        }
        path.extend(pixels.last());
    }
    let reach_px = reach * scale;
    let mut kept = vec![false; tiles[0] * tiles[1]];
    for p in &path {
        let (cx, cy) = ((p[0] / TILE as f64) as i64, (p[1] / TILE as f64) as i64);
        let span = (reach_px / TILE as f64).ceil() as i64 + 1;
        for ty in (cy - span).max(0)..=(cy + span).min(tiles[1] as i64 - 1) {
            for tx in (cx - span).max(0)..=(cx + span).min(tiles[0] as i64 - 1) {
                let middle = [
                    (tx as f64 + 0.5) * TILE as f64,
                    (ty as f64 + 0.5) * TILE as f64,
                ];
                if (middle[0] - p[0]).powi(2) + (middle[1] - p[1]).powi(2) <= reach_px.powi(2) {
                    kept[ty as usize * tiles[0] + tx as usize] = true;
                }
            }
        }
    }
    let mut words = vec![0u32; tiles[0] * tiles[1]];
    let mut pixels = Vec::new();
    let mut count = 0;
    for n in (0..kept.len()).filter(|&n| kept[n]) {
        count += 1;
        words[n] = count;
        let (tx, ty) = ((n % tiles[0]) * TILE, (n / tiles[0]) * TILE);
        for y in 0..TILE {
            for x in 0..TILE {
                pixels.extend_from_slice(&raster.rgb[(ty + y) * size[0] + tx + x]);
            }
        }
    }
    let end = |place: Option<&[f64; 2]>, checkpoint: u32| {
        place.map(|&p| {
            let at = view.pixel(p);
            MapPlace {
                checkpoint,
                x: quarters(at[0]),
                y: quarters(at[1]),
            }
        })
    };
    let places = [
        end(drawn.timed.first().or(drawn.route.first()), 0),
        end(drawn.timed.last().or(drawn.route.last()), 1),
    ]
    .into_iter()
    .flatten()
    .collect();
    Ok(Map {
        width: tiles[0] as u32,
        height: tiles[1] as u32,
        words,
        pixels,
        places,
    })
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

    /// The page's copy of the map of a straight route `length` metres long, and the pixels between
    /// its two ends on it.
    fn page_of_straight(length: f64) -> (Map, f64) {
        let n = (length / 8.0).round() as usize;
        let route: Vec<[f64; 2]> = (0..=n)
            .map(|k| [length * k as f64 / n as f64, 0.0])
            .collect();
        let frame = frame_for(&route).unwrap();
        let timed = [route[0], route[n]];
        let made = picture_with_land(
            &frame,
            &RouteDrawn {
                route: &route,
                timed: &timed,
            },
            &Land {
                patches: &[],
                roads: &[],
            },
        )
        .unwrap();
        let ends = &made.page.places;
        assert_eq!(ends.len(), 2);
        let apart = f64::from(ends[1].x.abs_diff(ends[0].x)) / 4.0;
        (made.page, apart)
    }

    #[test]
    fn a_short_road_is_drawn_on_the_page_as_large_as_a_road_of_the_least_span() {
        let room = crate::programs::route_picture::SOURCE_ROOM.0 as f64;
        let most = room / PAGE_LEAST_SPAN;
        for length in [60.0, 150.0, 300.0] {
            let (_, apart) = page_of_straight(length);
            assert!(
                (apart / length - most).abs() < 0.02,
                "{length} m: {apart} px"
            );
        }
        // On the stage page the 150 m road runs across most of the picture's width (it took
        // 75 pixels of 401 when the page's map was drawn at half a pixel a metre at the most).
        let (page, _) = page_of_straight(150.0);
        let picture = super::super::menu_picture::render(&page).unwrap();
        let [start, finish] = picture.markers.unwrap();
        let apart =
            (f64::from(start.0 - finish.0).powi(2) + f64::from(start.1 - finish.1).powi(2)).sqrt();
        assert!(apart > 200.0, "{apart}");
    }

    #[test]
    fn a_long_road_is_fitted_into_the_pages_room() {
        let room = crate::programs::route_picture::SOURCE_ROOM.0 as f64;
        let length = 3000.0;
        let (page, apart) = page_of_straight(length);
        let fitted = room / (length * (1.0 + 2.0 * PAGE_REACH));
        assert!((apart / length - fitted).abs() < 0.002, "{apart} px");
        assert!(page.width as usize * TILE <= crate::programs::route_picture::SOURCE_ROOM.0 + TILE);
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
            heights: [0.0; 4],
        };
        let timed = [route()[3], route()[36]];
        let made = picture_with_land(
            &frame,
            &RouteDrawn {
                route: &route(),
                timed: &timed,
            },
            &Land {
                patches: &[land],
                roads: &[vec![[0.0, 60.0], [300.0, 100.0]]],
            },
        )
        .unwrap();
        // The page's map is the same art, with fewer tiles and the route's ends placed.
        assert_eq!(made.page.places.len(), 2);
        assert!(!made.page.pixels.is_empty());
        let file = made.file;
        let tiles = &file[16 + 2 * 128 * 128..];
        // The lines are anti-aliased: a pixel near a line's centre is mostly its colour.
        let has = |c: [u8; 3]| {
            tiles.chunks(3).any(|px| {
                px.iter()
                    .zip([c[2], c[1], c[0]])
                    .all(|(&a, b)| a.abs_diff(b) <= 24)
            })
        };
        assert!(has(Material::Water.colour()));
        assert!(has(ROUTE.body));
        assert!(has(crate::stage_edit::top_view::SIDE_ROAD.body));
    }

    #[test]
    fn a_marker_word_is_the_pixel_in_quarters() {
        let frame = MapFrame {
            origin: [100.0, 200.0],
        };
        assert_eq!(frame.words([0.0, 0.0]), [400, 800]);
    }
}
