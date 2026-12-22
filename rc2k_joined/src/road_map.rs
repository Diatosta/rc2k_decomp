//! The picture of a generated road, drawn in the game's own map style from the player's own stage
//! maps: the two stages' map pieces near the road, set where the stages lie, the land between
//! them carried on from what the pieces show (open land and woodland, contours, streams and
//! tracks that reach a piece's edge going on and fading), woodland where the road's scenery has
//! trees, the 1 km grid, and the route as the stage maps draw it (the track's marks, the red
//! line, the glow), its look measured from the pieces at the route's ends.
//!
//! Lines and shapes are drawn at four times the resolution and filtered down. The picture
//! depends on its input and nothing else: the same bytes on every machine.

use super::BuildError;
use super::map_raster::{Cover, Rng, SUPER, blur, nearest, noise, pow_1_25, smooth};
use super::maths;
use super::stage_map::{Rgb, TILE};

/// Pixels of picture kept round the road on every side: a map shows a window of 128 pixels about
/// the car.
const MARGIN: f64 = 96.0;
/// The pixels over which a piece's cut edge fades into the land carried on from it.
pub(crate) const FADE: f64 = 14.0;
/// How far land is carried on from a piece before the road's own land takes over, in pixels, and
/// how much the border wobbles.
const CARRY: f64 = 55.0;
const CARRY_WOBBLE: f64 = 15.0;
/// The smoothing of the class borders, in pixels.
const SOFTEN: f32 = 1.2;
/// The woodland share away from the road, and the pixels round the road where the road's own
/// scenery decides, and over which it gives way.
const FAR_WOODLAND: f64 = 0.35;
const NEAR_ROAD: f64 = 45.0;
const NEAR_FADE: f64 = 40.0;
/// How many trees are drawn on a canvas of `TREE_AREA` pixels (those that fall in woodland).
const TREES: f64 = 1400.0;
const TREE_AREA: f64 = 235_200.0;
/// The pixels a contour, and a stream or track, carried on from a piece's edge goes on for.
const CONTOUR_LENGTH: (f64, f64) = (100.0, 150.0);
const LINE_LENGTH: (f64, f64) = (25.0, 60.0);
/// The pixels between two steps of a carried line.
const STEP: f64 = 2.0;
/// How far from a piece's edge its contours are read for the direction field, in pixels.
const FIELD_BAND: f64 = 20.0;
/// How strongly a carried contour turns to the field's direction each step.
const FIELD_PULL: f64 = 0.35;
/// The pixels round the route's end the route's look is measured in.
const MEASURE_REACH: f64 = 70.0;
/// The glow is drawn this share of its measured width, blurred, and strengthened to the maps' look.
const GLOW_SHARE: f64 = 0.85;
const GLOW_BLUR: f32 = 2.2;
const GLOW_GAIN: f32 = 1.25;
const GLOW_STRENGTH: f32 = 0.82;
/// A glow's edge is where the yellow of the glow ends: the yellowness below which a pixel is not
/// glow.
const GLOW_YELLOW: f32 = 95.0;
/// On a map whose land is yellowish, the glow's edge is found by the yellow's fall: how far the glow's yellow must fall from beside the route to
/// its far side to be told, and how many of the outermost samples the far level is taken from.
const GLOW_DROP: f32 = 25.0;
const GLOW_FAR: usize = 4;
/// The share, in per cent, of a glow's pixels (the yellowest) its colour is taken from.
const GLOW_CORE: usize = 30;
/// The grid's line width in pixels and its spacing: a kilometre on the maps.
const GRID_WIDTH: f64 = 0.6;
pub const GRID_SPACING: f64 = 94.5;
/// The blue pixels in a column or row of a piece that make it a grid line.
const GRID_LINE_PIXELS: usize = 40;
/// How much bluer (blue less red) a grid line's pixel is than the pixels two each side of it.
const GRID_CONTRAST: i32 = 12;

/// The stretch of the road (its places along it, 0 to 1) over which the stage maps of its two
/// ends hand over to each other.
const HANDOVER: (f64, f64) = (0.4, 0.6);

/// A pixel of a map with a component sum above this is map; the rest is where the scan has none.
pub const BLACK: u32 = 36;

/// How far from the road's path, in pixels, its picture is kept (the stages' maps keep a
/// ribbon of about this width round their routes).
pub(crate) const CORRIDOR: f64 = 80.0;

/// A stage map's piece, turned as its stage is: the pixels of the map round the route's end, those
/// the map has (`have`), and where the end's checkpoint is in them.
#[derive(Clone, Debug)]
pub struct Piece {
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<Rgb>,
    pub have: Vec<bool>,
    pub anchor: (f64, f64),
    /// Where the piece's first pixel is in the stage's turned map.
    pub origin: (i64, i64),
}

/// A stage's whole turned map as it lies in the rally's frame (a stage's own pixel plus `shift`):
/// the road's picture takes every pixel of it that falls inside the picture.
#[derive(Clone, Copy)]
pub struct Backdrop<'a> {
    pub region: &'a super::stage_map::Region,
    pub shift: (i64, i64),
}

/// What a road's picture is drawn from.
pub struct RoadSpec<'a> {
    /// The road's checkpoints in the plan, in metres (x, z), the first stage's last checkpoint
    /// first and the second stage's first checkpoint last. The picture's path goes from the first
    /// piece's checkpoint to the second's where the backdrops put them, the plan's shape moved
    /// evenly along it to fit.
    pub path: &'a [(f64, f64)],
    pub from: &'a Piece,
    pub to: &'a Piece,
    /// The two stages' maps and where each lies (`from`'s, then `to`'s).
    pub backdrops: [Backdrop<'a>; 2],
    /// How wooded the road's scenery is at each end, 0 to 1.
    pub treed: (f64, f64),
    /// Map pixels to a metre.
    pub scale: f64,
    pub seed: u64,
    /// The track marks to use where neither piece shows any: measured elsewhere on the rally's
    /// maps.
    pub marks: Option<Marks>,
    /// Pieces from all over the rally to measure the land's colours from, where the two pieces'
    /// own land is not the usual.
    pub sample: &'a [Piece],
}

/// A drawn road: a picture of whole tiles and where the path's points are in it.
#[derive(Clone, Debug)]
pub struct RoadPicture {
    pub w: usize,
    pub h: usize,
    /// Where the picture's first pixel is in the rally's frame (a multiple of a tile).
    pub origin: (i64, i64),
    pub rgb: Vec<Rgb>,
    /// For each tile of the picture, row by row, how near to the road (in pixels) its nearest
    /// pixel is, `None` for a tile that is not part of the map (the road's picture is kept only
    /// round the road).
    pub kept: Vec<Option<f32>>,
    pub path: Vec<(f64, f64)>,
}

/// The route as a stage map draws it, measured.
#[derive(Clone, Debug, PartialEq)]
pub struct RouteStyle {
    pub red_width: f64,
    pub red: [f32; 3],
    /// The glow's width across, and its tint (what the land under it is multiplied by).
    pub glow_width: f64,
    pub tint: [f32; 3],
    pub marks: Marks,
}

/// The track's marks as a stage map draws them: a mark's cover over 7 x 7 pixels, its colour and
/// the pixels between two marks.
#[derive(Clone, Debug, PartialEq)]
pub struct Marks {
    pub mark: [f32; MARK * MARK],
    pub colour: [f32; 3],
    pub spacing: f64,
}

/// The side of the track's mark in pixels.
const MARK: usize = 7;

/// Where a piece's grid lines are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    /// A vertical line's x and a horizontal line's y in the piece, where it shows one.
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub colour: [f32; 3],
}

fn lum(p: Rgb) -> f32 {
    (f32::from(p[0]) + f32::from(p[1]) + f32::from(p[2])) / 3.0
}

fn yellowness(p: Rgb) -> f32 {
    (f32::from(p[0]) + f32::from(p[1])) / 2.0 - f32::from(p[2])
}

fn is_red(p: Rgb) -> bool {
    p[0] > 200 && p[1] < 120 && p[2] < 90
}

fn is_glow(p: Rgb) -> bool {
    p[0] > 190 && p[1] > 180 && p[2] < 130 && !is_red(p)
}

fn is_open(p: Rgb) -> bool {
    p[0] > 225 && p[1] > 220 && p[2] > 195
}

fn is_wood(p: Rgb) -> bool {
    i32::from(p[1]) > i32::from(p[0]) + 6 && i32::from(p[1]) > i32::from(p[2]) + 40 && p[1] > 150
}

fn is_contour(p: Rgb) -> bool {
    let (r, g, b) = (i32::from(p[0]), i32::from(p[1]), i32::from(p[2]));
    r > 165 && (28..110).contains(&(r - g)) && b < 150 && g > 80
}

fn is_stream(p: Rgb) -> bool {
    p[2] > 150 && p[0] < 120
}

fn is_track(p: Rgb) -> bool {
    p[0] < 90 && p[1] < 90 && p[2] < 90
}

fn median_f32(mut values: Vec<f32>) -> Option<f32> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f32::total_cmp);
    Some(values[values.len() / 2])
}

