//! The editor's map window: a picture of the whole stage seen from above, drawn once into a
//! texture (`Layer`, `Canvas`) and shown through a view that zooms and pans (`MapView`). The rules
//! here are the pure parts: where a place of the world is on the texture and in the window, what
//! part of the texture the window shows, and where a click puts the camera.
//!
//! North is up the picture: the world's x runs right and z runs up, as a driver facing +z sees it.

use crate::math::portable;

/// The side of the square texture the map is drawn in, in texels.
pub const TEXTURE_SIDE: u32 = 2048;

/// The share of the picture's long side left empty round the stage.
const MARGIN: f64 = 0.03;

/// How far the view may be zoomed out past the stage fitting the window, and in past it.
pub const LEAST_OVER_FIT: f64 = 0.4;
pub const MOST_OVER_FIT: f64 = 24.0;

/// How much a notch of the wheel zooms, in octaves (a factor of two each).
pub const WHEEL_OCTAVES: f64 = 0.25;

/// A jump keeps the camera's height above the ground within these, in units; without a height to
/// keep it goes to `FIRST_HEIGHT`.
pub const LEAST_HEIGHT: f64 = 2.0;
pub const MOST_HEIGHT: f64 = 150.0;
pub const FIRST_HEIGHT: f64 = 8.0;

/// Where a double click puts the camera to frame a spot: this far behind it (along the camera's
/// heading) and this high over its ground, in units, looking at it.
pub const FRAME_BACK: f64 = 40.0;
pub const FRAME_UP: f64 = 24.0;

/// The text of the file that keeps whether the window is open.
pub fn prefs_text(open: bool) -> String {
    format!("open = {open}\n")
}

/// Whether the file's text says the window is open (anything else: closed).
pub fn prefs_open(text: &str) -> bool {
    text.lines()
        .filter_map(|line| line.split_once('='))
        .any(|(key, value)| key.trim() == "open" && value.trim() == "true")
}

/// The part of the world the picture covers, and its texels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    /// The world's x and z at the picture's top-left corner.
    pub origin: [f64; 2],
    /// Texels for a unit of the world.
    pub scale: f64,
    /// The picture's size in texels (at most `TEXTURE_SIDE` each way).
    pub width: u32,
    pub height: u32,
}

impl Layer {
    /// The layer that fits the box `least` .. `most` (x, z) into a picture of `side` texels at its
    /// longest, with a margin round it.
    pub fn fitting(least: [f64; 2], most: [f64; 2], side: u32) -> Self {
        let extent = [(most[0] - least[0]).max(1.0), (most[1] - least[1]).max(1.0)];
        let long = extent[0].max(extent[1]);
        let room = f64::from(side);
        let scale = room / (long * (1.0 + 2.0 * MARGIN));
        let pad = long * MARGIN;
        let size = |e: f64| ((e + 2.0 * pad) * scale).ceil().clamp(1.0, room) as u32;
        Self {
            origin: [least[0] - pad, most[1] + pad],
            scale,
            width: size(extent[0]),
            height: size(extent[1]),
        }
    }

    /// The texel (fractional) of a world place.
    pub fn texel(&self, [x, z]: [f64; 2]) -> [f32; 2] {
        [
            ((x - self.origin[0]) * self.scale) as f32,
            ((self.origin[1] - z) * self.scale) as f32,
        ]
    }

    /// The world place of a texel.
    pub fn world(&self, [u, v]: [f64; 2]) -> [f64; 2] {
        [
            self.origin[0] + u / self.scale,
            self.origin[1] - v / self.scale,
        ]
    }

    /// The box of the world the picture covers: the least and the most corner (x, z).
    pub fn extent(&self) -> ([f64; 2], [f64; 2]) {
        let far = self.world([f64::from(self.width), f64::from(self.height)]);
        ([self.origin[0], far[1]], [far[0], self.origin[1]])
    }
}

