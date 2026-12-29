//! How fast a car is, worked out from its figures: the car's index.
//!
//! The index is the speed, in millimetres a second, at which the car covers a reference course: a
//! lap of ten straights and bends, driven once on tarmac and once on gravel, each with the tyres
//! for it and the middle gearing. A higher index is a faster car. The run is made with the
//! physics' own rules, simplified to a car that drives along a line:
//!
//! - **Speeding up**: the engine's pull at a speed is the best any gear gives there (the torque
//!   curve at the gear's revs, times the power, over the gear's top speed), of which the driven
//!   wheels pass on a share (`PULL`), at most what the driven wheels' grip holds (`TRACTION`),
//!   less the air's drag.
//! - **Braking**: what the brakes give, at most what the tyres' brake grip holds, plus the drag.
//! - **Bends**: the speed whose sideways pull is a share (`LATERAL`) of what the tyres' grip in
//!   a slide holds on the bend's radius, the grip scale counting by its fourth root.
//!
//! The constants are set by the computer driver's measured stage times, of the game's cars and
//! of cars with one figure changed: the grip in a slide sets the pace of the bends, the grip
//! scale changes it a little. The figures the run leaves out did not change those times beyond
//! their noise: the side grip scale, the downforce, the revs (the pull is by the gears' speeds).
//!
//! On each straight the car speeds up, holds its top speed if it reaches it, and brakes as late as
//! it can for the bend; a bend is entered no faster than the car can brake from for the bends
//! after it. Speeds are worked in cells of half a metre a second, the pull and the
//! braking constant inside a cell, so the run is the exact motion of that simpler car: a car
//! with more pull at every speed is at least as fast at every place, and never has a lower index.
//!
//! The same bits on every machine: the sums are `f64` additions, multiplications, divisions and
//! square roots (each correctly rounded wherever the program runs), with no library function, and
//! the result is a whole number. A figure outside what a car's file may hold is held to it.
//!
//! `stage_time` turns an index into a time on a stage from the stage's four class times: the
//! index of each class's plain cars (`CLASS_INDEX`) stands for the class's time.

use super::car_def::SPEC_WORDS;

/// The speed cells' width, in metres a second.
const CELL: f64 = 0.5;
/// The speed cells: up to 120 metres a second.
const CELLS: usize = 240;
/// The least speed a car is given anywhere: one that cannot pull at all still crawls round.
const CRAWL: f64 = 1.0;
/// The pull below which a car no longer speeds up, in metres a second squared.
const LEAST_PULL: f64 = 0.01;
/// Gravity, in metres a second squared.
const GRAVITY: f64 = 9.8;
/// The air's drag: the speed's square times this, in metres a second squared.
const AIR_DRAG: f64 = 5.0 / 10_000.0;
/// A gear's top speed in metres a second from its figure in miles an hour.
const MPH: f64 = 2.25;
/// The engine's pull from the power figure over the gear's top speed.
const POWER_SCALE: f64 = 0.85;
/// The gears' top speeds are at least this figure.
const LEAST_GEAR_FIGURE: f64 = 8.0;
/// The middle gearing's share of the way from the shortest to the longest.
const GEARING: f64 = 0.5;
/// The steps of the torque curve.
const CURVE_STEPS: usize = 8;

/// What of the engine's pull the run counts, by drive kind (front, all four): the share the
/// wheels' slip passes on to the road.
const PULL: [f64; 2] = [0.68, 0.74];
/// What of the tyres' grip under power the driven wheels put down, by drive kind.
const TRACTION: [f64; 2] = [0.5, 0.7];
/// The share of the tyres' grip in a slide the run takes its bends with.
const LATERAL: f64 = 0.4;

/// The game's grip under power and under braking, for a grip in a slide of 1.
const GRIP_UNDER_POWER: f64 = 0.9;
const GRIP_BRAKING: f64 = 1.7;
/// What the tyres for a surface make of its grip: slicks on tarmac, dry gravel tyres on gravel.
const SLICKS_ON_TARMAC: f64 = 1.2;
const GRAVEL_TYRES_ON_GRAVEL: f64 = 0.85;

