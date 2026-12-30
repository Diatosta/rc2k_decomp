//! The small side pictures of the cars on the progress bar's end caps, beside the clocks of the
//! cars ahead and behind. The game's sheet has one for each of its first 23 cars: the car's picture
//! of the results rows, shrunk. Every other car (the game's further ones and the mods') gets one made
//! the same way, on a sheet of its own; a mod's car without a results picture has it from its icon.
//!
//! The game's small pictures are 36 by 13 pixels: the car fills the width or the height and stands
//! on the bottom row. The made ones are laid the same way (`shrink`).

use crate::gfx::big_picture::BigPicture;
use crate::hud::panels::{OF_GAME, stage_rect};
use crate::race::car_def::{ICON_SHEET, ICON_SIZE};
use crate::screens::best_scores::{FIRST_CAR_GLYPH, car_glyph};

/// A small picture's width and height in pixels.
pub const SIZE: [usize; 2] = [36, 13];
/// The clear pixels round each picture of the made sheet, so that none shows at another's edge
/// when the sheet is drawn stretched.
const GAP: usize = 1;
/// The smallest side of the made sheet; a sheet with more pictures than fit doubles it.
const LEAST_SIDE: usize = 256;
/// The alpha from which a pixel of a picture counts as the car: fainter ones are its soft edge or
/// the noise of its mask, and do not make the car smaller.
const CAR_ALPHA: u32 = 0x20;

/// Which small picture a car has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmallCar {
    /// The game's own: its rectangle's number in the HUD's table.
    OfGame(u32),
    /// One made from another picture of the car.
    Made(Source),
}

/// The picture a small one is made from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    /// The results picture a mod gave the car with this number.
    Results(u32),
    /// The icon a mod gave the car: the numbers of the picture and its mask.
    Icon { picture: u32, mask: u32 },
    /// The results picture of the car of the game with this number, on the menus' sprite sheet.
    GameResults(u32),
}

/// The small picture of car `number`: `own` is the picture of the car a mod gave it to make one from,
/// if one did, and `model` the car of the game whose model it has (none for a number that is no
/// car's, which shows what the game's table gives it).
pub fn small_car(number: u32, own: Option<Source>, model: Option<u32>) -> SmallCar {
    match (own, model) {
        (Some(own), _) => SmallCar::Made(own),
        (None, Some(model)) if model >= OF_GAME => SmallCar::Made(Source::GameResults(model)),
        (None, model) => SmallCar::OfGame(stage_rect(model.unwrap_or(number))),
    }
}

/// A part of a picture: `rect` (left, top, width and height) in the pixels of the game's picture,
/// which is `of` large; the picture in use may be a larger one of the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    of: [u32; 2],
    rect: [u32; 4],
}

/// The icon in the picture a mod gave a car: the left top of a sheet as large as the game's.
pub const MOD_ICON: Part = Part {
    of: [ICON_SHEET; 2],
    rect: [0, 0, ICON_SIZE[0], ICON_SIZE[1]],
};

/// Where the results picture of `car`, one of the game's cars past the first three, is on the menus'
/// first sprite sheet: rows of thirteen, a line between them.
pub fn game_results_part(car: u32) -> Part {
    const SHEET: [u32; 2] = [800, 600];
    /// The first of these cars: the first three's are elsewhere on the sheet.
    const FIRST_CAR: u32 = 3;
    const LEFT_TOP: [u32; 2] = [1, 112];
    const SIZE: [u32; 2] = [56, 21];
    const ACROSS: u32 = 13;
    const LINE: u32 = 1;
    let place = car_glyph(car).saturating_sub(FIRST_CAR_GLYPH + FIRST_CAR);
    let [left, top] = LEFT_TOP;
    Part {
        of: SHEET,
        rect: [
            left + place % ACROSS * (SIZE[0] + LINE),
            top + place / ACROSS * (SIZE[1] + LINE),
            SIZE[0],
            SIZE[1],
        ],
    }
}

/// A rectangle of a picture in pixels: left, top, right, bottom.
type Bounds = [usize; 4];

impl Part {
    /// Where the part lies in `picture`.
    fn bounds(&self, picture: &BigPicture) -> Bounds {
        let [left, top, width, height] = self.rect;
        let across = |x: u32| (x * picture.width / self.of[0]).min(picture.width) as usize;
        let down = |y: u32| (y * picture.height / self.of[1]).min(picture.height) as usize;
        [
            across(left),
            down(top),
            across(left + width),
            down(top + height),
        ]
    }
}

