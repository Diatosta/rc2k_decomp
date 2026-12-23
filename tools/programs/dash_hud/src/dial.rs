//! The rev counter's dial: the mod's blank dial picture with one car's scale painted on it.
//!
//! The mod ships `programs/dial.png`, a dial face with nothing on it. A car's engine may top
//! at 7000 revs a minute or at 9500, so the scale is not drawn in the file: the program reads
//! the file's pixels ([`rc2k_program::guest::read_picture`]), paints the scale of the car in use
//! on them and hands the result to the game as a picture of its own making
//! ([`rc2k_program::guest::make_picture`]). [`paint_dial`] is the painting: plain pixel work.
//!
//! Every edge is painted smooth: a pixel that a mark covers in part is mixed with the mark's
//! colour in part ([`cover`]). The game draws the dial larger or smaller than its 256 pixels,
//! as the screen's size asks, and a picture with smooth edges stays clean when it is scaled.

use crate::FONT_FILE;
use rc2k_program::error::Error;
use rc2k_program::guest;
use rc2k_program::hud::Engine;
use rc2k_program::picture::Pixels;
use std::f32::consts::PI;

/// The mod's blank dial, by its path in the mod (the file mods/dash_hud/programs/dial.png): 256
/// by 256 pixels.
pub const DIAL_FILE: &str = "programs/dial.png";

// The places of the scale on the dial, in pixels of the dial picture. A place is measured from
// the picture's top left corner, so the pixel in column 3 of row 5 covers the places from
// (3.0, 5.0) to (4.0, 6.0) and its middle is at (3.5, 5.5).
/// The centre of the dial picture, both across and down.
const CENTRE: f32 = 128.0;
/// How far from the centre the outer end of every tick mark is.
const TICK_OUTER: f32 = 112.0;
/// The inner end of a tick at a whole thousand, and of the short tick at each half.
const THOUSAND_TICK_INNER: f32 = 94.0;
const HALF_TICK_INNER: f32 = 103.0;
/// How wide the two kinds of tick are.
const THOUSAND_TICK_WIDTH: f32 = 3.0;
const HALF_TICK_WIDTH: f32 = 2.0;
/// How far from the centre the middle of each number is, and how high a line of its font is.
const NUMBER_RADIUS: f32 = 76.0;
const NUMBER_HEIGHT: u32 = 26;
/// The red zone is a band along the rim, between these two distances from the centre.
const RED_INNER: f32 = 104.0;
const RED_OUTER: f32 = 112.0;

// Angles are in radians, 0 to the right and growing clockwise, as the game's drawings have them.
/// Where the scale begins (0 revs): down and to the left.
const SCALE_START: f32 = 0.75 * PI;
/// How far the scale sweeps, clockwise, to its last number: three quarters of a turn.
const SCALE_SWEEP: f32 = 1.5 * PI;

const WHITE: [u8; 4] = [235, 235, 235, 255];
const RED: [u8; 4] = [230, 40, 30, 255];

/// The revs a number of the scale stands for: the dial counts in thousands.
const REVS_PER_NUMBER: f32 = 1000.0;

/// The figures of a car's engine that show on its dial. Two cars with the same figures have
/// the same dial, so this is also what the program compares to know that the car changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    /// The last number of the scale, in thousands of revs a minute: the engine's top revs
    /// rounded up (an engine that tops at 8500 has a scale to 9).
    pub last_number: u32,
    /// Where the red zone begins, in revs a minute.
    pub red_line_rpm: f32,
    /// The engine's top revs, where the red zone ends.
    pub max_rpm: f32,
}

impl Scale {
    /// The scale for an engine.
    pub fn of(engine: &Engine) -> Scale {
        Scale {
            last_number: (engine.max_rpm / REVS_PER_NUMBER).ceil() as u32,
            red_line_rpm: engine.red_line_rpm,
            max_rpm: engine.max_rpm,
        }
    }

