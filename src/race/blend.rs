//! The race's frames drawn between its ticks. The simulation ticks a hundred times a second;
//! a screen that shows more frames than that would repeat a tick. With the smooth choice on
//! (`set_smooth`), the values of each car the drawing reads that move (its place, its turn,
//! its wheels' turns and heights, its camera) are taken after every tick, and a frame between
//! two ticks draws the blend of the last two (`rc2k_core::race::blend`), a tick behind the
//! simulation at most. The blocks hold the blend only while the frame is drawn
//! (`Blended`); nothing the simulation reads is changed, so races and replays play out tick
//! for tick as with the choice off.
//!
//! Frames not preceded by a tick step (the pause, a still of a replay) show the last tick
//! exactly. A car or camera that moved a long way in one tick (a reset, a camera cut) is not
//! blended across it.

use crate::physics::car_store::Car;
use crate::race::blocks_store::BLOCK_COUNT;
use crate::race::owner::Race;
use rc2k_core::race::blend as core;
use smallvec::SmallVec;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// What moves with the car: its place and turn, the wheels.
#[derive(Clone, Copy, PartialEq)]
struct Body {
    position: [u32; 3],
    crash_matrix: [u32; 16],
    inverse_matrix: [u32; 16],
    wheel_turns: [u32; 2],
    squeeze: [u32; 4],
    spring_force: [u32; 4],
    ground_x: [u32; 4],
    ground_height: [u32; 4],
    ground_z: [u32; 4],
}

/// What moves with the car's camera.
#[derive(Clone, Copy, PartialEq)]
struct Camera {
    mode: u32,
    position: [u32; 3],
    /// Heading, pitch, roll turn and the three offset turns.
    angles: [u32; 6],
    zoom: u32,
    roll: u32,
}

#[derive(Clone, Copy, PartialEq)]
struct Snap {
    body: Body,
    camera: Camera,
}

/// The bits of a row of floats.
fn bits_of<const N: usize>(row: &[f32; N]) -> [u32; N] {
    row.map(f32::to_bits)
}

/// A row of floats from their bits.
fn floats_of<const N: usize>(bits: [u32; N]) -> [f32; N] {
    bits.map(f32::from_bits)
}

fn read(car: &Car) -> Snap {
    Snap {
        body: Body {
            position: bits_of(&car.position),
            crash_matrix: bits_of(&car.crash_matrix),
            inverse_matrix: bits_of(&car.car_inverse_matrix),
            wheel_turns: car.driven_wheel_turns,
            squeeze: bits_of(&car.wheel_squeeze),
            spring_force: car.wheel_spring_force,
            ground_x: car.wheel_ground_x,
            ground_height: car.wheel_ground_height,
            ground_z: car.wheel_ground_z,
        },
        camera: Camera {
            mode: car.camera_view,
            position: bits_of(&car.camera_position),
            angles: [
                car.camera_heading,
                car.camera_pitch,
                car.camera_roll_turn,
                car.camera_offset_turns[0].to_bits(),
                car.camera_offset_turns[1].to_bits(),
                car.camera_offset_turns[2].to_bits(),
            ],
            zoom: car.camera_zoom.to_bits(),
            roll: car.camera_roll.to_bits(),
        },
    }
}

fn write(car: &mut Car, snap: &Snap) {
    let (b, c) = (&snap.body, &snap.camera);
    car.position = floats_of(b.position);
    car.crash_matrix = floats_of(b.crash_matrix);
    car.car_inverse_matrix = floats_of(b.inverse_matrix);
    car.driven_wheel_turns = b.wheel_turns;
    car.wheel_squeeze = floats_of(b.squeeze);
    car.wheel_spring_force = b.spring_force;
    car.wheel_ground_x = b.ground_x;
    car.wheel_ground_height = b.ground_height;
    car.wheel_ground_z = b.ground_z;
    car.camera_position = floats_of(c.position);
    car.camera_heading = c.angles[0];
    car.camera_pitch = c.angles[1];
    car.camera_roll_turn = c.angles[2];
    car.camera_offset_turns = floats_of(std::array::from_fn(|k| c.angles[3 + k]));
    car.camera_zoom = f32::from_bits(c.zoom);
    car.camera_roll = f32::from_bits(c.roll);
}

fn words<const N: usize>(
    prev: &[u32; N],
    cur: &[u32; N],
    alpha: f32,
    f: fn(u32, u32, f32) -> u32,
) -> [u32; N] {
    std::array::from_fn(|k| f(prev[k], cur[k], alpha))
}

