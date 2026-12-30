//! A car's two small pictures as the game's own cars have them (`--car-icons`): the icon in the
//! race's corner with its mask, and the small car of the results rows. Here is where the eye is for
//! each and how they come out of large pictures of the car alone; the game draws those
//! (`car_picture::icons`).
//!
//! All was measured on the game's icons, by drawing its cars until they lay on them:
//! - one eye for every race icon, near enough that the bonnet comes towards it, and one for every
//!   results picture, straight from the side;
//! - the sky seen through a car's windows is one light blue, whatever the glass before it, while the
//!   seats and the crew stay as they are: `Cutout` finds it from two drawings of the car, before black
//!   and before white;
//! - the race icon has a black rim a little over a pixel wide, the gap below a spoiler filled with it;
//! - the results picture's edge pixels fade into the dark blue of the rows it stands on.

use crate::Invalid;
use crate::race::car_def::{ICON_SHEET, ICON_SIZE};
use crate::race::service_scene::Eye;

/// From where a car is looked at.
pub struct View {
    /// The way the eye looks, in degrees from the car's own heading; the pitch is downwards.
    heading: f64,
    pitch: f64,
    /// How far the eye is from the car's middle, in world units.
    distance: f64,
}

/// The race icons': from the front, on the car's right, its nose to the right of the picture.
pub const RACE_VIEW: View = View {
    heading: -137.0,
    pitch: 13.5,
    distance: 5.5,
};

/// The results pictures': from the car's right.
pub const RESULTS_VIEW: View = View {
    heading: -90.0,
    pitch: 5.0,
    distance: 10.0,
};

/// The car's heading in the scene, in degrees, which is how the light falls on it.
pub const CAR_HEADING: f64 = 135.0;
/// The car's reflections, in per cent of a race's.
pub const SHINE_PERCENT: u32 = 50;

/// How far below a car's middle the eye looks.
const AIM_DROP: f64 = 0.2;
/// The farthest any part of the game's cars is from its car's middle along the ground: the eye is that
/// much farther from a car that is larger.
const LARGEST_REACH: f64 = 2.8;

impl View {
    /// How far the eye is from a car that reaches `reach` from its middle along the ground.
    fn distance_to(&self, reach: f64) -> f64 {
        self.distance * (reach / LARGEST_REACH).max(1.0)
    }

    /// The pixels a world unit at the car's middle takes in the picture `eye` gives with `zoom`.
    pub fn unit(&self, reach: f64, zoom: f64) -> f64 {
        zoom / self.distance_to(reach)
    }

    /// The eye that looks at a car whose middle is at `place`, turned to `heading` degrees, and which
    /// reaches `reach` from its middle along the ground. `zoom` is the distance of the picture's plane
    /// in its pixels.
    pub fn eye(&self, place: [f64; 3], heading: f64, reach: f64, zoom: f64) -> Eye {
        let heading = heading + self.heading;
        let sin_cos = |degrees: f64| crate::math::portable::sin_cos(degrees.to_radians());
        let ((sin_h, cos_h), (sin_p, cos_p)) = (sin_cos(heading), sin_cos(self.pitch));
        let distance = self.distance_to(reach);
        let looks = [sin_h * cos_p, -sin_p, cos_h * cos_p];
        let aim = [place[0], place[1] - AIM_DROP, place[2]];
        Eye {
            place: std::array::from_fn(|k| aim[k] - distance * looks[k]),
            heading,
            pitch: self.pitch,
            zoom: zoom as f32,
        }
    }
}

/// The share of the backdrop that comes through where nothing of the car is.
const OPEN: f64 = 0.97;
/// The share that comes through one pane of the game's glass.
const PANE: f64 = 0.62;
/// The share from which on all that is seen is sky: that of two panes, the near window and the far one
/// of a car whose glass has two faces.
const GLASS: f64 = PANE * PANE;
/// The sky seen through a car's windows.
const SKY: [f64; 3] = [142.0, 213.0, 236.0];
/// How much brighter the cars are in the game's icons than the race draws them.
const BRIGHTER: f64 = 1.1;

