//! What a `hud.frame` call is told: the view and, for each car it may show, the race's state.
//!
//! The program gets only the parts of the snapshot it asked for (`INPUT_*`), so the copy stays
//! small; what it did not ask for is empty or zero. Nothing here says anything of the machine.

use crate::block::{BlockError, BlockWriter, Fields};
use crate::limits::{DAMAGE_GAUGES, MAX_HUD_CARS, MAX_SPLITS};
use crate::tags::interface as tag;
use crate::wire::Out;
use alloc::vec::Vec;

/// Parts of a snapshot a HUD piece may ask for.
pub const INPUT_DAMAGE: u32 = 1;
pub const INPUT_SPEED: u32 = 1 << 1;
pub const INPUT_TIMES: u32 = 1 << 2;
pub const INPUT_POSITION: u32 = 1 << 3;
/// The course's timed places and each car's way along it (`course::CourseIn`).
pub const INPUT_COURSE: u32 = 1 << 4;
/// Every part there is.
pub const INPUT_ALL: u32 = INPUT_DAMAGE | INPUT_SPEED | INPUT_TIMES | INPUT_POSITION | INPUT_COURSE;

/// The version of the view record: 2 added the screen's place after the viewed car, 3 the game's
/// progress bar's place after the screen's.
const VIEW_VERSION: u16 = 3;
/// The first version of the view record that tells the progress bar's place.
const BAR_VERSION: u16 = 3;
/// Where the game's progress bar's parts begin, in units from the view's left edge, and how far
/// from the view's right edge they end, in a view of the layout's own shape (800 across).
const BAR_FROM_LEFT: f32 = 137.0;
const BAR_FROM_RIGHT: f32 = 113.0;

/// How much a screen's edges may fall short of the view's, in units (rounding of the pixels' sizes).
const SLACK: f32 = 1e-3;

/// What the view shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ViewMode {
    Race = 0,
    Replay = 1,
    Paused = 2,
}

impl ViewMode {
    pub fn from_code(code: u8) -> Option<ViewMode> {
        match code {
            0 => Some(ViewMode::Race),
            1 => Some(ViewMode::Replay),
            2 => Some(ViewMode::Paused),
            _ => None,
        }
    }
}

/// A view of a player: its size in HUD units, its part of the screen, how the frame stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HudView {
    /// The player's number (0 to 3).
    pub player: u8,
    /// The virtual screen's size.
    pub width: f32,
    pub height: f32,
    /// The player's part of it: the corner and the size (the whole screen for one player).
    pub part_x: f32,
    pub part_y: f32,
    pub part_width: f32,
    pub part_height: f32,
    /// How far the safe area is in from every edge.
    pub safe_inset: f32,
    pub aspect: f32,
    pub frame: u32,
    /// Milliseconds since the program was last called for this piece.
    pub delta_ms: u32,
    pub mode: ViewMode,
    pub camera: u8,
    pub weather: u8,
}

impl HudView {
    pub fn write(&self, out: &mut Out) {
        out.u8(self.player)
            .f32(self.width)
            .f32(self.height)
            .f32(self.part_x)
            .f32(self.part_y)
            .f32(self.part_width)
            .f32(self.part_height)
            .f32(self.safe_inset)
            .f32(self.aspect)
            .u32(self.frame)
            .u32(self.delta_ms)
            .u8(self.mode as u8)
            .u8(self.camera)
            .u8(self.weather);
    }

    pub fn read(f: &mut Fields<'_>) -> Option<HudView> {
        Some(HudView {
            player: f.u8()?,
            width: f.f32()?,
            height: f.f32()?,
            part_x: f.f32()?,
            part_y: f.f32()?,
            part_width: f.f32()?,
            part_height: f.f32()?,
            safe_inset: f.f32()?,
            aspect: f.f32()?,
            frame: f.u32()?,
            delta_ms: f.u32()?,
            mode: ViewMode::from_code(f.u8()?)?,
            camera: f.u8()?,
            weather: f.u8()?,
        })
    }
}

