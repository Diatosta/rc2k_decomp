//! The connected rally's map: one table of tiles that lies as the world does. Each stage's map
//! picture is turned with its stage and put where the stage lies, and between two stages the road
//! is drawn onto the map (`road_map`: both stages' pictures faded into land the road's own look
//! draws on), so the map is one picture from the first stage's start to the last stage's finish,
//! with no seam where a road meets a stage. The route's checkpoints get their places on it: a
//! stage's own where its map puts them (moved with the picture), the road's along the drawn
//! road. The game scrolls the map picture to the car's place as it does in a stage.
//!
//! A checkpoint's place is a pair of words, quarter pixels from the table's corner; the game works
//! the places in between from the two nearest placed checkpoints.

use super::BuildError;
use super::maths;
use super::road_map::{self, BLACK, Backdrop, Marks, Piece, RoadPicture, RoadSpec};
use super::stage_map::{Region, Rgb, TILE, TileMap, turn_point};
use std::collections::{BTreeSet, HashMap};

/// The pixels of a stage's map taken round the route's end as the piece that is carried on.
const PIECE_REACH: i64 = 120;
/// The tiles left empty round the map in the table: more than the map picture shows beyond the
/// car, so the picture's edge never reaches the table's.
const MARGIN_TILES: i64 = 8;
/// The most tiles along a table's side: a checkpoint's place is a 16-bit figure of quarter
/// pixels.
const MOST_SIDE: i64 = 1023;
/// Fewest of a stage's checkpoints with places the map's scale is measured from.
const FEWEST_ANCHORS: usize = 10;
/// Every this many of a road's checkpoints is placed (the first and last always are).
const ROAD_STRIDE: usize = 4;

/// A checkpoint the stage's map places.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    /// The checkpoint's number along its stage's route.
    pub local: usize,
    /// Its place on the stage's own picture, in pixels.
    pub map: (f64, f64),
    /// Its place on the ground in the rally, in metres (x, z).
    pub world: (f64, f64),
}

/// A stage's map and where it lies.
pub struct StageInput<'a> {
    pub map: &'a TileMap,
    /// The stage's quarter turns.
    pub turns: u32,
    pub anchors: Vec<Anchor>,
    /// The stage's first checkpoint along the whole route and how many it has.
    pub first_checkpoint: usize,
    pub checkpoints: usize,
    /// Where the route's first and last checkpoints lie on the ground in the rally, in metres.
    pub ends: [(f64, f64); 2],
}

/// A road between two stages.
pub struct RoadInput {
    /// The road's checkpoints' places in metres, the earlier stage's last checkpoint first and the
    /// later stage's first checkpoint last.
    pub path: Vec<(f64, f64)>,
    /// The first of the road's own checkpoints along the whole route.
    pub first_checkpoint: usize,
    /// How wooded the road's scenery is at each end, 0 to 1.
    pub treed: (f64, f64),
}

/// The rally's map.
#[derive(Clone, Debug)]
pub struct RallyMap {
    /// The table of tiles, as large as the route needs.
    pub table: TileMap,
    /// The checkpoints with places (numbers along the whole route) and their words (x, y).
    pub places: Vec<(usize, [u16; 2])>,
    /// For the log: the scale and where each picture lies.
    pub lines: Vec<String>,
}

/// A place on the ground and the same place on a stage's picture.
type Pair = ((f64, f64), (f64, f64));

/// The map pixels to a metre, measured from the stages' checkpoints that have places: for each
/// stage the least-squares scale between the ground (x, -z) and the stage's turned picture, the
/// stages' scales averaged by how many places each has. Refused: a stage with too few.
pub fn measure_scale(stages: &[StageInput]) -> Result<f64, BuildError> {
    let (mut sum, mut count) = (0.0, 0.0);
    for stage in stages {
        if stage.anchors.len() < FEWEST_ANCHORS {
            return Err(BuildError::new(
                "a stage with too few checkpoints placed on its map to measure its scale",
            ));
        }
        let n = stage.anchors.len() as f64;
        let points: Vec<Pair> = stage
            .anchors
            .iter()
            .map(|a| {
                (
                    (a.world.0, -a.world.1),
                    turn_point(a.map.0, a.map.1, stage.turns),
                )
            })
            .collect();
        let mean = |f: fn(&Pair) -> f64| points.iter().map(f).sum::<f64>() / n;
        let (wx, wy, mx, my) = (
            mean(|p: &Pair| p.0.0),
            mean(|p: &Pair| p.0.1),
            mean(|p: &Pair| p.1.0),
            mean(|p: &Pair| p.1.1),
        );
        let (mut cross, mut ground) = (0.0, 0.0);
        for (w, m) in &points {
            cross += (w.0 - wx) * (m.0 - mx) + (w.1 - wy) * (m.1 - my);
            ground += (w.0 - wx) * (w.0 - wx) + (w.1 - wy) * (w.1 - wy);
        }
        if ground <= 0.0 {
            return Err(BuildError::new(
                "a stage whose map places are all at one spot",
            ));
        }
        sum += cross / ground * n;
        count += n;
    }
    let scale = sum / count;
    if !(0.02..0.5).contains(&scale) {
        return Err(BuildError::new(
            "the maps' scale measured out of any sensible range",
        ));
    }
    Ok(scale)
}

/// How many of the placed checkpoints nearest a route's end the end's place is worked from.
const END_NEIGHBOURS: usize = 8;