/// The snapshot between `prev` and `cur` at `alpha`.
fn blend(prev: &Snap, cur: &Snap, alpha: f32) -> Snap {
    let (p, c) = (&prev.body, &cur.body);
    let moved_far = p
        .position
        .iter()
        .zip(&c.position)
        .any(|(&a, &b)| !core::near(a, b, core::JUMP))
        || !core::matrices_near(&p.crash_matrix, &c.crash_matrix);
    let body = if moved_far {
        *c
    } else {
        Body {
            position: words(&p.position, &c.position, alpha, core::word),
            crash_matrix: words(&p.crash_matrix, &c.crash_matrix, alpha, core::float),
            inverse_matrix: words(&p.inverse_matrix, &c.inverse_matrix, alpha, core::float),
            wheel_turns: words(&p.wheel_turns, &c.wheel_turns, alpha, core::word),
            squeeze: words(&p.squeeze, &c.squeeze, alpha, core::float),
            spring_force: words(&p.spring_force, &c.spring_force, alpha, core::word),
            ground_x: words(&p.ground_x, &c.ground_x, alpha, core::word),
            ground_height: words(&p.ground_height, &c.ground_height, alpha, core::word),
            ground_z: words(&p.ground_z, &c.ground_z, alpha, core::word),
        }
    };
    let (p, c) = (&prev.camera, &cur.camera);
    let cut = p.mode != c.mode
        || p.position
            .iter()
            .zip(&c.position)
            .any(|(&a, &b)| !core::near(a, b, core::JUMP))
        || p.angles
            .iter()
            .zip(&c.angles)
            .any(|(&a, &b)| !core::near(a, b, core::JUMP_ANGLE));
    let camera = if cut {
        *c
    } else {
        Camera {
            mode: c.mode,
            position: words(&p.position, &c.position, alpha, core::word),
            angles: words(&p.angles, &c.angles, alpha, core::word),
            zoom: core::float(p.zoom, c.zoom, alpha),
            roll: core::float(p.roll, c.roll, alpha),
        }
    };
    Snap { body, camera }
}

/// A car's last two ticks.
#[derive(Clone, Copy, Default)]
struct Pair {
    prev: Option<Snap>,
    cur: Option<Snap>,
}

/// What the blend keeps between frames: each car's last two ticks and where the next frame is
/// between the ticks. One per race (`Frame::blend`).
pub struct Blend {
    pairs: Mutex<[Pair; BLOCK_COUNT]>,
    /// Where the next frame is between the ticks (`rc2k_core::race::blend::alpha`, as float
    /// bits); 1 (the last tick) unless a tick step has just set it.
    alpha: AtomicU32,
}

impl Blend {
    pub const fn new() -> Self {
        Blend {
            pairs: Mutex::new(
                [Pair {
                    prev: None,
                    cur: None,
                }; BLOCK_COUNT],
            ),
            alpha: AtomicU32::new(0x3F80_0000),
        }
    }

    fn pairs(&self) -> std::sync::MutexGuard<'_, [Pair; BLOCK_COUNT]> {
        self.pairs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The race's ticks begin: nothing is known of the ticks before.
    fn reset(&self) {
        *self.pairs() = [Pair::default(); BLOCK_COUNT];
        self.alpha.store(1.0f32.to_bits(), Relaxed);
    }
}

/// A tick has run: each car's values kept beside the tick before.
pub fn note_tick(race: &Race) {
    let mut pairs = race.frame.blend.pairs();
    for (pair, car) in pairs.iter_mut().zip(&race.car_blocks().cars) {
        pair.prev = pair.cur;
        pair.cur = Some(read(car));
    }
}

/// Whether frames between ticks are blended (the advanced page's "smooth"); off, a frame shows
/// the last tick as it is. Held by the pacing, which sets the frame period from it.
pub fn smooth_on() -> bool {
    crate::platform::pacing::smooth_on()
}

pub fn set_smooth(on: bool) {
    crate::platform::pacing::set_smooth(on);
}

/// The race's loop runs while this lives.
pub struct Racing;

impl Racing {
    pub fn begin(race: &Race) -> Self {
        race.frame.blend.reset();
        crate::platform::pacing::set_blending(true);
        Racing
    }
}

impl Drop for Racing {
    fn drop(&mut self) {
        crate::platform::pacing::set_blending(false);
    }
}

/// The ticks of this turn are done (`drive::race_step`): the frame to draw is `rest`
/// milliseconds past the last of them; `ticking` false (the simulation paused) shows the last
/// tick.
pub fn ticks_done(race: &Race, rest: u32, ticking: bool) {
    // Scripted runs with a held clock (one frame, one tick) show the ticks as they are, so their
    // pictures do not depend on the clock's phase; `RC2K_BLEND_HELD` blends them anyway.
    if crate::remote::held_clock().is_some() && std::env::var_os("RC2K_BLEND_HELD").is_none() {
        return;
    }
    let alpha = if ticking { core::alpha(rest) } else { 1.0 };
    race.frame.blend.alpha.store(alpha.to_bits(), Relaxed);
}

