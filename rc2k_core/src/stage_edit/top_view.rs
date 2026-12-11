//! A stage seen from above in the way the game's own stage maps are drawn: the land and the water
//! under the roads, the side roads thin and orange, and the route over them red with a yellow glow.
//! It is the one picture both the stage's route map (the race's minimap) and its menu picture (the
//! stage page's map) are made from; each fits it to its own frame.
//!
//! The pure parts are here: which colour a surface is, the raster the faces and the lines are
//! drawn into, and the road styles.

use super::route_map::MapFrame;

/// What the ground is made of, seen from above.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Grass,
    Rough,
    Gravel,
    Mud,
    Snow,
    Ice,
    Dust,
    Water,
    /// Tarmac that is not a road (a car park, a town's ground).
    Tarmac,
    /// A surface the road has (tarmac, gravel, dust, cattle grid): not drawn by its faces (a road is
    /// drawn from its line, in the style of the game's maps).
    Road,
    /// A ground the surface byte does not name.
    Other,
}

impl Material {
    /// The material of a texture's surface kind (`stage_edit::describe::SURFACE_NAMES`). The road
    /// kinds are told from the ground's by the face, not here: a gravel face is a road when it is
    /// driven on and ground when it is not, which `is_road` says.
    pub fn of_surface(kind: u8, is_road: bool) -> Self {
        match kind & 0xF {
            1 | 10 if is_road => Self::Road,
            1 | 10 => Self::Tarmac,
            2 if is_road => Self::Road,
            6 if is_road => Self::Road,
            2 => Self::Gravel,
            3 => Self::Mud,
            4 | 11 | 12 => Self::Snow,
            5 => Self::Water,
            6 => Self::Dust,
            7 => Self::Grass,
            8 => Self::Rough,
            9 => Self::Ice,
            _ => Self::Other,
        }
    }

    /// The colour of the surface on the map, as the game's own minimaps draw it: pale green
    /// grass, a yellower green for rough ground, buff gravel and dust, brown mud, white snow,
    /// blue water and grey town ground.
    pub fn colour(self) -> [u8; 3] {
        match self {
            Self::Grass | Self::Road | Self::Other => GRASS,
            Self::Rough => [214, 224, 162],
            Self::Gravel => [226, 212, 170],
            Self::Mud => [176, 148, 108],
            Self::Snow => [250, 250, 246],
            Self::Ice => [214, 232, 242],
            Self::Dust => [232, 218, 176],
            Self::Water => [150, 192, 226],
            Self::Tarmac => [208, 206, 198],
        }
    }

    /// The order the materials are drawn in: the land, the water over it, the road faces last.
    fn rank(self) -> u8 {
        match self {
            Self::Water => 1,
            Self::Road => 2,
            _ => 0,
        }
    }
}

/// A face of the stage seen from above: three or four corners (x, z in metres, round the face),
/// what it is made of, and how high it is (of two faces of a kind the higher is drawn over).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patch {
    pub corners: [[f64; 2]; 4],
    pub count: usize,
    pub material: Material,
    pub height: f64,
    /// How high each corner is, in metres (the height field the contours come from).
    pub heights: [f64; 4],
}

/// Which pixel a place of the stage is: x along x, z up the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub origin: [f64; 2],
    pub scale: f64,
}

impl View {
    pub fn pixel(&self, at: [f64; 2]) -> [f64; 2] {
        [
            self.origin[0] + at[0] * self.scale,
            self.origin[1] - at[1] * self.scale,
        ]
    }

    /// The view of a map's frame (`route_map::SCALE` pixels a metre), its picture's top left at
    /// `shift` pixels of the frame's.
    pub fn of_frame(frame: &MapFrame, shift: [f64; 2]) -> Self {
        Self {
            origin: [frame.origin[0] - shift[0], frame.origin[1] - shift[1]],
            scale: super::route_map::SCALE,
        }
    }
}

/// How a line is drawn: an optional glow under it (colour, pixels past the edge, opacity 0 to 255),
/// then its edge and its body, each a disc radius in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoadStyle {
    pub glow: Option<([u8; 3], f64, u8)>,
    pub edge: [u8; 3],
    pub edge_radius: f64,
    pub body: [u8; 3],
    pub body_radius: f64,
}