/// The part of `within` that holds the car; none when nothing is in it.
fn car_bounds(sheet: &BigPicture, within: Bounds) -> Option<Bounds> {
    let [left, top, right, bottom] = within;
    let mut found: Option<Bounds> = None;
    for y in top..bottom {
        for x in left..right {
            if sheet.pixels[y * sheet.width as usize + x] >> 24 < CAR_ALPHA {
                continue;
            }
            let [l, t, r, b] = found.unwrap_or([x, y, x + 1, y + 1]);
            found = Some([l.min(x), t.min(y), r.max(x + 1), b.max(y + 1)]);
        }
    }
    found
}

/// The source pixels the stretch `from .. to` covers inside `low .. high`, each with the share of
/// it that is covered.
fn covered(from: f64, to: f64, low: usize, high: usize) -> impl Iterator<Item = (usize, f64)> {
    let first = (from.floor().max(low as f64)) as usize;
    let last = (to.ceil().max(low as f64) as usize).min(high);
    (first..last).filter_map(move |n| {
        let share = to.min(n as f64 + 1.0) - from.max(n as f64);
        (share > 0.0).then_some((n, share))
    })
}

/// The small picture (`SIZE` pixels, 0xAARRGGBB) of the car in `part` of `picture`, or in all of it:
/// the whole car in its own proportions, as large as fits, in the middle and standing on the bottom
/// row. Each pixel is the mean of what it covers, the colours weighted by their alpha. None where
/// there is no car.
pub fn shrink(picture: &BigPicture, part: Option<Part>) -> Option<Vec<u32>> {
    let within = match part {
        Some(part) => part.bounds(picture),
        None => [0, 0, picture.width as usize, picture.height as usize],
    };
    let [left, top, right, bottom] = car_bounds(picture, within)?;
    let [width, height] = SIZE;
    // Source pixels to a pixel of the small picture.
    let step = ((right - left) as f64 / width as f64).max((bottom - top) as f64 / height as f64);
    let x0 = (left + right) as f64 / 2.0 - step * width as f64 / 2.0;
    let y0 = bottom as f64 - step * height as f64;
    let mut out = Vec::with_capacity(width * height);
    for y in 0..height {
        let from_y = y0 + step * y as f64;
        for x in 0..width {
            let from_x = x0 + step * x as f64;
            // Alpha, red, green, blue.
            let mut sums = [0.0f64; 4];
            for (sy, high) in covered(from_y, from_y + step, top, bottom) {
                for (sx, wide) in covered(from_x, from_x + step, left, right) {
                    let [a, r, g, b] =
                        picture.pixels[sy * picture.width as usize + sx].to_be_bytes();
                    let alpha = f64::from(a) * high * wide;
                    sums[0] += alpha;
                    for (sum, colour) in sums[1..].iter_mut().zip([r, g, b]) {
                        *sum += alpha * f64::from(colour);
                    }
                }
            }
            let byte = |v: f64| v.round().clamp(0.0, 255.0) as u8;
            out.push(if sums[0] > 0.0 {
                u32::from_be_bytes([
                    byte(sums[0] / (step * step)),
                    byte(sums[1] / sums[0]),
                    byte(sums[2] / sums[0]),
                    byte(sums[3] / sums[0]),
                ])
            } else {
                0
            });
        }
    }
    Some(out)
}

/// The made small pictures on one square sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sheet {
    /// The sheet's side in pixels.
    pub side: usize,
    /// Its pixels, 0xAARRGGBB.
    pub pixels: Vec<u32>,
}

impl Sheet {
    /// How far apart the pictures stand, across and down.
    const PITCH: [usize; 2] = [SIZE[0] + 2 * GAP, SIZE[1] + 2 * GAP];

    /// How many pictures a sheet of `side` holds.
    fn room(side: usize) -> usize {
        (side / Self::PITCH[0]) * (side / Self::PITCH[1])
    }

    /// The sheet of `pictures`, each as `shrink` makes it.
    pub fn of(pictures: &[Vec<u32>]) -> Self {
        let mut side = LEAST_SIDE;
        while Self::room(side) < pictures.len() {
            side *= 2;
        }
        let mut sheet = Self {
            side,
            pixels: vec![0; side * side],
        };
        for (n, picture) in pictures.iter().enumerate() {
            let [left, top] = sheet.corner(n);
            for (y, row) in picture.as_chunks::<{ SIZE[0] }>().0.iter().enumerate() {
                let at = (top + y) * side + left;
                sheet.pixels[at..at + SIZE[0]].copy_from_slice(row);
            }
        }
        sheet.spread_colours();
        sheet
    }

    /// The left and top of picture `n`.
    fn corner(&self, n: usize) -> [usize; 2] {
        let across = self.side / Self::PITCH[0];
        [
            (n % across) * Self::PITCH[0] + GAP,
            (n / across) * Self::PITCH[1] + GAP,
        ]
    }

    /// Picture `n`'s rectangle: left, top, width, height.
    pub fn rect(&self, n: usize) -> [u32; 4] {
        let [left, top] = self.corner(n);
        [left, top, SIZE[0], SIZE[1]].map(|v| v as u32)
    }