/// A surface with the tyres for it: the grip under power, under braking and in a slide.
#[derive(Clone, Copy)]
struct Surface {
    accel: f64,
    brake: f64,
    slide: f64,
}

/// Tarmac on slicks.
const TARMAC: Surface = Surface {
    accel: GRIP_UNDER_POWER * SLICKS_ON_TARMAC,
    brake: GRIP_BRAKING * SLICKS_ON_TARMAC,
    slide: SLICKS_ON_TARMAC,
};
/// Gravel on dry gravel tyres.
const GRAVEL: Surface = Surface {
    accel: GRIP_UNDER_POWER * GRAVEL_TYRES_ON_GRAVEL,
    brake: GRIP_BRAKING * GRAVEL_TYRES_ON_GRAVEL,
    slide: GRAVEL_TYRES_ON_GRAVEL,
};

/// A part of the reference course: a straight, then a bend.
struct Leg {
    /// The straight's length, in metres.
    straight: f64,
    /// The bend's radius and its length, in metres.
    radius: f64,
    bend: f64,
}

const fn leg(straight: f64, radius: f64, bend: f64) -> Leg {
    Leg {
        straight,
        radius,
        bend,
    }
}

/// The legs of the reference course.
const LEGS: usize = 10;

/// The reference course: a lap of straights and bends as a rally stage mixes them.
const COURSE: [Leg; LEGS] = [
    leg(120.0, 25.0, 30.0),
    leg(60.0, 60.0, 50.0),
    leg(250.0, 15.0, 20.0),
    leg(40.0, 40.0, 40.0),
    leg(180.0, 100.0, 80.0),
    leg(80.0, 20.0, 25.0),
    leg(350.0, 35.0, 35.0),
    leg(30.0, 12.0, 15.0),
    leg(150.0, 70.0, 60.0),
    leg(90.0, 30.0, 30.0),
];

/// The figures of a car the index is made from, each held to what a car's file may hold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Figures {
    /// All four wheels driven (else the front ones).
    pub all_wheel_drive: bool,
    /// The forward gears, 3 to 7.
    pub gears: u32,
    /// The gears' top speeds in miles an hour: the first's and the top's with the shortest
    /// gearing, then with the longest.
    pub gear_speeds: [f64; 4],
    /// The power figure.
    pub power: f64,
    /// The engine's pull at each eighth of its revs, as a share of the power.
    pub torque_curve: [f64; 9],
    /// The grip scale.
    pub grip: f64,
    /// The tyres' grip under power, under braking and in a slide.
    pub surface: [f64; 3],
    /// The brakes' strength.
    pub brakes: f64,
}

/// A float figure from its bits, held to `low ..= high` (not a number: `low`).
fn held(bits: u32, low: f64, high: f64) -> f64 {
    let value = f64::from(f32::from_bits(bits));
    if value >= low {
        if value <= high { value } else { high }
    } else {
        low
    }
}

impl Figures {
    /// The figures in a car's spec record (the 38 dwords after its title).
    pub fn of(spec: &[u32; SPEC_WORDS]) -> Figures {
        let whole = |k: usize| f64::from(spec[k].min(100_000));
        let grip = |k: usize| held(spec[k], 0.1, 4.0);
        Figures {
            all_wheel_drive: spec[0] == 1,
            gears: spec[1].clamp(3, 7),
            gear_speeds: [whole(19), whole(20), whole(21), whole(22)],
            power: whole(24),
            torque_curve: std::array::from_fn(|k| held(spec[25 + k], 0.0, 4.0)),
            grip: grip(3),
            surface: [grip(5), grip(6), grip(7)],
            brakes: held(spec[9], 0.01, 100.0),
        }
    }

    /// The drive kind's place in the tables by drive kind.
    fn drive(&self) -> usize {
        usize::from(self.all_wheel_drive)
    }