/// The route: red, with a yellow glow, as the game's stage maps draw theirs.
pub const ROUTE: RoadStyle = RoadStyle {
    glow: Some(([255, 238, 70], 1.4, 64)),
    edge: [176, 14, 12],
    edge_radius: 1.3,
    body: [240, 28, 24],
    body_radius: 0.8,
};

/// The side roads: yellow with a black casing, as the game's maps draw their roads.
pub const SIDE_ROAD: RoadStyle = RoadStyle {
    glow: None,
    edge: [24, 24, 24],
    edge_radius: 1.6,
    body: [252, 226, 56],
    body_radius: 0.6,
};

/// The colour of the land where the stage has none: the paper of the game's maps.
pub const LAND: [u8; 3] = [228, 234, 190];
/// Open grass, the pale green of the game's maps.
pub const GRASS: [u8; 3] = [204, 224, 160];

/// A picture of `size` pixels being drawn into: its colours, and where a face or a line has been
/// drawn (what the menu picture keeps and fades the rest of).
#[derive(Clone, Debug)]
pub struct Raster {
    pub size: [usize; 2],
    pub rgb: Vec<[u8; 3]>,
    pub covered: Vec<bool>,
    /// How much wider than the styles say lines are drawn (a map that is shrunk to the page).
    pub line_scale: f64,
    /// How far apart the stamps of a line are, in pixels.
    pub step: f64,
}

impl Raster {
    pub fn filled(size: [usize; 2], colour: [u8; 3]) -> Self {
        Self {
            size,
            rgb: vec![colour; size[0] * size[1]],
            covered: vec![false; size[0] * size[1]],
            line_scale: 1.0,
            step: STEP,
        }
    }

    /// A pixel mixed with `colour` by `opacity` of 255.
    fn mix(&mut self, x: usize, y: usize, colour: [u8; 3], opacity: u8) {
        let at = y * self.size[0] + x;
        let under = self.rgb[at];
        let o = u32::from(opacity);
        for k in 0..3 {
            self.rgb[at][k] =
                ((u32::from(under[k]) * (255 - o) + u32::from(colour[k]) * o + 127) / 255) as u8;
        }
    }

    /// A pixel mixed with `colour` by `cover` of 1.
    pub fn tint(&mut self, x: usize, y: usize, colour: [u8; 3], cover: f64) {
        self.mix(x, y, colour, (cover.clamp(0.0, 1.0) * 255.0).round() as u8);
        self.covered[y * self.size[0] + x] = true;
    }

