//! The roadside tyre change: the screen the game shows while a wheel is changed, drawn as shapes.
//!
//! The change is a timing game: a wheel turns once in half a second and the player presses the
//! button; the nearer the press is to a whole turn, the quicker the change. The piece is told
//! where the change is (`HudInput::TyreChange`): the turn of the wheel as a share of a whole turn
//! (`progress`, 0 with the mark straight up), the first wheel the change is for, the stage and,
//! once it is done, the time. The game calls the piece only while the change is under way, and
//! does not draw its own screen then, so the piece covers the whole view.
//!
//! A drawing may cost 512 vertices (`MAX_VERTICES_PER_VIEW`): the tyre's ring and the hub cost
//! about 200, the rest is lines and small squares.

use crate::FONT_FILE;
use rc2k_program::draw::{Anchor, DrawCmd, Font, HAnchor, Point, RectF, TextAlign, VAnchor};
use rc2k_program::guest::{self, Failure};
use rc2k_program::hud::{HudFrameIn, TyreChange, TyreStage};
use rc2k_program::limits::WHEELS;
use std::f32::consts::{FRAC_PI_2, TAU};

/// The wheel's place: its middle, in units from the middle of the view, and its radii: the
/// tyre's outside, its inside, and the hub.
const CENTRE: Point = Point { x: 0.0, y: -10.0 };
const TYRE_OUTER: f32 = 120.0;
const TYRE_INNER: f32 = 82.0;
const HUB: f32 = 26.0;
/// How long the turning mark is: from this radius to the tyre's outside; and how wide.
const MARK_FROM: f32 = 34.0;
const MARK_WIDTH: f32 = 9.0;
/// The target at the top of the ring, where a press is quickest: its length past the tyre and its
/// width.
const TARGET_LENGTH: f32 = 22.0;
const TARGET_WIDTH: f32 = 8.0;

/// The little car under the wheel, with a square for each wheel: its middle's place and how far
/// the squares are from it across and along, and the square's side.
const CAR_AT: Point = Point { x: 0.0, y: 190.0 };
const CAR_ACROSS: f32 = 34.0;
const CAR_ALONG: f32 = 38.0;
const SQUARE: f32 = 18.0;
/// The time's line: its place below the wheel and its height.
const TIME_AT: Point = Point { x: 0.0, y: 232.0 };
const TIME_SIZE: f32 = 56.0;

const BACKDROP: [u8; 4] = [10, 12, 20, 255];
const TYRE: [u8; 4] = [38, 40, 46, 255];
const TYRE_EDGE: [u8; 4] = [90, 94, 104, 255];
const HUB_COLOR: [u8; 4] = [150, 154, 164, 255];
const MARK: [u8; 4] = [255, 140, 30, 255];
const TARGET: [u8; 4] = [90, 220, 110, 255];
const WHEEL_ON: [u8; 4] = [70, 74, 84, 255];
const WHEEL_OFF: [u8; 4] = [255, 140, 30, 255];
const TIME: [u8; 4] = [255, 255, 255, 255];

/// The place `radius` units from the wheel's middle, `progress` of a turn clockwise from straight
/// up.
fn on_wheel(progress: f32, radius: f32) -> Point {
    let angle = progress * TAU - FRAC_PI_2;
    let (sin, cos) = angle.sin_cos();
    Point {
        x: CENTRE.x + cos * radius,
        y: CENTRE.y + sin * radius,
    }
}

/// The time as the figures a font of the mod can write: seconds, a point and hundredths.
fn time_text(time_ms: u32) -> String {
    let hundredths = time_ms / 10;
    format!("{}.{:02}", hundredths / 100, hundredths % 100)
}

/// The squares of the car's four wheels, front left first (the order of the wheels in
/// `TyreChange::wheel`); the wheel the change is for is lit.
fn wheels(change: &TyreChange, drawing: &mut Vec<DrawCmd>) {
    for wheel in 0..WHEELS {
        // The first two are the front: up; even is the left.
        let across = if wheel % 2 == 0 {
            -CAR_ACROSS
        } else {
            CAR_ACROSS
        };
        let along = if wheel < 2 { -CAR_ALONG } else { CAR_ALONG };
        drawing.push(DrawCmd::Rect {
            rect: RectF {
                x: CAR_AT.x + across - SQUARE / 2.0,
                y: CAR_AT.y + along - SQUARE / 2.0,
                w: SQUARE,
                h: SQUARE * 1.6,
            },
            color: if change.wheel == Some(wheel as u8) {
                WHEEL_OFF
            } else {
                WHEEL_ON
            },
        });
    }
}