    /// Each forward gear's top speed with the middle gearing, in metres a second (the gears
    /// between the first and the top evenly spaced), and how many there are.
    fn gear_tops(&self) -> ([f64; 7], usize) {
        let figure = |k: usize| self.gear_speeds[k].max(LEAST_GEAR_FIGURE);
        let middle = |short: usize, long: usize| {
            (figure(short) + (figure(long) - figure(short)) * GEARING) / MPH
        };
        let (first, top) = (middle(0, 2), middle(1, 3));
        let count = self.gears as usize;
        let step = (top - first) / (count as f64 - 1.0);
        (std::array::from_fn(|k| first + step * k as f64), count)
    }

    /// The torque curve at a share of the revs (0 up to 1, not 1).
    fn torque(&self, share: f64) -> f64 {
        let place = share * CURVE_STEPS as f64;
        let entry = (place as usize).min(CURVE_STEPS - 1);
        let (from, to) = (self.torque_curve[entry], self.torque_curve[entry + 1]);
        from + (to - from) * (place - entry as f64)
    }

    /// The engine's pull at a speed: the best any gear gives there.
    fn engine_pull(&self, speed: f64) -> f64 {
        let (tops, count) = self.gear_tops();
        let mut best = 0.0;
        for &top in &tops[..count] {
            let share = speed / top;
            if share < 1.0 {
                let pull = self.torque(share) * self.power * POWER_SCALE / top;
                if pull > best {
                    best = pull;
                }
            }
        }
        best
    }

    /// The speed the car takes a bend of `radius` metres with on `surface`.
    fn bend_speed(&self, surface: Surface, radius: f64) -> f64 {
        let hold = LATERAL * surface.slide * self.surface[2] * self.grip.sqrt().sqrt();
        let speed = (hold * GRAVITY * radius).sqrt();
        if speed > CRAWL { speed } else { CRAWL }
    }
}

/// A car's motion along a line on one surface: by speed cell, how it speeds up and brakes, and
/// the distance and time each takes from rest (speeding up) or down to rest (braking).
struct Motion {
    pull: [f64; CELLS],
    braking: [f64; CELLS],
    /// The metres and seconds of speeding up from rest to each cell's lower speed, up to the cell
    /// of the top speed.
    pull_metres: [f64; CELLS + 1],
    pull_seconds: [f64; CELLS + 1],
    /// The metres and seconds of braking from each cell's lower speed to rest.
    braking_metres: [f64; CELLS + 1],
    braking_seconds: [f64; CELLS + 1],
    /// The top speed: the lower speed of the first cell the car no longer speeds up in.
    top: f64,
}

/// The cell a speed is in.
fn cell_of(speed: f64) -> usize {
    ((speed / CELL) as usize).min(CELLS - 1)
}

/// A cell's lower speed.
fn cell_speed(cell: usize) -> f64 {
    cell as f64 * CELL
}

impl Motion {
    fn of(car: &Figures, surface: Surface) -> Motion {
        let grip_under_power = surface.accel * car.surface[0];
        let most_pull = TRACTION[car.drive()] * grip_under_power * GRAVITY;
        let grip_braking = surface.brake * car.surface[1];
        let brakes = if grip_braking < car.brakes {
            grip_braking
        } else {
            car.brakes
        } * GRAVITY;
        let mut motion = Motion {
            pull: [0.0; CELLS],
            braking: [0.0; CELLS],
            pull_metres: [0.0; CELLS + 1],
            pull_seconds: [0.0; CELLS + 1],
            braking_metres: [0.0; CELLS + 1],
            braking_seconds: [0.0; CELLS + 1],
            top: CELLS as f64 * CELL,
        };
        let mut speeds_up = true;
        for cell in 0..CELLS {
            let (low, high) = (cell_speed(cell), cell_speed(cell + 1));
            let speed = (low + high) / 2.0;
            let drag = speed * speed * AIR_DRAG;
            let engine = PULL[car.drive()] * car.engine_pull(speed);
            let pull = if engine < most_pull {
                engine
            } else {
                most_pull
            } - drag;
            let braking = brakes + drag;
            motion.pull[cell] = pull;
            motion.braking[cell] = braking;
            let squares = high * high - low * low;
            if speeds_up && pull < LEAST_PULL {
                speeds_up = false;
                motion.top = if low > CRAWL { low } else { CRAWL };
            }
            if speeds_up {
                motion.pull_metres[cell + 1] = motion.pull_metres[cell] + squares / (2.0 * pull);
                motion.pull_seconds[cell + 1] = motion.pull_seconds[cell] + CELL / pull;
            }
            motion.braking_metres[cell + 1] =
                motion.braking_metres[cell] + squares / (2.0 * braking);
            motion.braking_seconds[cell + 1] = motion.braking_seconds[cell] + CELL / braking;
        }
        motion
    }