    /// The angle at which `rpm` lies on the scale. The needle is turned to it, and the marks
    /// are painted at it.
    pub fn angle(&self, rpm: f32) -> f32 {
        let end_of_scale = self.last_number as f32 * REVS_PER_NUMBER;
        // Revs past either end of the scale stay at that end.
        let share = (rpm / end_of_scale).clamp(0.0, 1.0);
        SCALE_START + share * SCALE_SWEEP
    }
}

/// The place `radius` pixels from the dial's centre at `angle`.
fn at(angle: f32, radius: f32) -> (f32, f32) {
    (CENTRE + radius * angle.cos(), CENTRE + radius * angle.sin())
}

/// How much of a pixel a shape covers, from 0.0 (none) to 1.0 (all of it), when the pixel's
/// middle is `outside` pixels outside the shape's edge (a negative number is inside it).
///
/// A pixel well inside is covered whole and one well outside not at all. A pixel the edge runs
/// through is covered in part, and painting it in part is what makes a slanted edge look
/// smooth and not like a staircase.
fn cover(outside: f32) -> f32 {
    (0.5 - outside).clamp(0.0, 1.0)
}

/// Paints `color` over the pixel in column `x` of row `y`, as much as `cover` says (0.0 to 1.0).
///
/// The painting loops call this only for the pixels a shape covers, and it is a function of its
/// own, not written into them: the game counts a loop's instructions by its whole body each time
/// round, the branches not taken with them, so a loop over many pixels that are left as they are
/// is kept short.
#[inline(never)]
fn paint_pixel(dial: &mut Pixels, x: i32, y: i32, color: [u8; 4], cover: f32) {
    // Rounded to the nearest whole alpha (the number is not negative, so adding a half and
    // cutting the fraction off rounds it; `f32::round` is a call of its own in WebAssembly).
    let alpha = (f32::from(color[3]) * cover + 0.5) as u8;
    // `blend_pixel` mixes the colour with what the pixel holds, by the alpha; none leaves it.
    dial.blend_pixel(x, y, [color[0], color[1], color[2], alpha]);
}

/// How far past a shape's edge a pixel's middle may be and still be painted a little: [`cover`]
/// is 0 from half a pixel out.
const EDGE_REACH: f32 = 0.5;

/// The places `t` (in pixels along a row) at which `slope * t + start` lies from `low` to `high`,
/// as the lowest and the highest; an empty range (the lowest above the highest) when none do.
fn span(slope: f32, start: f32, low: f32, high: f32) -> (f32, f32) {
    if slope.abs() < 1e-6 {
        // The same all along the row: everywhere or nowhere.
        return if (low..=high).contains(&start) {
            (f32::MIN, f32::MAX)
        } else {
            (f32::MAX, f32::MIN)
        };
    }
    let (a, b) = ((low - start) / slope, (high - start) / slope);
    (a.min(b), a.max(b))
}

/// The columns (or rows) of the pixels that the places from `low` to `high` touch, with one
/// more on each side for the smoothed edge.
fn pixels_between(low: f32, high: f32) -> std::ops::RangeInclusive<i32> {
    (low.floor() as i32 - 1)..=(high.ceil() as i32 + 1)
}