/// A picture of RGBA bytes that triangles are filled into.
#[derive(Clone, Debug)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Canvas {
    pub fn new(width: u32, height: u32, colour: [u8; 4]) -> Self {
        let count = width as usize * height as usize;
        let mut pixels = Vec::with_capacity(count * 4);
        for _ in 0..count {
            pixels.extend_from_slice(&colour);
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    /// The pixel at `x`, `y`.
    pub fn at(&self, x: u32, y: u32) -> [u8; 4] {
        let k = (y as usize * self.width as usize + x as usize) * 4;
        [
            self.pixels[k],
            self.pixels[k + 1],
            self.pixels[k + 2],
            self.pixels[k + 3],
        ]
    }

    /// A triangle filled (texel centres inside it or on its edge, so that triangles that share an
    /// edge leave no crack between them). Either winding.
    pub fn triangle(&mut self, a: [f32; 2], b: [f32; 2], c: [f32; 2], colour: [u8; 4]) {
        let area = edge(a, b, c);
        if area == 0.0 || !area.is_finite() {
            return;
        }
        let least_x = a[0].min(b[0]).min(c[0]).floor().max(0.0);
        let least_y = a[1].min(b[1]).min(c[1]).floor().max(0.0);
        let most_x = a[0].max(b[0]).max(c[0]).ceil().min(self.width as f32 - 1.0);
        let most_y = a[1]
            .max(b[1])
            .max(c[1])
            .ceil()
            .min(self.height as f32 - 1.0);
        if most_x < least_x || most_y < least_y {
            return;
        }
        let sign = area.signum();
        for y in least_y as u32..=most_y as u32 {
            let row = y as usize * self.width as usize;
            for x in least_x as u32..=most_x as u32 {
                let p = [x as f32 + 0.5, y as f32 + 0.5];
                if edge(a, b, p) * sign >= 0.0
                    && edge(b, c, p) * sign >= 0.0
                    && edge(c, a, p) * sign >= 0.0
                {
                    let k = (row + x as usize) * 4;
                    self.pixels[k..k + 4].copy_from_slice(&colour);
                }
            }
        }
    }

    /// A quad given in the order that goes round it, filled as two triangles.
    pub fn quad(&mut self, q: [[f32; 2]; 4], colour: [u8; 4]) {
        self.triangle(q[0], q[1], q[2], colour);
        self.triangle(q[0], q[2], q[3], colour);
    }

    /// A round dot of `radius` texels.
    pub fn dot(&mut self, at: [f32; 2], radius: f32, colour: [u8; 4]) {
        let reach = radius.ceil() as i32 + 1;
        let (cx, cy) = (at[0].floor() as i32, at[1].floor() as i32);
        for y in (cy - reach).max(0)..=(cy + reach).min(self.height as i32 - 1) {
            for x in (cx - reach).max(0)..=(cx + reach).min(self.width as i32 - 1) {
                let (dx, dy) = (x as f32 + 0.5 - at[0], y as f32 + 0.5 - at[1]);
                if dx * dx + dy * dy <= radius * radius {
                    let k = (y as usize * self.width as usize + x as usize) * 4;
                    self.pixels[k..k + 4].copy_from_slice(&colour);
                }
            }
        }
    }
}

/// Twice the signed area of the triangle `a`, `b`, `p`.
fn edge(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

/// The window's view of the map: the world place at the middle of the window and the window's
/// pixels for a unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapView {
    pub centre: [f64; 2],
    pub zoom: f64,
    /// The zoom at which the whole layer fits the window (the limits are made from it).
    fit: f64,
}

/// The part of a window the picture covers, and the part of the texture that shows there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visible {
    /// The corners in the window's pixels from its top-left.
    pub from: [f32; 2],
    pub to: [f32; 2],
    /// The texture's coordinates (0..1 over the whole texture) at those corners.
    pub uv_from: [f32; 2],
    pub uv_to: [f32; 2],
}

impl MapView {
    /// The view that fits `layer` in a window of `size` pixels, its middle at the layer's.
    pub fn fitting(layer: &Layer, size: [f64; 2]) -> Self {
        let (least, most) = layer.extent();
        let fit = (size[0].max(1.0) / (most[0] - least[0]))
            .min(size[1].max(1.0) / (most[1] - least[1]))
            .max(f64::MIN_POSITIVE);
        Self {
            centre: [(least[0] + most[0]) / 2.0, (least[1] + most[1]) / 2.0],
            zoom: fit,
            fit,
        }
    }

    /// The window pixel (from its top-left) of a world place.
    pub fn to_window(&self, [x, z]: [f64; 2], size: [f64; 2]) -> [f64; 2] {
        [
            size[0] / 2.0 + (x - self.centre[0]) * self.zoom,
            size[1] / 2.0 - (z - self.centre[1]) * self.zoom,
        ]
    }

    /// The world place at a window pixel (from its top-left).
    pub fn to_world(&self, [px, py]: [f64; 2], size: [f64; 2]) -> [f64; 2] {
        [
            self.centre[0] + (px - size[0] / 2.0) / self.zoom,
            self.centre[1] - (py - size[1] / 2.0) / self.zoom,
        ]
    }

