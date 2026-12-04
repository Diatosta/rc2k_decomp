//! The page where a course built by a program is chosen shows the course's whole map where the
//! game's pages show a stage's: at the page's left, laid straight on the page's own picture like
//! the game's stage maps are (without a stage's overlay: no glow, no logos, and no sheet under
//! it). The map is made as large as it can be there: within the room that the game's own maps are
//! drawn in (measured across all the stages' overlays), turned (in steps of `TURN_STEP` degrees,
//! up to a quarter turn either way) where a turn lets it be larger. Its land fades out at its own
//! outer edge into the page. The course's first and last places on the picture are given back for
//! the page's two markers.
//!
//! Pixels are the game's pictures' dwords, 0x00RRGGBB.

use super::route_resample::{self as resample, Rgb};
use crate::Invalid;
use crate::math::portable;

/// The course's whole map as a picture, before it is fitted to the page.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub width: usize,
    pub height: usize,
    /// The pixels, row by row: the colour of the map where it is (the average of its pixels
    /// there), black where it is not.
    pub rgb: Vec<Rgb>,
    /// For each pixel, how much of it the map covers, 0 to 255.
    pub coverage: Vec<u8>,
    /// Where the course's first and last checkpoints are in the picture, in pixels.
    pub start: (f64, f64),
    pub finish: (f64, f64),
}

impl Source {
    /// The picture shrunk by `scale` (0 to 1; Lanczos, the colours averaged in light and weighted by
    /// coverage, then lightly sharpened), the course's ends moved with it.
    pub fn scaled(&self, scale: f64) -> Source {
        if scale >= 1.0 {
            return self.clone();
        }
        let scale = scale.clamp(1e-3, 1.0);
        let width = ((self.width as f64 * scale).ceil() as usize).max(1);
        let height = ((self.height as f64 * scale).ceil() as usize).max(1);
        let (rgb, coverage) = resample::shrink(
            &self.rgb,
            &self.coverage,
            (self.width, self.height),
            (width, height),
            scale,
        );
        let moved = |(x, y): (f64, f64)| (x * scale, y * scale);
        Source {
            width,
            height,
            rgb,
            coverage,
            start: moved(self.start),
            finish: moved(self.finish),
        }
    }
}

/// The room the game's own stage maps are drawn in on the page, in the pixels of the stage
/// overlays (which are laid at the page's top left): for some rows, the first and the last
/// column where any of the game's 36 overlays has a map pixel (red above 100), the map makers'
/// logos' corner left out. The room is these edges, joined by straight lines.
const ROOM_EDGES: [(usize, usize, usize); 22] = [
    (120, 311, 339),
    (136, 227, 366),
    (152, 185, 377),
    (168, 141, 378),
    (184, 122, 379),
    (200, 100, 382),
    (216, 82, 383),
    (232, 67, 383),
    (248, 55, 385),
    (264, 46, 385),
    (280, 43, 383),
    (296, 34, 380),
    (312, 29, 384),
    (328, 27, 386),
    (344, 25, 387),
    (360, 26, 388),
    (376, 27, 388),
    (392, 28, 388),
    (408, 31, 386),
    (424, 36, 379),
    (440, 43, 382),
    (447, 48, 382),
];
/// How many degrees apart the turns are that are tried (from a quarter turn one way to a
/// quarter turn the other).
const TURN_STEP: i32 = 5;
/// How much of the scale a quarter turn costs when comparing turns (a turn must make the map
/// larger by more than this, in proportion to the turn, to be taken).
const TURN_COST: f64 = 0.04;
/// The smallest scale tried, as a share of the picture's own size; and the largest (the picture
/// is never made larger than itself).
const SMALLEST_FIT: f64 = 0.1;
const LARGEST_FIT: f64 = 1.0;
/// How many times the scale's range is halved to find the largest that fits.
const FIT_HALVINGS: u32 = 10;
/// How many pixels apart the places tried are.
const FIT_GRID: usize = 2;
/// How far the route's outer edge fades out, in pixels each way (the blur's radius, which is
/// applied twice).
pub const FEATHER: usize = 8;
/// The blurred coverage at which the land begins to show (0 .. 1); it is whole land at 1.
const FADE_FROM: f64 = 0.05;