    /// The metres and seconds of speeding up from rest to `speed` (at most the top speed).
    fn sped_up(&self, speed: f64) -> (f64, f64) {
        let cell = cell_of(speed);
        let low = cell_speed(cell);
        if speed <= low {
            return (self.pull_metres[cell], self.pull_seconds[cell]);
        }
        let pull = self.pull[cell];
        (
            self.pull_metres[cell] + (speed * speed - low * low) / (2.0 * pull),
            self.pull_seconds[cell] + (speed - low) / pull,
        )
    }

    /// The metres and seconds of braking from `speed` to rest.
    fn braked(&self, speed: f64) -> (f64, f64) {
        let cell = cell_of(speed);
        let low = cell_speed(cell);
        let braking = self.braking[cell];
        (
            self.braking_metres[cell] + (speed * speed - low * low) / (2.0 * braking),
            self.braking_seconds[cell] + (speed - low) / braking,
        )
    }

    /// The highest speed from which the car brakes to `to` within `length` metres.
    fn braking_from(&self, to: f64, length: f64) -> f64 {
        let room = self.braked(to).0 + length;
        let mut cell = cell_of(to);
        while cell < CELLS && self.braking_metres[cell + 1] <= room {
            cell += 1;
        }
        if cell == CELLS {
            return cell_speed(CELLS);
        }
        let low = cell_speed(cell);
        (low * low + 2.0 * self.braking[cell] * (room - self.braking_metres[cell])).sqrt()
    }

    /// The metres of a straight on which the car speeds up from `from` to `peak` and brakes to
    /// `to` (no braking when `to` is not below `peak`).
    fn metres(&self, from: f64, peak: f64, to: f64) -> f64 {
        let speeding = self.sped_up(peak).0 - self.sped_up(from).0;
        if to < peak {
            speeding + self.braked(peak).0 - self.braked(to).0
        } else {
            speeding
        }
    }

    /// The seconds of the same.
    fn seconds(&self, from: f64, peak: f64, to: f64) -> f64 {
        let speeding = self.sped_up(peak).1 - self.sped_up(from).1;
        if to < peak {
            speeding + self.braked(peak).1 - self.braked(to).1
        } else {
            speeding
        }
    }

    /// The highest speed the car reaches on a straight of `length` metres entered at `from` (at
    /// most the top speed) that still lets it brake to `to` by the end; none when it reaches its
    /// top speed with room to spare.
    fn peak(&self, from: f64, to: f64, length: f64) -> Option<f64> {
        if self.metres(from, self.top, to) <= length {
            return None;
        }
        // The cell the peak is in: the first whose upper speed is too much for the straight.
        let mut cell = cell_of(from);
        while self.metres(from, cell_speed(cell + 1), to) <= length {
            cell += 1;
        }
        // Inside the cell both the pull and the braking are constant, so the distance is linear
        // in the peak's square: the straight's length less what the cell's lower end needs.
        let low = cell_speed(cell);
        let start = if from > low { from } else { low };
        let spare = length - self.metres(from, start, to);
        let pull = self.pull[cell];
        let free = start * start + 2.0 * pull * spare;
        // Without braking in this cell (the bend is taken faster than the peak).
        if to * to >= free {
            return Some(free.sqrt());
        }
        // With braking from the peak: down to the bend's speed if it is in this cell, else to
        // the cell's lower end (the rest of the braking is in `spare` already).
        let floor = if to > start { to } else { start };
        let braking = self.braking[cell];
        let before = if to > start {
            (to * to - start * start) / (2.0 * pull)
        } else {
            0.0
        };
        let rest = spare - before;
        let square = floor * floor + rest / (1.0 / (2.0 * pull) + 1.0 / (2.0 * braking));
        Some(square.sqrt())
    }