/// Paints a straight mark along the dial's radius at `angle`, from `inner` to `outer` pixels
/// from the centre and `width` pixels wide.
fn radial_mark(dial: &mut Pixels, angle: f32, inner: f32, outer: f32, width: f32, color: [u8; 4]) {
    // The direction along the mark (out from the centre), and the direction across it.
    let (along_x, along_y) = (angle.cos(), angle.sin());
    let (across_x, across_y) = (-along_y, along_x);
    // The mark is a rectangle. Its four corners give the pixels worth looking at.
    let half_width = width / 2.0;
    let mut corners_x = [0.0; 4];
    let mut corners_y = [0.0; 4];
    let ends_and_sides = [
        (inner, -half_width),
        (inner, half_width),
        (outer, -half_width),
        (outer, half_width),
    ];
    for (corner, (radius, side)) in ends_and_sides.into_iter().enumerate() {
        corners_x[corner] = CENTRE + along_x * radius + across_x * side;
        corners_y[corner] = CENTRE + along_y * radius + across_y * side;
    }
    let columns = pixels_between(
        corners_x.iter().copied().fold(f32::MAX, f32::min),
        corners_x.iter().copied().fold(f32::MIN, f32::max),
    );
    let rows = pixels_between(
        corners_y.iter().copied().fold(f32::MAX, f32::min),
        corners_y.iter().copied().fold(f32::MIN, f32::max),
    );
    for y in rows {
        let from_centre_y = y as f32 + 0.5 - CENTRE;
        // Along the row, `along` and `across` (below) change steadily with the column: the
        // pixels near enough the mark to be painted are one run of the row, worked out at once,
        // so a slanted mark does not cost the whole square round it.
        let (along_low, along_high) = span(
            along_x,
            from_centre_y * along_y,
            inner - EDGE_REACH,
            outer + EDGE_REACH,
        );
        let (across_low, across_high) = span(
            across_x,
            from_centre_y * across_y,
            -half_width - EDGE_REACH,
            half_width + EDGE_REACH,
        );
        let (low, high) = (along_low.max(across_low), along_high.min(across_high));
        if low > high {
            continue;
        }
        // The columns whose middles (x + 0.5 - CENTRE) are in the run, a column more each side
        // for the rounding, inside the square round the mark.
        let first = ((low + CENTRE - 0.5).floor() as i32)
            .saturating_sub(1)
            .max(*columns.start());
        let last = ((high + CENTRE - 0.5).ceil() as i32)
            .saturating_add(1)
            .min(*columns.end());
        for x in first..=last {
            // The middle of the pixel, as seen from the dial's centre.
            let from_centre_x = x as f32 + 0.5 - CENTRE;
            // How far out along the mark's direction the pixel is, and how far to its side.
            let along = from_centre_x * along_x + from_centre_y * along_y;
            let across = from_centre_x * across_x + from_centre_y * across_y;
            // How far the pixel is outside the mark: past one of its ends, or past a side.
            let past_an_end = (inner - along).max(along - outer);
            let past_a_side = across.abs() - half_width;
            // How much of the pixel the mark covers: what of it is inside both the ends and the
            // sides. At a corner of the mark that is a part of a part, so the corner is as sharp
            // as the mark's edges. Each pixel is painted once, so the smoothed edge is mixed in
            // once.
            let covered = cover(past_an_end) * cover(past_a_side);
            if covered > 0.0 {
                paint_pixel(dial, x, y, color, covered);
            }
        }
    }
}