/// Where the whole screen (the player's part of it) lies in the view's units: the view is the area
/// the HUD keeps to (the player's HUD setting), which may be narrower than the screen, so a piece
/// that wants to fill the screen's width, as the game's top bar does, learns how far it reaches.
/// Measured from the view's left and top edges (unit 0, 0), whatever the `Anchor`: the left and
/// top are zero or less, and the screen reaches at least over the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HudScreen {
    /// The screen's left edge, at or left of the view's.
    pub left: f32,
    /// The screen's top edge, at or above the view's.
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

impl HudScreen {
    /// The screen of a view that is all of it (what a program told by a host that does not say
    /// gets).
    pub fn of_view(view: &HudView) -> HudScreen {
        HudScreen {
            left: 0.0,
            top: 0.0,
            width: view.width,
            height: view.height,
        }
    }

    /// Whether the numbers can be: finite, a screen with some size, reaching over the view.
    pub fn is_valid(&self, view: &HudView) -> bool {
        let finite = [self.left, self.top, self.width, self.height]
            .iter()
            .all(|v| v.is_finite());
        finite
            && self.left <= SLACK
            && self.top <= SLACK
            && self.left + self.width >= view.width - SLACK
            && self.top + self.height >= view.height - SLACK
    }

    fn write(&self, out: &mut Out) {
        out.f32(self.left)
            .f32(self.top)
            .f32(self.width)
            .f32(self.height);
    }

    fn read(f: &mut Fields<'_>) -> Option<HudScreen> {
        Some(HudScreen {
            left: f.f32()?,
            top: f.f32()?,
            width: f.f32()?,
            height: f.f32()?,
        })
    }
}

/// Where the game's own progress bar's parts lie across the view, in units from the view's left
/// edge (whatever the `Anchor`; with a centre anchor, take half the view's width off): from the
/// left edge of its first part to the right edge of its last. Its end caps, which hold the
/// clocks of the cars ahead and behind, lie outside, between this and the view's edges. The
/// game's bar takes the width the view has between its caps (a wide view stretches its middle),
/// so a piece that replaces the bar draws its parts between the same two places.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HudBar {
    pub left: f32,
    pub right: f32,
}

impl HudBar {
    /// The bar of a view in the layout's own shape stretched over its width: what a program told by
    /// a host that does not say gets.
    pub fn of_view(view: &HudView) -> HudBar {
        HudBar {
            left: BAR_FROM_LEFT,
            right: (view.width - BAR_FROM_RIGHT).max(BAR_FROM_LEFT),
        }
    }

    /// Whether the numbers can be: finite, the bar with some width, inside the view.
    pub fn is_valid(&self, view: &HudView) -> bool {
        self.left.is_finite()
            && self.right.is_finite()
            && self.left >= -SLACK
            && self.left < self.right
            && self.right <= view.width + SLACK
    }

    fn write(&self, out: &mut Out) {
        out.f32(self.left).f32(self.right);
    }

    fn read(f: &mut Fields<'_>) -> Option<HudBar> {
        Some(HudBar {
            left: f.f32()?,
            right: f.f32()?,
        })
    }
}

/// A car of the race.
#[derive(Clone, Debug, PartialEq)]
pub struct CarState {
    pub slot: u8,
    pub position: u8,
    pub lap: u16,
    pub checkpoint: u16,
    pub speed: f32,
    pub rpm: f32,
    pub gear: i8,
    pub steering: f32,
    pub throttle: f32,
    pub brake: f32,
    pub stage_ms: u32,
    pub penalty_ms: u32,
    /// The split times so far (with `INPUT_TIMES`).
    pub splits: Vec<u32>,
    /// The 51 damage gauges, in the game's own terms (with `INPUT_DAMAGE`; else none).
    pub damage: Vec<u32>,
}