/// Where the route's first and last places are on the page, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spots {
    pub start: (i32, i32),
    pub finish: (i32, i32),
}

fn pixel_of(rgb: Rgb) -> u32 {
    u32::from(rgb[0]) << 16 | u32::from(rgb[1]) << 8 | u32::from(rgb[2])
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The room for the map in an area of `width` x `height` pixels (the overlays' size): the pixels
/// set are those between the room's edges. Refused: an area that does not hold the room.
pub fn room((width, height): (usize, usize)) -> Result<Vec<bool>, Invalid> {
    let widest = ROOM_EDGES.iter().map(|e| e.2).max().unwrap_or(0);
    let lowest = ROOM_EDGES[ROOM_EDGES.len() - 1].0;
    if widest >= width || lowest >= height {
        return Err(Invalid(
            "a page area smaller than the room of the game's maps",
        ));
    }
    let mut room = vec![false; width * height];
    for pair in ROOM_EDGES.windows(2) {
        let ((y0, l0, r0), (y1, l1, r1)) = (pair[0], pair[1]);
        for y in y0..=y1 {
            let t = (y - y0) as f64 / (y1 - y0) as f64;
            let lerp = |a: usize, b: usize| a as f64 + (b as f64 - a as f64) * t;
            let (first, last) = (lerp(l0, l1).ceil() as usize, lerp(r0, r1).floor() as usize);
            room[y * width + first..=y * width + last].fill(true);
        }
    }
    Ok(room)
}

/// A box blur of `values` (`width` x `height`) of `radius` pixels each way, the edges taken as 0,
/// made of a pass along the rows and one down the columns.
fn blur(values: &[f64], (width, height): (usize, usize), radius: usize) -> Vec<f64> {
    let span = (2 * radius + 1) as f64;
    let mut across = vec![0.0; values.len()];
    for y in 0..height {
        let row = &values[y * width..(y + 1) * width];
        for x in 0..width {
            let from = x.saturating_sub(radius);
            let to = (x + radius + 1).min(width);
            across[y * width + x] = row[from..to].iter().sum::<f64>() / span;
        }
    }
    let mut out = vec![0.0; values.len()];
    for x in 0..width {
        for y in 0..height {
            let from = y.saturating_sub(radius);
            let to = (y + radius + 1).min(height);
            out[y * width + x] = (from..to).map(|k| across[k * width + x]).sum::<f64>() / span;
        }
    }
    out
}

/// The route's picture as it lies on the page: each pixel's colour and how much of it is the
/// route's land (0 .. 1). The coverage is blurred `FEATHER` pixels each way (twice, which
/// rounds the box into a bell) and made the share, so the stepped edge fades out into the page
/// and is whole land a little inside the old edge. A pixel keeps its own colour where it is land; where
/// it is not (the feather's outside, and the part of an edge pixel that is not land) the colour
/// is the land's blurred outwards the same way, so the feather has the land's colours and not
/// black.
pub fn feathered(picture: &Source) -> Vec<([f64; 3], f64)> {
    let size = (picture.width, picture.height);
    let cover: Vec<f64> = picture
        .coverage
        .iter()
        .map(|&c| f64::from(c) / 255.0)
        .collect();
    let blur_twice = |v: &[f64]| blur(&blur(v, size, FEATHER), size, FEATHER);
    let share = blur_twice(&cover);
    let colour: [Vec<f64>; 3] = [0, 1, 2].map(|c| {
        let weighted: Vec<f64> = picture
            .rgb
            .iter()
            .zip(&cover)
            .map(|(rgb, &w)| f64::from(rgb[c]) * w)
            .collect();
        blur_twice(&weighted)
    });
    (0..share.len())
        .map(|i| {
            let s = share[i];
            let own = f64::from(picture.coverage[i]) / 255.0;
            // The land's own pixel, with the colour carried out from the land round it where the
            // pixel is not all land.
            let rgb = [0, 1, 2].map(|c| {
                let outward = if s > 1e-9 { colour[c][i] / s } else { 0.0 };
                f64::from(picture.rgb[i][c]) * own + outward * (1.0 - own)
            });
            // The land fades in from where the blurred coverage has just begun to the whole land
            // a little inside the old edge.
            (rgb, smooth((s - FADE_FROM) / (1.0 - FADE_FROM)))
        })
        .collect()
}

/// For each pixel set in `mask` (`width` x `height`), its distance (city block) to the nearest
/// pixel that is not, the picture's own edges counting as such; 0 for a pixel not set.
pub fn edge_distance(mask: &[bool], (width, height): (usize, usize)) -> Vec<u32> {
    let mut far: Vec<u32> = mask
        .iter()
        .map(|&m| if m { u32::MAX / 2 } else { 0 })
        .collect();
    for y in 0..height {
        for x in 0..width {
            let i = y * width + x;
            if far[i] != 0 {
                let up = if y == 0 { 0 } else { far[i - width] };
                let left = if x == 0 { 0 } else { far[i - 1] };
                far[i] = far[i].min(up.min(left) + 1);
            }
        }
    }
    for y in (0..height).rev() {
        for x in (0..width).rev() {
            let i = y * width + x;
            if far[i] != 0 {
                let down = if y + 1 == height { 0 } else { far[i + width] };
                let right = if x + 1 == width { 0 } else { far[i + 1] };
                far[i] = far[i].min(down.min(right) + 1);
            }
        }
    }
    far
}

/// The convex hull of `points` (counter-clockwise, the first not repeated).
fn hull(mut points: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    points.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let cross = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    let mut out: Vec<(f64, f64)> = Vec::new();
    for pass in 0..2 {
        let start = out.len();
        let order: Box<dyn Iterator<Item = &(f64, f64)>> = if pass == 0 {
            Box::new(points.iter())
        } else {
            Box::new(points.iter().rev())
        };
        for &p in order {
            while out.len() >= start + 2 && cross(out[out.len() - 2], out[out.len() - 1], p) <= 0.0
            {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
    }
    out
}

/// The convex hull of the picture's land (the corners of the pixels with any coverage), in
/// pixels of the picture. `None`: it has no land.
fn land_hull(picture: &Source) -> Option<Vec<(f64, f64)>> {
    let mut corners = Vec::new();
    for y in 0..picture.height {
        let row = &picture.coverage[y * picture.width..(y + 1) * picture.width];
        let (Some(first), Some(last)) = (
            row.iter().position(|&c| c > 0),
            row.iter().rposition(|&c| c > 0),
        ) else {
            continue;
        };
        for (x, y) in [(first, y), (last + 1, y), (first, y + 1), (last + 1, y + 1)] {
            corners.push((x as f64, y as f64));
        }
    }
    (!corners.is_empty()).then(|| hull(corners))
}

/// The room the map must lie in and what it is judged by.
struct Room<'a> {
    /// The pixels the land (its fade included) may lie on, `width` x `height`.
    set: &'a [bool],
    width: usize,
    height: usize,
    /// The middle of the room's pixels: the map is put as near it as it can be.
    middle: (f64, f64),
}

/// How a picture lies on the page: its pixels scaled by `scale` about its corner, turned by
/// `angle` (radians) about it, then moved by `offset`.
#[derive(Clone, Copy, Debug)]
struct Placement {
    angle: f64,
    scale: f64,
    offset: (f64, f64),
}

impl Placement {
    /// The point `p` of the picture (in its pixels) on the page.
    fn on_page(&self, p: (f64, f64)) -> (f64, f64) {
        let (sin, cos) = portable::sin_cos(self.angle);
        let (x, y) = (p.0 * self.scale, p.1 * self.scale);
        (
            x * cos - y * sin + self.offset.0,
            x * sin + y * cos + self.offset.1,
        )
    }
}

/// Where the land's `hull` (in picture pixels) turned by `angle` and scaled by `scale` lies
/// wholly in `room`: the offset of the place nearest the room's middle (or the first found if
/// `first_only`). `None`: nowhere.
fn place(
    hull: &[(f64, f64)],
    room: &Room,
    (angle, scale): (f64, f64),
    first_only: bool,
) -> Option<(f64, f64)> {
    let at_origin = Placement {
        angle,
        scale,
        offset: (0.0, 0.0),
    };
    let turned: Vec<(f64, f64)> = hull.iter().map(|&p| at_origin.on_page(p)).collect();
    let (mut min, mut max) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
    for &(x, y) in &turned {
        (min, max) = ((min.0.min(x), min.1.min(y)), (max.0.max(x), max.1.max(y)));
    }
    let middle = ((min.0 + max.0) / 2.0, (min.1 + max.1) / 2.0);
    let inside = |(ox, oy): (f64, f64)| {
        turned.iter().all(|&(x, y)| {
            let (px, py) = ((x + ox).floor(), (y + oy).floor());
            px >= 0.0
                && py >= 0.0
                && (px as usize) < room.width
                && (py as usize) < room.height
                && room.set[py as usize * room.width + px as usize]
        })
    };
    let (x_from, x_to) = (
        (-min.0).ceil() as i64,
        (room.width as f64 - max.0).floor() as i64,
    );
    let (y_from, y_to) = (
        (-min.1).ceil() as i64,
        (room.height as f64 - max.1).floor() as i64,
    );
    let mut best: Option<(f64, (f64, f64))> = None;
    for oy in (y_from..=y_to).step_by(FIT_GRID) {
        for ox in (x_from..=x_to).step_by(FIT_GRID) {
            let offset = (ox as f64, oy as f64);
            if !inside(offset) {
                continue;
            }
            if first_only {
                return Some(offset);
            }
            let (dx, dy) = (
                middle.0 + offset.0 - room.middle.0,
                middle.1 + offset.1 - room.middle.1,
            );
            let d = dx * dx + dy * dy;
            if best.is_none_or(|(b, _)| d < b) {
                best = Some((d, offset));
            }
        }
    }
    best.map(|(_, offset)| offset)
}

/// The largest scale (to `LARGEST_FIT`) at which the land's `hull` turned by `angle` lies in
/// `room` somewhere. `None`: not even at `SMALLEST_FIT`.
fn largest_scale(hull: &[(f64, f64)], room: &Room, angle: f64) -> Option<f64> {
    let fits = |scale: f64| place(hull, room, (angle, scale), true).is_some();
    if fits(LARGEST_FIT) {
        return Some(LARGEST_FIT);
    }
    if !fits(SMALLEST_FIT) {
        return None;
    }
    let (mut small, mut large) = (SMALLEST_FIT, LARGEST_FIT);
    for _ in 0..FIT_HALVINGS {
        let middle = (small + large) / 2.0;
        if fits(middle) {
            small = middle;
        } else {
            large = middle;
        }
    }
    Some(small)
}

/// The turn (radians) and scale that make the land's `hull` largest in `room`, a turn counted a
/// little against it (`TURN_COST`). `None`: it fits at no turn.
fn best_turn(hull: &[(f64, f64)], room: &Room) -> Option<(f64, f64)> {
    let mut best: Option<(f64, (f64, f64))> = None;
    for degrees in (-90..=90_i32).step_by(TURN_STEP as usize) {
        let angle = f64::from(degrees).to_radians();
        let Some(scale) = largest_scale(hull, room, angle) else {
            continue;
        };
        let worth = scale * (1.0 - TURN_COST * f64::from(degrees.abs()) / 90.0);
        if best.is_none_or(|(w, _)| worth > w) {
            best = Some((worth, (angle, scale)));
        }
    }
    best.map(|(_, turn)| turn)
}

/// `picture` with `pad` empty pixels all round it (its ends moved with it), so that its fade
/// has room outside the picture's own edge.
fn padded(picture: &Source, pad: usize) -> Source {
    let (width, height) = (picture.width + 2 * pad, picture.height + 2 * pad);
    let mut rgb = vec![[0, 0, 0]; width * height];
    let mut coverage = vec![0; width * height];
    for y in 0..picture.height {
        let (from, to) = (y * picture.width, (y + pad) * width + pad);
        rgb[to..to + picture.width].copy_from_slice(&picture.rgb[from..from + picture.width]);
        coverage[to..to + picture.width]
            .copy_from_slice(&picture.coverage[from..from + picture.width]);
    }
    let moved = |(x, y): (f64, f64)| (x + pad as f64, y + pad as f64);
    Source {
        width,
        height,
        rgb,
        coverage,
        start: moved(picture.start),
        finish: moved(picture.finish),
    }
}

/// A course's map as it lies on the page's area: each pixel's colour (`0xRRGGBB`) and how much of
/// it is the map (0 where the page shows through), and where the course's ends are.
#[derive(Clone, Debug, PartialEq)]
pub struct Laid {
    pub pixels: Vec<u32>,
    pub alpha: Vec<u8>,
    pub spots: Spots,
}

/// The course's picture laid in an area of `width` x `height` pixels (the page's, which shows round
/// the map): as large as it can be in the room of the game's own maps (`room`), turned where a turn
/// lets it be larger, its land fading out at its outer edge. Refused: a picture with no land, one
/// that fits nowhere, an area that does not hold the room.
pub fn lay((width, height): (usize, usize), picture: &Source) -> Result<Laid, Invalid> {
    if width == 0 || height == 0 {
        return Err(Invalid("an empty page area for the map"));
    }
    let mut pixels = vec![0u32; width * height];
    let mut alpha = vec![0u8; width * height];
    let set = room((width, height))?;
    // The fade reaches `FEATHER` pixels out: the land's edge is kept that far inside the room.
    let kept: Vec<bool> = edge_distance(&set, (width, height))
        .iter()
        .map(|&d| d > FEATHER as u32)
        .collect();
    let (mut sum, mut count) = ((0.0, 0.0), 0.0);
    for i in (0..kept.len()).filter(|&i| kept[i]) {
        sum = (sum.0 + (i % width) as f64, sum.1 + (i / width) as f64);
        count += 1.0;
    }
    if count == 0.0 {
        return Err(Invalid("no room for the route's map on the page"));
    }
    let room = Room {
        set: &kept,
        width,
        height,
        middle: (sum.0 / count, sum.1 / count),
    };
    let no_room = Invalid("no room for the route's map on the page");
    let hull = land_hull(picture).ok_or(Invalid("a route's map with no land"))?;
    let (angle, scale) = best_turn(&hull, &room).ok_or(no_room)?;
    let offset = place(&hull, &room, (angle, scale), false).ok_or(no_room)?;
    // The picture at its scale, with room round it for the fade, and the fade made.
    let pad = 2 * FEATHER;
    let scaled = picture.scaled(scale);
    let faded = padded(&scaled, pad);
    let laid = feathered(&faded);
    let (pw, ph) = (faded.width, faded.height);
    let placement = Placement {
        angle,
        scale: 1.0,
        offset,
    };
    let to_page = |x: f64, y: f64| placement.on_page((x - pad as f64, y - pad as f64));
    // The box the padded picture covers on the page.
    let corners = [
        to_page(0.0, 0.0),
        to_page(pw as f64, 0.0),
        to_page(0.0, ph as f64),
        to_page(pw as f64, ph as f64),
    ];
    let low = |f: fn(&(f64, f64)) -> f64| corners.iter().map(f).fold(f64::MAX, f64::min);
    let high = |f: fn(&(f64, f64)) -> f64| corners.iter().map(f).fold(f64::MIN, f64::max);
    let (x0, x1) = (
        low(|c| c.0).floor().max(0.0) as usize,
        high(|c| c.0).ceil().max(0.0) as usize,
    );
    let (y0, y1) = (
        low(|c| c.1).floor().max(0.0) as usize,
        high(|c| c.1).ceil().max(0.0) as usize,
    );
    let (sin, cos) = portable::sin_cos(angle);
    let texel = |x: i64, y: i64| {
        if x < 0 || y < 0 || x as usize >= pw || y as usize >= ph {
            ([0.0; 3], 0.0)
        } else {
            laid[y as usize * pw + x as usize]
        }
    };
    for y in y0..y1.min(height) {
        for x in x0..x1.min(width) {
            // The pixel's centre in the padded picture (the turn undone), and the picture's
            // pixels about it, mixed by how near each is.
            let (rx, ry) = (x as f64 + 0.5 - offset.0, y as f64 + 0.5 - offset.1);
            let (qx, qy) = (
                rx * cos + ry * sin + pad as f64 - 0.5,
                -rx * sin + ry * cos + pad as f64 - 0.5,
            );
            let (fx, fy) = (qx - qx.floor(), qy - qy.floor());
            let (ix, iy) = (qx.floor() as i64, qy.floor() as i64);
            let (wx, wy) = (resample::cubic(fx), resample::cubic(fy));
            // The colours weighted by their share of land, so that the page's colour does not
            // come into the land's, and the cubic's overshoot cannot leave the share's range.
            let (mut land, mut share) = ([0.0; 3], 0.0);
            for (j, wy) in wy.iter().enumerate() {
                for (i, wx) in wx.iter().enumerate() {
                    let (rgb, s) = texel(ix + i as i64 - 1, iy + j as i64 - 1);
                    let w = wx * wy * s;
                    for c in 0..3 {
                        land[c] += rgb[c] * w;
                    }
                    share += w;
                }
            }
            if share <= 1e-6 {
                continue;
            }
            let colour = land.map(|v| (v / share).clamp(0.0, 255.0));
            let share = share.min(1.0);
            let at = y * width + x;
            pixels[at] = pixel_of(colour.map(|v| v.round() as u8));
            alpha[at] = (share * 255.0).round() as u8;
        }
    }
    let spot = |p: (f64, f64)| {
        let (x, y) = placement.on_page(p);
        (x.round() as i32, y.round() as i32)
    };
    Ok(Laid {
        pixels,
        alpha,
        spots: Spots {
            start: spot(scaled.start),
            finish: spot(scaled.finish),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The size of the overlays, and so of the page's area for a map.
    const AREA: (usize, usize) = (401, 502);
    const STRIDE: usize = 3200;
    const PAGE: Rgb = [20, 40, 140];
    const LAND: Rgb = [250, 200, 100];

    fn rgb_of(pixel: u32) -> Rgb {
        [(pixel >> 16) as u8, (pixel >> 8) as u8, pixel as u8]
    }

    /// The map laid on the page `to` (the page's pixels as the game keeps them, `STRIDE` bytes a row).
    fn lay_on_page(to: &mut [u8], picture: &Source) -> Result<Spots, Invalid> {
        let laid = lay(AREA, picture)?;
        for (n, (&over, &alpha)) in laid.pixels.iter().zip(&laid.alpha).enumerate() {
            let (x, y) = (n % AREA.0, n / AREA.0);
            let t = y * STRIDE + x * 4;
            let under = rgb_of(u32::from_le_bytes([to[t], to[t + 1], to[t + 2], to[t + 3]]));
            let over = rgb_of(over);
            let share = f64::from(alpha) / 255.0;
            let mixed = [0, 1, 2].map(|c| {
                (f64::from(under[c]) * (1.0 - share) + f64::from(over[c]) * share).round() as u8
            });
            to[t..t + 4].copy_from_slice(&pixel_of(mixed).to_le_bytes());
        }
        Ok(laid.spots)
    }

    fn page() -> Vec<u8> {
        let mut to = Vec::new();
        for _ in 0..STRIDE / 4 * AREA.1 {
            to.extend_from_slice(&pixel_of(PAGE).to_le_bytes());
        }
        to
    }

    fn pixel(to: &[u8], x: usize, y: usize) -> Rgb {
        let i = y * STRIDE + x * 4;
        rgb_of(u32::from_le_bytes([to[i], to[i + 1], to[i + 2], to[i + 3]]))
    }

    /// A picture of `width` x `height` pixels, all land of one colour, its ends at the middle
    /// of its left and right edges.
    fn slab(width: usize, height: usize) -> Source {
        Source {
            width,
            height,
            rgb: vec![LAND; width * height],
            coverage: vec![255; width * height],
            start: (0.0, height as f64 / 2.0),
            finish: (width as f64, height as f64 / 2.0),
        }
    }

    /// Whether every pixel of `to` that is not the page's own is in the room or within the
    /// fade's tail of it (the land's edge is kept `FEATHER` pixels inside the room).
    fn only_in_the_room(to: &[u8]) -> bool {
        let set = room(AREA).unwrap();
        let outside: Vec<bool> = set.iter().map(|&s| !s).collect();
        let away = edge_distance(&outside, AREA);
        (0..AREA.0 * AREA.1).all(|i| {
            pixel(to, i % AREA.0, i / AREA.0) == PAGE || set[i] || away[i] <= 2 * FEATHER as u32
        })
    }

    #[test]
    fn the_room_is_where_the_games_maps_are() {
        let set = room(AREA).unwrap();
        let at = |x: usize, y: usize| set[y * AREA.0 + x];
        // The left edge's curve, the right edge, the corner where the logos are, the top.
        assert!(at(30, 330) && at(380, 330) && at(200, 250));
        assert!(!at(20, 330) && !at(395, 330));
        assert!(!at(30, 200) && !at(200, 100) && !at(200, 460));
        // A smaller area cannot hold it.
        assert!(room((300, 502)).is_err() && room((401, 300)).is_err());
    }

    #[test]
    fn a_map_is_laid_on_the_page_inside_the_room_and_fades_out() {
        let mut to = page();
        let spots = lay_on_page(&mut to, &slab(300, 200)).unwrap();
        assert!(only_in_the_room(&to));
        let changed = (0..AREA.0 * AREA.1)
            .filter(|&i| pixel(&to, i % AREA.0, i / AREA.0) != PAGE)
            .count();
        assert!(changed > 10_000);
        // Whole land deep inside, between its ends; the edge between it and the page.
        let middle = (
            (spots.start.0 + spots.finish.0) as usize / 2,
            (spots.start.1 + spots.finish.1) as usize / 2,
        );
        assert_eq!(pixel(&to, middle.0, middle.1), LAND);
        // The ends of the route lie on the land, a fade away from its edge.
        for spot in [spots.start, spots.finish] {
            let p = pixel(&to, spot.0 as usize, spot.1 as usize);
            assert_ne!(p, PAGE, "{spot:?}");
        }
    }

    #[test]
    fn the_edge_fades_in_steps_that_never_fall() {
        // A picture too small to be shrunk lies unturned at its own size; across it from the
        // outside the land comes in.
        let mut to = page();
        let spots = lay_on_page(&mut to, &slab(120, 80)).unwrap();
        let y = spots.start.1 as usize;
        let row: Vec<u8> = (0..(spots.finish.0 + 10) as usize)
            .map(|x| pixel(&to, x, y)[0])
            .collect();
        let from = row.iter().position(|&r| r != PAGE[0]).unwrap();
        let whole = row.iter().position(|&r| r == LAND[0]).unwrap();
        assert!(whole - from >= FEATHER, "{from} {whole}");
        assert!(row[from..=whole].windows(2).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn a_long_map_is_turned_where_that_lets_it_be_larger() {
        // A long thin map does not fit across the room's width, but along a diagonal it does at
        // a larger size.
        let long = slab(600, 40);
        let mut to = page();
        let spots = lay_on_page(&mut to, &long).unwrap();
        let (dx, dy) = (
            f64::from(spots.finish.0 - spots.start.0),
            f64::from(spots.finish.1 - spots.start.1),
        );
        let length = (dx * dx + dy * dy).sqrt();
        assert!(dy.abs() > 0.1 * dx.abs(), "{spots:?}");
        // The widest row of the room is 361 pixels across.
        assert!(length > 361.0, "{length}");
        assert!(only_in_the_room(&to));
    }

    #[test]
    fn a_map_that_is_not_longer_than_it_is_wide_is_not_turned() {
        let mut to = page();
        let spots = lay_on_page(&mut to, &slab(1000, 800)).unwrap();
        assert_eq!(spots.start.1, spots.finish.1);
    }

    #[test]
    fn the_ends_follow_the_turn() {
        // The left half of a long map is red, its right half green: the first end is on the red.
        let mut long = slab(600, 40);
        for y in 0..40 {
            for x in 0..600 {
                long.rgb[y * 600 + x] = if x < 300 {
                    [250, 20, 20]
                } else {
                    [20, 250, 20]
                };
            }
        }
        long.start = (60.0, 20.0);
        long.finish = (540.0, 20.0);
        let mut to = page();
        let spots = lay_on_page(&mut to, &long).unwrap();
        let start = pixel(&to, spots.start.0 as usize, spots.start.1 as usize);
        let finish = pixel(&to, spots.finish.0 as usize, spots.finish.1 as usize);
        assert!(start[0] > 200 && start[1] < 60, "{start:?}");
        assert!(finish[1] > 200 && finish[0] < 60, "{finish:?}");
    }

    #[test]
    fn a_map_never_grows_past_its_own_size() {
        let mut to = page();
        let spots = lay_on_page(&mut to, &slab(100, 60)).unwrap();
        assert_eq!(spots.finish.0 - spots.start.0, 100);
    }

    #[test]
    fn a_picture_with_no_land_or_no_room_is_refused() {
        let mut none = slab(50, 50);
        none.coverage = vec![0; 2500];
        assert!(lay(AREA, &none).is_err());
        // An empty area, and one that is too small for the room.
        assert!(lay((0, 502), &slab(50, 50)).is_err());
        assert!(lay((300, 502), &slab(50, 50)).is_err());
    }

    #[test]
    fn the_hull_of_points_is_their_outline() {
        let points = vec![
            (0.0, 0.0),
            (4.0, 0.0),
            (4.0, 4.0),
            (0.0, 4.0),
            (2.0, 2.0),
            (2.0, 0.0),
            (1.0, 3.0),
        ];
        let mut h = hull(points);
        h.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(h, [(0.0, 0.0), (0.0, 4.0), (4.0, 0.0), (4.0, 4.0)]);
        // The land's hull skips rows with no land.
        let mut picture = slab(10, 6);
        for y in [0, 5] {
            picture.coverage[y * 10..(y + 1) * 10].fill(0);
        }
        let h = land_hull(&picture).unwrap();
        assert!(h.iter().all(|p| p.1 >= 1.0 && p.1 <= 5.0));
    }

    #[test]
    fn the_feather_keeps_the_land_whole_inside_and_the_page_outside() {
        // Land over the columns 20 to 59 of a picture 80 wide.
        let picture = Source {
            width: 80,
            height: 40,
            rgb: (0..3200)
                .map(|i| {
                    if (20..60).contains(&(i % 80)) {
                        LAND
                    } else {
                        [0, 0, 0]
                    }
                })
                .collect(),
            coverage: (0..3200)
                .map(|i| if (20..60).contains(&(i % 80)) { 255 } else { 0 })
                .collect(),
            start: (0.0, 0.0),
            finish: (1.0, 1.0),
        };
        let laid = feathered(&picture);
        let at = |x: usize, y: usize| laid[y * 80 + x];
        let (land, share) = at(40, 20);
        assert_eq!((land.map(|v| v.round() as u8), share), (LAND, 1.0));
        // Far outside the land has no share.
        assert_eq!(at(0, 20).1, 0.0);
        // The land's colour carries on past its edge: a half-covered pixel is not darkened.
        let (edge, share) = at(18, 20);
        assert!(share > 0.0 && share < 1.0);
        assert!(
            edge.iter()
                .zip(LAND)
                .all(|(&a, b)| (a - f64::from(b)).abs() < 1e-6)
        );
    }

    #[test]
    fn a_blur_spreads_a_dot_and_keeps_its_weight() {
        let mut v = vec![0.0; 11 * 11];
        v[5 * 11 + 5] = 9.0;
        let b = blur(&v, (11, 11), 1);
        assert!((b.iter().sum::<f64>() - 9.0).abs() < 1e-9);
        assert!((b[5 * 11 + 5] - 1.0).abs() < 1e-9);
        assert!((b[4 * 11 + 4] - 1.0).abs() < 1e-9);
        assert_eq!(b[2 * 11 + 2], 0.0);
    }

    #[test]
    fn the_distance_to_the_edge_counts_the_pictures_own_edges() {
        // A 6 x 5 picture with a 3 x 3 block set one pixel in from the left and top.
        let mut mask = vec![false; 30];
        for y in 1..4 {
            for x in 1..4 {
                mask[y * 6 + x] = true;
            }
        }
        let far = edge_distance(&mask, (6, 5));
        assert_eq!(far[0], 0);
        assert_eq!(far[2 * 6 + 2], 2);
        assert_eq!(far[6 + 1], 1);
        assert_eq!(far[3 * 6 + 3], 1);
        // A set pixel at the picture's border is one step from its edge.
        let full = edge_distance(&[true; 12], (4, 3));
        assert_eq!(full, [1, 1, 1, 1, 1, 2, 2, 1, 1, 1, 1, 1]);
    }
}
