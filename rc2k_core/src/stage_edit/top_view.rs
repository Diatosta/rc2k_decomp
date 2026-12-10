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
    /// A surface the road has (tarmac, gravel, dust, cattle grid): drawn as the side roads are.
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
            1 | 10 => Self::Other,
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

    pub fn colour(self) -> [u8; 3] {
        match self {
            Self::Grass => [132, 176, 92],
            Self::Rough => [100, 138, 76],
            Self::Gravel => [196, 178, 138],
            Self::Mud => [140, 108, 74],
            Self::Snow => [238, 242, 248],
            Self::Ice => [196, 224, 238],
            Self::Dust => [210, 190, 148],
            Self::Water => [78, 128, 204],
            Self::Road => SIDE_ROAD,
            Self::Other => [148, 168, 118],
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

/// The side roads' colour: orange, as the map's other roads are.
pub const SIDE_ROAD: [u8; 3] = [244, 184, 70];

/// The marks on the route's timed places: the start, a split, the finish (colour, radius).
pub const START: ([u8; 3], f64) = ([40, 170, 60], 2.6);
pub const SPLIT: ([u8; 3], f64) = ([60, 100, 220], 1.8);
pub const FINISH: ([u8; 3], f64) = ([255, 255, 255], 2.6);

/// A picture of `size` pixels being drawn into: its colours, and where a face or a line has been
/// drawn (what the menu picture keeps and fades the rest of).
#[derive(Clone, Debug)]
pub struct Raster {
    pub size: [usize; 2],
    pub rgb: Vec<[u8; 3]>,
    pub covered: Vec<bool>,
    /// How much wider than the styles say lines are drawn (a picture that is shrunk afterwards).
    pub line_scale: f64,
}

impl Raster {
    pub fn filled(size: [usize; 2], colour: [u8; 3]) -> Self {
        Self {
            size,
            rgb: vec![colour; size[0] * size[1]],
            covered: vec![false; size[0] * size[1]],
            line_scale: 1.0,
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

    /// A line of pixel places stamped with discs every half pixel.
    fn stamp(&mut self, path: &[[f64; 2]], radius: f64, colour: [u8; 3], opacity: u8) {
        for pair in path.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
            let n = ((length / STEP).ceil() as usize).max(1);
            for k in 0..n {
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
        let mut order: Vec<&Patch> = patches.iter().collect();
        order.sort_by(|a, b| {
            a.material
                .rank()
                .cmp(&b.material.rank())
                .then(a.height.total_cmp(&b.height))
        });
        for patch in order {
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

    /// The route (stage places) drawn over everything in the `ROUTE` style, with a mark at each
    /// timed place (the first is the start, the last the finish).
    pub fn route(&mut self, view: &View, route: &[[f64; 2]], timed: &[[f64; 2]]) {
        let path: Vec<[f64; 2]> = route.iter().map(|&p| view.pixel(p)).collect();
        self.lines(&[path], &ROUTE);
        for (k, &place) in timed.iter().enumerate() {
            let (colour, radius) = if k == 0 {
                START
            } else if k + 1 == timed.len() {
                FINISH
            } else {
                SPLIT
            };
            self.disc(view.pixel(place), radius * self.line_scale, colour, 255);
        }
    }
}

/// How far apart the stamps of a line are, in pixels.
const STEP: f64 = 0.5;

#[cfg(test)]
mod tests {
    use super::*;

    fn patch(corners: [[f64; 2]; 4], count: usize, material: Material) -> Patch {
        Patch {
            corners,
            count,
            material,
            height: 0.0,
        }
    }

    const VIEW: View = View {
        origin: [0.0, 100.0],
        scale: 1.0,
    };

    #[test]
    fn surfaces_are_told_apart_and_a_driven_on_gravel_is_a_road() {
        assert_eq!(Material::of_surface(7, false), Material::Grass);
        assert_eq!(Material::of_surface(5, false), Material::Water);
        assert_eq!(Material::of_surface(1, true), Material::Road);
        assert_eq!(Material::of_surface(1, false), Material::Other);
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
        assert_eq!(at(5, 95), Material::Grass.colour());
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
        let strip = [[0.0, 40.0], [90.0, 40.0], [0.0, 42.0], [90.0, 42.0]];
        raster.patches(
            &VIEW,
            &[
                patch(land, 4, Material::Grass),
                patch(strip, 4, Material::Road),
            ],
        );
        raster.route(&VIEW, &[[46.0, 0.0], [46.0, 90.0]], &[]);
        let at = |x: usize, y: usize| raster.rgb[y * 100 + x];
        assert_eq!(at(46, 20), ROUTE.body);
        assert_eq!(at(10, 100 - 41), SIDE_ROAD);
        assert_eq!(at(10, 100 - 70), Material::Grass.colour());
        // The glow tints the land beside the route and not the land far off.
        assert_ne!(at(46 + 2, 20), Material::Grass.colour());
        assert_eq!(at(46 + 9, 20), Material::Grass.colour());
    }

    #[test]
    fn the_timed_places_are_marked_start_split_finish() {
        let mut raster = Raster::filled([100, 100], [0; 3]);
        let route = [[10.0, 0.0], [10.0, 80.0]];
        raster.route(&VIEW, &route, &[[10.0, 0.0], [10.0, 40.0], [10.0, 80.0]]);
        let at = |x: usize, y: usize| raster.rgb[y * 100 + x];
        assert_eq!(at(10, 99), START.0);
        assert_eq!(at(10, 59), SPLIT.0);
        assert_eq!(at(10, 20), FINISH.0);
    }
}