fn median_colour(pixels: &[Rgb]) -> Option<[f32; 3]> {
    let channel = |c: usize| median_f32(pixels.iter().map(|p| f32::from(p[c])).collect());
    Some([channel(0)?, channel(1)?, channel(2)?])
}

/// The ground of a pair of map pieces told into open land and woodland.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Land {
    /// The usual look: open land cream-white, woodland green, told by fixed tests; the two
    /// colours (the median of each kind's pixels in the pieces) are what a road's land of a kind
    /// its picture holds too little of is painted.
    Standard { open: [f32; 3], wood: [f32; 3] },
    /// A map whose land is not those colours (a green country with darker woods, say): the two
    /// colours measured from the pieces.
    Measured { open: [f32; 3], wood: [f32; 3] },
}

/// The most a pixel's colour may be from a measured land colour (summed over the components) to be
/// plainly that land.
const LAND_REACH: f32 = 45.0;
/// The fewest pixels of a kind of land that make it one.
const LAND_LEAST: usize = 50;

fn distance(a: [f32; 3], p: Rgb) -> f32 {
    (0..3).map(|c| (a[c] - f32::from(p[c])).abs()).sum()
}

impl Land {
    /// The land of a road's two pieces: the standard where both kinds are plainly there, else
    /// measured from the `sample` of pieces (those of the whole rally, so that every road's land
    /// has the same look; the two pieces when there is none). Refused: a map with no open land.
    pub fn of(pieces: [&Piece; 2], sample: &[Piece]) -> Result<Self, BuildError> {
        let standard = |test: fn(Rgb) -> bool| {
            pieces
                .iter()
                .map(|p| {
                    (0..p.w * p.h)
                        .filter(|&i| p.have[i] && test(p.rgb[i]))
                        .count()
                })
                .max()
                .unwrap_or(0)
        };
        if standard(is_open) >= LAND_LEAST && standard(is_wood) >= LAND_LEAST {
            let colour = |test: fn(Rgb) -> bool| {
                let pixels: Vec<Rgb> = pieces
                    .iter()
                    .flat_map(|p| {
                        (0..p.w * p.h)
                            .filter(|&i| p.have[i] && test(p.rgb[i]))
                            .map(|i| p.rgb[i])
                    })
                    .collect();
                median_colour(&pixels)
            };
            // Each kind has at least `LAND_LEAST` pixels in one piece, so neither median is none.
            return match (colour(is_open), colour(is_wood)) {
                (Some(open), Some(wood)) => Ok(Self::Standard { open, wood }),
                _ => Err(BuildError::new(
                    "a usual map whose land's colours cannot be measured",
                )),
            };
        }
        let all: Vec<&Piece> = if sample.is_empty() {
            pieces.to_vec()
        } else {
            sample.iter().collect()
        };
        let land: Vec<Rgb> = all
            .iter()
            .flat_map(|p| (0..p.w * p.h).filter(|&i| p.have[i]).map(|i| p.rgb[i]))
            .filter(|&p| lum(p) >= 125.0 && !is_red(p) && !is_contour(p) && !is_stream(p))
            .collect();
        let none = || BuildError::new("a map with no open land");
        if land.len() < LAND_LEAST {
            return Err(none());
        }
        let mean = |pixels: &[Rgb]| {
            let n = pixels.len().max(1) as f32;
            [0, 1, 2].map(|c| pixels.iter().map(|p| f32::from(p[c])).sum::<f32>() / n)
        };
        // The open land is the colour most of the land has: the busiest bucket of colours, then
        // the mean of what lies near it.
        let mut buckets: std::collections::BTreeMap<[u8; 3], usize> = Default::default();
        for p in &land {
            *buckets.entry(p.map(|c| c >> 4)).or_default() += 1;
        }
        let busiest = buckets
            .iter()
            .max_by_key(|&(key, &n)| (n, std::cmp::Reverse(*key)))
            .map(|(key, _)| key.map(|c| f32::from(c) * 16.0 + 8.0))
            .ok_or_else(none)?;
        let near = |centre: [f32; 3]| -> Vec<Rgb> {
            land.iter()
                .copied()
                .filter(|&p| distance(centre, p) <= LAND_REACH)
                .collect()
        };
        let open = mean(&near(busiest));
        // The woodland is the green that is darker and greener than that; where none is seen,
        // the open land's colour darkened.
        let greenness = |c: [f32; 3]| c[1] - c[0];
        let woods: Vec<Rgb> = land
            .iter()
            .copied()
            .filter(|&p| {
                lum(p) < (open[0] + open[1] + open[2]) / 3.0 - 10.0
                    && f32::from(p[1]) - f32::from(p[0]) >= greenness(open) + 10.0
            })
            .collect();
        let wood = if woods.len() >= LAND_LEAST {
            let seed = mean(&woods);
            let nearest: Vec<Rgb> = woods
                .iter()
                .copied()
                .filter(|&p| distance(seed, p) <= LAND_REACH)
                .collect();
            mean(&nearest)
        } else {
            [open[0] * 0.8, open[1] * 0.9, open[2] * 0.75]
        };
        Ok(Self::Measured { open, wood })
    }

    /// The colour of a kind of land (0 open, 1 wood) that a picture has too little of.
    fn colour_of(&self, class: usize) -> [f32; 3] {
        let (Self::Standard { open, wood } | Self::Measured { open, wood }) = self;
        if class == 0 { *open } else { *wood }
    }

    /// 1 for plainly open land, 2 for plainly woodland, none for anything else.
    fn class(&self, p: Rgb) -> Option<u8> {
        match self {
            Self::Standard { .. } => {
                if is_open(p) {
                    Some(1)
                } else if is_wood(p) {
                    Some(2)
                } else {
                    None
                }
            }
            Self::Measured { open, wood } => {
                let (a, b) = (distance(*open, p), distance(*wood, p));
                if a <= b && a <= LAND_REACH {
                    Some(1)
                } else if b < a && b <= LAND_REACH {
                    Some(2)
                } else {
                    None
                }
            }
        }
    }

    /// The colour of the open land in a piece, none where the piece has none.
    fn open_colour(&self, piece: &Piece) -> Option<[f32; 3]> {
        match self {
            Self::Standard { .. } => median_colour(
                &piece
                    .find(is_open, f64::MAX)
                    .iter()
                    .map(|&(x, y)| piece.rgb[y as usize * piece.w + x as usize])
                    .collect::<Vec<_>>(),
            ),
            Self::Measured { open, .. } => Some(*open),
        }
    }
}

impl Piece {
    fn at(&self, x: i64, y: i64) -> Option<Rgb> {
        if x < 0 || y < 0 || x >= self.w as i64 || y >= self.h as i64 {
            return None;
        }
        let i = y as usize * self.w + x as usize;
        self.have[i].then(|| self.rgb[i])
    }

    /// The pixels where `test` holds, in the reach of the route's end.
    fn find(&self, test: impl Fn(Rgb) -> bool, reach: f64) -> Vec<(i64, i64)> {
        let mut out = Vec::new();
        for y in 0..self.h {
            for x in 0..self.w {
                let i = y * self.w + x;
                let (dx, dy) = (x as f64 - self.anchor.0, y as f64 - self.anchor.1);
                if self.have[i] && dx * dx + dy * dy <= reach * reach && test(self.rgb[i]) {
                    out.push((x as i64, y as i64));
                }
            }
        }
        out
    }