/// A stage whose map does not place its route's first or last checkpoint (the map may begin
/// at the start line) gets that end placed where the ground puts it: the stage's picture moved
/// as the placed checkpoints nearest the end lie on it, at the measured scale.
fn complete_ends(stage: &StageInput, scale: f64) -> Vec<Anchor> {
    let mut anchors = stage.anchors.clone();
    if anchors.is_empty() {
        return anchors;
    }
    let back = (4 - stage.turns % 4) % 4;
    let last = stage.checkpoints - 1;
    let wanted = [(0usize, stage.ends[0]), (last, stage.ends[1])];
    for (local, world) in wanted {
        if anchors.iter().any(|a| a.local == local) {
            continue;
        }
        let mut near: Vec<&Anchor> = anchors.iter().collect();
        near.sort_by_key(|a| a.local.abs_diff(local));
        near.truncate(END_NEIGHBOURS);
        let n = near.len() as f64;
        let shift = near.iter().fold((0.0, 0.0), |sum, a| {
            let m = turn_point(a.map.0, a.map.1, stage.turns);
            (
                sum.0 + m.0 - scale * a.world.0,
                sum.1 + m.1 + scale * a.world.1,
            )
        });
        let turned = (
            scale * world.0 + shift.0 / n,
            -scale * world.1 + shift.1 / n,
        );
        anchors.push(Anchor {
            local,
            map: turn_point(turned.0, turned.1, back),
            world,
        });
    }
    anchors.sort_by_key(|a| a.local);
    anchors
}

/// The piece of a turned stage map round a place on it: `PIECE_REACH` pixels each way, the pixels
/// that are black (no map) marked as not there.
fn piece_at(region: &Region, at: (f64, f64)) -> Piece {
    let side = (2 * PIECE_REACH) as usize;
    let (ox, oy) = (
        at.0.floor() as i64 - PIECE_REACH,
        at.1.floor() as i64 - PIECE_REACH,
    );
    let mut rgb = vec![[0u8; 3]; side * side];
    let mut have = vec![false; side * side];
    for y in 0..side {
        for x in 0..side {
            if let Some(p) = region.pixel((ox + x as i64) as i32, (oy + y as i64) as i32) {
                let sum: u32 = p.iter().map(|&c| u32::from(c)).sum();
                if sum > BLACK {
                    rgb[y * side + x] = p;
                    have[y * side + x] = true;
                }
            }
        }
    }
    Piece {
        w: side,
        h: side,
        rgb,
        have,
        anchor: (at.0 - ox as f64, at.1 - oy as f64),
        origin: (ox, oy),
    }
}

/// A stage's map moved to lie as the ground does: the whole pixels its turned picture is shifted
/// by (the checkpoints its map places, on average, where the ground puts them at `scale`, taken
/// away). Refused: a stage with none placed.
fn stage_shift(
    stage: &StageInput,
    anchors: &[Anchor],
    scale: f64,
) -> Result<(i64, i64), BuildError> {
    if anchors.is_empty() {
        return Err(BuildError::new(
            "a stage with no checkpoint placed on its map",
        ));
    }
    let n = anchors.len() as f64;
    let sum = anchors.iter().fold((0.0, 0.0), |sum, a| {
        let m = turn_point(a.map.0, a.map.1, stage.turns);
        (
            sum.0 + m.0 - scale * a.world.0,
            sum.1 + m.1 + scale * a.world.1,
        )
    });
    Ok(((-sum.0 / n).round() as i64, (-sum.1 / n).round() as i64))
}

/// How far `at` is from the line through the points `route` (the nearest point of its segments).
#[cfg(test)]
fn route_distance(route: &[(f64, f64)], at: (f64, f64)) -> f64 {
    let all: Vec<usize> = (0..route.len().saturating_sub(1)).collect();
    route_distance_among(route, &all, at)
}