/// The handler of the piece `tyre_change`. It is told the change (`HudInput::TyreChange`).
pub fn draw(frame: HudFrameIn) -> Result<Vec<DrawCmd>, Failure> {
    let Some(change) = frame.viewed_car().and_then(|car| car.tyre_change) else {
        return Ok(Vec::new());
    };
    let screen = frame.screen;
    let mut drawing = Vec::with_capacity(16);
    // The backdrop covers the screen, which may reach past the view: measured from the view's top
    // left corner.
    drawing.push(DrawCmd::Anchor(Anchor {
        h: HAnchor::Left,
        v: VAnchor::Top,
    }));
    drawing.push(DrawCmd::Rect {
        rect: RectF {
            x: screen.left,
            y: screen.top,
            w: screen.width,
            h: screen.height,
        },
        color: BACKDROP,
    });
    // The rest is measured from the middle of the view.
    drawing.push(DrawCmd::Anchor(Anchor {
        h: HAnchor::Centre,
        v: VAnchor::Middle,
    }));
    drawing.push(DrawCmd::Arc {
        centre: CENTRE,
        r0: TYRE_INNER,
        r1: TYRE_OUTER,
        a0: 0.0,
        a1: TAU,
        color: TYRE,
    });
    drawing.push(DrawCmd::Arc {
        centre: CENTRE,
        r0: TYRE_OUTER - 4.0,
        r1: TYRE_OUTER,
        a0: 0.0,
        a1: TAU,
        color: TYRE_EDGE,
    });
    drawing.push(DrawCmd::Arc {
        centre: CENTRE,
        r0: 0.0,
        r1: HUB,
        a0: 0.0,
        a1: TAU,
        color: HUB_COLOR,
    });
    // Where a press is quickest: straight up, where the mark starts and ends each turn.
    drawing.push(DrawCmd::Line {
        from: on_wheel(0.0, TYRE_OUTER + 4.0),
        to: on_wheel(0.0, TYRE_OUTER + TARGET_LENGTH),
        width: TARGET_WIDTH,
        color: TARGET,
    });
    drawing.push(DrawCmd::Line {
        from: on_wheel(change.progress, MARK_FROM),
        to: on_wheel(change.progress, TYRE_OUTER),
        width: MARK_WIDTH,
        color: MARK,
    });
    wheels(&change, &mut drawing);
    if change.stage == TyreStage::Done {
        // The time in the mod's own font, centred on its line by what is seen of it.
        let text = time_text(change.time_ms);
        let ink = guest::text_box(FONT_FILE, &text)?.at_size(TIME_SIZE);
        drawing.push(DrawCmd::Text {
            font: Font::File(FONT_FILE.into()),
            text,
            at: Point {
                x: TIME_AT.x - (ink.left + ink.right) / 2.0,
                y: TIME_AT.y,
            },
            size: TIME_SIZE,
            align: TextAlign::Left,
            color: TIME,
        });
    }
    Ok(drawing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_starts_straight_up_and_turns_clockwise() {
        let up = on_wheel(0.0, 10.0);
        assert!((up.x - CENTRE.x).abs() < 1e-3 && (up.y - (CENTRE.y - 10.0)).abs() < 1e-3);
        let right = on_wheel(0.25, 10.0);
        assert!((right.x - (CENTRE.x + 10.0)).abs() < 1e-3 && (right.y - CENTRE.y).abs() < 1e-3);
        let down = on_wheel(0.5, 10.0);
        assert!((down.y - (CENTRE.y + 10.0)).abs() < 1e-3);
    }

    #[test]
    fn the_time_is_in_seconds_and_hundredths() {
        assert_eq!(time_text(1840), "1.84");
        assert_eq!(time_text(5), "0.00");
        assert_eq!(time_text(61_230), "61.23");
    }
}