    /// A disc of `radius` pixels at the pixel place `at`, mixed in by `opacity`.
    pub fn disc(&mut self, at: [f64; 2], radius: f64, colour: [u8; 3], opacity: u8) {
        if self.size[0] == 0 || self.size[1] == 0 {
            return;
        }
        let low = |v: f64| (v.floor().max(0.0)) as usize;
        let (x0, y0) = (low(at[0] - radius), low(at[1] - radius));
        let x1 = ((at[0] + radius).ceil().max(0.0) as usize).min(self.size[0] - 1);
        let y1 = ((at[1] + radius).ceil().max(0.0) as usize).min(self.size[1] - 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (dx, dy) = (x as f64 + 0.5 - at[0], y as f64 + 0.5 - at[1]);
                if dx * dx + dy * dy <= radius * radius {
                    self.mix(x, y, colour, opacity);
                    if opacity == 255 {
                        self.covered[y * self.size[0] + x] = true;
                    }
                }
            }
        }
    }

    /// The pixel that holds the pixel place `at`, set to `colour`.
    fn dot(&mut self, at: [f64; 2], colour: [u8; 3]) {
        if at[0] < 0.0 || at[1] < 0.0 {
            return;
        }
        let (x, y) = (at[0] as usize, at[1] as usize);
        if x < self.size[0] && y < self.size[1] {
            let n = y * self.size[0] + x;
            self.rgb[n] = colour;
            self.covered[n] = true;
        }
    }

    /// A triangle of pixel places filled with `colour`: the pixels whose centres it holds.
    pub fn triangle(&mut self, a: [f64; 2], b: [f64; 2], c: [f64; 2], colour: [u8; 3]) {
        if self.size[0] == 0 || self.size[1] == 0 {
            return;
        }
        let low = [a[0].min(b[0]).min(c[0]), a[1].min(b[1]).min(c[1])];
        let high = [a[0].max(b[0]).max(c[0]), a[1].max(b[1]).max(c[1])];
        if high[0] < 0.0 || high[1] < 0.0 {
            return;
        }
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area == 0.0 {
            return;
        }
        let (x0, y0) = (
            low[0].floor().max(0.0) as usize,
            low[1].floor().max(0.0) as usize,
        );
        let x1 = (high[0].ceil() as usize).min(self.size[0] - 1);
        let y1 = (high[1].ceil() as usize).min(self.size[1] - 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let p = [x as f64 + 0.5, y as f64 + 0.5];
                let edge = |u: [f64; 2], v: [f64; 2]| {
                    ((v[0] - u[0]) * (p[1] - u[1]) - (v[1] - u[1]) * (p[0] - u[0])) / area
                };
                if edge(a, b) >= 0.0 && edge(b, c) >= 0.0 && edge(c, a) >= 0.0 {
                    let at = y * self.size[0] + x;
                    self.rgb[at] = colour;
                    self.covered[at] = true;
                }
            }
        }
    }

    /// A line of pixel places stamped with discs every half pixel. Only the part of a segment that
    /// can reach the raster is walked: a segment kilometres past it costs what its visible part does.
    fn stamp(&mut self, path: &[[f64; 2]], radius: f64, colour: [u8; 3], opacity: u8) {
        let size = [self.size[0] as f64, self.size[1] as f64];
        for pair in path.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
            if !length.is_finite() {
                continue;
            }
            let Some((from, to)) = visible_span(a, b, size, radius + 1.0) else {
                continue;
            };
            // The discs are where they would be along the whole segment, `n` steps of it.
            let n = ((length / self.step).ceil() as usize).max(1);
            let first = (from * n as f64).floor() as usize;
            let last = ((to * n as f64).ceil() as usize).min(n - 1);
            for k in first..=last {
                let t = k as f64 / n as f64;
                self.disc(
                    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t],
                    radius,
                    colour,
                    opacity,
                );
            }
        }
        if let [only] = path {
            self.disc(*only, radius, colour, opacity);
        } else if let Some(&last) = path.last() {
            self.disc(last, radius, colour, opacity);
        }
    }

    /// The lines of `paths` (pixel places) drawn in `style`: every line's glow, then every edge,
    /// then every body, so that lines that cross have no edge over another's body.
    pub fn lines(&mut self, paths: &[Vec<[f64; 2]>], style: &RoadStyle) {
        let k = self.line_scale;
        if let Some((colour, past, opacity)) = style.glow {
            for path in paths {
                self.stamp(path, (style.edge_radius + past) * k, colour, opacity);
            }
        }
        for path in paths {
            self.stamp(path, style.edge_radius * k, style.edge, 255);
        }
        for path in paths {
            self.stamp(path, style.body_radius * k, style.body, 255);
        }
    }

    /// The patches, land first and the road faces last, each a filled face (a face smaller than a
    /// pixel is still marked, so a road narrower than a pixel is a line of dots).
    pub fn patches(&mut self, view: &View, patches: &[Patch]) {
        self.patches_where(view, patches, |_| true);
    }

    /// The patches whose material `keep` says yes to, drawn as `patches` does.
    pub fn patches_where(
        &mut self,
        view: &View,
        patches: &[Patch],
        keep: impl Fn(Material) -> bool,
    ) {
        let mut order: Vec<&Patch> = patches.iter().collect();
        order.sort_by(|a, b| {
            a.material
                .rank()
                .cmp(&b.material.rank())
                .then(a.height.total_cmp(&b.height))
        });
        for patch in order
            .into_iter()
            .filter(|p| p.material != Material::Road && keep(p.material))
        {
            let c: Vec<[f64; 2]> = patch.corners[..patch.count]
                .iter()
                .map(|&p| view.pixel(p))
                .collect();
            let colour = patch.material.colour();
            match c[..] {
                [a, b, d] => self.triangle(a, b, d, colour),
                // A quad's corners are in a Z: round it they are 0, 1, 3, 2.
                [a, b, d, e] => {
                    self.triangle(a, b, e, colour);
                    self.triangle(a, e, d, colour);
                }
                _ => continue,
            }
            // A face smaller than a pixel holds no pixel's centre: its corners and middle are set
            // so that a stage of many small faces is not left bare.
            let middle = [
                c.iter().map(|p| p[0]).sum::<f64>() / c.len() as f64,
                c.iter().map(|p| p[1]).sum::<f64>() / c.len() as f64,
            ];
            for &p in c.iter().chain(std::iter::once(&middle)) {
                self.dot(p, colour);
            }
        }
    }

    /// A capsule (the pixels within `radius` of the segment `a` to `b`, round at both ends) filled
    /// with `colour`.
    pub fn capsule(&mut self, a: [f64; 2], b: [f64; 2], radius: f64, colour: [u8; 3]) {
        if self.size[0] == 0 || self.size[1] == 0 {
            return;
        }
        let low = |v: f64| v.floor().max(0.0) as usize;
        let (x0, y0) = (low(a[0].min(b[0]) - radius), low(a[1].min(b[1]) - radius));
        let x1 = ((a[0].max(b[0]) + radius).ceil().max(0.0) as usize).min(self.size[0] - 1);
        let y1 = ((a[1].max(b[1]) + radius).ceil().max(0.0) as usize).min(self.size[1] - 1);
        let along = [b[0] - a[0], b[1] - a[1]];
        let length2 = along[0] * along[0] + along[1] * along[1];
        for y in y0..=y1 {
            for x in x0..=x1 {
                let p = [x as f64 + 0.5 - a[0], y as f64 + 0.5 - a[1]];
                let t = if length2 > 0.0 {
                    ((p[0] * along[0] + p[1] * along[1]) / length2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let (dx, dy) = (p[0] - along[0] * t, p[1] - along[1] * t);
                if dx * dx + dy * dy <= radius * radius {
                    let at = y * self.size[0] + x;
                    self.rgb[at] = colour;
                    self.covered[at] = true;
                }
            }
        }
    }

    /// The picture blurred by a box of `radius` pixels each way (twice over, so the soft edge
    /// is bell-shaped): the colours of the land run into each other as a printed map's do.
    pub fn blur(&mut self, radius: usize) {
        let [w, h] = self.size;
        if radius == 0 || w == 0 || h == 0 {
            return;
        }
        for _ in 0..2 {
            let mut line: Vec<[u8; 3]> = Vec::new();
            for y in 0..h {
                line.clear();
                line.extend_from_slice(&self.rgb[y * w..(y + 1) * w]);
                box_row(&line, &mut self.rgb[y * w..(y + 1) * w], radius, w);
            }
            let mut column: Vec<[u8; 3]> = vec![[0; 3]; h];
            let mut out: Vec<[u8; 3]> = vec![[0; 3]; h];
            for x in 0..w {
                for y in 0..h {
                    column[y] = self.rgb[y * w + x];
                }
                box_row(&column, &mut out, radius, h);
                for y in 0..h {
                    self.rgb[y * w + x] = out[y];
                }
            }
        }
    }

    /// The picture shrunk by `factor` each way: every pixel the average of its block, in linear
    /// light so that a thin line's edge pixels are as light as the line's coverage says.
    pub fn downsample(&self, factor: usize) -> Raster {
        let size = [self.size[0] / factor, self.size[1] / factor];
        let mut out = Raster::filled(size, [0; 3]);
        out.line_scale = self.line_scale;
        let table = linear_table();
        let weight = 1.0 / (factor * factor) as f32;
        for y in 0..size[1] {
            for x in 0..size[0] {
                let mut sum = [0.0f32; 3];
                let mut covered = false;
                for sy in 0..factor {
                    let row = (y * factor + sy) * self.size[0] + x * factor;
                    for sx in 0..factor {
                        let c = self.rgb[row + sx];
                        for k in 0..3 {
                            sum[k] += table[usize::from(c[k])];
                        }
                        covered |= self.covered[row + sx];
                    }
                }
                let at = y * size[0] + x;
                out.rgb[at] = [
                    encode(sum[0] * weight),
                    encode(sum[1] * weight),
                    encode(sum[2] * weight),
                ];
                out.covered[at] = covered;
            }
        }
        out
    }

    /// The roads (stage places) drawn in the `SIDE_ROAD` style.
    pub fn roads(&mut self, view: &View, roads: &[Vec<[f64; 2]>]) {
        let paths: Vec<Vec<[f64; 2]>> = roads
            .iter()
            .map(|r| r.iter().map(|&p| view.pixel(p)).collect())
            .collect();
        self.lines(&paths, &SIDE_ROAD);
    }

    /// The route (stage places) drawn over everything in the `ROUTE` style.
    pub fn route(&mut self, view: &View, route: &[[f64; 2]]) {
        let path: Vec<[f64; 2]> = route.iter().map(|&p| view.pixel(p)).collect();
        self.lines(&[path], &ROUTE);
    }
}

/// `src` averaged over a window of `radius` either side (the edges repeat), into `out`.
fn box_row(src: &[[u8; 3]], out: &mut [[u8; 3]], radius: usize, n: usize) {
    let r = radius as i64;
    let width = (2 * r + 1) as u32;
    let at = |i: i64| src[i.clamp(0, n as i64 - 1) as usize];
    let mut sum = [0u32; 3];
    for i in -r..=r {
        let c = at(i);
        for k in 0..3 {
            sum[k] += u32::from(c[k]);
        }
    }
    for i in 0..n as i64 {
        for k in 0..3 {
            out[i as usize][k] = ((sum[k] + width / 2) / width) as u8;
        }
        let (gone, come) = (at(i - r), at(i + r + 1));
        for k in 0..3 {
            sum[k] = sum[k] + u32::from(come[k]) - u32::from(gone[k]);
        }
    }
}

/// An sRGB byte's linear light.
fn linear_table() -> &'static [f32; 256] {
    static TABLE: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|n| {
            let c = n as f32 / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                crate::math::portable::powf((c + 0.055) / 1.055, 2.4)
            }
        })
    })
}