    /// How the route is drawn near the piece's end. Refused: a piece that shows no route, no
    /// glow.
    pub fn measure_route(&self, open: [f32; 3], marks: Marks) -> Result<RouteStyle, BuildError> {
        let reds = self.find(is_red, MEASURE_REACH);
        if reds.len() < 30 {
            return Err(BuildError::new(
                "a map piece that shows no route at its end",
            ));
        }
        let mut red_mask = vec![false; self.w * self.h];
        for &(x, y) in &reds {
            red_mask[y as usize * self.w + x as usize] = true;
        }
        let red_at = |x: i64, y: i64| {
            x >= 0
                && y >= 0
                && x < self.w as i64
                && y < self.h as i64
                && red_mask[y as usize * self.w + x as usize]
        };
        let boundary = reds
            .iter()
            .filter(|&&(x, y)| {
                !(red_at(x - 1, y) && red_at(x + 1, y) && red_at(x, y - 1) && red_at(x, y + 1))
            })
            .count();
        let red_width = reds.len() as f64 / (boundary.max(1) as f64 / 2.0);
        let red = median_colour(
            &reds
                .iter()
                .map(|&(x, y)| self.rgb[y as usize * self.w + x as usize])
                .collect::<Vec<_>>(),
        )
        .ok_or_else(|| BuildError::new("a map piece that shows no route at its end"))?;
        // The glow's tint: its colour over the open land's.
        let mut glow: Vec<Rgb> = self
            .find(is_glow, MEASURE_REACH)
            .iter()
            .map(|&(x, y)| self.rgb[y as usize * self.w + x as usize])
            .collect();
        // The glow's own colour is that of its strongest part: the rest is the land showing
        // through.
        glow.sort_by(|a, b| yellowness(*b).total_cmp(&yellowness(*a)));
        glow.truncate(glow.len() * GLOW_CORE / 100);
        let Some(glow) = median_colour(&glow) else {
            return Err(BuildError::new("a map piece with no glow colour"));
        };
        // The glow's width: along the normal of the route at every seventh red pixel, to where
        // the yellow ends on each side: below the usual level, and where that finds too few
        // (a map whose land is itself yellowish), half way between the yellow beside the route
        // and that far from it.
        let measure = |relative: bool| -> Vec<f32> {
            let mut widths = Vec::new();
            for &(x, y) in reds.iter().step_by(7) {
                let (mut n, mut sx, mut sy, mut sxx, mut syy, mut sxy) =
                    (0.0f64, 0.0, 0.0, 0.0, 0.0, 0.0);
                for wy in y - 4..=y + 4 {
                    for wx in x - 4..=x + 4 {
                        if red_at(wx, wy) {
                            let (fx, fy) = ((wx - x) as f64, (wy - y) as f64);
                            n += 1.0;
                            sx += fx;
                            sy += fy;
                            sxx += fx * fx;
                            syy += fy * fy;
                            sxy += fx * fy;
                        }
                    }
                }
                if n < 5.0 {
                    continue;
                }
                let (cxx, cyy, cxy) = (
                    sxx / n - (sx / n) * (sx / n),
                    syy / n - (sy / n) * (sy / n),
                    sxy / n - (sx / n) * (sy / n),
                );
                let theta = 0.5 * maths::atan2(2.0 * cxy, cxx - cyy);
                let normal = (-maths::sin(theta), maths::cos(theta));
                let mut sides = Vec::new();
                for sign in [1.0, -1.0] {
                    // The yellowness along the normal, out to where the route or the map ends.
                    let mut profile: Vec<(f64, f32)> = Vec::new();
                    for t in 2..16 {
                        let t = f64::from(t);
                        let (px, py) = (
                            (x as f64 + sign * normal.0 * t).round() as i64,
                            (y as f64 + sign * normal.1 * t).round() as i64,
                        );
                        if red_at(px, py) {
                            break;
                        }
                        let Some(p) = self.at(px, py) else { break };
                        profile.push((t, yellowness(p)));
                    }
                    let edge = if relative {
                        let near = profile.first().map(|p| p.1);
                        let far = profile
                            .iter()
                            .rev()
                            .take(GLOW_FAR)
                            .map(|p| p.1)
                            .reduce(f32::min);
                        near.zip(far)
                            .filter(|&(near, far)| near - far >= GLOW_DROP)
                            .map(|(near, far)| (near + far) / 2.0)
                    } else {
                        Some(GLOW_YELLOW)
                    };
                    if let Some(t) = edge.and_then(|e| profile.iter().find(|p| p.1 < e)) {
                        sides.push(t.0);
                    }
                }
                if sides.len() == 2 {
                    widths.push((sides[0] + sides[1]) as f32);
                }
            }
            widths
        };
        let mut widths = measure(false);
        if widths.len() < 10 {
            widths = measure(true);
        }
        if widths.len() < 10 {
            return Err(BuildError::new(
                "a map piece that shows no glow along its route",
            ));
        }
        let glow_width = f64::from(median_f32(widths).unwrap_or(0.0));
        let tint = [0, 1, 2].map(|c| (glow[c] / open[c]).min(1.0));
        Ok(RouteStyle {
            red_width,
            red,
            glow_width,
            tint,
            marks,
        })
    }

    /// The track's marks: small dark blobs in a row at an even spacing. The mark is cut from the
    /// darkest of them, its cover being how much darker than the land round it each pixel is.
    pub fn measure_marks(&self) -> Option<Marks> {
        let mut seen = vec![false; self.w * self.h];
        // The blobs: connected dark pixels, small ones.
        let mut blobs: Vec<((f64, f64), f32)> = Vec::new();
        for y in 0..self.h as i64 {
            for x in 0..self.w as i64 {
                let i = y as usize * self.w + x as usize;
                if seen[i] || !self.at(x, y).is_some_and(|p| lum(p) < 115.0) {
                    continue;
                }
                let mut stack = vec![(x, y)];
                seen[i] = true;
                let mut cells = Vec::new();
                while let Some((cx, cy)) = stack.pop() {
                    cells.push((cx, cy));
                    for (dx, dy) in [
                        (-1, -1),
                        (0, -1),
                        (1, -1),
                        (-1, 0),
                        (1, 0),
                        (-1, 1),
                        (0, 1),
                        (1, 1),
                    ] {
                        let (nx, ny) = (cx + dx, cy + dy);
                        if nx < 0 || ny < 0 || nx >= self.w as i64 || ny >= self.h as i64 {
                            continue;
                        }
                        let j = ny as usize * self.w + nx as usize;
                        if !seen[j] && self.at(nx, ny).is_some_and(|p| lum(p) < 115.0) {
                            seen[j] = true;
                            stack.push((nx, ny));
                            if cells.len() > 40 {
                                break;
                            }
                        }
                    }
                }
                let (x0, x1) = (
                    cells.iter().map(|c| c.0).min().unwrap_or(0),
                    cells.iter().map(|c| c.0).max().unwrap_or(0),
                );
                let (y0, y1) = (
                    cells.iter().map(|c| c.1).min().unwrap_or(0),
                    cells.iter().map(|c| c.1).max().unwrap_or(0),
                );
                if (3..=20).contains(&cells.len()) && x1 - x0 < 6 && y1 - y0 < 6 {
                    let n = cells.len() as f64;
                    let centre = (
                        cells.iter().map(|c| c.0 as f64).sum::<f64>() / n,
                        cells.iter().map(|c| c.1 as f64).sum::<f64>() / n,
                    );
                    let darkest = cells
                        .iter()
                        .filter_map(|&(cx, cy)| self.at(cx, cy).map(lum))
                        .fold(f32::MAX, f32::min);
                    blobs.push((centre, darkest));
                }
            }
        }
        // Those with a neighbour each side at an even spacing.
        let mut chain: Vec<(usize, f64)> = Vec::new();
        for (i, a) in blobs.iter().enumerate() {
            let near: Vec<((f64, f64), f64)> = blobs
                .iter()
                .enumerate()
                .filter(|&(j, _)| j != i)
                .filter_map(|(_, b)| {
                    let d = maths::hypot(b.0.0 - a.0.0, b.0.1 - a.0.1);
                    ((5.0..=11.0).contains(&d))
                        .then(|| (((b.0.0 - a.0.0) / d, (b.0.1 - a.0.1) / d), d))
                })
                .collect();
            'pairs: for (k, u) in near.iter().enumerate() {
                for v in &near[k + 1..] {
                    if u.0.0 * v.0.0 + u.0.1 * v.0.1 < -0.8 && (u.1 - v.1).abs() < 1.5 {
                        chain.push((i, (u.1 + v.1) / 2.0));
                        break 'pairs;
                    }
                }
            }
        }
        if chain.len() < 4 {
            return None;
        }
        let spacing = f64::from(median_f32(chain.iter().map(|c| c.1 as f32).collect())?);
        // The mark: the darkest of the chain's blobs that stands clear of the piece's edge.
        let mut order: Vec<usize> = chain.iter().map(|c| c.0).collect();
        order.sort_by(|&a, &b| blobs[a].1.total_cmp(&blobs[b].1));
        for i in order {
            let (cx, cy) = (blobs[i].0.0.round() as i64, blobs[i].0.1.round() as i64);
            let half = (MARK / 2) as i64;
            let mut patch = Vec::with_capacity(MARK * MARK);
            for y in cy - half..=cy + half {
                for x in cx - half..=cx + half {
                    patch.push(self.at(x, y));
                }
            }
            if patch.iter().any(Option::is_none) {
                continue;
            }
            let patch: Vec<Rgb> = patch.into_iter().flatten().collect();
            let lums: Vec<f32> = patch.iter().map(|&p| lum(p)).collect();
            let ring: Vec<f32> = (0..MARK * MARK)
                .filter(|&k| {
                    k % MARK == 0 || k % MARK == MARK - 1 || !(MARK..MARK * (MARK - 1)).contains(&k)
                })
                .map(|k| lums[k])
                .collect();
            let background = median_f32(ring)?;
            let lowest = lums.iter().copied().fold(f32::MAX, f32::min);
            if background - lowest < 30.0 {
                continue;
            }
            let mut mark = [0.0f32; MARK * MARK];
            let (mut total, mut colour) = (0.0f32, [0.0f32; 3]);
            for (k, &l) in lums.iter().enumerate() {
                let c = ((background - l) / (background - lowest)).clamp(0.0, 1.0);
                mark[k] = pow_1_25(f64::from(c)) as f32;
                total += mark[k];
                for (ch, v) in colour.iter_mut().enumerate() {
                    *v += mark[k] * f32::from(patch[k][ch]);
                }
            }
            if total <= 0.0 {
                continue;
            }
            return Some(Marks {
                mark,
                colour: colour.map(|v| v / total),
                spacing,
            });
        }
        None
    }

    /// Where the piece's grid lines are: the strongest column and row that stand out blue from the
    /// pixels two to each side, and the lines' colour.
    pub fn measure_grid(&self) -> Option<Grid> {
        let blueness = |p: Rgb| i32::from(p[2]) - i32::from(p[0]);
        // The pixels that are bluer than both neighbours across a line, along each way.
        let across = |x: i64, y: i64, dx: i64, dy: i64| -> bool {
            match (
                self.at(x, y),
                self.at(x - 2 * dx, y - 2 * dy),
                self.at(x + 2 * dx, y + 2 * dy),
            ) {
                (Some(m), Some(a), Some(b)) => {
                    blueness(m) - (blueness(a) + blueness(b)) / 2 > GRID_CONTRAST
                }
                _ => false,
            }
        };
        let mut columns = vec![0usize; self.w];
        let mut rows = vec![0usize; self.h];
        for y in 0..self.h as i64 {
            for x in 0..self.w as i64 {
                if across(x, y, 1, 0) {
                    columns[x as usize] += 1;
                }
                if across(x, y, 0, 1) {
                    rows[y as usize] += 1;
                }
            }
        }
        let strongest = |counts: &[usize]| {
            let best = counts.iter().copied().max()?;
            (best >= GRID_LINE_PIXELS).then(|| {
                let at = counts.iter().position(|&c| c == best).unwrap_or(0);
                // The line may be two pixels wide: take the weighted middle of the run.
                let (mut sum, mut weight) = (0.0, 0.0);
                for (i, &c) in counts
                    .iter()
                    .enumerate()
                    .take(at + 3)
                    .skip(at.saturating_sub(2))
                {
                    if c * 2 >= best {
                        sum += (i as f64 + 0.5) * c as f64;
                        weight += c as f64;
                    }
                }
                sum / weight
            })
        };
        let (x, y) = (strongest(&columns), strongest(&rows));
        if x.is_none() && y.is_none() {
            return None;
        }
        let mut on_line = Vec::new();
        for py in 0..self.h as i64 {
            for px in 0..self.w as i64 {
                let on_x =
                    x.is_some_and(|l| (px as f64 + 0.5 - l).abs() < 1.5) && across(px, py, 1, 0);
                let on_y =
                    y.is_some_and(|l| (py as f64 + 0.5 - l).abs() < 1.5) && across(px, py, 0, 1);
                if on_x || on_y {
                    on_line.extend(self.at(px, py));
                }
            }
        }
        Some(Grid {
            x,
            y,
            colour: median_colour(&on_line)?,
        })
    }
}