/// The number of colours of a pixel.
const COLOURS: usize = 3;
/// Red, green and blue (0 to 255, times the share), and the share of the pixel that is the car.
type Covered = [f64; COLOURS + 1];

/// A car cut out of its backdrop.
pub struct Cutout {
    width: usize,
    pixels: Vec<Covered>,
    /// The car's left, top, right and bottom.
    bounds: [usize; 4],
}

/// The share of the backdrop that comes through at a pixel (blue, green, red and one byte unused) that
/// is `on_black` before black and `on_white` before white.
fn seen_through(on_black: [u8; 4], on_white: [u8; 4]) -> f64 {
    let through: i32 = (0..COLOURS)
        .map(|k| i32::from(on_white[k]) - i32::from(on_black[k]))
        .sum();
    f64::from(through.max(0)) / (255.0 * COLOURS as f64)
}

/// The left, top, right and bottom of the pixels `is_car` holds for; none when there are none.
fn bounds_of(width: usize, pixels: usize, is_car: impl Fn(usize) -> bool) -> Option<[usize; 4]> {
    (0..pixels)
        .filter(|&at| is_car(at))
        .fold(None, |found, at| {
            let (x, y) = (at % width, at / width);
            let [left, top, right, bottom] = found.unwrap_or([x, y, x + 1, y + 1]);
            Some([left.min(x), top.min(y), right.max(x + 1), bottom.max(y + 1)])
        })
}

impl Cutout {
    /// The car of two drawings (four bytes a pixel: blue, green, red and one unused; `width` pixels a
    /// row), one before black and one before white. Refused when there is no car in them.
    pub fn of(on_black: &[u8], on_white: &[u8], width: usize) -> Result<Self, Invalid> {
        let (black, white) = (on_black.as_chunks::<4>().0, on_white.as_chunks::<4>().0);
        if width == 0 || black.len() != white.len() || !black.len().is_multiple_of(width) {
            return Err(Invalid("the two drawings of the car are not one size"));
        }
        let pixels: Vec<Covered> = black
            .iter()
            .zip(white)
            .map(|(&black, &white)| {
                let through = seen_through(black, white);
                if through >= OPEN {
                    return [0.0; COLOURS + 1];
                }
                let sky = (through / GLASS).min(1.0);
                let colour = |k: usize| {
                    let car = f64::from(black[COLOURS - 1 - k]) * BRIGHTER;
                    (car * (1.0 - sky) + SKY[k] * sky).min(255.0)
                };
                [colour(0), colour(1), colour(2), 1.0]
            })
            .collect();
        let bounds = bounds_of(width, pixels.len(), |at| pixels[at][COLOURS] > 0.0)
            .ok_or(Invalid("nothing of the car is seen"))?;
        Ok(Self {
            width,
            pixels,
            bounds,
        })
    }

    /// How many times larger the car can be drawn from the same eye and still be whole in a picture
    /// of this size, a little left free round it. Refused when the car is cut already.
    pub fn room(&self) -> Result<f64, Invalid> {
        const FILLED: f64 = 0.96;
        let size = [self.width, self.pixels.len() / self.width];
        let [left, top, right, bottom] = self.bounds;
        if left == 0 || top == 0 || right == size[0] || bottom == size[1] {
            return Err(Invalid("the car is too large to be drawn whole"));
        }
        let farthest = [[left, right], [top, bottom]]
            .iter()
            .zip(size)
            .flat_map(|(ends, side)| {
                let half = side as f64 / 2.0;
                ends.map(|end| (end as f64 - half).abs() / half)
            })
            .fold(0.0, f64::max);
        Ok(FILLED / farthest)
    }