    /// The seconds of a straight of `length` metres entered at `from` and left at `to` at most,
    /// and the speed it is left at.
    fn straight(&self, from: f64, to: f64, length: f64) -> (f64, f64) {
        let from = if from < self.top { from } else { self.top };
        if from > to {
            let (here, there) = (self.braked(from), self.braked(to));
            if here.0 - there.0 >= length {
                // No room to speed up (the bends' speeds leave just the room to brake, so this
                // is their rounding): it brakes all the way.
                return (here.1 - there.1, to);
            }
        }
        match self.peak(from, to, length) {
            Some(peak) => {
                let out = if to < peak { to } else { peak };
                (self.seconds(from, peak, to), out)
            }
            None => {
                let hold = length - self.metres(from, self.top, to);
                let out = if to < self.top { to } else { self.top };
                (self.seconds(from, self.top, to) + hold / self.top, out)
            }
        }
    }
}

/// The seconds of a lap of the reference course on `surface`, begun at the speed of a lap before.
fn lap_seconds(car: &Figures, surface: Surface) -> f64 {
    let motion = Motion::of(car, surface);
    // Each bend's speed: what the car holds on its radius, and no more than it can brake from
    // for the bends after it (twice round, since the lap closes on itself).
    let mut bends: [f64; LEGS] =
        std::array::from_fn(|leg| car.bend_speed(surface, COURSE[leg].radius));
    for _lap in 0..2 {
        for leg in (0..LEGS).rev() {
            let before = (leg + LEGS - 1) % LEGS;
            let entry = motion.braking_from(bends[leg], COURSE[leg].straight);
            if entry < bends[before] {
                bends[before] = entry;
            }
        }
    }
    let mut speed = CRAWL;
    let mut seconds = 0.0;
    for _lap in 0..2 {
        seconds = 0.0;
        for (leg, &bend) in COURSE.iter().zip(&bends) {
            let (straight, out) = motion.straight(speed, bend, leg.straight);
            speed = out;
            seconds += straight + leg.bend / speed;
        }
    }
    seconds
}

/// The reference course's length, in metres.
fn course_metres() -> f64 {
    COURSE.iter().map(|leg| leg.straight + leg.bend).sum()
}

/// The index of a car with the figures `car`: its speed over the reference course on tarmac and
/// on gravel, in millimetres a second.
pub fn index_of(car: &Figures) -> u32 {
    let seconds = lap_seconds(car, TARMAC) + lap_seconds(car, GRAVEL);
    (2.0 * course_metres() * 1000.0 / seconds) as u32
}

/// The index of the car with the spec record `spec` (the 38 dwords after its title).
pub fn index(spec: &[u32; SPEC_WORDS]) -> u32 {
    index_of(&Figures::of(spec))
}

/// The classes of the game's cars (A8, A7, A6, A5).
pub const CLASSES: usize = 4;

/// The game's cars that stand for each class (A8 first), by car number: the rally cars the game
/// lists in the class. The cars the cheats and an arcade win give are left out: their figures are
/// not their class's (some are quicker than any A8 car, one is listed A7 with more power than the
/// A8 cars), or their model slows them whatever their figures say.
pub const CLASS_CARS: [&[usize]; CLASSES] = [
    &[2, 4, 7, 10, 14, 22],
    &[0, 1, 3, 8, 9, 15, 16, 17, 20],
    &[5, 11, 12, 18, 19],
    &[13, 21],
];

/// The game's cars that are slower than their figures say, by a good deal: their models hold them
/// back (the Skip, the Turbotater, the Lambaaghini), which the index does not see.
pub const MISJUDGED_CARS: [u32; 3] = [26, 27, 29];

/// The index that stands for each class: the mean of its cars' (`CLASS_CARS`).
pub const CLASS_INDEX: [u32; CLASSES] = [20043, 18966, 18839, 18798];

/// A time worked out is at least this share of the fastest class's (one over it).
const FASTEST_SHARE: u64 = 2;
/// A time worked out is at most this many times the slowest class's.
const SLOWEST_TIMES: u64 = 3;