impl CarState {
    pub fn write(&self, out: &mut Out) {
        out.u8(self.slot)
            .u8(self.position)
            .u16(self.lap)
            .u16(self.checkpoint)
            .f32(self.speed)
            .f32(self.rpm)
            .u8(self.gear as u8)
            .f32(self.steering)
            .f32(self.throttle)
            .f32(self.brake)
            .u32(self.stage_ms)
            .u32(self.penalty_ms)
            .count(self.splits.len());
        for split in &self.splits {
            out.u32(*split);
        }
        out.count(self.damage.len());
        for gauge in &self.damage {
            out.u32(*gauge);
        }
    }

    /// Reads a car. The lists have their limits (`MAX_SPLITS`, the gauges): a longer one is
    /// refused.
    pub fn read(f: &mut Fields<'_>) -> Option<CarState> {
        let mut car = CarState {
            slot: f.u8()?,
            position: f.u8()?,
            lap: f.u16()?,
            checkpoint: f.u16()?,
            speed: f.f32()?,
            rpm: f.f32()?,
            gear: f.u8()? as i8,
            steering: f.f32()?,
            throttle: f.f32()?,
            brake: f.f32()?,
            stage_ms: f.u32()?,
            penalty_ms: f.u32()?,
            splits: Vec::new(),
            damage: Vec::new(),
        };
        let n = usize::from(f.u16()?);
        if n > MAX_SPLITS {
            return None;
        }
        for _ in 0..n {
            car.splits.push(f.u32()?);
        }
        let n = usize::from(f.u16()?);
        if n != 0 && n != DAMAGE_GAUGES {
            return None;
        }
        for _ in 0..n {
            car.damage.push(f.u32()?);
        }
        Some(car)
    }
}

/// Everything a `hud.frame` call is told: the view (one `IN_HUD_VIEW` record: the view's fields,
/// then the slot of the car it follows, then, from version 2, the screen's place `HudScreen`, from version 3 the progress bar's `HudBar`) and each car it may show (one `IN_HUD_CAR` record each).
#[derive(Clone, Debug, PartialEq)]
pub struct HudFrameIn {
    pub view: HudView,
    /// The slot of the car the view follows.
    pub viewed: u8,
    /// Where the screen lies in the view's units.
    pub screen: HudScreen,
    /// Where the game's progress bar's parts lie in the view's units.
    pub bar: HudBar,
    pub cars: Vec<CarState>,
    /// The course (with `INPUT_COURSE`; else empty).
    pub course: crate::course::CourseIn,
}

impl HudFrameIn {
    /// The input block. Refused: more cars than a view may show.
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        if self.cars.len() > MAX_HUD_CARS {
            return Err(BlockError::TooLong);
        }
        let mut block = BlockWriter::new();
        if !self.screen.is_valid(&self.view) || !self.bar.is_valid(&self.view) {
            return Err(BlockError::BadRecord(tag::IN_HUD_VIEW));
        }
        let mut view = Out::new(VIEW_VERSION);
        self.view.write(&mut view);
        view.u8(self.viewed);
        self.screen.write(&mut view);
        self.bar.write(&mut view);
        block.record(tag::IN_HUD_VIEW, &view.finish()?)?;
        for car in &self.cars {
            let mut out = Out::new(1);
            car.write(&mut out);
            block.record(tag::IN_HUD_CAR, &out.finish()?)?;
        }
        self.course.write(&mut block, MAX_HUD_CARS)?;
        Ok(block.finish())
    }
}