    /// The car drawn into `room` (left, top, width and height in pixels of the new picture, which is
    /// `size` large), as large as it fits but with no fewer than `least_step` of its pixels to a new
    /// one's side: at its left and standing on its bottom. Each new pixel is the mean of what it covers.
    fn drawn_into(&self, room: [f64; 4], size: [usize; 2], least_step: f64) -> Vec<Covered> {
        let [left, top, right, bottom] = self.bounds.map(|v| v as f64);
        let step = ((right - left) / room[2])
            .max((bottom - top) / room[3])
            .max(least_step);
        let x0 = left - step * room[0];
        let y0 = bottom - step * (room[1] + room[3]);
        let mut pixels = Vec::with_capacity(size[0] * size[1]);
        for y in 0..size[1] {
            for x in 0..size[0] {
                pixels.push(self.mean(x0 + step * x as f64, y0 + step * y as f64, step));
            }
        }
        pixels
    }

    /// The mean of the square of side `step` whose left top corner is `x`, `y`.
    fn mean(&self, x: f64, y: f64, step: f64) -> Covered {
        let [left, top, right, bottom] = self.bounds;
        let mut sum = [0.0; COLOURS + 1];
        for (row, high) in shares(y, step, top, bottom) {
            for (column, wide) in shares(x, step, left, right) {
                let pixel = &self.pixels[row * self.width + column];
                for (sum, value) in sum.iter_mut().zip(pixel) {
                    *sum += high * wide * value;
                }
            }
        }
        sum.map(|sum| sum / (step * step))
    }
}

/// The pixels of `low .. high` the stretch of `step` from `from` covers, each with how much of it.
fn shares(from: f64, step: f64, low: usize, high: usize) -> impl Iterator<Item = (usize, f64)> {
    let to = from + step;
    let first = from.floor().max(low as f64) as usize;
    let last = (to.ceil().max(0.0) as usize).min(high);
    (first..last).map(move |n| (n, to.min(n as f64 + 1.0) - from.max(n as f64)))
}

/// No least step: the car is as large as its room lets it be.
const ANY_STEP: f64 = 0.0;

// ---- the race's icon ----

/// Where the car is in its icon, without its rim: left, top, width and height.
const RACE_ROOM: [f64; 4] = [2.0, 2.0, 78.0, 38.0];
/// How far the rim reaches past the car, in the icon's pixels.
const RIM: f64 = 1.2;
/// The parts a pixel's side is divided into to draw the rim.
const RIM_STEPS: usize = 5;

/// The race's icon of the car and its mask: the red, green and blue of the two sheets (`ICON_SHEET`
/// square), the icon in their left top.
pub fn race_icon(car: &Cutout) -> [Vec<u8>; 2] {
    let side = ICON_SHEET as usize;
    let [width, height] = ICON_SIZE.map(|v| v as usize);
    let small = car.drawn_into(RACE_ROOM, [width, height], ANY_STEP);
    let shape = rim_shape(car, [width, height]);
    let mut sheets = [vec![0u8; 3 * side * side], vec![0xFFu8; 3 * side * side]];
    for (n, (pixel, solid)) in small.iter().zip(shape).enumerate() {
        let at = 3 * (n / width * side + n % width);
        for (k, value) in pixel[..COLOURS].iter().enumerate() {
            sheets[0][at + k] = byte(*value);
        }
        // Black is the icon, white what is clear.
        sheets[1][at..at + 3].fill(byte(255.0 * (1.0 - solid)));
    }
    sheets
}

/// The share of each pixel of the icon that is the car or its rim, gaps the rim goes round closed.
fn rim_shape(car: &Cutout, size: [usize; 2]) -> Vec<f64> {
    let steps = RIM_STEPS as f64;
    let fine = size.map(|v| v * RIM_STEPS);
    let drawn = car.drawn_into(RACE_ROOM.map(|v| v * steps), fine, ANY_STEP);
    let mut shape = vec![0.0f64; drawn.len()];
    let reach = (RIM * steps) as isize;
    let near: Vec<[isize; 2]> = (-reach..=reach)
        .flat_map(|y| (-reach..=reach).map(move |x| [x, y]))
        .filter(|[x, y]| ((x * x + y * y) as f64) <= (RIM * steps).powi(2))
        .collect();
    for (at, pixel) in drawn.iter().enumerate() {
        if pixel[COLOURS] == 0.0 {
            continue;
        }
        for [dx, dy] in &near {
            let (x, y) = ((at % fine[0]) as isize + dx, (at / fine[0]) as isize + dy);
            if (0..fine[0] as isize).contains(&x) && (0..fine[1] as isize).contains(&y) {
                let to = &mut shape[y as usize * fine[0] + x as usize];
                *to = to.max(pixel[COLOURS]);
            }
        }
    }
    close_gaps(&mut shape, fine[0]);
    (0..size[0] * size[1])
        .map(|n| {
            let (x, y) = (n % size[0] * RIM_STEPS, n / size[0] * RIM_STEPS);
            let sum: f64 = (y..y + RIM_STEPS)
                .map(|y| shape[y * fine[0] + x..][..RIM_STEPS].iter().sum::<f64>())
                .sum();
            sum / (steps * steps)
        })
        .collect()
}

