//! The stage's map painted: the surfaces in the colours of the game's paper maps with soft edges,
//! contour lines from the ground's heights, the water, the side roads and the route over them,
//! every edge anti-aliased.
//!
//! The picture is drawn at several times its size and averaged down in linear light, so a line or
//! a face's edge at any angle has its pixels in between, not steps; the colours of the land are
//! also blurred a little before the lines go on.

use super::map_terrain::{BOLD_EVERY, Terrain, iso_curves};
use super::top_view::{LAND, Material, Patch, Raster, View};

/// The most pixels the picture drawn large may have, which bounds how much it is enlarged.
const MOST_PIXELS: usize = 40_000_000;
/// The most it is enlarged each way.
const MOST_SUPERSAMPLE: usize = 4;
/// The contour lines' colours (a thin brown, and a bolder one every fifth) and their radii in
/// pixels of the picture at the scale of its lines.
const CONTOUR: [u8; 3] = [186, 128, 78];
const CONTOUR_BOLD: [u8; 3] = [160, 98, 52];
const CONTOUR_RADIUS: f64 = 0.3;
const CONTOUR_BOLD_RADIUS: f64 = 0.5;
/// The faint blue grid over the land.
const GRID_COLOUR: [u8; 3] = [200, 218, 214];
/// How far the land's colours are blurred, in pixels of the picture.
const BLUR: f64 = 2.0;
/// How far the water's coverage is blurred before its shore is taken, in pixels of the picture:
/// the shore is smooth at any size of the faces under it.
const WATER_SIGMA: f64 = 8.0;
/// How many times the shore's corners are cut so that it is an organic curve.
const SHORE_ROUNDING: usize = 2;
/// The water's shore line: a darker blue, and its radius in pixels of the picture at the scale
/// of its lines.
const SHORE: [u8; 3] = [92, 146, 196];
const SHORE_RADIUS: f64 = 0.4;

/// A grid over the picture: a line at every `every` pixels of the map, the picture's top left being
/// `shift` pixels into the map.
#[derive(Clone, Copy, Debug)]
pub struct GridLines {
    pub shift: [usize; 2],
    pub every: usize,
}

/// What the map shows (stage places in metres).
pub struct Subject<'a> {
    pub patches: &'a [Patch],
    pub roads: &'a [Vec<[f64; 2]>],
    pub route: &'a [[f64; 2]],
}

/// How much the picture is enlarged while it is drawn.
fn supersample(size: [usize; 2]) -> usize {
    let mut factor = MOST_SUPERSAMPLE;
    while factor > 1 && size[0] * size[1] * factor * factor > MOST_PIXELS {
        factor -= 1;
    }
    factor
}

/// The map in a picture of `size` pixels seen through `view`. `line_scale` widens the lines (a map
/// that is shrunk later); `grid` puts the faint grid over the land.
pub fn paint(
    size: [usize; 2],
    view: &View,
    subject: &Subject,
    line_scale: f64,
    grid: Option<GridLines>,
) -> Raster {
    let ss = supersample(size);
    let big = View {
        origin: [view.origin[0] * ss as f64, view.origin[1] * ss as f64],
        scale: view.scale * ss as f64,
    };
    let low = [
        -view.origin[0] / view.scale,
        (view.origin[1] - size[1] as f64) / view.scale,
    ];
    let high = [
        (size[0] as f64 - view.origin[0]) / view.scale,
        view.origin[1] / view.scale,
    ];
    let terrain = Terrain::build(subject.patches, low, high, 1.0 / view.scale);
    let mut raster = Raster::filled([size[0] * ss, size[1] * ss], LAND);
    raster.line_scale = line_scale * ss as f64;
    raster.step = ss as f64 * 0.25;
    background(&mut raster, &big, &terrain, low, high);
    raster.patches_where(&big, subject.patches, |m| m != Material::Water);
    raster.blur((BLUR * ss as f64).round() as usize);
    if let Some(g) = grid {
        grid_lines(&mut raster, g, ss);
    }
    contours(&mut raster, &big, &terrain, line_scale * ss as f64);
    water(
        &mut raster,
        &big,
        &terrain,
        view.scale,
        line_scale * ss as f64,
    );
    raster.roads(&big, subject.roads);
    raster.route(&big, subject.route);
    raster.downsample(ss)
}