/// The picture of a road. Refused: a piece the route's look cannot be measured from, or no grid
/// to carry on, or a path of fewer than two points.
pub fn draw(spec: &RoadSpec) -> Result<RoadPicture, BuildError> {
    if spec.path.len() < 2 {
        return Err(BuildError::new("a road map of fewer than two points"));
    }
    let land = Land::of([spec.from, spec.to], spec.sample)?;
    let opens = [land.open_colour(spec.from), land.open_colour(spec.to)];
    let open_of = |own: Option<[f32; 3]>, other: Option<[f32; 3]>| {
        own.or(other)
            .ok_or_else(|| BuildError::new("a map piece with no open land"))
    };
    // A piece with no track marks has the other piece's, or those measured elsewhere.
    let marks = [spec.from.measure_marks(), spec.to.measure_marks()];
    let marks_of = |own: &Option<Marks>, other: &Option<Marks>| {
        own.clone()
            .or_else(|| other.clone())
            .or_else(|| spec.marks.clone())
            .ok_or_else(|| BuildError::new("a map piece with no track marks"))
    };
    let style = [
        spec.from.measure_route(
            open_of(opens[0], opens[1])?,
            marks_of(&marks[0], &marks[1])?,
        )?,
        spec.to.measure_route(
            open_of(opens[1], opens[0])?,
            marks_of(&marks[1], &marks[0])?,
        )?,
    ];
    let grids = [spec.from.measure_grid(), spec.to.measure_grid()];
    let s = spec.scale;
    let pieces = [spec.from, spec.to];
    // Where each piece's first pixel and checkpoint are in the rally's frame.
    let first: Vec<(i64, i64)> = pieces
        .iter()
        .zip(&spec.backdrops)
        .map(|(p, b)| (p.origin.0 + b.shift.0, p.origin.1 + b.shift.1))
        .collect();
    let ends: Vec<(f64, f64)> = pieces
        .iter()
        .zip(&first)
        .map(|(p, f)| (f.0 as f64 + p.anchor.0, f.1 as f64 + p.anchor.1))
        .collect();
    let plan: Vec<(f64, f64)> = spec.path.iter().map(|&(x, z)| (s * x, -s * z)).collect();
    let mut along = vec![0.0f64];
    for k in 1..plan.len() {
        let last = along[k - 1];
        along.push(last + maths::hypot(plan[k].0 - plan[k - 1].0, plan[k].1 - plan[k - 1].1));
    }
    let length = along[along.len() - 1].max(1e-9);
    // The plan's shape moved so that it begins and ends at the pieces' checkpoints.
    let moves = [
        (ends[0].0 - plan[0].0, ends[0].1 - plan[0].1),
        (
            ends[1].0 - plan[plan.len() - 1].0,
            ends[1].1 - plan[plan.len() - 1].1,
        ),
    ];
    let world: Vec<(f64, f64)> = plan
        .iter()
        .zip(&along)
        .map(|(p, &a)| {
            let t = a / length;
            (
                p.0 + moves[0].0 * (1.0 - t) + moves[1].0 * t,
                p.1 + moves[0].1 * (1.0 - t) + moves[1].1 * t,
            )
        })
        .collect();
    // The canvas: the road and the pieces, with room round them.
    let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
    for &(x, y) in &world {
        lo = (lo.0.min(x - MARGIN), lo.1.min(y - MARGIN));
        hi = (hi.0.max(x + MARGIN), hi.1.max(y + MARGIN));
    }
    for (piece, f) in pieces.iter().zip(&first) {
        lo = (lo.0.min(f.0 as f64), lo.1.min(f.1 as f64));
        hi = (
            hi.0.max(f.0 as f64 + piece.w as f64),
            hi.1.max(f.1 as f64 + piece.h as f64),
        );
    }
    let tile = TILE as f64;
    let origin = ((lo.0 / tile).floor() * tile, (lo.1 / tile).floor() * tile);
    let w = (((hi.0 - origin.0) / tile).ceil() as usize).max(1) * TILE;
    let h = (((hi.1 - origin.1) / tile).ceil() as usize).max(1) * TILE;
    let origin_px = (origin.0 as i64, origin.1 as i64);
    let offsets: Vec<(i64, i64)> = first
        .iter()
        .map(|f| (f.0 - origin_px.0, f.1 - origin_px.1))
        .collect();
    let path: Vec<(f64, f64)> = world
        .iter()
        .map(|p| (p.0 - origin.0, p.1 - origin.1))
        .collect();
    let mut canvas = Canvas::new(w, h, spec.seed);
    canvas.locate(&path, &along, length);
    canvas.paste(&spec.backdrops, origin_px, &offsets);
    canvas.fill(spec, &land)?;
    canvas.woodland();
    canvas.carry_lines();
    canvas.piece_grid(&grids)?;
    canvas.fade_pieces();
    canvas.route(&path, &along, length, &style);
    let kept = canvas.kept_tiles();
    Ok(RoadPicture {
        w,
        h,
        origin: origin_px,
        kept,
        rgb: canvas
            .img
            .iter()
            .map(|c| c.map(|v| v.round().clamp(0.0, 255.0) as u8))
            .collect(),
        path,
    })
}

/// The picture being drawn.
struct Canvas {
    w: usize,
    h: usize,
    img: Vec<[f32; 3]>,
    /// The pieces' own pixels, where they have them, and which piece.
    src: Vec<[f32; 3]>,
    have: Vec<bool>,
    owner: Vec<u8>,
    /// For each pixel, the land class (0 none, 1 open, 2 wood), and the distance and path
    /// position (0..1) of the nearest road point.
    class: Vec<u8>,
    road_dist: Vec<f32>,
    road_t: Vec<f32>,
    cover: Cover,
    rng: Rng,
    /// Where each piece's first pixel is in the canvas.
    offsets: [(f64, f64); 2],
}

impl Canvas {
    fn new(w: usize, h: usize, seed: u64) -> Self {
        Self {
            w,
            h,
            img: vec![[0.0; 3]; w * h],
            src: vec![[0.0; 3]; w * h],
            have: vec![false; w * h],
            owner: vec![0; w * h],
            class: vec![0; w * h],
            road_dist: vec![f32::MAX; w * h],
            road_t: vec![0.0; w * h],
            cover: Cover::new(w, h),
            rng: Rng::new(seed),
            offsets: [(0.0, 0.0); 2],
        }
    }