/// Makes solid what is clear in `shape` (`width` a row) and cannot be reached from its border.
fn close_gaps(shape: &mut [f64], width: usize) {
    const HALF: f64 = 0.5;
    let height = shape.len() / width;
    let mut outside = vec![false; shape.len()];
    let mut next: Vec<usize> = (0..shape.len())
        .filter(|at| {
            let (x, y) = (at % width, at / width);
            x == 0 || y == 0 || x == width - 1 || y == height - 1
        })
        .collect();
    while let Some(at) = next.pop() {
        if outside[at] || shape[at] >= HALF {
            continue;
        }
        outside[at] = true;
        let (x, y) = (at % width, at / width);
        next.extend((x > 0).then(|| at - 1));
        next.extend((x + 1 < width).then_some(at + 1));
        next.extend((y > 0).then(|| at - width));
        next.extend((y + 1 < height).then_some(at + width));
    }
    for (value, outside) in shape.iter_mut().zip(outside) {
        if !outside && *value < HALF {
            *value = 1.0;
        }
    }
}

// ---- the picture of the results rows ----

/// The picture's width and height, as the game's.
pub const RESULTS_SIZE: [usize; 2] = [56, 21];
/// Where the car is in it: left, top, width and height.
const RESULTS_ROOM: [f64; 4] = [2.0, 1.0, 52.0, 19.0];
/// The pixels a world unit takes in it: the game's cars are all to one scale, 47 to 52 pixels long.
const RESULTS_UNIT: f64 = 6.75;
/// The rows' dark blue, into which the car's edge fades.
const ROW_COLOUR: [f64; 3] = [33.0, 34.0, 120.0];
/// A pixel is the picture's when at least this much of it is the car.
const LEAST_COVER: f64 = 0.15;
/// The colour of what is clear.
const CLEAR: [u8; 3] = [0xFF, 0x00, 0xFF];

/// The car's picture for the results rows: red, green and blue, `RESULTS_SIZE` large. `unit` is the
/// pixels a world unit takes in `car` (`View::unit`).
pub fn results_picture(car: &Cutout, unit: f64) -> Vec<u8> {
    car.drawn_into(RESULTS_ROOM, RESULTS_SIZE, unit / RESULTS_UNIT)
        .iter()
        .flat_map(|pixel| {
            let cover = pixel[COLOURS];
            if cover < LEAST_COVER {
                return CLEAR;
            }
            std::array::from_fn(|k| byte(pixel[k] + (1.0 - cover) * ROW_COLOUR[k]))
        })
        .collect()
}