/// The land's colours from the terrain's grid, nearest cell, over the whole picture.
fn background(raster: &mut Raster, view: &View, terrain: &Terrain, low: [f64; 2], high: [f64; 2]) {
    let [w, h] = raster.size;
    let [cols, rows] = terrain.size;
    for y in 0..h {
        let z = high[1] - (y as f64 + 0.5) / view.scale;
        let row = (((z - low[1]) / terrain.cell).floor().max(0.0) as usize).min(rows - 1);
        for x in 0..w {
            let at = low[0] + (x as f64 + 0.5) / view.scale;
            let col = (((at - low[0]) / terrain.cell).floor().max(0.0) as usize).min(cols - 1);
            raster.rgb[y * w + x] = terrain.colour[row * cols + col];
        }
    }
}

/// The water as smooth areas: the coverage of the water faces is blurred and the shore is where it
/// crosses a half. Each pixel is filled by its distance from the shore, so the edge is anti-aliased
/// whatever its angle, and a thin darker line follows the shore.
fn water(raster: &mut Raster, view: &View, terrain: &Terrain, display_scale: f64, line_scale: f64) {
    if !terrain.water.iter().any(|&c| c > 0.0) {
        return;
    }
    let sigma = (WATER_SIGMA / (terrain.cell * display_scale)).max(0.8);
    let field = terrain.smoothed_water(sigma);
    let [cols, rows] = terrain.size;
    let at = |i: i64, j: i64| {
        field[j.clamp(0, rows as i64 - 1) as usize * cols + i.clamp(0, cols as i64 - 1) as usize]
    };
    // The field's bilinear value at a node place.
    let sample = |u: f64, v: f64| {
        let (i, j) = (u.floor(), v.floor());
        let (fx, fy) = (u - i, v - j);
        let (i, j) = (i as i64, j as i64);
        let low = at(i, j) * (1.0 - fx) + at(i + 1, j) * fx;
        let high = at(i, j + 1) * (1.0 - fx) + at(i + 1, j + 1) * fx;
        low * (1.0 - fy) + high * fy
    };
    let [w, h] = raster.size;
    // A pixel's step in nodes.
    let step = 1.0 / (view.scale * terrain.cell);
    let colour = Material::Water.colour();
    for y in 0..h {
        let z = (view.origin[1] - (y as f64 + 0.5)) / view.scale;
        let v = (z - terrain.low[1]) / terrain.cell - 0.5;
        for x in 0..w {
            let place = (x as f64 + 0.5 - view.origin[0]) / view.scale;
            let u = (place - terrain.low[0]) / terrain.cell - 0.5;
            let value = sample(u, v);
            if value < 0.02 {
                continue;
            }
            let (gx, gy) = (
                (sample(u + step, v) - sample(u - step, v)) / (2.0 * step),
                (sample(u, v + step) - sample(u, v - step)) / (2.0 * step),
            );
            // The distance to the shore in pixels (positive inside the water).
            let slope = (gx * gx + gy * gy).sqrt() * step;
            let inside = if slope > 1e-9 {
                (value - 0.5) / slope
            } else if value >= 0.5 {
                1.0
            } else {
                -1.0
            };
            let cover = (inside + 0.5).clamp(0.0, 1.0);
            if cover > 0.0 {
                raster.tint(x, y, colour, cover);
            }
        }
    }
    let pixel = |node: [f64; 2]| view.pixel(terrain.place(node));
    for curve in iso_curves(&field, terrain.size, 0.5, SHORE_ROUNDING) {
        for pair in curve.windows(2) {
            raster.capsule(
                pixel(pair[0]),
                pixel(pair[1]),
                SHORE_RADIUS * line_scale,
                SHORE,
            );
        }
    }
}