    /// The view moved by `pixels` of the window (what is under the mouse follows it).
    pub fn pan(&mut self, [dx, dy]: [f64; 2]) {
        self.centre[0] -= dx / self.zoom;
        self.centre[1] += dy / self.zoom;
    }

    /// Zoomed by `factor` about the window pixel `at`, which keeps its world place.
    pub fn zoom_about(&mut self, factor: f64, at: [f64; 2], size: [f64; 2]) {
        let before = self.to_world(at, size);
        self.zoom = (self.zoom * factor).clamp(self.fit * LEAST_OVER_FIT, self.fit * MOST_OVER_FIT);
        let after = self.to_world(at, size);
        self.centre[0] += before[0] - after[0];
        self.centre[1] += before[1] - after[1];
    }

    /// Zoomed by `notches` of the wheel about `at`.
    pub fn wheel(&mut self, notches: f64, at: [f64; 2], size: [f64; 2]) {
        self.zoom_about(portable::exp2(WHEEL_OCTAVES * notches), at, size);
    }

    /// The view centred on `place`, as close as `across` units across the window's short side
    /// (within the limits).
    pub fn frame(&mut self, place: [f64; 2], across: f64, size: [f64; 2]) {
        self.centre = place;
        let zoom = size[0].min(size[1]) / across.max(1.0);
        self.zoom = zoom.clamp(self.fit * LEAST_OVER_FIT, self.fit * MOST_OVER_FIT);
    }

    /// Where the picture lies in a window of `size` and which part of the texture shows there,
    /// none when it is all outside. `side` is the texture's side in texels.
    pub fn visible(&self, layer: &Layer, size: [f64; 2], side: u32) -> Option<Visible> {
        let (least, most) = layer.extent();
        let a = self.to_window([least[0], most[1]], size);
        let b = self.to_window([most[0], least[1]], size);
        let from = [a[0].max(0.0), a[1].max(0.0)];
        let to = [b[0].min(size[0]), b[1].min(size[1])];
        if from[0] >= to[0] || from[1] >= to[1] {
            return None;
        }
        // The share of the picture at a window pixel, then its texels over the texture.
        let uv = |p: [f64; 2]| {
            [
                ((p[0] - a[0]) / (b[0] - a[0]) * f64::from(layer.width) / f64::from(side)) as f32,
                ((p[1] - a[1]) / (b[1] - a[1]) * f64::from(layer.height) / f64::from(side)) as f32,
            ]
        };
        Some(Visible {
            from: from.map(|v| v as f32),
            to: to.map(|v| v as f32),
            uv_from: uv(from),
            uv_to: uv(to),
        })
    }
}

/// The height the camera goes to when a click moves it over ground at `new_ground`: as far over
/// the ground as it was over `old_ground` (the ground under it, if there is any), kept between
/// `LEAST_HEIGHT` and `MOST_HEIGHT`.
pub fn height_after_jump(new_ground: f64, old_ground: Option<f64>, old_height: f64) -> f64 {
    let above = old_ground
        .map(|g| old_height - g)
        .filter(|a| a.is_finite())
        .unwrap_or(FIRST_HEIGHT);
    new_ground + above.clamp(LEAST_HEIGHT, MOST_HEIGHT)
}

/// Where the camera goes to frame the spot (x, z) over ground at `ground`, with the camera
/// heading `yaw`: its place, and the pitch that looks at the spot.
pub fn frame_camera(spot: [f64; 2], ground: f64, yaw: f64) -> ([f64; 3], f64) {
    let (sin, cos) = portable::sin_cos(yaw);
    let place = [
        spot[0] - sin * FRAME_BACK,
        ground + FRAME_UP,
        spot[1] - cos * FRAME_BACK,
    ];
    (place, -portable::atan2(FRAME_UP, FRAME_BACK))
}