    /// For each pixel the distance to the road's nearest point and that point's place along the
    /// road (0 to 1).
    fn locate(&mut self, path: &[(f64, f64)], along: &[f64], length: f64) {
        let (w, h) = (self.w, self.h);
        let mut seeds: Vec<Option<f32>> = vec![None; w * h];
        for (p, &a) in path.iter().zip(along) {
            let (x, y) = (p.0.round() as i64, p.1.round() as i64);
            if x >= 0 && y >= 0 && x < w as i64 && y < h as i64 {
                seeds[y as usize * w + x as usize] = Some((a / length) as f32);
            }
        }
        let (dist, carry) = nearest(w, h, &seeds);
        self.road_dist = dist;
        self.road_t = carry.iter().map(|c| c.unwrap_or(0.0)).collect();
    }

    /// The stages' maps' pixels into place: every pixel the maps have (the rest, black, is not
    /// there) that falls in the canvas. The two stages' maps overlap round the join, where each
    /// shows the ground its own stage has there: each is taken where the road's nearer to its
    /// own end, and over the middle stretch (`HANDOVER`) the two are mixed where both have a
    /// pixel. `origin` is the canvas's first pixel in the rally's frame, `offsets` where the
    /// pieces' first pixels are in the canvas.
    fn paste(&mut self, backdrops: &[Backdrop; 2], origin: (i64, i64), offsets: &[(i64, i64)]) {
        self.offsets = [
            (offsets[0].0 as f64, offsets[0].1 as f64),
            (offsets[1].0 as f64, offsets[1].1 as f64),
        ];
        let at = |n: usize| {
            (
                origin.0 - backdrops[n].shift.0,
                origin.1 - backdrops[n].shift.1,
            )
        };
        let (at0, at1) = (at(0), at(1));
        let pixel = |n: usize, at: (i64, i64), cx: usize, cy: usize| -> Option<[f32; 3]> {
            let p = backdrops[n]
                .region
                .pixel((at.0 + cx as i64) as i32, (at.1 + cy as i64) as i32)?;
            (p.iter().map(|&c| u32::from(c)).sum::<u32>() > BLACK).then(|| p.map(f32::from))
        };
        for cy in 0..self.h {
            for cx in 0..self.w {
                let i = cy * self.w + cx;
                // 0 where the pixel is nearer the first stage's end, 1 nearer the second's.
                let later =
                    smooth((f64::from(self.road_t[i]) - HANDOVER.0) / (HANDOVER.1 - HANDOVER.0))
                        as f32;
                let (first, second) = (pixel(0, at0, cx, cy), pixel(1, at1, cx, cy));
                let (src, owner) = match (first, second) {
                    (Some(a), Some(b)) => (
                        [0, 1, 2].map(|c| a[c] * (1.0 - later) + b[c] * later),
                        usize::from(later >= 0.5),
                    ),
                    (Some(a), None) if later < 0.5 => (a, 0),
                    (None, Some(b)) if later >= 0.5 => (b, 1),
                    _ => continue,
                };
                self.src[i] = src;
                self.have[i] = true;
                self.owner[i] = owner as u8;
            }
        }
    }

    /// The tiles that are part of the map: those with a pixel within `CORRIDOR` of the road, and
    /// those where a stage's map fades into the land near it (the fade is part of the picture,
    /// so the tile is, or the map would end in a hard edge), each with its nearest pixel's
    /// distance to the road.
    fn kept_tiles(&self) -> Vec<Option<f32>> {
        let inside = self.inside_distance();
        let (tw, th) = (self.w / TILE, self.h / TILE);
        let mut nearest = vec![f32::MAX; tw * th];
        let mut fading = vec![f32::MAX; tw * th];
        for y in 0..self.h {
            for x in 0..self.w {
                let i = y * self.w + x;
                let n = (y / TILE) * tw + x / TILE;
                nearest[n] = nearest[n].min(self.road_dist[i]);
                if self.have[i] && f64::from(inside[i]) < FADE {
                    fading[n] = fading[n].min(self.road_dist[i]);
                }
            }
        }
        nearest
            .into_iter()
            .zip(fading)
            .map(|(near, fade)| {
                (f64::from(near) <= CORRIDOR || f64::from(fade) <= CORRIDOR + 2.0 * FADE)
                    .then_some(near)
            })
            .collect()
    }