/// Paints the red zone: a band along the rim from the red line to the engine's top revs.
fn red_zone(dial: &mut Pixels, scale: &Scale) {
    let (from, to) = (scale.angle(scale.red_line_rpm), scale.angle(scale.max_rpm));
    let sweep = to - from;
    if sweep <= 0.0 {
        return;
    }
    // The band is a bent strip. The pixels worth looking at are those round its four corners
    // and round the places where it is furthest right, down, left and up: there the rim
    // crosses a quarter turn (angle 0, a quarter, a half, three quarters of a turn, ...).
    let mut furthest = vec![
        at(from, RED_INNER),
        at(from, RED_OUTER),
        at(to, RED_INNER),
        at(to, RED_OUTER),
    ];
    let quarter_turn = PI / 2.0;
    let mut quarter = (from / quarter_turn).ceil() * quarter_turn;
    while quarter < to {
        furthest.push(at(quarter, RED_OUTER));
        quarter += quarter_turn;
    }
    let columns = pixels_between(
        furthest
            .iter()
            .map(|place| place.0)
            .fold(f32::MAX, f32::min),
        furthest
            .iter()
            .map(|place| place.0)
            .fold(f32::MIN, f32::max),
    );
    let rows = pixels_between(
        furthest
            .iter()
            .map(|place| place.1)
            .fold(f32::MAX, f32::min),
        furthest
            .iter()
            .map(|place| place.1)
            .fold(f32::MIN, f32::max),
    );
    // The band's two ends are straight lines out from the centre. How far a pixel is past an end
    // is how far it is from that line, on the line's outer side: the cross product of the end's
    // direction and the pixel's place.
    let (start_x, start_y) = (from.cos(), from.sin());
    let (end_x, end_y) = (to.cos(), to.sin());
    // A pixel whose middle is this near the centre or this far out may be painted.
    let nearest = (RED_INNER - EDGE_REACH) * (RED_INNER - EDGE_REACH);
    let furthest = (RED_OUTER + EDGE_REACH) * (RED_OUTER + EDGE_REACH);
    for y in rows {
        let from_centre_y = y as f32 + 0.5 - CENTRE;
        // The row crosses the ring of the band in one run of pixels, or two where it also
        // crosses the ring's hole: only those are looked at, not the whole square round the band.
        let down_squared = from_centre_y * from_centre_y;
        if down_squared > furthest {
            continue;
        }
        let outer = (furthest - down_squared).sqrt();
        let inner = if down_squared < nearest {
            (nearest - down_squared).sqrt()
        } else {
            0.0
        };
        for (low, high) in [(-outer, -inner), (inner, outer)] {
            // The columns whose middles (x + 0.5 - CENTRE) are in the run, inside the square.
            let first = ((low + CENTRE - 0.5).ceil() as i32).max(*columns.start());
            let last = ((high + CENTRE - 0.5).floor() as i32).min(*columns.end());
            for x in first..=last {
                let from_centre_x = x as f32 + 0.5 - CENTRE;
                let radius = (from_centre_x * from_centre_x + down_squared).sqrt();
                // How far the pixel is outside the band across it: nearer the centre, or past
                // the rim.
                let past_an_edge = (RED_INNER - radius).max(radius - RED_OUTER);
                // How far the pixel is inside each end: after the start (clockwise of it) and
                // before the end.
                let after_start = start_x * from_centre_y - start_y * from_centre_x;
                let before_end = from_centre_x * end_y - from_centre_y * end_x;
                // A band of up to half a turn is where the pixel is inside both ends; a longer
                // one is where it is inside either.
                let past_an_end = if sweep <= PI {
                    -after_start.min(before_end)
                } else {
                    -after_start.max(before_end)
                };
                // What of the pixel is inside both the band's edges and its ends.
                let covered = cover(past_an_edge) * cover(past_an_end);
                if covered > 0.0 {
                    paint_pixel(dial, x, y, RED, covered);
                }
            }
        }
    }
}

/// Paints the number `number` of the scale (the thousands of revs) in the mod's font.
fn number(dial: &mut Pixels, scale: &Scale, number: u32) -> Result<(), Error> {
    let text = number.to_string();
    // The game draws the digits with the mod's font file and gives them as pixels: white
    // letters whose alpha says how much of each pixel a letter covers. The picture is the
    // whole line: as high as asked, with room above, below and beside the digits.
    let digits = guest::text_pixels(FONT_FILE, &text, NUMBER_HEIGHT)?;
    // Where in that picture the digits themselves are, in its pixels: the game measures the
    // text in line heights, and `at_size` makes that pixels of a line this high.
    let ink = guest::text_box(FONT_FILE, &text)?.at_size(NUMBER_HEIGHT as f32);
    let (ink_middle_x, ink_middle_y) = ((ink.left + ink.right) / 2.0, (ink.top + ink.bottom) / 2.0);
    // Put the middle of the digits on the number's place on the scale. The picture is painted
    // at whole pixels, so its letters stay as sharp as the game drew them.
    let (x, y) = at(scale.angle(number as f32 * REVS_PER_NUMBER), NUMBER_RADIUS);
    let left = (x - ink_middle_x).round() as i32;
    let top = (y - ink_middle_y).round() as i32;
    // The numbers of the red zone are red, the others white.
    let in_red_zone = number as f32 * REVS_PER_NUMBER >= scale.red_line_rpm;
    dial.draw(&digits, left, top, if in_red_zone { RED } else { WHITE });
    Ok(())
}