/// `route_distance` looking only at the segments `among` (numbered by their first point). The
/// answer is the same as long as `among` holds the nearest one (`segments_near`).
fn route_distance_among(route: &[(f64, f64)], among: &[usize], at: (f64, f64)) -> f64 {
    let to = |p: (f64, f64)| maths::hypot(at.0 - p.0, at.1 - p.1);
    let mut best = route.first().map_or(f64::INFINITY, |&p| to(p));
    for &k in among {
        let (a, b) = (route[k], route[k + 1]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let long = dx * dx + dy * dy;
        let t = if long > 0.0 {
            (((at.0 - a.0) * dx + (at.1 - a.1) * dy) / long).clamp(0.0, 1.0)
        } else {
            0.0
        };
        best = best.min(to((a.0 + t * dx, a.1 + t * dy)));
    }
    best
}

/// A rectangle of the plane: left, top, right, bottom.
type Rect = [f64; 4];

/// The segments of `route` (of those `among`, or all) that can be the nearest to a place in `rect`:
/// every segment that lies no farther from the rectangle than the farthest corner of the
/// rectangle is from some point of the route, with a little to spare. A place of the rectangle is
/// no farther from the route than that corner is from the point, so a segment left out is farther
/// from every place of it than the route itself is.
fn segments_near(route: &[(f64, f64)], among: Option<&[usize]>, rect: Rect) -> Vec<usize> {
    /// Metres to spare for the rounding of the distances.
    const SPARE: f64 = 1e-6;
    let segments = route.len().saturating_sub(1);
    let all: Vec<usize>;
    let among = match among {
        Some(list) => list,
        None => {
            all = (0..segments).collect();
            &all
        }
    };
    let farthest = |p: (f64, f64)| {
        let dx = (p.0 - rect[0]).abs().max((p.0 - rect[2]).abs());
        let dy = (p.1 - rect[1]).abs().max((p.1 - rect[3]).abs());
        maths::hypot(dx, dy)
    };
    let bound = among
        .iter()
        .map(|&k| farthest(route[k]).min(farthest(route[k + 1])))
        .fold(f64::INFINITY, f64::min);
    among
        .iter()
        .copied()
        .filter(|&k| {
            let (a, b) = (route[k], route[k + 1]);
            let gap = |lo: f64, hi: f64, from: f64, to: f64| (lo - to).max(from - hi).max(0.0);
            let dx = gap(a.0.min(b.0), a.0.max(b.0), rect[0], rect[2]);
            let dy = gap(a.1.min(b.1), a.1.max(b.1), rect[1], rect[3]);
            maths::hypot(dx, dy) <= bound + SPARE
        })
        .collect()
}

/// How many tiles a side the blocks are that the nearest segments are first narrowed to.
const BLOCK_TILES: usize = 8;

/// The pixels a road's picture counts nearer its road than a stage's picture counts its route
/// where they overlap, so the road's own picture wins along it.
const ROAD_ADVANTAGE: f64 = 24.0;
/// How far from the road's path (in pixels) its picture still shows: the farthest a tile of the
/// road's picture is kept from it (`road_map`'s corridor and the fade of the stages' pieces).
const ROAD_REACH: f64 = road_map::CORRIDOR + 2.0 * road_map::FADE;
/// Where pictures overlap, the pixels over which one fades into the other: a picture's weight
/// falls from 1 at the nearest route's distance to 0 this much farther.
const PICTURE_BLEND: f64 = 24.0;

/// The pixel of several pictures at one place, each given with its route's distance from the
/// place: the pictures within `PICTURE_BLEND` of the nearest one's distance are mixed, each by how
/// much nearer its route is, so no picture's edge cuts across another's where they overlap.
/// `None` for no picture.
fn blend_by_distance(layers: &[(Rgb, f64)]) -> Option<Rgb> {
    let nearest = layers.iter().map(|l| l.1).fold(f64::INFINITY, f64::min);
    let mut sum = [0.0f64; 3];
    let mut total = 0.0;
    for (p, d) in layers {
        let weight = (1.0 - (d - nearest) / PICTURE_BLEND).max(0.0);
        total += weight;
        for k in 0..3 {
            sum[k] += f64::from(p[k]) * weight;
        }
    }
    (total > 0.0).then(|| sum.map(|c| (c / total).round() as u8))
}

/// The map of the rally. Refused: a stage with no tile, its route's ends not placed on its map, a
/// road that cannot be drawn, a map too large for its table.
pub fn build(stages: &[StageInput], roads: &[RoadInput]) -> Result<RallyMap, BuildError> {
    if roads.len() + 1 != stages.len() {
        return Err(BuildError::new(
            "a rally map with other than a road between each two stages",
        ));
    }
    let scale = measure_scale(stages)?;
    let completed: Vec<Vec<Anchor>> = stages.iter().map(|s| complete_ends(s, scale)).collect();
    let regions: Vec<Region> = stages
        .iter()
        .map(|s| {
            s.map
                .region(s.turns)
                .ok_or_else(|| BuildError::new("a stage map with no tile"))
        })
        .collect::<Result<_, _>>()?;
    for (s, anchors) in stages.iter().zip(&completed) {
        let ends = (
            anchors.first().map(|a| a.local),
            anchors.last().map(|a| a.local),
        );
        if ends != (Some(0), Some(s.checkpoints - 1)) {
            return Err(BuildError::new(
                "a stage whose route's first or last checkpoint has no place on its map",
            ));
        }
    }
    let shifts: Vec<(i64, i64)> = stages
        .iter()
        .zip(&completed)
        .map(|(s, anchors)| stage_shift(s, anchors, scale))
        .collect::<Result<_, _>>()?;
    let turned = |s: &StageInput, a: &Anchor| turn_point(a.map.0, a.map.1, s.turns);
    // The pieces at every stage's two ends: the track marks are measured on each, for a road whose
    // own two pieces show none, and the land's colours of a map that is not the usual's are
    // measured over all of them.
    let end_pieces: Vec<Piece> = stages
        .iter()
        .zip(&completed)
        .zip(&regions)
        .flat_map(|((s, anchors), region)| {
            [anchors.first(), anchors.last()]
                .into_iter()
                .flatten()
                .map(|a| piece_at(region, turn_point(a.map.0, a.map.1, s.turns)))
        })
        .collect();
    let measured: Vec<Option<Marks>> = end_pieces.iter().map(Piece::measure_marks).collect();
    // The nearest to road `r` (between stages `r` and `r + 1`) that has some.
    let fallback_marks = |r: usize| -> Option<Marks> {
        let mut order: Vec<usize> = (0..measured.len()).collect();
        order.sort_by_key(|&k| (2 * (k / 2)).abs_diff(2 * r + 1));
        order.into_iter().find_map(|k| measured[k].clone())
    };
    // The roads' pictures, each from the two stages' pieces at its ends and drawn in the frame the
    // stages' maps are put in.
    let mut pictures: Vec<RoadPicture> = Vec::with_capacity(roads.len());
    for (r, road) in roads.iter().enumerate() {
        let (a, b) = (&stages[r], &stages[r + 1]);
        let from = piece_at(&regions[r], turned(a, completed[r].last().unwrap()));
        let to = piece_at(&regions[r + 1], turned(b, &completed[r + 1][0]));
        let picture = road_map::draw(&RoadSpec {
            path: &road.path,
            from: &from,
            to: &to,
            backdrops: [
                Backdrop {
                    region: &regions[r],
                    shift: shifts[r],
                },
                Backdrop {
                    region: &regions[r + 1],
                    shift: shifts[r + 1],
                },
            ],
            treed: road.treed,
            scale,
            seed: r as u64 + 1,
            marks: fallback_marks(r),
            sample: &end_pieces,
        })
        .map_err(|e| BuildError::new(format!("the map of road {}: {e}", r + 1)))?;
        pictures.push(picture);
    }
    // The table: the tiles every picture reaches, with a margin, from the least of them.
    let tile = TILE as i64;
    let mut reach: Option<(i64, i64, i64, i64)> = None;
    let mut take = |x0: i64, y0: i64, x1: i64, y1: i64| {
        let (tx0, ty0) = (x0.div_euclid(tile), y0.div_euclid(tile));
        let (tx1, ty1) = ((x1 - 1).div_euclid(tile) + 1, (y1 - 1).div_euclid(tile) + 1);
        reach = Some(reach.map_or((tx0, ty0, tx1, ty1), |r| {
            (r.0.min(tx0), r.1.min(ty0), r.2.max(tx1), r.3.max(ty1))
        }));
    };
    for (region, shift) in regions.iter().zip(&shifts) {
        let (x0, y0) = (
            i64::from(region.x0) + shift.0,
            i64::from(region.y0) + shift.1,
        );
        take(
            x0,
            y0,
            x0 + (region.w * TILE) as i64,
            y0 + (region.h * TILE) as i64,
        );
    }
    for picture in &pictures {
        take(
            picture.origin.0,
            picture.origin.1,
            picture.origin.0 + picture.w as i64,
            picture.origin.1 + picture.h as i64,
        );
    }
    let (rx0, ry0, rx1, ry1) =
        reach.ok_or_else(|| BuildError::new("a rally map with no picture"))?;
    let (first_x, first_y) = (rx0 - MARGIN_TILES, ry0 - MARGIN_TILES);
    let (width, height) = (rx1 + MARGIN_TILES - first_x, ry1 + MARGIN_TILES - first_y);
    if width > MOST_SIDE || height > MOST_SIDE {
        return Err(BuildError::new(format!(
            "the rally's map is {width} x {height} tiles, more than a table of {MOST_SIDE} holds"
        )));
    }
    // A picture's pixel in the rally's frame plus this is its place in the table.
    let to_table = (-first_x * tile, -first_y * tile);
    // The table's tiles: every pixel is the pictures that have it (the stages' and the roads')
    // blended by how near each one's own route is. A tile with no pixel of the map is not kept.
    let mut road_tiles: HashMap<(usize, usize), Vec<(usize, usize)>> = HashMap::new();
    let mut wanted: BTreeSet<(usize, usize)> = BTreeSet::new();
    for (r, picture) in pictures.iter().enumerate() {
        let (cols, rows) = (picture.w / TILE, picture.h / TILE);
        let at = (
            (picture.origin.0 + to_table.0).div_euclid(tile) as usize,
            (picture.origin.1 + to_table.1).div_euclid(tile) as usize,
        );
        for cy in 0..rows {
            for cx in 0..cols {
                if picture.kept[cy * cols + cx].is_some() {
                    road_tiles
                        .entry((at.0 + cx, at.1 + cy))
                        .or_default()
                        .push((r, cy * cols + cx));
                    wanted.insert((at.1 + cy, at.0 + cx));
                }
            }
        }
    }
    for (region, shift) in regions.iter().zip(&shifts) {
        for ty in 0..region.h {
            for tx in 0..region.w {
                if region.tiles[ty * region.w + tx].is_none() {
                    continue;
                }
                let x = i64::from(region.x0) + shift.0 + to_table.0 + (tx * TILE) as i64;
                let y = i64::from(region.y0) + shift.1 + to_table.1 + (ty * TILE) as i64;
                for (dy, dx) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                    wanted.insert((
                        (y.div_euclid(tile) + dy) as usize,
                        (x.div_euclid(tile) + dx) as usize,
                    ));
                }
            }
        }
    }
    // Each stage's route in the rally's pixels, from the checkpoints its map places.
    let routes: Vec<Vec<(f64, f64)>> = completed
        .iter()
        .map(|anchors| {
            anchors
                .iter()
                .map(|a| (scale * a.world.0, -scale * a.world.1))
                .collect()
        })
        .collect();
    // Each road's path in the rally's pixels.
    let road_paths: Vec<Vec<(f64, f64)>> = pictures
        .iter()
        .map(|p| {
            p.path
                .iter()
                .map(|&(x, y)| (x + p.origin.0 as f64, y + p.origin.1 as f64))
                .collect()
        })
        .collect();
    let mut table = TileMap::sized(width as usize, height as usize);
    // The routes and the roads' paths, and for each block of tiles the segments of each that can
    // be nearest to a pixel in it.
    let polylines: Vec<&[(f64, f64)]> = routes
        .iter()
        .chain(&road_paths)
        .map(Vec::as_slice)
        .collect();
    let mut blocks: HashMap<(usize, usize), Vec<Vec<usize>>> = HashMap::new();
    for &(ty, tx) in &wanted {
        let mut pixels = [[0u8; 3]; TILE * TILE];
        let mut any = false;
        let on_road = road_tiles.get(&(tx, ty));
        // The segments of each route that can be nearest to a pixel of the tile (narrowed from
        // those of the block of tiles it is in).
        let rect = |size: usize, x: usize, y: usize| -> Rect {
            let (x0, y0) = (
                (x * size) as f64 - to_table.0 as f64,
                (y * size) as f64 - to_table.1 as f64,
            );
            [x0, y0, x0 + (size - 1) as f64, y0 + (size - 1) as f64]
        };
        let block = blocks
            .entry((tx / BLOCK_TILES, ty / BLOCK_TILES))
            .or_insert_with(|| {
                let rect = rect(TILE * BLOCK_TILES, tx / BLOCK_TILES, ty / BLOCK_TILES);
                polylines
                    .iter()
                    .map(|line| segments_near(line, None, rect))
                    .collect()
            });
        let tile_rect = rect(TILE, tx, ty);
        let near_of = |line: usize| segments_near(polylines[line], Some(&block[line]), tile_rect);
        let stage_segments: Vec<Vec<usize>> = (0..routes.len()).map(near_of).collect();
        let road_segments: Vec<Vec<usize>> = (0..road_paths.len())
            .map(|r| {
                if on_road.is_some() {
                    near_of(routes.len() + r)
                } else {
                    Vec::new()
                }
            })
            .collect();
        for j in 0..TILE {
            for i in 0..TILE {
                let rally = (
                    (tx * TILE + i) as i64 - to_table.0,
                    (ty * TILE + j) as i64 - to_table.1,
                );
                let at = (rally.0 as f64, rally.1 as f64);
                let mut layers: Vec<(Rgb, f64)> = Vec::new();
                for (k, (region, shift)) in regions.iter().zip(&shifts).enumerate() {
                    let Some(p) =
                        region.pixel((rally.0 - shift.0) as i32, (rally.1 - shift.1) as i32)
                    else {
                        continue;
                    };
                    if p.iter().map(|&c| u32::from(c)).sum::<u32>() > BLACK {
                        layers.push((p, route_distance_among(&routes[k], &stage_segments[k], at)));
                    }
                }
                for &(r, n) in on_road.map_or(&[][..], Vec::as_slice) {
                    let picture = &pictures[r];
                    let cols = picture.w / TILE;
                    let (cx, cy) = (n % cols, n / cols);
                    let near = route_distance_among(&road_paths[r], &road_segments[r], at);
                    if near < ROAD_REACH {
                        layers.push((
                            picture.rgb[(cy * TILE + j) * picture.w + cx * TILE + i],
                            near - ROAD_ADVANTAGE,
                        ));
                    }
                }
                let pixel = blend_by_distance(&layers);
                if let Some(p) = pixel {
                    pixels[j * TILE + i] = p;
                    any = true;
                }
            }
        }
        if any {
            table.set(tx, ty, &pixels)?;
        }
    }
    // The checkpoints' places, in the table.
    let word = |v: f64| -> Result<u16, BuildError> {
        let q = (v * 4.0).round();
        if !(1.0..65535.0).contains(&q) {
            return Err(BuildError::new("a checkpoint's place off the map's table"));
        }
        Ok(q as u16)
    };
    let mut lines = vec![
        format!("scale {scale:.5} map pixels to a metre"),
        format!(
            "table {width} x {height} tiles, {} of them kept",
            table.tile_count()
        ),
    ];
    let mut places: Vec<(usize, [u16; 2])> = Vec::new();
    for (i, stage) in stages.iter().enumerate() {
        let shift = shifts[i];
        let (dx, dy) = ((shift.0 + to_table.0) as f64, (shift.1 + to_table.1) as f64);
        for anchor in &completed[i] {
            let m = turned(stage, anchor);
            places.push((
                stage.first_checkpoint + anchor.local,
                [word(m.0 + dx)?, word(m.1 + dy)?],
            ));
        }
        let region = &regions[i];
        // How far the ground puts the route's ends from where the map moved to the ground's
        // average does, in pixels.
        let off = |a: &Anchor| {
            let m = turned(stage, a);
            let (gx, gy) = (scale * a.world.0, -scale * a.world.1);
            (maths::hypot(m.0 + shift.0 as f64 - gx, m.1 + shift.1 as f64 - gy) * 10.0).round()
                / 10.0
        };
        lines.push(format!(
            "stage {i}: {} x {} tiles, {} kept, moved by ({}, {}) px, route ends {:.1} and {:.1} px from the ground",
            region.w,
            region.h,
            region.tiles.iter().flatten().count(),
            shift.0,
            shift.1,
            off(&completed[i][0]),
            off(completed[i].last().unwrap_or(&completed[i][0])),
        ));
    }
    for (r, (picture, road)) in pictures.iter().zip(roads).enumerate() {
        let (dx, dy) = (
            (picture.origin.0 + to_table.0) as f64,
            (picture.origin.1 + to_table.1) as f64,
        );
        lines.push(format!(
            "road {r}: {} x {} px at ({}, {}), {} of its {} tiles kept",
            picture.w,
            picture.h,
            picture.origin.0 + to_table.0,
            picture.origin.1 + to_table.1,
            picture.kept.iter().flatten().count(),
            picture.kept.len()
        ));
        let inner = road.path.len() - 2;
        for k in 0..inner {
            if k % ROAD_STRIDE == 0 || k + 1 == inner {
                let p = picture.path[k + 1];
                places.push((
                    road.first_checkpoint + k,
                    [word(p.0 + dx)?, word(p.1 + dy)?],
                ));
            }
        }
    }
    places.sort_by_key(|p| p.0);
    Ok(RallyMap {
        table,
        places,
        lines,
    })
}