impl HudFrameIn {
    /// The input a `hud.frame` call got, read back (a program's side). `None` for a block that is
    /// not one: no view, a car that does not read, more cars than a view may show.
    pub fn parse(bytes: &[u8]) -> Option<HudFrameIn> {
        let block = crate::block::Block::parse(bytes).ok()?;
        let mut rec = crate::wire::Rec::open(block.required(tag::IN_HUD_VIEW).ok()?)?;
        let view = HudView::read(&mut rec.fields)?;
        let viewed = rec.fields.u8()?;
        // A record of version 1 does not say: the screen is the view.
        let screen = if rec.version >= VIEW_VERSION {
            HudScreen::read(&mut rec.fields)?
        } else {
            HudScreen::of_view(&view)
        };
        let bar = if rec.version >= BAR_VERSION {
            HudBar::read(&mut rec.fields)?
        } else {
            HudBar::of_view(&view)
        };
        if !screen.is_valid(&view) || !bar.is_valid(&view) {
            return None;
        }
        let mut cars = Vec::new();
        for record in block.all(tag::IN_HUD_CAR) {
            if cars.len() == MAX_HUD_CARS {
                return None;
            }
            cars.push(CarState::read(&mut crate::wire::Rec::open(record)?.fields)?);
        }
        let course = crate::course::CourseIn::read(&block, MAX_HUD_CARS)?;
        Some(HudFrameIn {
            view,
            viewed,
            screen,
            bar,
            cars,
            course,
        })
    }
}

/// The places of the damage gauges a program reads in a car's `damage`, in the game's own order
/// (a part's gauge goes from 0, whole, towards 100, gone).
pub mod gauge {
    pub const ENGINE_HEAT: usize = 6;
    pub const ENGINE: usize = 7;
    pub const EXHAUST: usize = 8;
    pub const TURBO: usize = 9;
    pub const COOLING: usize = 10;
    pub const CLUTCH: usize = 11;
    pub const DIFFERENTIAL: usize = 12;
    pub const GEARBOX: usize = 22;
    /// A wheel's gauges are in the order front left, front right, rear left, rear right.
    pub const WHEEL_HIT: usize = 23;
    pub const BODY: usize = 28;
    pub const ELECTRICS: usize = 29;
    pub const LIGHT: usize = 30;
    pub const LIGHTS: usize = 36;
    pub const STEERING: usize = 37;
    pub const SUSPENSION: usize = 38;
    pub const BRAKES: usize = 45;
    pub const TYRE: usize = 46;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::Rec;

    pub(crate) fn sample_car() -> CarState {
        CarState {
            slot: 2,
            position: 3,
            lap: 1,
            checkpoint: 40,
            speed: 123.5,
            rpm: 6000.0,
            gear: -1,
            steering: -0.25,
            throttle: 1.0,
            brake: 0.0,
            stage_ms: 61_000,
            penalty_ms: 5000,
            splits: alloc::vec![20_000, 41_000],
            damage: (0..DAMAGE_GAUGES as u32).collect(),
        }
    }

    #[test]
    fn a_view_and_a_car_round_trip() {
        let view = HudView {
            player: 1,
            width: 640.0,
            height: 480.0,
            part_x: 320.0,
            part_y: 0.0,
            part_width: 320.0,
            part_height: 240.0,
            safe_inset: 16.0,
            aspect: 1.333,
            frame: 99,
            delta_ms: 16,
            mode: ViewMode::Replay,
            camera: 2,
            weather: 1,
        };
        let mut out = Out::new(1);
        view.write(&mut out);
        let bytes = out.finish().unwrap();
        let mut rec = Rec::open(&bytes).unwrap();
        assert_eq!(HudView::read(&mut rec.fields), Some(view));
        assert!(rec.ends(1));

        let car = sample_car();
        let mut out = Out::new(1);
        car.write(&mut out);
        let bytes = out.finish().unwrap();
        let mut rec = Rec::open(&bytes).unwrap();
        assert_eq!(CarState::read(&mut rec.fields), Some(car));
        assert!(rec.ends(1));
    }