/// The dial for `scale`: a copy of the blank dial `blank` with the red zone, the tick marks
/// and the numbers painted on it.
pub fn paint_dial(blank: &Pixels, scale: &Scale) -> Result<Pixels, Error> {
    let mut dial = blank.clone();
    // The red zone first: the ticks at its thousands are painted over it.
    red_zone(&mut dial, scale);
    for thousand in 0..=scale.last_number {
        let revs = thousand as f32 * REVS_PER_NUMBER;
        // A long tick and a number at each thousand.
        radial_mark(
            &mut dial,
            scale.angle(revs),
            THOUSAND_TICK_INNER,
            TICK_OUTER,
            THOUSAND_TICK_WIDTH,
            WHITE,
        );
        number(&mut dial, scale, thousand)?;
        // A short tick half way to the next thousand.
        if thousand < scale.last_number {
            radial_mark(
                &mut dial,
                scale.angle(revs + REVS_PER_NUMBER / 2.0),
                HALF_TICK_INNER,
                TICK_OUTER,
                HALF_TICK_WIDTH,
                WHITE,
            );
        }
    }
    Ok(dial)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scale() -> Scale {
        Scale {
            last_number: 9,
            red_line_rpm: 7600.0,
            max_rpm: 8500.0,
        }
    }

    /// The pixel that holds the place `radius` pixels from the centre at `angle`.
    fn pixel_at(dial: &Pixels, angle: f32, radius: f32) -> [u8; 4] {
        let (x, y) = at(angle, radius);
        dial.pixel(x.floor() as i32, y.floor() as i32).unwrap()
    }

    const CLEAR: [u8; 4] = [0, 0, 0, 0];

    #[test]
    fn the_scale_runs_three_quarters_of_a_turn_and_holds_at_its_ends() {
        let scale = scale();
        assert_eq!(scale.angle(0.0), SCALE_START);
        assert!((scale.angle(9000.0) - (SCALE_START + SCALE_SWEEP)).abs() < 1e-5);
        assert!((scale.angle(4500.0) - (SCALE_START + SCALE_SWEEP / 2.0)).abs() < 1e-5);
        assert_eq!(scale.angle(-50.0), scale.angle(0.0));
        assert_eq!(scale.angle(20_000.0), scale.angle(9000.0));
    }

    #[test]
    fn a_mark_is_solid_inside_clear_outside_and_smooth_at_its_edge() {
        // A mark pointing right, 3 pixels wide: the places from 94 to 112 pixels right of the
        // centre, and from 1.5 above the centre's height to 1.5 below it.
        let mut dial = Pixels::new(256, 256);
        radial_mark(&mut dial, 0.0, THOUSAND_TICK_INNER, TICK_OUTER, 3.0, WHITE);
        // The rows 127 and 128 lie whole inside it; the rows 126 and 129 are half covered.
        assert_eq!(dial.pixel(128 + 100, 127), Some(WHITE));
        assert_eq!(dial.pixel(128 + 100, 128), Some(WHITE));
        let edge = dial.pixel(128 + 100, 126).unwrap();
        assert_eq!(&edge[..3], &WHITE[..3]);
        assert!((120..=135).contains(&edge[3]), "{edge:?}");
        assert_eq!(dial.pixel(128 + 100, 129), Some(edge));
        assert_eq!(dial.pixel(128 + 100, 125), Some(CLEAR));
        // Its ends are at whole pixels: sharp.
        assert_eq!(dial.pixel(128 + 94, 127), Some(WHITE));
        assert_eq!(dial.pixel(128 + 93, 127), Some(CLEAR));
        assert_eq!(dial.pixel(128 + 111, 127), Some(WHITE));
        assert_eq!(dial.pixel(128 + 112, 127), Some(CLEAR));
    }

    #[test]
    fn a_slanted_mark_is_as_heavy_as_a_straight_one() {
        // The alpha of all the pixels of a mark adds up to its area, at any angle: nothing of
        // it is painted twice and nothing is missed.
        let area = |angle: f32| {
            let mut dial = Pixels::new(256, 256);
            radial_mark(
                &mut dial,
                angle,
                THOUSAND_TICK_INNER,
                TICK_OUTER,
                3.0,
                WHITE,
            );
            let alpha: u32 = dial
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| u32::from(p[3]))
                .sum();
            alpha as f32 / 255.0
        };
        let expected = (TICK_OUTER - THOUSAND_TICK_INNER) * 3.0;
        for angle in [0.0, 0.3, 0.75 * PI, 1.1 * PI, 1.9 * PI] {
            assert!(
                (area(angle) - expected).abs() < 2.5,
                "{angle}: {}",
                area(angle)
            );
        }
    }

    #[test]
    fn the_red_zone_is_a_band_on_the_rim_from_the_red_line_to_the_top_revs() {
        let mut dial = Pixels::new(256, 256);
        let scale = scale();
        red_zone(&mut dial, &scale);
        // Inside the band.
        assert_eq!(pixel_at(&dial, scale.angle(8000.0), 108.0), RED);
        assert_eq!(pixel_at(&dial, scale.angle(7700.0), 110.0), RED);
        // Before its start, past its end, nearer the centre and past the rim.
        assert_eq!(pixel_at(&dial, scale.angle(7400.0), 108.0), CLEAR);
        assert_eq!(pixel_at(&dial, scale.angle(8700.0), 108.0), CLEAR);
        assert_eq!(pixel_at(&dial, scale.angle(8000.0), 100.0), CLEAR);
        assert_eq!(pixel_at(&dial, scale.angle(8000.0), 116.0), CLEAR);
        assert_eq!(pixel_at(&dial, scale.angle(5000.0), 108.0), CLEAR);
        // Its area is its length along the middle of the band times its width.
        let alpha: u32 = dial
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| u32::from(p[3]))
            .sum();
        let sweep = scale.angle(8500.0) - scale.angle(7600.0);
        let expected = sweep * (RED_INNER + RED_OUTER) / 2.0 * (RED_OUTER - RED_INNER);
        assert!((alpha as f32 / 255.0 - expected).abs() < 4.0, "{alpha}");
    }

    #[test]
    fn a_red_zone_across_the_top_of_the_dial_is_painted_whole() {
        // A scale to 6 whose red zone runs from 2500 to 4500 revs: across the top of the dial,
        // where the angle passes one and a half turns.
        let scale = Scale {
            last_number: 6,
            red_line_rpm: 2500.0,
            max_rpm: 4500.0,
        };
        let mut dial = Pixels::new(256, 256);
        red_zone(&mut dial, &scale);
        for revs in [2600.0, 3000.0, 3500.0, 4000.0, 4400.0] {
            assert_eq!(pixel_at(&dial, scale.angle(revs), 108.0), RED, "{revs}");
        }
        assert_eq!(pixel_at(&dial, scale.angle(2300.0), 108.0), CLEAR);
        assert_eq!(pixel_at(&dial, scale.angle(4700.0), 108.0), CLEAR);
    }

    #[test]
    fn a_red_zone_of_more_than_half_a_turn_is_painted_whole() {
        // A scale to 8 whose red zone runs from 1000 to 7000 revs: more than half a turn.
        let scale = Scale {
            last_number: 8,
            red_line_rpm: 1000.0,
            max_rpm: 7000.0,
        };
        let mut dial = Pixels::new(256, 256);
        red_zone(&mut dial, &scale);
        for revs in [1100.0, 2000.0, 4000.0, 6000.0, 6900.0] {
            assert_eq!(pixel_at(&dial, scale.angle(revs), 108.0), RED, "{revs}");
        }
        assert_eq!(pixel_at(&dial, scale.angle(800.0), 108.0), CLEAR);
        assert_eq!(pixel_at(&dial, scale.angle(7300.0), 108.0), CLEAR);
        // Nothing of it at the bottom of the dial, where the scale has a gap.
        assert_eq!(pixel_at(&dial, PI / 2.0, 108.0), CLEAR);
    }
}