    /// The land: its class everywhere, its colours, softened.
    fn fill(&mut self, spec: &RoadSpec, land: &Land) -> Result<(), BuildError> {
        let (w, h) = (self.w, self.h);
        let n = w * h;
        // What each piece's land is: classes where the pixel is plainly open land or woodland.
        let mut known: Vec<Option<u8>> = vec![None; n];
        let mut by_piece: [[Vec<Rgb>; 2]; 2] = Default::default();
        for i in 0..n {
            if !self.have[i] {
                continue;
            }
            let p = self.src[i].map(|v| v as u8);
            let Some(class) = land.class(p) else {
                continue;
            };
            known[i] = Some(class);
            by_piece[usize::from(self.owner[i])][usize::from(class - 1)].push(p);
        }
        let palette = |piece: usize, class: usize| -> Option<[f32; 3]> {
            let own = &by_piece[piece][class];
            let list = if own.len() >= 50 {
                own
            } else {
                &by_piece[1 - piece][class]
            };
            if list.len() < 50 {
                None
            } else {
                median_colour(list)
            }
        };
        let mut pal = [[[0.0f32; 3]; 2]; 2];
        for (piece, row) in pal.iter_mut().enumerate() {
            for (class, slot) in row.iter_mut().enumerate() {
                *slot = palette(piece, class).unwrap_or_else(|| land.colour_of(class));
            }
        }
        let (known_dist, known_class) = nearest(w, h, &known);
        let treed = spec.treed;
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let (fx, fy) = (x as f64, y as f64);
                // The carried land's border wobbles: the nearest known land is looked up at a
                // moved place, and the carrying stops at a wobbling distance.
                let qx = (fx + 12.0 * noise(fx, fy, 24.0, 1))
                    .round()
                    .clamp(0.0, w as f64 - 1.0) as usize;
                let qy = (fy + 12.0 * noise(fx, fy, 24.0, 2))
                    .round()
                    .clamp(0.0, h as f64 - 1.0) as usize;
                let carried = known_class[qy * w + qx].unwrap_or(1);
                let reach = CARRY + CARRY_WOBBLE * noise(fx, fy, 30.0, 3);
                let t = f64::from(self.road_t[i]);
                let near = 1.0 - smooth((f64::from(self.road_dist[i]) - NEAR_ROAD) / NEAR_FADE);
                let share = (treed.0 * (1.0 - smooth(t)) + treed.1 * smooth(t)) * near
                    + FAR_WOODLAND * (1.0 - near);
                let blob = 0.5 + 0.5 * noise(fx, fy, 40.0, 7);
                let generated = if blob < 0.15 + 0.7 * share { 2 } else { 1 };
                self.class[i] = if self.have[i] && known[i].is_some() {
                    known[i].unwrap_or(1)
                } else if self.have[i] || f64::from(known_dist[i]) < reach {
                    carried
                } else {
                    generated
                };
            }
        }
        // The colours: the pieces' own, and the generated land's from the two pieces' blended
        // along the road.
        for i in 0..n {
            self.img[i] = if self.have[i] {
                self.src[i]
            } else {
                let t = smooth(f64::from(self.road_t[i])) as f32;
                let class = usize::from(self.class[i].max(1) - 1);
                [0, 1, 2].map(|c| pal[0][class][c] * (1.0 - t) + pal[1][class][c] * t)
            };
        }
        for c in 0..3 {
            let plane: Vec<f32> = self.img.iter().map(|p| p[c]).collect();
            let soft = blur(w, h, &plane, SOFTEN);
            for (p, v) in self.img.iter_mut().zip(soft) {
                p[c] = v;
            }
        }
        Ok(())
    }

    /// Alpha and colour put over the picture.
    fn put(&mut self, alpha: &[f32], colour: impl Fn(usize) -> [f32; 3]) {
        for (i, &a) in alpha.iter().enumerate() {
            if a > 0.0 {
                let c = colour(i);
                for k in 0..3 {
                    self.img[i][k] += (c[k] - self.img[i][k]) * a;
                }
            }
        }
    }

    /// The grid beyond the pieces: a kilometre's lines, as the nearer piece has them.
    fn piece_grid(&mut self, grids: &[Option<Grid>; 2]) -> Result<(), BuildError> {
        let (w, h) = (self.w, self.h);
        let none = || BuildError::new("map pieces with no grid lines");
        let colour = match (grids[0], grids[1]) {
            (Some(a), Some(b)) => [0, 1, 2].map(|c| (a.colour[c] + b.colour[c]) / 2.0),
            (Some(g), None) | (None, Some(g)) => g.colour,
            (None, None) => return Err(none()),
        };
        let seeds: Vec<Option<u8>> = (0..w * h)
            .map(|i| self.have[i].then_some(self.owner[i]))
            .collect();
        let (_, nearer) = nearest(w, h, &seeds);
        // The grids' lines in canvas pixels: a piece's line positions are its own pixels'. A
        // piece that shows no line one way has the other's.
        let offsets = self.offsets;
        let lines_of = |piece: usize| {
            grids[piece].map(|g| {
                (
                    g.x.map(|x| x + offsets[piece].0),
                    g.y.map(|y| y + offsets[piece].1),
                )
            })
        };
        let (a, b) = (lines_of(0), lines_of(1));
        let pick = |own: Option<(Option<f64>, Option<f64>)>,
                    other: Option<(Option<f64>, Option<f64>)>| {
            let x = own.and_then(|l| l.0).or(other.and_then(|l| l.0));
            let y = own.and_then(|l| l.1).or(other.and_then(|l| l.1));
            x.zip(y)
        };
        let phases = [pick(a, b).ok_or_else(none)?, pick(b, a).ok_or_else(none)?];
        let lines = |p: f64, line: f64| -> f64 {
            let k = ((p + 0.5 - line) / GRID_SPACING).round();
            let centre = line + k * GRID_SPACING;
            ((p + 1.0).min(centre + GRID_WIDTH / 2.0) - p.max(centre - GRID_WIDTH / 2.0)).max(0.0)
        };
        let mut alpha = vec![0.0f32; w * h];
        for y in 0..h {
            for x in 0..w {
                let piece = usize::from(nearer[y * w + x].unwrap_or(0));
                let (px, py) = phases[piece];
                alpha[y * w + x] = lines(x as f64, px).max(lines(y as f64, py)).min(1.0) as f32;
            }
        }
        self.put(&alpha, |_| colour);
        Ok(())
    }

    /// The distance inside the pieces to where they end.
    fn inside_distance(&self) -> Vec<f32> {
        let outside: Vec<Option<()>> = self.have.iter().map(|&h| (!h).then_some(())).collect();
        nearest(self.w, self.h, &outside).0
    }

    /// The edges of the generated woodland and its trees, as the maps draw them.
    fn woodland(&mut self) {
        let (w, h) = (self.w, self.h);
        let wood: Vec<bool> = (0..w * h)
            .map(|i| self.class[i] == 2 && !self.have[i])
            .collect();
        let at = |x: i64, y: i64| {
            x >= 0 && y >= 0 && x < w as i64 && y < h as i64 && wood[y as usize * w + x as usize]
        };
        self.cover.clear();
        for y in 0..h as i64 {
            for x in 0..w as i64 {
                if !at(x, y) {
                    continue;
                }
                let edge = (-1..=1).any(|dy| (-1..=1).any(|dx| !at(x + dx, y + dy)));
                if edge && self.rng.unit() < 0.5 {
                    for (dx, dy) in [(1, 1), (2, 1), (1, 2), (2, 2)] {
                        self.cover
                            .dot(x * SUPER as i64 + dx, y * SUPER as i64 + dy, 255);
                    }
                }
            }
        }
        let alpha = self.cover.alpha();
        self.put(&alpha, |_| [70.0, 80.0, 50.0]);
        self.cover.clear();
        let count = (w * h) as f64 * TREES / TREE_AREA;
        for _ in 0..count as usize {
            let (x, y) = (self.rng.below(w), self.rng.below(h));
            if wood[y * w + x] {
                let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
                self.cover.triangle(
                    [(fx, fy - 3.0), (fx - 1.5, fy + 1.5), (fx + 1.5, fy + 1.5)],
                    255,
                );
            }
        }
        let alpha = self.cover.alpha();
        self.put(&alpha, |_| [120.0, 150.0, 90.0]);
    }

    /// The pieces' lines that reach a piece's edge carried on outward and faded: contours along
    /// the direction of the contours near the edge (no contour of its own), streams and tracks
    /// straighter and a shorter way.
    fn carry_lines(&mut self) {
        let (w, h) = (self.w, self.h);
        let inside = self.inside_distance();
        let px = |i: usize| self.src[i].map(|v| v as u8);
        let near_edge = |i: usize| self.have[i] && f64::from(inside[i]) <= FIELD_BAND;
        // The direction field: where a contour runs near an edge, its direction (doubled, so that
        // a line's two ways agree).
        let mut samples: Vec<(f64, f64, f64, f64)> = Vec::new();
        for y in 0..h as i64 {
            for x in 0..w as i64 {
                let i = y as usize * w + x as usize;
                if (x + y) % 2 != 0 || !near_edge(i) || !is_contour(px(i)) {
                    continue;
                }
                if let Some((a, b, c, n)) = self.spread(x, y, 4, is_contour) {
                    let (diff, twice) = (a - c, 2.0 * b);
                    let r = maths::hypot(diff, twice);
                    let root = maths::hypot(diff / 2.0, b);
                    let (big, small) = ((a + c) / 2.0 + root, (a + c) / 2.0 - root);
                    if n >= 5.0 && r > 0.0 && big >= 3.0 * small {
                        samples.push((x as f64, y as f64, diff / r, twice / r));
                    }
                }
            }
        }
        const BIN: f64 = 32.0;
        let (bw, bh) = ((w as f64 / BIN) as usize + 1, (h as f64 / BIN) as usize + 1);
        let mut bins: Vec<Vec<usize>> = vec![Vec::new(); bw * bh];
        for (k, s) in samples.iter().enumerate() {
            bins[(s.1 / BIN) as usize * bw + (s.0 / BIN) as usize].push(k);
        }
        let field = |x: f64, y: f64| -> Option<f64> {
            let (bx, by) = ((x / BIN) as i64, (y / BIN) as i64);
            let (mut c, mut s, mut any) = (0.0, 0.0, false);
            for gy in by - 1..=by + 1 {
                for gx in bx - 1..=bx + 1 {
                    if gx < 0 || gy < 0 || gx >= bw as i64 || gy >= bh as i64 {
                        continue;
                    }
                    for &k in &bins[gy as usize * bw + gx as usize] {
                        let q = samples[k];
                        let d2 = (q.0 - x) * (q.0 - x) + (q.1 - y) * (q.1 - y) + 4.0;
                        let weight = 1.0 / (d2 * d2.sqrt());
                        c += weight * q.2;
                        s += weight * q.3;
                        any = true;
                    }
                }
            }
            any.then(|| maths::atan2(s, c) / 2.0)
        };
        // The lines to carry: from each border pixel of a kind of line not near one already taken.
        #[derive(Clone, Copy, PartialEq)]
        enum Kind {
            Contour,
            Stream,
            Track,
        }
        let kind_of = |p: Rgb| {
            if is_contour(p) {
                Some(Kind::Contour)
            } else if is_stream(p) {
                Some(Kind::Stream)
            } else if is_track(p) {
                Some(Kind::Track)
            } else {
                None
            }
        };
        let mut used = vec![false; w * h];
        let mut lines: Vec<(Kind, Vec<(f64, f64)>)> = Vec::new();
        for y in 0..h as i64 {
            for x in 0..w as i64 {
                let i = y as usize * w + x as usize;
                if !(self.have[i] && f64::from(inside[i]) < 2.5) {
                    continue;
                }
                let Some(kind) = kind_of(px(i)) else { continue };
                let taken = (-1..=1).any(|dy| {
                    (-1..=1).any(|dx| {
                        let (nx, ny) = (x + dx, y + dy);
                        nx >= 0
                            && ny >= 0
                            && nx < w as i64
                            && ny < h as i64
                            && used[ny as usize * w + nx as usize]
                    })
                });
                if taken {
                    continue;
                }
                used[i] = true;
                let same = |p: Rgb| kind_of(p) == Some(kind);
                let Some((a, b, c, n)) = self.spread(x, y, 6, same) else {
                    continue;
                };
                if n < 4.0 {
                    continue;
                }
                let theta = 0.5 * maths::atan2(2.0 * b, a - c);
                let mut dir = (maths::cos(theta), maths::sin(theta));
                // Away from the piece: the side where its pixels end.
                let (qx, qy) = (
                    (x as f64 + dir.0 * 8.0).round() as i64,
                    (y as f64 + dir.1 * 8.0).round() as i64,
                );
                if qx >= 0
                    && qy >= 0
                    && qx < w as i64
                    && qy < h as i64
                    && self.have[qy as usize * w + qx as usize]
                {
                    dir = (-dir.0, -dir.1);
                }
                let mut angle = maths::atan2(dir.1, dir.0);
                let contour = kind == Kind::Contour;
                let length = if contour {
                    self.rng.range(CONTOUR_LENGTH.0, CONTOUR_LENGTH.1)
                } else {
                    self.rng.range(LINE_LENGTH.0, LINE_LENGTH.1)
                };
                let bend = (self.rng.unit() * 2.0 - 1.0) * 0.035;
                let steps = (length / STEP) as usize;
                let (mut fx, mut fy) = (x as f64, y as f64);
                let mut points = vec![(fx, fy)];
                for _ in 0..steps {
                    if contour {
                        if let Some(mut f) = field(fx, fy) {
                            if maths::cos(f - angle) < 0.0 {
                                f += std::f64::consts::PI;
                            }
                            angle += FIELD_PULL
                                * maths::atan2(maths::sin(f - angle), maths::cos(f - angle));
                        }
                    } else {
                        angle += bend;
                    }
                    fx += STEP * maths::cos(angle);
                    fy += STEP * maths::sin(angle);
                    if fx < 0.0
                        || fy < 0.0
                        || fx >= w as f64
                        || fy >= h as f64
                        || self.have[fy as usize * w + fx as usize]
                    {
                        break;
                    }
                    points.push((fx, fy));
                }
                lines.push((kind, points));
            }
        }
        for (kind, colour, width) in [
            (Kind::Contour, [230.0, 140.0, 90.0], 1.0),
            (Kind::Stream, [70.0, 130.0, 200.0], 1.0),
            (Kind::Track, [40.0, 40.0, 40.0], 1.2),
        ] {
            self.cover.clear();
            for (_, points) in lines.iter().filter(|l| l.0 == kind) {
                let n = points.len().max(2) - 1;
                for k in 0..points.len().saturating_sub(1) {
                    let share = k as f64 / n as f64;
                    let fade = if kind == Kind::Contour {
                        pow_1_25(share)
                    } else {
                        share
                    };
                    if kind == Kind::Track && (k / 2) % 2 == 1 {
                        continue;
                    }
                    self.cover.line(
                        points[k],
                        points[k + 1],
                        width,
                        ((1.0 - fade) * 255.0).round() as u8,
                    );
                }
            }
            let alpha = self.cover.alpha();
            self.put(&alpha, |_| colour);
        }
    }

    /// The covariance (xx, xy, yy) and count of the pixels about (`x`, `y`), `reach` each way, of
    /// the piece's own that `is` holds for.
    fn spread(
        &self,
        x: i64,
        y: i64,
        reach: i64,
        is: impl Fn(Rgb) -> bool,
    ) -> Option<(f64, f64, f64, f64)> {
        let (mut n, mut sx, mut sy, mut sxx, mut syy, mut sxy) = (0.0f64, 0.0, 0.0, 0.0, 0.0, 0.0);
        for wy in (y - reach).max(0)..=(y + reach).min(self.h as i64 - 1) {
            for wx in (x - reach).max(0)..=(x + reach).min(self.w as i64 - 1) {
                let i = wy as usize * self.w + wx as usize;
                if self.have[i] && is(self.src[i].map(|v| v as u8)) {
                    let (fx, fy) = ((wx - x) as f64, (wy - y) as f64);
                    n += 1.0;
                    sx += fx;
                    sy += fy;
                    sxx += fx * fx;
                    syy += fy * fy;
                    sxy += fx * fy;
                }
            }
        }
        (n > 0.0).then(|| {
            (
                sxx / n - (sx / n) * (sx / n),
                sxy / n - (sx / n) * (sy / n),
                syy / n - (sy / n) * (sy / n),
                n,
            )
        })
    }

    /// The pieces over the picture, fading in over `FADE` pixels from their cut edges.
    fn fade_pieces(&mut self) {
        let inside = self.inside_distance();
        for i in 0..self.w * self.h {
            if self.have[i] {
                let a = smooth(f64::from(inside[i]) / FADE) as f32;
                for k in 0..3 {
                    self.img[i][k] += (self.src[i][k] - self.img[i][k]) * a;
                }
            }
        }
    }

    /// The route, as the stage maps draw it: the glow as a tint over the land, the track's marks,
    /// the red line. Widths and colours go from the first piece's to the second's along the road.
    fn route(&mut self, path: &[(f64, f64)], along: &[f64], length: f64, style: &[RouteStyle; 2]) {
        let (w, h) = (self.w, self.h);
        let mix = |a: f64, b: f64, t: f64| a * (1.0 - t) + b * t;
        let share = |k: usize| smooth(along[k] / length);
        // The glow.
        self.cover.clear();
        for k in 0..path.len() - 1 {
            let width = mix(style[0].glow_width, style[1].glow_width, share(k)) * GLOW_SHARE;
            self.cover.line(path[k], path[k + 1], width, 255);
        }
        let glow = blur(w, h, &self.cover.alpha(), GLOW_BLUR);
        for i in 0..w * h {
            let a = (glow[i] * GLOW_GAIN).min(1.0) * GLOW_STRENGTH;
            if a > 0.0 {
                let t = smooth(f64::from(self.road_t[i])) as f32;
                for k in 0..3 {
                    let tint = style[0].tint[k] * (1.0 - t) + style[1].tint[k] * t;
                    self.img[i][k] += (self.img[i][k] * tint - self.img[i][k]) * a;
                }
            }
        }
        // The track's marks, at their spacing along the road.
        self.cover.clear();
        let mut at = 0.0;
        let mut k = 0;
        while at <= length && k + 1 < path.len() {
            while k + 2 < path.len() && along[k + 1] < at {
                k += 1;
            }
            let span = (along[k + 1] - along[k]).max(1e-9);
            let f = ((at - along[k]) / span).clamp(0.0, 1.0);
            let (x, y) = (
                path[k].0 + (path[k + 1].0 - path[k].0) * f,
                path[k].1 + (path[k + 1].1 - path[k].1) * f,
            );
            let piece = usize::from(at / length >= 0.5);
            let mark = &style[piece].marks.mark;
            let (ox, oy) = (
                ((x - MARK as f64 / 2.0) * SUPER as f64).floor() as i64,
                ((y - MARK as f64 / 2.0) * SUPER as f64).floor() as i64,
            );
            for cy in 0..MARK * SUPER {
                for cx in 0..MARK * SUPER {
                    let (u, v) = (
                        ((cx as f64 + 0.5) / SUPER as f64 - 0.5).clamp(0.0, (MARK - 1) as f64),
                        ((cy as f64 + 0.5) / SUPER as f64 - 0.5).clamp(0.0, (MARK - 1) as f64),
                    );
                    let (i0, j0) = (u.floor() as usize, v.floor() as usize);
                    let (i1, j1) = ((i0 + 1).min(MARK - 1), (j0 + 1).min(MARK - 1));
                    let (fu, fv) = (u - i0 as f64, v - j0 as f64);
                    let m = |i: usize, j: usize| f64::from(mark[j * MARK + i]);
                    let c = (m(i0, j0) * (1.0 - fu) + m(i1, j0) * fu) * (1.0 - fv)
                        + (m(i0, j1) * (1.0 - fu) + m(i1, j1) * fu) * fv;
                    self.cover
                        .dot(ox + cx as i64, oy + cy as i64, (c * 255.0).round() as u8);
                }
            }
            at += mix(
                style[0].marks.spacing,
                style[1].marks.spacing,
                smooth(at / length),
            );
        }
        let alpha = self.cover.alpha();
        let colours = [style[0].marks.colour, style[1].marks.colour];
        let road_t = self.road_t.clone();
        self.put(&alpha, |i| colours[usize::from(road_t[i] >= 0.5)]);
        // The red line.
        self.cover.clear();
        for k in 0..path.len() - 1 {
            let width = mix(style[0].red_width, style[1].red_width, share(k));
            self.cover.line(path[k], path[k + 1], width, 255);
        }
        let alpha = self.cover.alpha();
        let road_t = self.road_t.clone();
        self.put(&alpha, |i| {
            let t = smooth(f64::from(road_t[i])) as f32;
            [0, 1, 2].map(|c| style[0].red[c] * (1.0 - t) + style[1].red[c] * t)
        });
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The pixel of a made-up stage map at (`x`, `y`): open land, a wood, a red route along
    /// y = 179 with its yellow glow, a row of track marks along y = 150 seven pixels apart, and
    /// a grid of blue lines at x = 100 + 94.5 k and y = 100 + 94.5 k.
    pub(crate) fn map_pixel(x: i32, y: i32) -> Rgb {
        let on_grid = |v: i32, at: f64| {
            let k = ((f64::from(v) + 0.5 - at) / GRID_SPACING).round();
            (f64::from(v) + 0.5 - (at + k * GRID_SPACING)).abs() < 0.5
        };
        let mark = (0..40).any(|k| {
            let (cx, cy) = (70 + 7 * k, 150);
            (x - cx).abs() + (y - cy).abs() <= 1
        });
        if mark {
            [50, 50, 50]
        } else if (178..180).contains(&y) && (50..320).contains(&x) {
            [235, 60, 15]
        } else if (172..187).contains(&y) && (50..320).contains(&x) {
            [225, 215, 70]
        } else if on_grid(x, 100.5) || on_grid(y, 100.5) {
            [100, 140, 200]
        } else if (60..120).contains(&x) && (60..110).contains(&y) {
            [140, 175, 95]
        } else {
            [250, 245, 225]
        }
    }

    /// A piece of 240 x 240 pixels of the made-up map, `anchor` pixels in.
    pub(crate) fn piece(anchor: (f64, f64)) -> Piece {
        let side = 240;
        let rgb: Vec<Rgb> = (0..side * side)
            .map(|i| map_pixel((i % side) as i32 + 40, (i / side) as i32 + 60))
            .collect();
        Piece {
            w: side,
            h: side,
            have: vec![true; side * side],
            rgb,
            anchor,
            origin: (0, 0),
        }
    }

    /// The made-up piece as a stage's map: whole tiles from pixel (0, 0).
    pub(crate) fn region_of(piece: &Piece) -> super::super::stage_map::Region {
        let (w, h) = (piece.w / TILE, piece.h / TILE);
        let mut pixels = Vec::with_capacity(piece.w * piece.h);
        for ty in 0..h {
            for tx in 0..w {
                for j in 0..TILE {
                    for i in 0..TILE {
                        pixels.push(piece.rgb[(ty * TILE + j) * piece.w + tx * TILE + i]);
                    }
                }
            }
        }
        super::super::stage_map::Region {
            x0: 0,
            y0: 0,
            w,
            h,
            tiles: (0..w * h).map(Some).collect(),
            pixels,
        }
    }

    #[test]
    fn the_routes_look_is_measured_from_a_piece() {
        let from = piece((260.0 - 40.0, 179.0 - 60.0));
        let usual = Land::Standard {
            open: [0.0; 3],
            wood: [0.0; 3],
        };
        let open = usual.open_colour(&from).unwrap();
        let marks = from.measure_marks().unwrap();
        let style = from.measure_route(open, marks).unwrap();
        assert!((style.red_width - 2.0).abs() < 0.3, "{}", style.red_width);
        assert_eq!(style.red.map(|c| c as u8), [235, 60, 15]);
        assert!(
            (10.0..20.0).contains(&style.glow_width),
            "{}",
            style.glow_width
        );
        assert!((style.marks.spacing - 7.0).abs() < 0.01);
        assert!(style.tint.iter().all(|&t| (0.2..=1.0).contains(&t)));
        assert!(style.marks.mark.iter().copied().fold(0.0, f32::max) > 0.9);
        let grid = piece((220.0, 119.0)).measure_grid().unwrap();
        // Lines at x = 100.5 and 195 in the map: the strongest column of the piece, at its x - 40.
        let x = grid.x.unwrap();
        assert!((x - 60.0).abs() < 1.5 || (x - 155.0).abs() < 1.5, "{x}");
        assert!(grid.y.is_some());
    }

    #[test]
    fn a_road_is_drawn_the_same_every_time() {
        let from = piece((220.0, 119.0));
        let to = piece((20.0, 119.0));
        let path: Vec<(f64, f64)> = (0..=100)
            .map(|k| {
                (
                    f64::from(k) * 20.0,
                    crate::portable::sin(f64::from(k) * 0.1) * 100.0,
                )
            })
            .collect();
        let (region_from, region_to) = (region_of(&from), region_of(&to));
        // The pieces' checkpoints lie where the plan's first and last points are.
        let backdrops = [
            Backdrop {
                region: &region_from,
                shift: (-220, -119),
            },
            Backdrop {
                region: &region_to,
                shift: (169, -114),
            },
        ];
        let draw_it = |seed| {
            draw(&RoadSpec {
                path: &path,
                from: &from,
                to: &to,
                backdrops,
                treed: (0.2, 0.9),
                scale: 0.0945,
                seed,
                marks: None,
                sample: &[],
            })
            .unwrap()
        };
        let (a, b) = (draw_it(3), draw_it(3));
        assert_eq!(a.rgb, b.rgb);
        assert_eq!(a.path, b.path);
        assert_ne!(a.rgb, draw_it(4).rgb);
        assert_eq!((a.w % TILE, a.h % TILE), (0, 0));
        assert_eq!(a.rgb.len(), a.w * a.h);
        // The route is drawn red along the road: the path's middle is red.
        let (x, y) = a.path[a.path.len() / 2];
        let p = a.rgb[y.round() as usize * a.w + x.round() as usize];
        assert!(p[0] > 200 && p[1] < 120 && p[2] < 90, "{p:?}");
        // The path begins and ends at the pieces' checkpoints, where the backdrops put them.
        let to_rally = |p: (f64, f64)| (p.0 + a.origin.0 as f64, p.1 + a.origin.1 as f64);
        let near =
            |p: (f64, f64), q: (f64, f64)| (p.0 - q.0).abs() < 1e-9 && (p.1 - q.1).abs() < 1e-9;
        assert!(near(to_rally(a.path[0]), (0.0, 0.0)));
        assert!(near(to_rally(a.path[a.path.len() - 1]), (189.0, 5.0)));
        assert_eq!((a.origin.0 % 16, a.origin.1 % 16), (0, 0));
        assert_eq!(a.kept.len(), a.w / TILE * (a.h / TILE));
        // The tiles round the road are kept, the far corners of the picture are not.
        let tile_at = |p: (f64, f64)| (p.1 as usize / TILE) * (a.w / TILE) + p.0 as usize / TILE;
        assert_eq!(a.kept[tile_at(a.path[a.path.len() / 2])], Some(0.0));
        assert!(a.kept.iter().any(Option::is_none));
        // No input, no picture.
        assert!(
            draw(&RoadSpec {
                path: &path[..1],
                from: &from,
                to: &to,
                backdrops,
                treed: (0.0, 0.0),
                scale: 0.0945,
                seed: 1,
                marks: None,
                sample: &[],
            })
            .is_err()
        );
    }

    /// The usual land is told from the two pieces, but a road's picture is painted from the
    /// stages' maps round it, which may hold too little of a kind: that kind takes the pieces'
    /// colour, and the road still has its picture.
    #[test]
    fn a_road_whose_maps_hold_no_wood_takes_the_pieces_wood() {
        let from = piece((220.0, 119.0));
        let to = piece((20.0, 119.0));
        let wood = from.rgb[10 * from.w + 40];
        assert!(is_wood(wood));
        let without_wood = |p: &Piece| {
            let mut bare = p.clone();
            for c in &mut bare.rgb {
                if is_wood(*c) {
                    *c = [250, 245, 225];
                }
            }
            region_of(&bare)
        };
        let (region_from, region_to) = (without_wood(&from), without_wood(&to));
        let path: Vec<(f64, f64)> = (0..=100)
            .map(|k| {
                (
                    f64::from(k) * 20.0,
                    crate::portable::sin(f64::from(k) * 0.1) * 100.0,
                )
            })
            .collect();
        let land = Land::of([&from, &to], &[]).unwrap();
        assert_eq!(land.colour_of(1), wood.map(f32::from));
        let picture = draw(&RoadSpec {
            path: &path,
            from: &from,
            to: &to,
            backdrops: [
                Backdrop {
                    region: &region_from,
                    shift: (-220, -119),
                },
                Backdrop {
                    region: &region_to,
                    shift: (169, -114),
                },
            ],
            treed: (0.9, 0.9),
            scale: 0.0945,
            seed: 1,
            marks: None,
            sample: &[],
        });
        assert!(picture.is_ok(), "{:?}", picture.err());
    }

    #[test]
    fn a_piece_with_no_route_is_refused() {
        let mut bare = piece((220.0, 119.0));
        for p in &mut bare.rgb {
            if is_red(*p) || is_glow(*p) {
                *p = [250, 245, 225];
            }
        }
        let marks = bare.measure_marks().unwrap();
        assert!(bare.measure_route([250.0, 245.0, 225.0], marks).is_err());
    }

    /// A piece of yellowish-green land with a darker green wood in one corner.
    fn green_piece() -> Piece {
        let side = 100;
        let rgb = (0..side * side)
            .map(|i| {
                let (x, y) = (i % side, i / side);
                if x < 30 && y < 30 {
                    [130, 170, 90]
                } else {
                    [205, 215, 120]
                }
            })
            .collect();
        Piece {
            w: side,
            h: side,
            rgb,
            have: vec![true; side * side],
            anchor: (50.0, 50.0),
            origin: (0, 0),
        }
    }

    #[test]
    fn a_green_maps_land_is_measured() {
        let piece = green_piece();
        let Land::Measured { open, wood } = Land::of([&piece, &piece], &[]).unwrap() else {
            panic!("the standard land for a green map");
        };
        assert!((open[1] - 215.0).abs() < 2.0 && (wood[1] - 170.0).abs() < 2.0);
        let land = Land::Measured { open, wood };
        assert_eq!(land.class([205, 215, 120]), Some(1));
        assert_eq!(land.class([130, 170, 90]), Some(2));
        assert_eq!(land.class([20, 20, 20]), None);
        // The usual cream-and-green map keeps the usual tests.
        let usual = Piece {
            rgb: (0..100 * 100)
                .map(|i| {
                    if i % 100 < 50 {
                        [250, 245, 225]
                    } else {
                        [150, 200, 90]
                    }
                })
                .collect(),
            ..green_piece()
        };
        let Land::Standard { open, wood } = Land::of([&usual, &usual], &[]).unwrap() else {
            panic!("a measured land for the usual map");
        };
        assert_eq!((open, wood), ([250.0, 245.0, 225.0], [150.0, 200.0, 90.0]));
    }

    #[test]
    fn a_piece_with_no_marks_takes_the_others() {
        let with = piece((260.0 - 40.0, 179.0 - 60.0));
        assert!(with.measure_marks().is_some());
        let mut without = piece((220.0, 119.0));
        for p in &mut without.rgb {
            if p.iter().all(|&c| c < 115) {
                *p = [250, 245, 225];
            }
        }
        assert!(without.measure_marks().is_none());
    }
}
