//! What a `hud.frame` call is told: the view and, for each car it may show, the race's state.
//!
//! The program gets only the parts of the snapshot it asked for (`INPUT_*`), so the copy stays
//! small; what it did not ask for is empty or zero. Nothing here says anything of the machine.

use crate::block::Fields;
use crate::limits::{DAMAGE_GAUGES, MAX_SPLITS};
use crate::wire::Out;
use alloc::vec::Vec;

/// Parts of a snapshot a HUD piece may ask for.
pub const INPUT_DAMAGE: u32 = 1;
pub const INPUT_SPEED: u32 = 1 << 1;
pub const INPUT_TIMES: u32 = 1 << 2;
pub const INPUT_POSITION: u32 = 1 << 3;
/// Every part there is.
pub const INPUT_ALL: u32 = INPUT_DAMAGE | INPUT_SPEED | INPUT_TIMES | INPUT_POSITION;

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
}