/// A linear light as an sRGB byte.
fn encode(linear: f32) -> u8 {
    let l = linear.clamp(0.0, 1.0);
    let c = if l <= 0.003_130_8 {
        l * 12.92
    } else {
        1.055 * crate::math::portable::powf(l, 1.0 / 2.4) - 0.055
    };
    (c * 255.0 + 0.5) as u8
}

/// How far apart the stamps of a line are, in pixels.
const STEP: f64 = 0.5;

/// The part of the segment `a` to `b` (as the shares 0 to 1 of its length) that lies within `pad`
/// pixels of a raster of `size`, or none when no part does.
fn visible_span(a: [f64; 2], b: [f64; 2], size: [f64; 2], pad: f64) -> Option<(f64, f64)> {
    let (mut from, mut to) = (0.0_f64, 1.0_f64);
    for axis in 0..2 {
        let (low, high) = (-pad, size[axis] + pad);
        let d = b[axis] - a[axis];
        if d == 0.0 {
            if a[axis] < low || a[axis] > high {
                return None;
            }
            continue;
        }
        let (t0, t1) = ((low - a[axis]) / d, (high - a[axis]) / d);
        from = from.max(t0.min(t1));
        to = to.min(t0.max(t1));
    }
    (from <= to).then_some((from, to))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patch(corners: [[f64; 2]; 4], count: usize, material: Material) -> Patch {
        Patch {
            corners,
            count,
            material,
            height: 0.0,
            heights: [0.0; 4],
        }
    }

    const VIEW: View = View {
        origin: [0.0, 100.0],
        scale: 1.0,
    };

    #[test]
    fn a_segment_is_walked_only_where_it_can_touch_the_raster() {
        let size = [100.0, 100.0];
        // Across the raster from far left to far right: the visible part is a sliver of it.
        let (from, to) = visible_span([-1.0e6, 50.0], [1.0e6, 50.0], size, 3.0).unwrap();
        assert!((to - from) * 2.0e6 < 110.0);
        // Wholly beside it, or off in a corner.
        assert!(visible_span([-10.0, -10.0], [-5.0, 400.0], size, 3.0).is_none());
        assert!(visible_span([-1.0e6, -1.0e6], [-1.0e6, 1.0e6], size, 3.0).is_none());
        // Inside: all of it.
        assert_eq!(
            visible_span([10.0, 10.0], [20.0, 20.0], size, 3.0),
            Some((0.0, 1.0))
        );
    }

    #[test]
    fn a_line_of_enormous_segments_is_drawn_where_it_crosses_and_fast() {
        let mut raster = Raster::filled([100, 100], LAND);
        raster.lines(&[vec![[-1.0e9, 50.0], [1.0e9, 50.0]]], &ROUTE);
        assert!(raster.covered[50 * 100 + 50]);
        assert!(!raster.covered[10 * 100 + 50]);
    }

    #[test]
    fn surfaces_are_told_apart_and_a_driven_on_gravel_is_a_road() {
        assert_eq!(Material::of_surface(7, false), Material::Grass);
        assert_eq!(Material::of_surface(5, false), Material::Water);
        assert_eq!(Material::of_surface(1, true), Material::Road);
        assert_eq!(Material::of_surface(1, false), Material::Tarmac);
        assert_eq!(Material::of_surface(2, false), Material::Gravel);
        assert_eq!(Material::of_surface(2, true), Material::Road);
        assert_eq!(Material::of_surface(12, false), Material::Snow);
        assert_eq!(Material::of_surface(0, false), Material::Other);
    }

    #[test]
    fn a_view_puts_x_along_x_and_z_up() {
        assert_eq!(VIEW.pixel([10.0, 30.0]), [10.0, 70.0]);
    }

    #[test]
    fn faces_are_filled_and_water_goes_over_land() {
        let mut raster = Raster::filled([100, 100], [0, 0, 0]);
        let square = [[0.0, 0.0], [40.0, 0.0], [0.0, 40.0], [40.0, 40.0]];
        let small = [[10.0, 10.0], [20.0, 10.0], [10.0, 20.0], [20.0, 20.0]];
        // The water is given first and still drawn over the land.
        raster.patches(
            &VIEW,
            &[
                patch(small, 4, Material::Water),
                patch(square, 4, Material::Grass),
            ],
        );
        let at = |x: usize, y: usize| raster.rgb[y * 100 + x];
        assert_eq!(at(5, 95), GRASS);
        assert_eq!(at(15, 85), Material::Water.colour());
        assert_eq!(at(60, 40), [0, 0, 0]);
        assert!(raster.covered[95 * 100 + 5] && !raster.covered[40 * 100 + 60]);
    }

    #[test]
    fn a_face_smaller_than_a_pixel_still_shows() {
        let mut raster = Raster::filled([20, 20], [0; 3]);
        let tiny = [[5.1, 95.1], [5.4, 95.1], [5.1, 95.4], [5.4, 95.4]];
        raster.patches(&VIEW, &[patch(tiny, 4, Material::Grass)]);
        assert_eq!(raster.rgb[4 * 20 + 5], Material::Grass.colour());
    }

    #[test]
    fn a_triangle_of_either_winding_is_filled() {
        for corners in [
            [[0.0, 0.0], [30.0, 0.0], [0.0, 30.0]],
            [[0.0, 0.0], [0.0, 30.0], [30.0, 0.0]],
        ] {
            let mut raster = Raster::filled([50, 100], [0; 3]);
            let [a, b, c] = corners.map(|p| VIEW.pixel(p));
            raster.triangle(a, b, c, [9, 9, 9]);
            assert_eq!(raster.rgb[71 * 50 + 29], [0; 3]);
            let inside = raster.covered.iter().filter(|&&c| c).count();
            assert!((400..500).contains(&inside), "{inside}");
        }
    }

    #[test]
    fn the_route_is_red_over_a_side_road_over_the_land() {
        let mut raster = Raster::filled([100, 100], [0, 0, 0]);
        let land = [[0.0, 0.0], [90.0, 0.0], [0.0, 90.0], [90.0, 90.0]];
        raster.patches(&VIEW, &[patch(land, 4, Material::Grass)]);
        raster.roads(&VIEW, &[vec![[0.0, 41.0], [90.0, 41.0]]]);
        raster.route(&VIEW, &[[46.0, 0.0], [46.0, 90.0]]);
        let at = |x: usize, y: usize| raster.rgb[y * 100 + x];
        assert_eq!(at(46, 20), ROUTE.body);
        assert_eq!(at(10, 100 - 41), SIDE_ROAD.body);
        assert_eq!(at(10, 100 - 41 - 2), SIDE_ROAD.edge);
        assert_eq!(at(10, 100 - 70), GRASS);
        // The glow tints the land beside the route and not the land far off.
        assert_ne!(at(46 + 2, 20), GRASS);
        assert_eq!(at(46 + 9, 20), GRASS);
    }

    #[test]
    fn a_road_face_is_not_drawn_its_line_is() {
        let mut raster = Raster::filled([20, 20], [0; 3]);
        let strip = [[0.0, 90.0], [10.0, 90.0], [0.0, 92.0], [10.0, 92.0]];
        raster.patches(&VIEW, &[patch(strip, 4, Material::Road)]);
        assert!(raster.covered.iter().all(|&c| !c));
    }
}