/// `a` + (`b` - `a`) x `part` / `whole`, rounded to the nearest (`whole` not 0).
fn between(a: u64, b: u64, part: u64, whole: u64) -> u64 {
    if b >= a {
        a + ((b - a) * part + whole / 2) / whole
    } else {
        a - ((a - b) * part + whole / 2) / whole
    }
}

/// The time on a stage of a car of index `index` that is in none of the game's classes, from the
/// stage's four class times (A8 first, in hundredths of a second): each class's time at its
/// class's index (`CLASS_INDEX`), a straight line between two classes, and beyond the fastest and
/// the slowest class the line through those two, held to half the fastest class's time and
/// three times the slowest's.
pub fn stage_time(index: u32, class_times: [u32; CLASSES]) -> u32 {
    let times = class_times.map(u64::from);
    let places = CLASS_INDEX.map(u64::from);
    let index = u64::from(index);
    let (first, last) = (0, CLASSES - 1);
    let least = times[first] / FASTEST_SHARE;
    let most = times[last] * SLOWEST_TIMES;
    // What a point of index is worth beyond the classes: the slowest class's time less the
    // fastest's over their indices (nothing when the stage's times do not rise).
    let span = places[first] - places[last];
    let gain = times[last].saturating_sub(times[first]);
    let time = if index >= places[first] {
        let off = ((index - places[first]) * gain + span / 2) / span;
        times[first].saturating_sub(off)
    } else if index <= places[last] {
        times[last] + ((places[last] - index) * gain + span / 2) / span
    } else {
        // Between two classes: the faster one's place is above the index.
        let slower = (first + 1..=last)
            .find(|&k| index >= places[k])
            .unwrap_or(last);
        let faster = slower - 1;
        between(
            times[slower],
            times[faster],
            index - places[slower],
            places[faster] - places[slower],
        )
    };
    time.clamp(least.min(most), most) as u32
}