    /// The clear pixels beside a car take the mean colour of the car's pixels next to them (and
    /// stay clear): the sheet is drawn stretched, and black would show as a dark rim.
    fn spread_colours(&mut self) {
        let side = self.side;
        let before = self.pixels.clone();
        for (at, pixel) in self.pixels.iter_mut().enumerate() {
            if *pixel != 0 {
                continue;
            }
            let (x, y) = (at % side, at / side);
            let mut sums = [0u32; 3];
            let mut count = 0;
            for ny in y.saturating_sub(1)..(y + 2).min(side) {
                for nx in x.saturating_sub(1)..(x + 2).min(side) {
                    let [alpha, colour @ ..] = before[ny * side + nx].to_be_bytes();
                    if alpha != 0 {
                        count += 1;
                        for (sum, c) in sums.iter_mut().zip(colour) {
                            *sum += u32::from(c);
                        }
                    }
                }
            }
            if count > 0 {
                let [r, g, b] = sums.map(|sum| (sum / count) as u8);
                *pixel = u32::from_be_bytes([0, r, g, b]);
            }
        }
    }

    /// The pixels as bytes of red, green, blue and alpha.
    pub fn rgba(&self) -> Vec<u8> {
        self.pixels
            .iter()
            .flat_map(|pixel| {
                let [a, r, g, b] = pixel.to_be_bytes();
                [r, g, b, a]
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: u32 = 0xFFFF_0000;

    /// An icon sheet `scale` times the game's size with a block of `colour` in the icon at `corner`,
    /// `block` (left, top, right, bottom) in the game's pixels from there.
    fn sheet(scale: u32, corner: [u32; 2], block: [u32; 4], colour: u32) -> BigPicture {
        let side = ICON_SHEET * scale;
        let inside = |x: u32, y: u32| {
            let (x, y) = (x / scale, y / scale);
            (corner[0] + block[0]..corner[0] + block[2]).contains(&x)
                && (corner[1] + block[1]..corner[1] + block[3]).contains(&y)
        };
        BigPicture {
            width: side,
            height: side,
            pixels: (0..side * side)
                .map(|n| {
                    if inside(n % side, n / side) {
                        colour
                    } else {
                        0
                    }
                })
                .collect(),
        }
    }

    /// The icon at `corner` of an icon sheet.
    fn icon(corner: [u32; 2]) -> Option<Part> {
        Some(Part {
            rect: [corner[0], corner[1], ICON_SIZE[0], ICON_SIZE[1]],
            ..MOD_ICON
        })
    }

    /// The bounds of the pixels that are not clear.
    fn filled(picture: &[u32]) -> Bounds {
        let page = BigPicture {
            width: SIZE[0] as u32,
            height: SIZE[1] as u32,
            pixels: picture.to_vec(),
        };
        car_bounds(&page, [0, 0, SIZE[0], SIZE[1]]).unwrap()
    }

    #[test]
    fn a_car_has_its_own_picture() {
        let icon = Source::Icon {
            picture: 3000,
            mask: 3001,
        };
        // The game's first cars: the game's pictures, as before.
        for car in 0..OF_GAME {
            assert_eq!(
                small_car(car, None, Some(car)),
                SmallCar::OfGame(0x29 + car)
            );
        }
        // The game's further cars: from their results pictures.
        for car in OF_GAME..34 {
            assert_eq!(
                small_car(car, None, Some(car)),
                SmallCar::Made(Source::GameResults(car))
            );
        }
        // A mod's car: its own picture, or without one its model's.
        for own in [icon, Source::Results(40)] {
            assert_eq!(small_car(40, Some(own), Some(3)), SmallCar::Made(own));
        }
        assert_eq!(small_car(40, None, Some(3)), SmallCar::OfGame(0x2C));
        assert_eq!(
            small_car(40, None, Some(30)),
            SmallCar::Made(Source::GameResults(30))
        );
        // A car of the game a mod gave an icon.
        assert_eq!(small_car(7, Some(icon), Some(7)), SmallCar::Made(icon));
        // No car's number: what the game's table gives it.
        assert_eq!(small_car(99, None, None), SmallCar::OfGame(0x3F));
    }

    #[test]
    fn the_games_results_pictures_are_where_its_sheet_has_them() {
        assert_eq!(game_results_part(3).rect, [1, 112, 56, 21]);
        assert_eq!(game_results_part(16).rect, [1, 134, 56, 21]);
        assert_eq!(game_results_part(23).rect, [400, 134, 56, 21]);
        // These two are in each other's place.
        assert_eq!(game_results_part(24).rect, [514, 134, 56, 21]);
        assert_eq!(game_results_part(25).rect, [457, 134, 56, 21]);
        assert_eq!(game_results_part(33).rect, [229, 156, 56, 21]);
    }

    #[test]
    fn a_picture_of_a_car_alone_is_taken_whole() {
        let picture = BigPicture {
            width: 56,
            height: 21,
            pixels: (0..56 * 21)
                .map(|n| if n % 56 < 52 { RED } else { 0 })
                .collect(),
        };
        let small = shrink(&picture, None).unwrap();
        let [left, top, right, bottom] = filled(&small);
        assert_eq!((top, bottom), (0, 13));
        assert!((32..=34).contains(&(right - left)));
    }

    #[test]
    fn a_wide_car_fills_the_width_and_stands_on_the_bottom() {
        // 72 by 20 at half size: 36 by 10.
        let small = shrink(&sheet(1, [0, 0], [4, 6, 76, 26], RED), icon([0, 0])).unwrap();
        assert_eq!(small.len(), SIZE[0] * SIZE[1]);
        assert_eq!(filled(&small), [0, 3, 36, 13]);
        assert!(small[3 * SIZE[0]..].iter().all(|&p| p == RED));
    }

    #[test]
    fn a_high_car_keeps_its_proportions_in_the_middle() {
        // 40 by 39 at a third: 13.3 by 13.
        let small = shrink(&sheet(1, [82, 42], [10, 1, 50, 40], RED), icon([82, 42])).unwrap();
        let [left, top, right, bottom] = filled(&small);
        assert_eq!((top, bottom), (0, 13));
        assert_eq!(left, SIZE[0] - right);
        assert!((13..=15).contains(&(right - left)), "{left} .. {right}");
    }

    #[test]
    fn a_larger_picture_of_the_sheet_gives_the_same() {
        let block = [3, 2, 70, 40];
        let one = shrink(&sheet(1, [164, 84], block, RED), icon([164, 84]));
        assert_eq!(
            shrink(&sheet(4, [164, 84], block, RED), icon([164, 84])),
            one
        );
    }

    #[test]
    fn a_pixel_is_the_mean_of_what_it_covers() {
        // Two halves of a car 72 by 26, red over blue in stripes of one row: purple.
        let mut page = sheet(1, [0, 0], [0, 0, 72, 26], RED);
        for (n, p) in page.pixels.iter_mut().enumerate() {
            if *p != 0 && (n / ICON_SHEET as usize) % 2 == 1 {
                *p = 0xFF00_00FF;
            }
        }
        let small = shrink(&page, icon([0, 0])).unwrap();
        assert!(small.iter().all(|&p| p == 0xFF80_0080));
        // Half of the pixels clear: half the alpha, the colour not darkened.
        for p in page.pixels.iter_mut().filter(|p| **p == 0xFF00_00FF) {
            *p = 0;
        }
        let small = shrink(&page, icon([0, 0])).unwrap();
        assert!(small[SIZE[0]..].iter().all(|&p| p & 0xFF_FFFF == 0xFF_0000));
        assert!((0x70..0x90).contains(&(small[6 * SIZE[0] + 18] >> 24)));
    }

    #[test]
    fn an_empty_icon_has_no_picture() {
        assert_eq!(
            shrink(&sheet(1, [0, 0], [0, 0, 0, 0], RED), icon([0, 0])),
            None
        );
        assert_eq!(
            shrink(&sheet(1, [0, 0], [0, 0, 9, 9], 0x0800_0000), icon([0, 0])),
            None
        );
    }

    #[test]
    fn the_sheet_holds_any_number_of_pictures_apart() {
        for count in [0, 1, 102, 103, 1000] {
            let pictures = vec![vec![RED; SIZE[0] * SIZE[1]]; count];
            let sheet = Sheet::of(&pictures);
            assert_eq!(sheet.pixels.len(), sheet.side * sheet.side);
            assert_eq!(sheet.side == LEAST_SIDE, count <= 102, "{count}");
            // None over another or past the sheet.
            let shown = sheet.pixels.iter().filter(|&&p| p == RED).count();
            assert_eq!(shown, count * SIZE[0] * SIZE[1]);
            for n in 0..count {
                let [left, top, width, height] = sheet.rect(n).map(|v| v as usize);
                assert!(left >= GAP && left + width + GAP <= sheet.side);
                assert!(top >= GAP && top + height + GAP <= sheet.side);
                assert_eq!(sheet.pixels[top * sheet.side + left], RED);
                // The rim is clear and has the car's colour.
                assert_eq!(sheet.pixels[(top - 1) * sheet.side + left], RED & 0xFF_FFFF);
            }
        }
        assert_eq!(
            Sheet::of(&[vec![0x8001_0203; SIZE[0] * SIZE[1]]]).rgba()[4 * (LEAST_SIDE + 1)..][..4],
            [1, 2, 3, 0x80]
        );
    }
}