/// The blocks holding the frame's blend while it is drawn; the ticks' values are put back when
/// it is dropped.
pub struct Blended<'a> {
    race: &'a Race,
    /// Each blended car's number, its tick's values and the blend.
    saved: SmallVec<[(usize, Snap, Snap); 8]>,
}

impl<'a> Blended<'a> {
    /// Takes the frame's place between the ticks (it is the last tick again for the next frame)
    /// and puts the blend in the blocks of the cars that have two ticks to blend and whose
    /// blocks are still as the last tick left them.
    pub fn new(race: &'a Race) -> Self {
        let alpha = f32::from_bits(race.frame.blend.alpha.swap(0x3F80_0000, Relaxed));
        let mut saved = SmallVec::new();
        if smooth_on() && alpha < 1.0 {
            let pairs = race.frame.blend.pairs();
            for (n, (pair, car)) in pairs
                .iter()
                .zip(&mut race.car_blocks_mut().cars)
                .enumerate()
            {
                let (Some(prev), Some(cur)) = (&pair.prev, &pair.cur) else {
                    continue;
                };
                let now = read(car);
                if now != *cur {
                    continue;
                }
                let blended = blend(prev, cur, alpha);
                write(car, &blended);
                saved.push((n, now, blended));
            }
        }
        Blended { race, saved }
    }
}

impl Blended<'_> {
    fn restore(&mut self) {
        for (n, snap, _) in self.saved.drain(..) {
            write(&mut self.race.car_blocks_mut().cars[n], &snap);
        }
    }

    /// `f` run with the ticks' values in the blocks, for what keeps state from one frame to the
    /// next that depends on the places it saw (the maps' scroll).
    pub(super) fn at_the_tick<T>(&self, f: impl FnOnce() -> T) -> T {
        for (n, tick, _) in &self.saved {
            write(&mut self.race.car_blocks_mut().cars[*n], tick);
        }
        let out = f();
        for (n, _, blended) in &self.saved {
            write(&mut self.race.car_blocks_mut().cars[*n], blended);
        }
        out
    }

    /// The frame is drawn: the ticks' values are put back, and the parts' matrices the drawing
    /// kept in the blocks (which the simulation's sound reads) are made again from them, as an
    /// unblended frame leaves them.
    pub fn finish(
        mut self,
        scene: &crate::scene::owner::Scene,
    ) -> Result<(), crate::errors::Refused> {
        if self.saved.is_empty() {
            return Ok(());
        }
        self.restore();
        let _held = crate::race::frame_view::Held::take(self.race);
        crate::race::car_parts::ready_car_parts(self.race, scene)
    }
}

impl Drop for Blended<'_> {
    fn drop(&mut self) {
        self.restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::plain_floats::FloatRow;

    fn snap(x: u32) -> Snap {
        let mut s = read(&Car::new());
        s.body.position[0] = x;
        s.camera.position[0] = x;
        s.camera.angles[0] = x << 10;
        s
    }

    #[test]
    fn a_blend_lies_between_the_ticks() {
        let (a, b) = (snap(1000), snap(2000));
        let half = blend(&a, &b, 0.5);
        assert_eq!(half.body.position[0], 1500);
        assert_eq!(half.camera.position[0], 1500);
        assert!(blend(&a, &b, 1.0) == b);
        assert!(blend(&a, &b, 0.0) == a);
    }

    #[test]
    fn a_reset_or_a_cut_shows_the_tick() {
        let (a, b) = (snap(1000), snap(1000 + (20 << 16)));
        assert!(blend(&a, &b, 0.5) == b);
        let mut c = snap(1000);
        c.camera.mode = 5;
        assert!(blend(&a, &c, 0.5).camera == c.camera);
    }

    #[test]
    fn the_blocks_get_the_blend_for_a_frame_only() {
        let race = crate::test_support::own::race();
        let _lock = crate::test_support::test_lock();
        let (a, b) = (snap(1000), snap(2000));
        write(&mut race.car_blocks_mut().cars[0], &a);
        note_tick(race);
        write(&mut race.car_blocks_mut().cars[0], &b);
        note_tick(race);
        race.frame.blend.alpha.store(0.5f32.to_bits(), Relaxed);
        {
            let _blended = Blended::new(race);
            assert_eq!(race.car_blocks().cars[0].position.bits_at(0), 1500);
        }
        assert_eq!(race.car_blocks().cars[0].position.bits_at(0), 2000);
        // The frame after is the tick itself.
        {
            let _blended = Blended::new(race);
            assert_eq!(race.car_blocks().cars[0].position.bits_at(0), 2000);
        }
        race.frame.blend.reset();
    }
}