fn byte(value: f64) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What one pixel of a made-up drawing shows.
    #[derive(Clone, Copy)]
    enum Shown {
        Nothing,
        /// The car, in this red, green and blue.
        Paint([u8; 3]),
        /// Nothing behind this many panes.
        Panes(i32),
    }

    /// The cutout of a drawing of `size` whose pixels `shown` says.
    fn cutout(size: [usize; 2], shown: impl Fn(usize, usize) -> Shown) -> Result<Cutout, Invalid> {
        let drawn = |backdrop: u8| -> Vec<u8> {
            (0..size[0] * size[1])
                .flat_map(|n| match shown(n % size[0], n / size[0]) {
                    Shown::Nothing => [backdrop, backdrop, backdrop, 0],
                    Shown::Paint([r, g, b]) => [b, g, r, 0],
                    Shown::Panes(panes) => {
                        let through = (f64::from(backdrop) * PANE.powi(panes)).ceil() as u8;
                        [through, through, through, 0]
                    }
                })
                .collect()
        };
        Cutout::of(&drawn(0), &drawn(255), size[0])
    }

    const PAINT: [u8; 3] = [200, 100, 50];

    /// A plain car: a rectangle of paint `left`, `top`, `right`, `bottom`.
    fn block([left, top, right, bottom]: [usize; 4]) -> impl Fn(usize, usize) -> Shown {
        move |x, y| {
            if (left..right).contains(&x) && (top..bottom).contains(&y) {
                Shown::Paint(PAINT)
            } else {
                Shown::Nothing
            }
        }
    }

    /// The red, green and blue of a picture `width` wide at `x`, `y`.
    fn at(rgb: &[u8], width: usize, x: usize, y: usize) -> [u8; 3] {
        rgb.as_chunks::<3>().0[y * width + x]
    }

    const SHEET: usize = ICON_SHEET as usize;

    #[test]
    fn an_eye_looks_at_the_car_from_where_it_should() {
        let place = [10.0, 1.0, 20.0];
        let eye = RESULTS_VIEW.eye(place, 90.0, 1.0, 500.0);
        // The car's nose is towards x and its right towards minus z.
        assert!((eye.place[0] - 10.0).abs() < 1e-9 && eye.place[2] < 11.0);
        assert!(eye.place[1] > 1.0 && eye.zoom == 500.0);
        let away = |eye: &Eye| {
            let [x, y, z]: [f64; 3] = std::array::from_fn(|k| eye.place[k] - place[k]);
            (x * x + (y + AIM_DROP) * (y + AIM_DROP) + z * z).sqrt()
        };
        assert!((away(&eye) - RESULTS_VIEW.distance).abs() < 1e-9);
        // A car twice the largest is looked at from twice as far, and a unit of it is half as large.
        let far = RESULTS_VIEW.eye(place, 90.0, 2.0 * LARGEST_REACH, 500.0);
        assert!((away(&far) - 2.0 * RESULTS_VIEW.distance).abs() < 1e-9);
        assert_eq!(
            RESULTS_VIEW.unit(1.0, 500.0),
            2.0 * RESULTS_VIEW.unit(2.0 * LARGEST_REACH, 500.0)
        );
    }

    #[test]
    fn what_is_no_car_is_refused() {
        assert!(cutout([20, 20], |_, _| Shown::Nothing).is_err());
        assert!(Cutout::of(&[0; 16], &[0; 12], 2).is_err());
        assert!(Cutout::of(&[], &[], 0).is_err());
        // One cut by the picture's edge.
        assert!(
            cutout([20, 20], block([0, 5, 9, 9]))
                .unwrap()
                .room()
                .is_err()
        );
    }

    #[test]
    fn a_car_is_drawn_larger_until_it_is_nearly_the_picture() {
        let room = cutout([100, 100], block([40, 30, 70, 60]))
            .unwrap()
            .room()
            .unwrap();
        assert!((room - 0.96 / 0.4).abs() < 1e-9, "{room}");
    }

    #[test]
    fn glass_shows_the_sky_and_paint_does_not() {
        let car = cutout([5, 1], |x, _| match x {
            1 => Shown::Panes(1),
            2 => Shown::Paint(PAINT),
            3 => Shown::Panes(2),
            _ => Shown::Nothing,
        })
        .unwrap();
        assert_eq!(car.pixels[0], [0.0; 4]);
        for glass in [1, 3] {
            assert_eq!(car.pixels[glass], [SKY[0], SKY[1], SKY[2], 1.0]);
        }
        let paint = PAINT.map(|v| f64::from(v) * BRIGHTER);
        assert_eq!(car.pixels[2], [paint[0], paint[1], paint[2], 1.0]);
        assert_eq!(car.bounds, [1, 0, 4, 1]);
    }

    #[test]
    fn an_icon_fills_its_height_and_has_a_black_rim() {
        let car = cutout([400, 400], block([20, 100, 320, 290])).unwrap();
        let [icon, mask] = race_icon(&car);
        assert_eq!([icon.len(), mask.len()], [3 * SHEET * SHEET; 2]);
        let paint = PAINT.map(|v| byte(f64::from(v) * BRIGHTER));
        // 300 x 190 in 78 x 38: 60 x 38 from the room's left top corner.
        for (x, y) in [(2, 2), (61, 2), (2, 39), (61, 39), (30, 20)] {
            assert_eq!(at(&icon, SHEET, x, y), paint, "{x} {y}");
            assert_eq!(at(&mask, SHEET, x, y), [0; 3], "{x} {y}");
        }
        for (x, y) in [(1, 20), (62, 20), (30, 1), (30, 40)] {
            assert_eq!(at(&icon, SHEET, x, y), [0; 3], "{x} {y}");
            assert_eq!(at(&mask, SHEET, x, y), [0; 3], "{x} {y}");
        }
        // Faint a pixel farther out, and nothing beyond or on the rest of the sheet.
        assert!((1..255).contains(&at(&mask, SHEET, 0, 20)[0]));
        for (x, y) in [(64, 20), (82, 0), (0, 42), (255, 255)] {
            assert_eq!(at(&mask, SHEET, x, y), [255; 3], "{x} {y}");
        }
    }

    #[test]
    fn a_long_car_is_whole_and_stands_on_the_same_line() {
        let car = cutout([400, 100], block([10, 40, 390, 60])).unwrap();
        let [icon, mask] = race_icon(&car);
        assert_ne!(at(&icon, SHEET, 79, 38), [0; 3]);
        assert_eq!(at(&icon, SHEET, 80, 38), [0; 3]);
        assert_eq!(at(&mask, SHEET, 40, 40), [0; 3]);
        assert_eq!(at(&mask, SHEET, 40, 20), [255; 3]);
    }

    #[test]
    fn a_gap_the_car_goes_round_is_black() {
        let car = cutout([200, 200], |x, y| {
            if (60..120).contains(&x) && (60..120).contains(&y) {
                Shown::Nothing
            } else {
                block([20, 20, 180, 180])(x, y)
            }
        })
        .unwrap();
        let [icon, mask] = race_icon(&car);
        // 160 pixels in 38, from (2, 2): the gap's middle is at (90 - 20) * 38 / 160 + 2.
        assert_eq!(at(&icon, SHEET, 18, 18), [0; 3]);
        assert_eq!(at(&mask, SHEET, 18, 18), [0; 3]);
    }

    #[test]
    fn a_results_picture_keeps_the_scale_until_the_car_is_too_long() {
        let width = RESULTS_SIZE[0];
        let long = |right: usize| {
            let car = cutout([600, 100], block([10, 40, right, 60])).unwrap();
            // Ten pixels of the drawing to one of the picture's.
            let picture = results_picture(&car, 10.0 * RESULTS_UNIT);
            assert_eq!(picture.len(), 3 * width * RESULTS_SIZE[1]);
            assert_eq!(at(&picture, width, 1, 19), CLEAR);
            assert_eq!(at(&picture, width, 20, 20), CLEAR);
            (0..width)
                .filter(|&x| at(&picture, width, x, 19) != CLEAR)
                .count()
        };
        assert_eq!((long(210), long(410), long(590)), (20, 40, 52));
    }

    #[test]
    fn a_results_pictures_edge_fades_into_the_rows() {
        // The car's right column covers half a pixel.
        let car = cutout([100, 100], block([10, 40, 55, 60])).unwrap();
        let picture = results_picture(&car, 10.0 * RESULTS_UNIT);
        let half = std::array::from_fn(|k| {
            byte(f64::from(PAINT[k]) * BRIGHTER / 2.0 + ROW_COLOUR[k] / 2.0)
        });
        assert_eq!(at(&picture, RESULTS_SIZE[0], 6, 19), half);
        assert_eq!(at(&picture, RESULTS_SIZE[0], 7, 19), CLEAR);
    }
}
