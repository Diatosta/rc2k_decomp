//! The rev counter's dial: the mod's blank dial picture with one car's scale painted on it.
//!
//! The mod ships `programs/dial.png`, a dial face with nothing on it. A car's engine may top
//! at 7000 revs a minute or at 9500, so the scale is not drawn in the file: the program reads
//! the file's pixels ([`rc2k_program::guest::read_picture`]), paints the scale of the car in use
//! on them and hands the result to the game as a picture of its own making
//! ([`rc2k_program::guest::make_picture`]). [`paint`] is the painting: plain pixel work.

use crate::FONT_FILE;
use rc2k_program::error::Error;
use rc2k_program::guest;
use rc2k_program::hud::Engine;
use rc2k_program::picture::Pixels;
use std::f32::consts::PI;

/// The mod's blank dial, by its path in the mod: 256 by 256 pixels.
pub const DIAL_FILE: &str = "programs/dial.png";

// The places of the scale on the dial, in the dial picture's own pixels from its centre.
/// The centre of the dial picture.
const CENTRE: f32 = 128.0;
/// The outer end of every tick mark.
const TICK_OUTER: f32 = 112.0;
/// The inner end of a tick at a whole thousand, and of the short tick at each half.
const THOUSAND_TICK_INNER: f32 = 94.0;
const HALF_TICK_INNER: f32 = 103.0;
/// How far from the centre the middle of each number is, and how high its letters are.
const NUMBER_RADIUS: f32 = 76.0;
const NUMBER_HEIGHT: u32 = 26;
/// The red zone is a band along the rim.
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

/// The pixel `radius` pixels from the dial's centre at `angle`.
fn at(angle: f32, radius: f32) -> (f32, f32) {
    (CENTRE + radius * angle.cos(), CENTRE + radius * angle.sin())
}

/// Paints a straight mark along the dial's radius at `angle`, from `inner` to `outer` pixels
/// from the centre, about `width` pixels wide.
fn radial_mark(dial: &mut Pixels, angle: f32, inner: f32, outer: f32, width: f32, color: [u8; 4]) {
    // Walk along the mark and across it in half-pixel steps, so no pixel under it is missed.
    const STEP: f32 = 0.5;
    // The direction across the mark is the radius turned a quarter turn.
    let (across_x, across_y) = (-angle.sin(), angle.cos());
    let mut radius = inner;
    while radius <= outer {
        let (x, y) = at(angle, radius);
        let mut offset = -width / 2.0;
        while offset <= width / 2.0 {
            let pixel_x = (x + across_x * offset).round() as i32;
            let pixel_y = (y + across_y * offset).round() as i32;
            // A solid colour: the pixel is replaced, so painting it twice changes nothing.
            dial.set_pixel(pixel_x, pixel_y, color);
            offset += STEP;
        }
        radius += STEP;
    }
}

/// Paints the red zone: a band along the rim from the red line to the engine's top revs.
fn red_zone(dial: &mut Pixels, scale: &Scale) {
    let (from, to) = (scale.angle(scale.red_line_rpm), scale.angle(scale.max_rpm));
    // The band is many thin radial marks side by side: one for each half pixel of its length
    // along the rim.
    let length_in_pixels = (to - from) * RED_OUTER;
    let marks = (length_in_pixels * 2.0).ceil().max(1.0) as u32;
    for mark in 0..=marks {
        let angle = from + (to - from) * mark as f32 / marks as f32;
        radial_mark(dial, angle, RED_INNER, RED_OUTER, 1.0, RED);
    }
}

/// Paints the number `number` of the scale (the thousands of revs) in the mod's font.
fn number(dial: &mut Pixels, scale: &Scale, number: u32) -> Result<(), Error> {
    // The game draws the digits with the mod's font file and gives them as pixels: white
    // letters whose alpha says how much of each pixel a letter covers.
    let digits = guest::text_pixels(FONT_FILE, &number.to_string(), NUMBER_HEIGHT)?;
    // Centre the little picture on its place on the scale.
    let (x, y) = at(scale.angle(number as f32 * REVS_PER_NUMBER), NUMBER_RADIUS);
    let left = (x - digits.width as f32 / 2.0).round() as i32;
    let top = (y - digits.height as f32 / 2.0).round() as i32;
    // The numbers of the red zone are red, the others white.
    let in_red_zone = number as f32 * REVS_PER_NUMBER >= scale.red_line_rpm;
    dial.draw(&digits, left, top, if in_red_zone { RED } else { WHITE });
    Ok(())
}

/// The dial for `scale`: a copy of the blank dial `blank` with the red zone, the tick marks
/// and the numbers painted on it.
pub fn paint(blank: &Pixels, scale: &Scale) -> Result<Pixels, Error> {
    let mut dial = blank.clone();
    red_zone(&mut dial, scale);
    for thousand in 0..=scale.last_number {
        let revs = thousand as f32 * REVS_PER_NUMBER;
        // A long tick and a number at each thousand.
        radial_mark(
            &mut dial,
            scale.angle(revs),
            THOUSAND_TICK_INNER,
            TICK_OUTER,
            3.0,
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
                2.0,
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
    fn a_mark_is_painted_along_the_radius_and_the_red_zone_on_the_rim() {
        let mut dial = Pixels::new(256, 256);
        // A mark pointing right: on the row of the centre, from 94 to 112 pixels out.
        radial_mark(&mut dial, 0.0, THOUSAND_TICK_INNER, TICK_OUTER, 3.0, WHITE);
        assert_eq!(dial.pixel(128 + 100, 128), Some(WHITE));
        assert_eq!(dial.pixel(128 + 80, 128), Some([0, 0, 0, 0]));
        let mut dial = Pixels::new(256, 256);
        let scale = scale();
        red_zone(&mut dial, &scale);
        let (x, y) = at(scale.angle(8000.0), 108.0);
        assert_eq!(dial.pixel(x.round() as i32, y.round() as i32), Some(RED));
        let (x, y) = at(scale.angle(5000.0), 108.0);
        assert_eq!(
            dial.pixel(x.round() as i32, y.round() as i32),
            Some([0, 0, 0, 0])
        );
    }
}