/// The rally's whole map as a small picture, for the page where the rally is chosen.
#[derive(Clone, Debug, PartialEq)]
pub struct RoutePicture {
    pub width: usize,
    pub height: usize,
    /// The pixels, row by row: the colour of the map where it is (the average of its pixels
    /// there), black where it is not.
    pub rgb: Vec<Rgb>,
    /// For each pixel, how much of it the map covers, 0 to 255.
    pub coverage: Vec<u8>,
    /// Where the route's first and last checkpoints are in the picture, in pixels.
    pub start: (f64, f64),
    pub finish: (f64, f64),
}

impl RoutePicture {
    /// The picture shrunk by `scale` (0 to 1; Lanczos, the colours averaged in light and weighted by
    /// coverage, then lightly sharpened), the route's ends moved with it.
    pub fn scaled(&self, scale: f64) -> RoutePicture {
        if scale >= 1.0 {
            return self.clone();
        }
        let scale = scale.clamp(1e-3, 1.0);
        let width = ((self.width as f64 * scale).ceil() as usize).max(1);
        let height = ((self.height as f64 * scale).ceil() as usize).max(1);
        let (rgb, coverage) = super::resample::shrink(
            &self.rgb,
            &self.coverage,
            (self.width, self.height),
            (width, height),
            scale,
        );
        let moved = |(x, y): (f64, f64)| (x * scale, y * scale);
        RoutePicture {
            width,
            height,
            rgb,
            coverage,
            start: moved(self.start),
            finish: moved(self.finish),
        }
    }
}