/// The camera's wedge on the map: the three corners of the picture of its view (apex at the
/// camera) in the window's pixels, `reach` pixels long and `half_angle` radians to each side.
pub fn wedge(apex: [f64; 2], yaw: f64, half_angle: f64, reach: f64) -> [[f64; 2]; 3] {
    let corner = |turn: f64| {
        let (sin, cos) = portable::sin_cos(yaw + turn);
        // The window's y runs down while the world's z runs up.
        [apex[0] + sin * reach, apex[1] - cos * reach]
    };
    [apex, corner(-half_angle), corner(half_angle)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer() -> Layer {
        Layer::fitting([-100.0, -50.0], [300.0, 50.0], 1000)
    }

    #[test]
    fn the_layer_fits_the_long_side_with_a_margin() {
        let l = layer();
        assert_eq!(l.width, 1000);
        assert!(l.height < 300 && l.height > 200);
        let (least, most) = l.extent();
        assert!(least[0] < -100.0 && most[0] > 300.0);
        assert!(least[1] < -50.0 && most[1] > 50.0);
    }

    #[test]
    fn a_texel_and_its_world_place_agree_and_north_is_up() {
        let l = layer();
        let t = l.texel([20.0, 10.0]);
        let w = l.world([f64::from(t[0]), f64::from(t[1])]);
        assert!((w[0] - 20.0).abs() < 1e-3 && (w[1] - 10.0).abs() < 1e-3);
        assert!(l.texel([0.0, 40.0])[1] < l.texel([0.0, -40.0])[1]);
        assert!(l.texel([-50.0, 0.0])[0] < l.texel([50.0, 0.0])[0]);
    }

    #[test]
    fn a_stage_of_one_point_still_has_a_layer() {
        let l = Layer::fitting([5.0, 5.0], [5.0, 5.0], 512);
        assert!(l.scale.is_finite() && l.width >= 1 && l.height >= 1);
    }

    #[test]
    fn a_triangle_fills_its_inside_either_way_round() {
        for flip in [false, true] {
            let mut c = Canvas::new(8, 8, [0, 0, 0, 0]);
            let (a, b, d) = ([0.0, 0.0], [8.0, 0.0], [0.0, 8.0]);
            if flip {
                c.triangle(a, d, b, [9, 9, 9, 255]);
            } else {
                c.triangle(a, b, d, [9, 9, 9, 255]);
            }
            assert_eq!(c.at(1, 1), [9, 9, 9, 255]);
            assert_eq!(c.at(7, 7), [0, 0, 0, 0]);
        }
    }

    #[test]
    fn two_quads_that_share_an_edge_leave_no_crack() {
        let mut c = Canvas::new(16, 4, [0; 4]);
        c.quad(
            [[0.0, 0.0], [7.3, 0.0], [7.3, 4.0], [0.0, 4.0]],
            [1, 1, 1, 255],
        );
        c.quad(
            [[7.3, 0.0], [16.0, 0.0], [16.0, 4.0], [7.3, 4.0]],
            [2, 2, 2, 255],
        );
        for x in 0..16 {
            assert_ne!(c.at(x, 2)[3], 0, "column {x}");
        }
    }

    #[test]
    fn a_triangle_off_the_canvas_draws_nothing_and_does_not_fail() {
        let mut c = Canvas::new(4, 4, [0; 4]);
        c.triangle([-50.0, -50.0], [-40.0, -50.0], [-50.0, -40.0], [1; 4]);
        c.triangle([2.0, 2.0], [2.0, 2.0], [2.0, 2.0], [1; 4]);
        assert!(c.pixels.iter().all(|&b| b == 0));
    }

    #[test]
    fn a_dot_is_round() {
        let mut c = Canvas::new(9, 9, [0; 4]);
        c.dot([4.5, 4.5], 2.0, [1; 4]);
        assert_eq!(c.at(4, 4)[3], 1);
        assert_eq!(c.at(0, 0)[3], 0);
    }

    const WINDOW: [f64; 2] = [400.0, 300.0];

    #[test]
    fn the_fitting_view_shows_the_whole_layer() {
        let l = layer();
        let v = MapView::fitting(&l, WINDOW);
        let seen = v.visible(&l, WINDOW, 1024).unwrap();
        assert!(seen.from[0] >= 0.0 && seen.to[0] <= 400.0 + 1e-3);
        assert!((seen.uv_to[0] - seen.uv_from[0] - 1000.0 / 1024.0).abs() < 1e-3);
    }

    #[test]
    fn a_window_pixel_and_its_world_place_agree() {
        let v = MapView::fitting(&layer(), WINDOW);
        let w = v.to_world([123.0, 77.0], WINDOW);
        let p = v.to_window(w, WINDOW);
        assert!((p[0] - 123.0).abs() < 1e-9 && (p[1] - 77.0).abs() < 1e-9);
    }

    #[test]
    fn zooming_keeps_the_place_under_the_mouse() {
        let mut v = MapView::fitting(&layer(), WINDOW);
        let at = [90.0, 220.0];
        let under = v.to_world(at, WINDOW);
        v.wheel(4.0, at, WINDOW);
        let after = v.to_world(at, WINDOW);
        assert!((under[0] - after[0]).abs() < 1e-6 && (under[1] - after[1]).abs() < 1e-6);
        assert!(v.zoom > v.fit);
    }

    #[test]
    fn zoom_is_limited_both_ways() {
        let mut v = MapView::fitting(&layer(), WINDOW);
        v.wheel(1000.0, [0.0, 0.0], WINDOW);
        assert!((v.zoom / v.fit - MOST_OVER_FIT).abs() < 1e-9);
        v.wheel(-1000.0, [0.0, 0.0], WINDOW);
        assert!((v.zoom / v.fit - LEAST_OVER_FIT).abs() < 1e-9);
    }

    #[test]
    fn panning_takes_what_is_under_the_mouse_along() {
        let mut v = MapView::fitting(&layer(), WINDOW);
        let at = [200.0, 150.0];
        let under = v.to_world(at, WINDOW);
        v.pan([30.0, -12.0]);
        let moved = v.to_window(under, WINDOW);
        assert!((moved[0] - 230.0).abs() < 1e-9 && (moved[1] - 138.0).abs() < 1e-9);
    }

    #[test]
    fn a_zoomed_view_shows_a_part_of_the_texture() {
        let l = layer();
        let mut v = MapView::fitting(&l, WINDOW);
        v.zoom_about(4.0, [200.0, 150.0], WINDOW);
        let seen = v.visible(&l, WINDOW, 1024).unwrap();
        assert!(seen.uv_to[0] - seen.uv_from[0] < 0.3);
        assert_eq!(seen.from, [0.0, 0.0]);
        assert_eq!(seen.to, [400.0, 300.0]);
    }

    #[test]
    fn a_view_far_off_the_stage_shows_nothing() {
        let l = layer();
        let mut v = MapView::fitting(&l, WINDOW);
        v.centre = [1.0e6, 0.0];
        assert!(v.visible(&l, WINDOW, 1024).is_none());
    }

    #[test]
    fn framing_centres_the_spot_and_zooms_in() {
        let mut v = MapView::fitting(&layer(), WINDOW);
        v.frame([40.0, -10.0], 150.0, WINDOW);
        assert_eq!(v.centre, [40.0, -10.0]);
        assert!((v.zoom - 2.0).abs() < 1e-9);
    }

    #[test]
    fn a_jump_keeps_the_height_over_the_ground() {
        assert_eq!(height_after_jump(100.0, Some(10.0), 30.0), 120.0);
        // Too low is lifted, too high is brought down, no ground under the camera: the first height.
        assert_eq!(height_after_jump(0.0, Some(10.0), 10.5), LEAST_HEIGHT);
        assert_eq!(height_after_jump(0.0, Some(0.0), 900.0), MOST_HEIGHT);
        assert_eq!(height_after_jump(5.0, None, 77.0), 5.0 + FIRST_HEIGHT);
        assert_eq!(
            height_after_jump(5.0, Some(f64::NAN), 77.0),
            5.0 + FIRST_HEIGHT
        );
    }

    #[test]
    fn framing_puts_the_camera_behind_the_spot_looking_at_it() {
        let (place, pitch) = frame_camera([10.0, 20.0], 3.0, 0.0);
        assert!((place[0] - 10.0).abs() < 1e-9);
        assert!((place[2] - (20.0 - FRAME_BACK)).abs() < 1e-9);
        assert!((place[1] - (3.0 + FRAME_UP)).abs() < 1e-9);
        assert!(pitch < 0.0);
        let (sin, cos) = portable::sin_cos(-pitch);
        assert!((sin / cos - FRAME_UP / FRAME_BACK).abs() < 1e-9);
        // Heading east puts it west of the spot.
        let (place, _) = frame_camera([0.0, 0.0], 0.0, std::f64::consts::FRAC_PI_2);
        assert!((place[0] + FRAME_BACK).abs() < 1e-9);
    }

    #[test]
    fn the_setting_is_written_and_read_back() {
        assert!(prefs_open(&prefs_text(true)));
        assert!(!prefs_open(&prefs_text(false)));
        assert!(!prefs_open(""));
        assert!(!prefs_open("open = maybe\n"));
    }

    #[test]
    fn the_wedge_points_where_the_camera_heads() {
        // Heading +z is up the window.
        let [apex, left, right] = wedge([50.0, 50.0], 0.0, 0.5, 20.0);
        assert_eq!(apex, [50.0, 50.0]);
        assert!(left[1] < 50.0 && right[1] < 50.0);
        assert!(left[0] < right[0]);
        // Heading +x is to the right.
        let [_, a, b] = wedge([0.0, 0.0], std::f64::consts::FRAC_PI_2, 0.1, 10.0);
        assert!(a[0] > 9.0 && b[0] > 9.0);
    }
}