fn grid_lines(raster: &mut Raster, grid: GridLines, ss: usize) {
    let [w, h] = raster.size;
    for y in 0..h {
        for x in 0..w {
            let (gx, gy) = (x / ss + grid.shift[0], y / ss + grid.shift[1]);
            if gx % grid.every == 0 || gy % grid.every == 0 {
                raster.rgb[y * w + x] = GRID_COLOUR;
            }
        }
    }
}

/// The contour lines of the terrain drawn thin and brown, every fifth bolder.
fn contours(raster: &mut Raster, view: &View, terrain: &Terrain, line_scale: f64) {
    let Some((_, lines)) = terrain.contours() else {
        return;
    };
    let pixel = |node: [f64; 2]| {
        let place = terrain.place(node);
        view.pixel(place)
    };
    for bold in [false, true] {
        for (level, [a, b]) in &lines {
            if (level.rem_euclid(BOLD_EVERY) == 0) != bold {
                continue;
            }
            let (colour, radius) = if bold {
                (CONTOUR_BOLD, CONTOUR_BOLD_RADIUS)
            } else {
                (CONTOUR, CONTOUR_RADIUS)
            };
            raster.capsule(pixel(*a), pixel(*b), radius * line_scale, colour);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat_patch(material: Material) -> Patch {
        Patch {
            corners: [
                [-300.0, -300.0],
                [300.0, -300.0],
                [-300.0, 300.0],
                [300.0, 300.0],
            ],
            count: 4,
            material,
            height: 0.0,
            heights: [0.0; 4],
        }
    }

    fn sloped(material: Material) -> Patch {
        let mut p = flat_patch(material);
        p.heights = [0.0, 0.0, 120.0, 120.0];
        p
    }

    fn view(size: [usize; 2]) -> View {
        View {
            origin: [size[0] as f64 / 2.0, size[1] as f64 / 2.0],
            scale: 0.1,
        }
    }

    #[test]
    fn a_diagonal_line_has_pixels_in_between() {
        let size = [64, 64];
        let route = [[-250.0, -250.0], [250.0, 120.0]];
        let raster = paint(
            size,
            &view(size),
            &Subject {
                patches: &[flat_patch(Material::Grass)],
                roads: &[],
                route: &route,
            },
            1.0,
            None,
        );
        // Along a column the line crosses, the redness rises and falls through intermediate values.
        let mut seen_between = 0;
        for x in 10..50 {
            let reds: Vec<i32> = (0..size[1])
                .map(|y| {
                    let c = raster.rgb[y * size[0] + x];
                    i32::from(c[0]) - i32::from(c[1])
                })
                .collect();
            let (low, high) = (
                reds.iter().copied().min().unwrap(),
                reds.iter().copied().max().unwrap(),
            );
            seen_between += reds
                .iter()
                .filter(|&&r| r > low + (high - low) / 6 && r < high - (high - low) / 6)
                .count();
        }
        assert!(seen_between > 40, "{seen_between} in-between pixels");
    }

    #[test]
    fn grass_is_green_and_snow_is_white_and_no_ground_is_paper() {
        let size = [32, 32];
        let none = paint(
            size,
            &view(size),
            &Subject {
                patches: &[],
                roads: &[],
                route: &[],
            },
            1.0,
            None,
        );
        assert_eq!(none.rgb[16 * 32 + 16], LAND);
        let grass = paint(
            size,
            &view(size),
            &Subject {
                patches: &[flat_patch(Material::Grass)],
                roads: &[],
                route: &[],
            },
            1.0,
            None,
        );
        assert_eq!(grass.rgb[16 * 32 + 16], Material::Grass.colour());
        let snow = paint(
            size,
            &view(size),
            &Subject {
                patches: &[flat_patch(Material::Snow)],
                roads: &[],
                route: &[],
            },
            1.0,
            None,
        );
        assert_eq!(snow.rgb[16 * 32 + 16], Material::Snow.colour());
    }

    #[test]
    fn a_slope_has_contour_lines_and_a_lake_hides_them() {
        let size = [96, 96];
        let slope = sloped(Material::Grass);
        let with = paint(
            size,
            &view(size),
            &Subject {
                patches: &[slope],
                roads: &[],
                route: &[],
            },
            1.0,
            None,
        );
        let marks = with
            .rgb
            .iter()
            .filter(|c| c[2] + 20 < Material::Grass.colour()[2])
            .count();
        assert!(marks > 100, "{marks} contour pixels");
        let lake = flat_patch(Material::Water);
        let under = paint(
            size,
            &view(size),
            &Subject {
                patches: &[slope, lake],
                roads: &[],
                route: &[],
            },
            1.0,
            None,
        );
        assert!(under.rgb[48 * 96 + 48] == Material::Water.colour());
    }

    /// A picture of a lake (its first `count` corners) on grass, and how much of each pixel is water
    /// (the darker shore line counts as water).
    fn lake_picture(corners: [[f64; 2]; 4], count: usize) -> (usize, Vec<f64>) {
        let size = [160, 160];
        let mut ground = flat_patch(Material::Grass);
        ground.corners = [
            [-1000.0, -1000.0],
            [1000.0, -1000.0],
            [-1000.0, 1000.0],
            [1000.0, 1000.0],
        ];
        let mut lake = flat_patch(Material::Water);
        lake.corners = corners;
        lake.count = count;
        let raster = paint(
            size,
            &view(size),
            &Subject {
                patches: &[ground, lake],
                roads: &[],
                route: &[],
            },
            1.0,
            None,
        );
        let (grass, water) = (Material::Grass.colour(), Material::Water.colour());
        let cover = raster
            .rgb
            .iter()
            .map(|c| {
                ((f64::from(grass[0]) - f64::from(c[0])) / f64::from(grass[0] - water[0]))
                    .clamp(0.0, 1.0)
            })
            .collect();
        (size[0], cover)
    }

    #[test]
    fn a_lakes_diagonal_shore_has_no_stair_steps() {
        let (width, cover) = lake_picture(
            [
                [-700.0, -700.0],
                [700.0, -700.0],
                [700.0, 700.0],
                [0.0, 0.0],
            ],
            3,
        );
        // How much of each row is water: the shore moves one pixel a row, so the coverage rises
        // steadily, with no jumps of a step.
        let rows: Vec<f64> = cover.chunks(width).map(|r| r.iter().sum()).collect();
        for y in 60..100 {
            let rise = rows[y + 1] - rows[y];
            assert!(
                (rise - (rows[y] - rows[y - 1])).abs() < 0.25 && (0.5..1.5).contains(&rise.abs()),
                "row {y}: {rows:?}"
            );
        }
    }

    #[test]
    fn a_square_lakes_corners_are_rounded() {
        let (width, cover) = lake_picture(
            [
                [-500.0, -500.0],
                [500.0, -500.0],
                [-500.0, 500.0],
                [500.0, 500.0],
            ],
            4,
        );
        // The lake is pixels 30 to 130 each way. A pixel two pixels in from a corner along its
        // diagonal is land (a corner rounded by a radius of 5 pixels or more), the middle of a
        // side and the middle of the lake are water.
        assert!(cover[32 * width + 32] < 0.5, "{}", cover[32 * width + 32]);
        assert!(cover[128 * width + 128] < 0.5);
        assert!(cover[80 * width + 32] > 0.5 && cover[80 * width + 80] > 0.99);
    }
}