impl RallyMap {
    /// The map shrunk to fit `room` (width, height) pixels, as large as it can be there, never
    /// larger than itself, from the least to the most of the map's tiles. `None`: no tile, or no
    /// place for the route's ends.
    pub fn route_picture(&self, room: (usize, usize)) -> Option<RoutePicture> {
        let table = &self.table;
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        for ty in 0..table.height {
            for tx in 0..table.width {
                if table.words[ty * table.width + tx] != 0 {
                    (x0, y0) = (x0.min(tx), y0.min(ty));
                    (x1, y1) = (x1.max(tx + 1), y1.max(ty + 1));
                }
            }
        }
        if x0 == usize::MAX || room.0 == 0 || room.1 == 0 {
            return None;
        }
        let (x0, y0, x1, y1) = (x0 * TILE, y0 * TILE, x1 * TILE, y1 * TILE);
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
                        let Some(p) = table.pixel(x, y) else { continue };
                        if p.iter().map(|&c| u32::from(c)).sum::<u32>() > BLACK {
                            seen += 1;
                            for k in 0..3 {
                                sum[k] += u32::from(p[k]);
                            }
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
        let place = |&(_, [x, y]): &(usize, [u16; 2])| {
            (
                (f64::from(x) / 4.0 - x0 as f64) * scale,
                (f64::from(y) / 4.0 - y0 as f64) * scale,
            )
        };
        Some(RoutePicture {
            width,
            height,
            rgb,
            coverage,
            start: place(self.places.first()?),
            finish: place(self.places.last()?),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::road_map::tests::map_pixel;
    use super::*;

    /// A map of 20 x 16 tiles from tile (3, 3) holding the made-up map's pixels.
    fn made_up() -> TileMap {
        let mut map = TileMap::empty();
        for ty in 0..16 {
            for tx in 0..20 {
                let mut t = [[0u8; 3]; TILE * TILE];
                for j in 0..TILE {
                    for i in 0..TILE {
                        let p: Rgb =
                            map_pixel(((3 + tx) * TILE + i) as i32, ((3 + ty) * TILE + j) as i32);
                        t[j * TILE + i] = p;
                    }
                }
                map.set(3 + tx, 3 + ty, &t).unwrap();
            }
        }
        map
    }

    const SCALE: f64 = 0.0945;

    #[test]
    fn a_scaled_picture_keeps_its_colours_and_moves_its_ends() {
        let picture = RoutePicture {
            width: 16,
            height: 16,
            rgb: (0..256)
                .map(|i| {
                    if i % 16 < 8 {
                        [200, 100, 50]
                    } else {
                        [0, 0, 0]
                    }
                })
                .collect(),
            coverage: (0..256).map(|i| if i % 16 < 8 { 255 } else { 0 }).collect(),
            start: (4.0, 8.0),
            finish: (12.0, 16.0),
        };
        let half = picture.scaled(0.5);
        assert_eq!((half.width, half.height), (8, 8));
        assert_eq!(half.coverage[0], 255);
        assert_eq!(half.coverage[7], 0);
        assert!(half.rgb[0][0].abs_diff(200) <= 1 && half.rgb[0][2].abs_diff(50) <= 1);
        assert_eq!((half.start, half.finish), ((2.0, 4.0), (6.0, 8.0)));
        assert_eq!(picture.scaled(1.0), picture);
    }

    /// A stage whose route runs along the made-up map's red line, 13 checkpoints placed 20 pixels
    /// apart, turned `turns` quarter turns and moved by `shift` metres.
    fn stage(map: &TileMap, turns: u32, shift: (f64, f64), first: usize) -> StageInput<'_> {
        let anchors = (0..13)
            .map(|k| {
                let (x, z) = (f64::from(k) * 20.0 / SCALE, 0.0);
                let (tx, tz) = match turns % 4 {
                    0 => (x, z),
                    1 => (-z, x),
                    2 => (-x, -z),
                    _ => (z, -x),
                };
                Anchor {
                    local: k as usize * 10,
                    map: (60.0 + f64::from(k) * 20.0, 179.0),
                    world: (tx + shift.0, tz + shift.1),
                }
            })
            .collect::<Vec<Anchor>>();
        StageInput {
            map,
            turns,
            ends: [anchors[0].world, anchors[12].world],
            anchors,
            first_checkpoint: first,
            checkpoints: 121,
        }
    }

    fn road_between(a: &StageInput, b: &StageInput, first: usize) -> RoadInput {
        let from = a.anchors[a.anchors.len() - 1].world;
        let to = b.anchors[0].world;
        let path = (0..=40)
            .map(|k| {
                let t = f64::from(k) / 40.0;
                (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t)
            })
            .collect();
        RoadInput {
            path,
            first_checkpoint: first,
            treed: (0.3, 0.8),
        }
    }

    #[test]
    fn the_segments_kept_for_a_rectangle_give_every_place_in_it_the_same_distance() {
        // A wandering route and rectangles of two sizes, the narrowing done as the map does it
        // (a block first, then a tile of it); the places are whole pixels.
        let mut seed = 12345u64;
        let mut next = move |most: f64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) as f64 / f64::from(1u32 << 31) * most
        };
        let route: Vec<(f64, f64)> = (0..300)
            .scan((500.0, 500.0), |at, _| {
                *at = (at.0 + next(40.0) - 20.0, at.1 + next(40.0) - 20.0);
                Some(*at)
            })
            .collect();
        for _ in 0..40 {
            let (x, y) = (next(1000.0).floor(), next(1000.0).floor());
            let block = [x, y, x + 127.0, y + 127.0];
            let in_block = segments_near(&route, None, block);
            let tile = [x + 16.0, y + 32.0, x + 31.0, y + 47.0];
            let in_tile = segments_near(&route, Some(&in_block), tile);
            assert!(in_tile.len() <= in_block.len());
            for dy in 0..16 {
                for dx in 0..16 {
                    let at = (tile[0] + f64::from(dx), tile[1] + f64::from(dy));
                    assert_eq!(
                        route_distance_among(&route, &in_tile, at),
                        route_distance(&route, at)
                    );
                }
            }
        }
    }

    #[test]
    fn a_place_is_as_far_from_a_route_as_its_nearest_segment() {
        let route = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)];
        assert!((route_distance(&route, (5.0, 3.0)) - 3.0).abs() < 1e-9);
        assert!((route_distance(&route, (14.0, 5.0)) - 4.0).abs() < 1e-9);
        // Past an end it is the distance to the end.
        assert!((route_distance(&route, (-3.0, 4.0)) - 5.0).abs() < 1e-9);
        assert!((route_distance(&[(1.0, 1.0)], (4.0, 5.0)) - 5.0).abs() < 1e-9);
        assert!(route_distance(&[], (0.0, 0.0)).is_infinite());
    }

    #[test]
    fn the_scale_is_measured_for_stages_turned_with_their_ground() {
        let map = made_up();
        for turns in 0..4 {
            let s = stage(&map, turns, (4000.0, -2500.0), 0);
            let scale = measure_scale(std::slice::from_ref(&s)).unwrap();
            assert!((scale - SCALE).abs() < 1e-9, "turns {turns}: {scale}");
        }
        // A stage with few places gives no scale.
        let mut few = stage(&map, 0, (0.0, 0.0), 0);
        few.anchors.truncate(4);
        assert!(measure_scale(&[few]).is_err());
    }

    /// Where the table has checkpoint `c`'s place, as a tile.
    fn tile_of(built: &RallyMap, c: usize) -> Option<(usize, usize)> {
        let [x, y] = built.places.iter().find(|p| p.0 == c)?.1;
        Some((usize::from(x) / 4 / TILE, usize::from(y) / 4 / TILE))
    }

    #[test]
    fn the_rally_map_is_one_table_with_every_stage_and_road_in_place() {
        let map = made_up();
        let a = stage(&map, 0, (0.0, 0.0), 0);
        let b = stage(&map, 1, (3200.0, 1500.0), 160);
        let road = road_between(&a, &b, 121);
        let built = build(&[a, b], std::slice::from_ref(&road)).unwrap();
        // The table is as large as the pictures need, not the packed maps' 128 x 128.
        let table = &built.table;
        assert_eq!(table.words.len(), table.width * table.height);
        assert!(table.tile_count() > 2 * 20 * 16);
        let again = build(
            &[
                stage(&map, 0, (0.0, 0.0), 0),
                stage(&map, 1, (3200.0, 1500.0), 160),
            ],
            &[road_between(
                &stage(&map, 0, (0.0, 0.0), 0),
                &stage(&map, 1, (3200.0, 1500.0), 160),
                121,
            )],
        )
        .unwrap();
        assert_eq!(built.table, again.table);
        assert_eq!(built.places, again.places);
        // Every placed checkpoint has a place on a tile that is kept, in checkpoint order.
        let mut last = None;
        for &(checkpoint, _) in &built.places {
            assert!(Some(checkpoint) > last);
            last = Some(checkpoint);
            let (tx, ty) = tile_of(&built, checkpoint).unwrap();
            assert_ne!(
                table.words[ty * table.width + tx],
                0,
                "checkpoint {checkpoint}"
            );
        }
        // The first stage's route ends are placed, and the road's first and last checkpoints.
        let at = |c: usize| built.places.iter().find(|p| p.0 == c).map(|p| p.1);
        assert!(at(0).is_some() && at(120).is_some() && at(121).is_some());
        assert!(at(121 + 38).is_some() && at(160).is_some());
        // The second stage's turned map runs along y, not x: its route (turned a quarter turn) goes
        // down the picture while the first runs across it.
        let (p0, p1) = (at(160).unwrap(), at(280).unwrap());
        assert!(p1[1].abs_diff(p0[1]) > 3 * p1[0].abs_diff(p0[0]));
        let (q0, q1) = (at(0).unwrap(), at(120).unwrap());
        assert!(q1[0].abs_diff(q0[0]) > 3 * q1[1].abs_diff(q0[1]));
        // The road goes from the first stage's last place to the second stage's first, with no
        // jump between: each step along the route is of about the same size as the places are
        // apart on the ground (a road checkpoint at least every `ROAD_STRIDE`).
        let (end_a, road_first, road_last, start_b) = (
            at(120).unwrap(),
            at(121).unwrap(),
            at(121 + 38).unwrap(),
            at(160).unwrap(),
        );
        let gap = |p: [u16; 2], q: [u16; 2]| {
            maths::hypot(
                f64::from(p[0].abs_diff(q[0])),
                f64::from(p[1].abs_diff(q[1])),
            ) / 4.0
        };
        assert!(gap(end_a, road_first) < 30.0, "{end_a:?} {road_first:?}");
        assert!(gap(road_last, start_b) < 30.0, "{road_last:?} {start_b:?}");
        // A stage whose map does not place its route's last checkpoint has it placed where the
        // ground puts it, as near to the place its map gave as a pixel or two.
        let mut open = stage(&map, 1, (3200.0, 1500.0), 160);
        open.anchors.pop();
        open.anchors.remove(0);
        let rebuilt = build(
            &[stage(&map, 0, (0.0, 0.0), 0), open],
            std::slice::from_ref(&road),
        )
        .unwrap();
        let place = |m: &RallyMap, c: usize| m.places.iter().find(|p| p.0 == c).unwrap().1;
        for c in [160, 280] {
            let (a, b) = (place(&rebuilt, c), place(&built, c));
            assert!(
                a[0].abs_diff(b[0]) < 8 && a[1].abs_diff(b[1]) < 8,
                "{c}: {a:?} {b:?}"
            );
        }
        // One with too few placed checkpoints to place its ends from is refused.
        let mut few = stage(&map, 0, (0.0, 0.0), 0);
        few.anchors.truncate(4);
        assert!(
            build(
                &[few, stage(&map, 0, (3200.0, 0.0), 160)],
                &[road_between(
                    &stage(&map, 0, (0.0, 0.0), 0),
                    &stage(&map, 0, (3200.0, 0.0), 160),
                    121
                )]
            )
            .is_err()
        );
    }

    #[test]
    fn the_whole_route_is_shown_in_a_small_picture() {
        let map = made_up();
        let a = stage(&map, 0, (0.0, 0.0), 0);
        let b = stage(&map, 1, (3200.0, 1500.0), 160);
        let road = road_between(&a, &b, 121);
        let built = build(&[a, b], std::slice::from_ref(&road)).unwrap();
        let picture = built.route_picture((200, 150)).unwrap();
        // As large as the room lets it be, in the map's proportions.
        assert!(picture.width == 200 || picture.height == 150);
        assert!(picture.width <= 200 && picture.height <= 150);
        assert_eq!(picture.rgb.len(), picture.width * picture.height);
        assert_eq!(picture.coverage.len(), picture.rgb.len());
        // Some of the picture is map and some is not; the map's pixels are in colour.
        assert!(picture.coverage.contains(&0));
        assert!(picture.coverage.iter().any(|&c| c > 200));
        for (p, &c) in picture.rgb.iter().zip(&picture.coverage) {
            assert_eq!(c == 0, *p == [0, 0, 0]);
        }
        // The route's ends are in the picture, on the map, the start apart from the finish.
        let (w, h) = (picture.width as f64, picture.height as f64);
        for (x, y) in [picture.start, picture.finish] {
            assert!((0.0..w).contains(&x) && (0.0..h).contains(&y), "{x} {y}");
            let i = y as usize * picture.width + x as usize;
            assert!(picture.coverage[i] > 0);
        }
        assert!(picture.start != picture.finish);
        // A room larger than the map shows it as it is.
        let whole = built.route_picture((100_000, 100_000)).unwrap();
        assert!(
            whole.width <= built.table.width * TILE && whole.height <= built.table.height * TILE
        );
        assert!(built.route_picture((0, 10)).is_none());
    }

    #[test]
    fn a_stage_that_is_off_the_ground_is_moved_to_it() {
        // A stage whose map is a few pixels off where the ground puts it is moved by the whole
        // pixels that make the average of its places right.
        let map = made_up();
        let mut s = stage(&map, 0, (0.0, 0.0), 0);
        let before = stage_shift(&s, &s.anchors, SCALE).unwrap();
        for a in &mut s.anchors {
            a.world.0 += 7.0 / SCALE;
            a.world.1 -= 3.0 / SCALE;
        }
        let anchors = s.anchors.clone();
        let shift = stage_shift(&s, &anchors, SCALE).unwrap();
        assert_eq!(shift, (before.0 + 7, before.1 + 3));
        s.anchors.clear();
        assert!(stage_shift(&s, &[], SCALE).is_err());
    }

    #[test]
    fn overlapping_pictures_fade_into_each_other_by_their_routes_distance() {
        let (red, blue) = ([200u8, 0, 0], [0u8, 0, 200]);
        assert_eq!(blend_by_distance(&[]), None);
        assert_eq!(blend_by_distance(&[(red, 500.0)]), Some(red));
        // The nearer route's picture alone where the other is a blend's width farther or more.
        assert_eq!(
            blend_by_distance(&[(red, 10.0), (blue, 10.0 + PICTURE_BLEND)]),
            Some(red)
        );
        // Equally near: half and half; and nearer by half the width: a third and two thirds.
        assert_eq!(
            blend_by_distance(&[(red, 30.0), (blue, 30.0)]),
            Some([100, 0, 100])
        );
        let third = blend_by_distance(&[(red, 0.0), (blue, PICTURE_BLEND / 2.0)]).unwrap();
        assert_eq!(third, [133, 0, 67]);
        // The order does not matter, and no step: nearer by a pixel changes the pixel little.
        let a = blend_by_distance(&[(red, 0.0), (blue, 1.0)]).unwrap();
        let b = blend_by_distance(&[(blue, 1.0), (red, 0.0)]).unwrap();
        assert_eq!(a, b);
        assert!(a[0] > 90 && a[2] > 90 && a[0] > a[2]);
    }
}