    #[test]
    fn a_car_with_odd_lists_is_refused() {
        for (splits, gauges) in [(MAX_SPLITS + 1, 0), (0, 5)] {
            let car = CarState {
                splits: alloc::vec![0; splits],
                damage: alloc::vec![0; gauges],
                ..sample_car()
            };
            let mut out = Out::new(1);
            car.write(&mut out);
            let bytes = out.finish().unwrap();
            assert_eq!(CarState::read(&mut Rec::open(&bytes).unwrap().fields), None);
        }
        let mut out = Out::new(1);
        sample_car().write(&mut out);
        let bytes = out.finish().unwrap();
        assert_eq!(
            CarState::read(&mut Rec::open(&bytes[..bytes.len() - 1]).unwrap().fields),
            None
        );
        assert_eq!(ViewMode::from_code(3), None);
    }

    #[test]
    fn a_frame_input_is_a_view_and_a_record_for_each_car() {
        use crate::block::Block;
        let view = HudView {
            player: 0,
            width: 800.0,
            height: 600.0,
            part_x: 0.0,
            part_y: 0.0,
            part_width: 800.0,
            part_height: 600.0,
            safe_inset: 0.0,
            aspect: 1.333,
            frame: 1,
            delta_ms: 16,
            mode: ViewMode::Race,
            camera: 0,
            weather: 0,
        };
        let input = HudFrameIn {
            view,
            viewed: 2,
            screen: HudScreen {
                left: -200.0,
                top: 0.0,
                width: 1200.0,
                height: 600.0,
            },
            bar: HudBar {
                left: 137.0,
                right: 687.0,
            },
            cars: alloc::vec![sample_car(), sample_car()],
            course: crate::course::CourseIn {
                places: alloc::vec![crate::course::CoursePlace {
                    stage: 1,
                    role: crate::course::ROLE_START,
                    checkpoint: 0,
                    metres: 0.0,
                }],
                cars: alloc::vec![],
            },
        };
        let bytes = input.block().unwrap();
        let block = Block::parse(&bytes).unwrap();
        assert_eq!(block.len(), 4);
        let mut rec = crate::wire::Rec::open(block.required(tag::IN_HUD_VIEW).unwrap()).unwrap();
        assert_eq!(HudView::read(&mut rec.fields), Some(view));
        assert_eq!(rec.fields.u8(), Some(2));
        assert_eq!(HudScreen::read(&mut rec.fields), Some(input.screen));
        assert_eq!(HudBar::read(&mut rec.fields), Some(input.bar));
        assert_eq!(block.all(tag::IN_HUD_CAR).count(), 2);
        assert_eq!(HudFrameIn::parse(&bytes), Some(input.clone()));
        assert_eq!(HudFrameIn::parse(&bytes[..bytes.len() - 3]), None);
        assert_eq!(HudFrameIn::parse(&[]), None);
        // A screen that does not reach over the view, or is not a number, is not told or read.
        for screen in [
            HudScreen {
                left: 10.0,
                ..input.screen
            },
            HudScreen {
                width: 700.0,
                ..input.screen
            },
            HudScreen {
                top: f32::NAN,
                ..input.screen
            },
        ] {
            assert!(
                HudFrameIn {
                    screen,
                    ..input.clone()
                }
                .block()
                .is_err()
            );
        }
        // A bar that is not a stretch inside the view is not told or read.
        for bar in [
            HudBar {
                left: 300.0,
                right: 300.0,
            },
            HudBar {
                left: 100.0,
                right: 900.0,
            },
            HudBar {
                left: f32::NAN,
                right: 600.0,
            },
        ] {
            assert!(
                HudFrameIn {
                    bar,
                    ..input.clone()
                }
                .block()
                .is_err()
            );
        }
        assert_eq!(
            HudBar::of_view(&input.view),
            HudBar {
                left: 137.0,
                right: 687.0
            }
        );
        let too_many = HudFrameIn {
            cars: alloc::vec![sample_car(); MAX_HUD_CARS + 1],
            ..input
        };
        assert!(too_many.block().is_err());
    }
}