/// The time on a stage of a car of index `index` that is in class `class` (0: A8), from the
/// class's time on the stage (hundredths of a second): the class's time for a car as fast as
/// the class's own (`CLASS_INDEX`), and in proportion for a faster or slower one (the index is a
/// speed), held as `stage_time` holds its times. None for a class past the four.
pub fn class_stage_time(index: u32, class: usize, class_time: u32) -> Option<u32> {
    let place = u64::from(*CLASS_INDEX.get(class)?);
    let time = u64::from(class_time);
    let index = u64::from(index.max(1));
    let scaled = (time * place + index / 2) / index;
    Some(scaled.clamp(time / FASTEST_SHARE, time * SLOWEST_TIMES) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::car_def::{
        CARS, CarPatch, ModCar, ModPatch, NewCar, cars_with_new, original_cars,
    };

    /// The index of each of the game's 34 cars, by car number.
    const GAME_CARS: [u32; CARS] = [
        19478, 19065, 19902, 18906, 20278, 18865, 20448, 20383, 19081, 18930, 19563, 19089, 18869,
        18880, 20305, 18745, 18576, 19005, 18758, 18612, 18910, 18716, 19827, 20640, 20582, 19018,
        17579, 20455, 18923, 18653, 18946, 18946, 18630, 20582,
    ];

    /// The dwords of a spec record the tests change.
    const BRAKES: usize = 9;
    const ENGINE_TOP: usize = 23;
    const POWER: usize = 24;
    const TORQUE_CURVE: usize = 25;
    const GRIP_SCALE: usize = 3;
    const SURFACE: usize = 5;

    fn spec(car: usize) -> [u32; SPEC_WORDS] {
        original_cars()[car].spec
    }

    /// The spec with the float figure at `place` times `factor`.
    fn scaled(mut spec: [u32; SPEC_WORDS], place: usize, factor: f32) -> [u32; SPEC_WORDS] {
        spec[place] = (f32::from_bits(spec[place]) * factor).to_bits();
        spec
    }

    #[test]
    fn the_games_cars_have_their_indices() {
        let all: Vec<u32> = original_cars().iter().map(|c| index(&c.spec)).collect();
        assert_eq!(all, GAME_CARS);
    }

    #[test]
    fn each_class_stands_at_the_mean_of_its_cars() {
        for (class, cars) in CLASS_CARS.iter().enumerate() {
            let sum: u32 = cars.iter().map(|&car| GAME_CARS[car]).sum();
            let count = cars.len() as u32;
            assert_eq!(
                CLASS_INDEX[class],
                (sum + count / 2) / count,
                "class {class}"
            );
        }
        // A faster class stands higher, and every A8 car is above every other class's place.
        assert!(CLASS_INDEX.is_sorted_by(|a, b| a > b));
        assert!(
            CLASS_CARS[0]
                .iter()
                .all(|&car| GAME_CARS[car] > CLASS_INDEX[1])
        );
    }

    /// The sample mods' cars, as their files make them: (the mod's car, its index).
    #[test]
    fn the_sample_mods_cars_have_sane_indices() {
        let mod_car = |id: &str, stem: &str, text: &str| {
            // A line the mod's texts would give is any plain text here.
            let plain = |line: &str| match line.strip_prefix("text:") {
                Some(_) => Ok("Text".to_owned()),
                None => Ok(line.to_owned()),
            };
            let car = NewCar::parse_with(stem, text, &plain).unwrap();
            ModCar {
                id: car.content_id(&id.parse().unwrap()),
                car,
                own: None,
                icon: None,
            }
        };
        let patch = ModPatch {
            mod_id: "sample_car".parse().unwrap(),
            patch: CarPatch::parse("07", include_str!("../../../mods/sample_car/cars/07.toml"))
                .unwrap(),
            own: None,
            icon: None,
        };
        let added = [
            mod_car(
                "sample_car",
                "sunrise",
                include_str!("../../../mods/sample_car/cars/sunrise.toml"),
            ),
            mod_car(
                "rc2k_test_car",
                "rc2k_test_car",
                include_str!("../../../mods/rc2k_test_car/cars/rc2k_test_car.toml"),
            ),
        ];
        let cars = cars_with_new(&[patch], &added).unwrap();
        let (lancer, sunrise, box_racer) = (
            index(&cars[7].spec),
            index(&cars[CARS].spec),
            index(&cars[CARS + 1].spec),
        );
        // The Sunrise is car 3 with higher revs, which do not make a car pull harder.
        assert_eq!(sunrise, GAME_CARS[3]);
        // The patched Lancer's grip scale is a tenth more: quicker than the game's, by a little.
        assert!(lancer > GAME_CARS[7] && lancer < GAME_CARS[7] + GAME_CARS[7] / 50);
        // The Box Racer: 150 of power through five short gears, among the slowest rally cars.
        assert!(box_racer < CLASS_INDEX[1] && box_racer > GAME_CARS[26]);
        assert_eq!((lancer, box_racer), (20_635, 18_479));
    }

    #[test]
    fn more_never_makes_a_car_slower() {
        for car in 0..CARS {
            let base = spec(car);
            // Power, a point at a time and in big steps.
            let mut last = index(&base);
            for more in (1..=40).chain((50..=1000).step_by(50)) {
                let mut stronger = base;
                stronger[POWER] += more;
                let now = index(&stronger);
                assert!(now >= last, "car {car} power +{more}: {now} < {last}");
                last = now;
            }
            // Each point of the torque curve, the brakes, the grip scale and the tyres' grips.
            let places = (TORQUE_CURVE..TORQUE_CURVE + 9)
                .chain([BRAKES, GRIP_SCALE])
                .chain(SURFACE..SURFACE + 3);
            for place in places {
                let mut last = index(&scaled(base, place, 0.5));
                for step in 11..=40 {
                    let now = index(&scaled(base, place, step as f32 / 20.0));
                    assert!(now >= last, "car {car} dword {place} x {step}/20");
                    last = now;
                }
            }
        }
    }

    /// Whole numbers that look random, the same on every run.
    fn scrambled(seed: &mut u64) -> u32 {
        *seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (*seed >> 32) as u32
    }

    #[test]
    fn any_figures_give_an_index_and_more_power_never_a_lower_one() {
        // A car that only crawls, and one at the last speed cell.
        let (least, most) = (900, (CELLS as f64 * CELL * 1000.0) as u32);
        let mut seed = 2000;
        for round in 0..3000 {
            // Any bits at all in a third of the rounds; else figures in a file's ranges.
            let mut any = [0u32; SPEC_WORDS];
            for (place, word) in any.iter_mut().enumerate() {
                let bits = scrambled(&mut seed);
                let share = (bits >> 8) as f32 / (1u32 << 24) as f32;
                *word = match (round % 3, place) {
                    (0, _) => bits,
                    (_, 0) => bits % 2,
                    (_, 1) => 3 + bits % 5,
                    (_, 19..=22) => bits % 400,
                    (_, 24) => bits % 2000,
                    (_, 25..=33) => (share * 4.0).to_bits(),
                    _ => (0.1 + share * 3.9).to_bits(),
                };
            }
            let now = index(&any);
            assert!((least..=most).contains(&now), "round {round}: {now}");
            let mut stronger = any;
            stronger[POWER] = stronger[POWER].saturating_add(1 + scrambled(&mut seed) % 500);
            assert!(index(&stronger) >= now, "round {round}");
        }
        // Nothing, everything, and not numbers.
        for word in [0, u32::MAX, f32::NAN.to_bits(), f32::INFINITY.to_bits()] {
            let now = index(&[word; SPEC_WORDS]);
            assert!((least..=most).contains(&now), "{word:#x}: {now}");
        }
    }

    #[test]
    fn the_revs_do_not_change_the_index() {
        let mut high = spec(3);
        high[ENGINE_TOP] = 9500;
        assert_eq!(index(&high), GAME_CARS[3]);
    }

    #[test]
    fn a_stage_time_follows_the_class_times() {
        let times = [90_000, 96_000, 99_000, 101_000];
        for class in 0..CLASSES {
            assert_eq!(stage_time(CLASS_INDEX[class], times), times[class]);
        }
        // Half way between two classes, half way between their times.
        let middle = (CLASS_INDEX[0] + CLASS_INDEX[1]) / 2;
        assert!(stage_time(middle, times).abs_diff(93_000) <= 10);
        // Beyond the classes: the line from the fastest class to the slowest, held.
        let span = CLASS_INDEX[0] - CLASS_INDEX[3];
        assert_eq!(stage_time(CLASS_INDEX[0] + span, times), 79_000);
        assert_eq!(stage_time(CLASS_INDEX[3] - span, times), 112_000);
        assert_eq!(stage_time(u32::MAX, times), 45_000);
        assert_eq!(stage_time(0, [50_000, 60_000, 70_000, 200_000]), 600_000);
        // A higher index never has a longer time.
        let mut last = u32::MAX;
        for index in (15_000..25_000).step_by(7) {
            let now = stage_time(index, times);
            assert!(now <= last, "{index}");
            last = now;
        }
        // Times that do not rise between two classes are kept at the classes' places.
        let odd = [90_000, 96_000, 99_000, 98_000];
        assert_eq!(stage_time(CLASS_INDEX[2], odd), 99_000);
        assert_eq!(stage_time(CLASS_INDEX[3], odd), 98_000);
        assert_eq!(stage_time(u32::MAX, [0; CLASSES]), 0);
    }

    #[test]
    fn a_plain_car_gets_about_its_classs_time() {
        let time = 100_000;
        for (class, cars) in CLASS_CARS.iter().enumerate() {
            assert_eq!(
                class_stage_time(CLASS_INDEX[class], class, time),
                Some(time)
            );
            for &car in *cars {
                let own = class_stage_time(GAME_CARS[car], class, time).unwrap();
                assert!(own.abs_diff(time) <= time / 25, "car {car}: {own}");
            }
        }
        assert_eq!(class_stage_time(20_000, CLASSES, time), None);
        assert_eq!(class_stage_time(0, 0, time), Some(300_000));
        assert_eq!(class_stage_time(u32::MAX, 0, time), Some(50_000));
    }
}
