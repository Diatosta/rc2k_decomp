//! When a piece is called again. A draw list says how long it is good for (`Valid`); the game also
//! keeps the average cost of a mod's HUD calls and, when it passes the soft cap, halves the rate the
//! mod is called at (a program may ask for a slower one itself). Nothing here reads a clock: the
//! caller measures and says how long a frame's calls took.

use rc2k_program::draw::Valid;
use rc2k_program::hud::{CarState, HudInput, HudInputs, RaceMap};
use rc2k_program::limits::MAX_RATE_DIVISOR;
use std::collections::VecDeque;

/// The most a mod's HUD calls take per frame, on average over `WINDOW_FRAMES`, before the game calls
/// them less often.
pub const SOFT_CAP_MICROS: u64 = 1500;
/// The frames the average is taken over.
pub const WINDOW_FRAMES: usize = 60;

/// The average cost of a mod's HUD calls and the rate it is therefore called at.
#[derive(Debug)]
pub struct Governor {
    window: VecDeque<u64>,
    total: u64,
    divisor: u8,
}

impl Default for Governor {
    fn default() -> Self {
        Self::new()
    }
}

impl Governor {
    pub fn new() -> Self {
        Self {
            window: VecDeque::with_capacity(WINDOW_FRAMES),
            total: 0,
            divisor: 1,
        }
    }

    /// A race begins: the mod is called every frame again and judged anew (a slow stretch of one
    /// race, a pause of the machine's, does not hold the rate down in the races after it).
    pub fn new_race(&mut self) {
        *self = Self::new();
    }

    /// The mod is called every this many frames (at the most).
    pub fn divisor(&self) -> u8 {
        self.divisor
    }

    /// A frame is done, its calls having taken `micros` in all (0 for a frame with none). The new
    /// divisor, when the average of the last `WINDOW_FRAMES` frames passed the cap and the rate was
    /// halved; the window then starts again, so the new rate is judged by its own frames.
    pub fn frame(&mut self, micros: u64) -> Option<u8> {
        if self.window.len() == WINDOW_FRAMES
            && let Some(old) = self.window.pop_front()
        {
            self.total -= old;
        }
        self.window.push_back(micros);
        self.total += micros;
        let average = self.total / self.window.len() as u64;
        if self.window.len() == WINDOW_FRAMES
            && average > SOFT_CAP_MICROS
            && self.divisor < MAX_RATE_DIVISOR
        {
            self.divisor = (self.divisor * 2).min(MAX_RATE_DIVISOR);
            self.window.clear();
            self.total = 0;
            return Some(self.divisor);
        }
        None
    }
}

/// A 64-bit mix (FNV-1a over words): what the snapshot's masked parts are compared by.
struct Mix(u64);

impl Mix {
    fn word(&mut self, w: u32) {
        for byte in w.to_le_bytes() {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3);
        }
    }
}

/// What the inputs in `inputs` hold in this frame, as one number: two frames with the same number
/// have the same figures in those inputs, for every car. `map` is the frame's map, when the piece
/// is told of one.
pub fn change_digest(inputs: HudInputs, cars: &[CarState], map: Option<&RaceMap>) -> u64 {
    let mut mix = Mix(0xCBF2_9CE4_8422_2325);
    mix.word(cars.len() as u32);
    for car in cars {
        mix.word(u32::from(car.slot));
        if inputs.has(HudInput::Damage) {
            car.damage.iter().for_each(|g| mix.word(*g));
        }
        if inputs.has(HudInput::Speed) {
            for f in [car.speed, car.rpm, car.steering, car.throttle, car.brake] {
                mix.word(f.to_bits());
            }
            mix.word(car.gear as u32);
        }
        if inputs.has(HudInput::Times) {
            mix.word(car.stage_ms);
            mix.word(car.penalty_ms);
            car.splits.iter().for_each(|t| mix.word(*t));
            for rival in [car.ahead, car.behind] {
                mix.word(rival.map_or(u32::MAX, |r| u32::from(r.number)));
                mix.word(rival.map_or(0, |r| r.gap_ms as u32));
            }
        }
        if inputs.has(HudInput::Position) {
            mix.word(u32::from(car.position));
            mix.word(u32::from(car.lap));
            mix.word(u32::from(car.checkpoint));
        }
        if inputs.has(HudInput::Course) {
            // A car's way along the course and what it made of the places are the checkpoint's.
            mix.word(u32::from(car.checkpoint));
        }
        if inputs.has(HudInput::Engine)
            && let Some(engine) = &car.engine
        {
            for f in [
                engine.rpm,
                engine.idle_rpm,
                engine.red_line_rpm,
                engine.max_rpm,
            ] {
                mix.word(f.to_bits());
            }
            mix.word(engine.gear as u32);
            mix.word(u32::from(engine.gears) << 8 | u32::from(engine.car));
        }
        if inputs.has(HudInput::PaceNotes) {
            mix.word(car.notes.len() as u32);
            car.notes.iter().for_each(|n| mix.word(u32::from(*n)));
        }
        if inputs.has(HudInput::StartLights) {
            mix.word(car.start_lights.map_or(u32::MAX, u32::from));
        }
        for (input, text) in [
            (HudInput::Messages, &car.message),
            (HudInput::Pause, &car.pause),
            (HudInput::QuitQuestion, &car.quit_question),
        ] {
            if inputs.has(input) {
                match text {
                    None => mix.word(u32::MAX),
                    Some(text) => text.bytes().for_each(|b| mix.word(u32::from(b))),
                }
            }
        }
        if inputs.has(HudInput::TyreChange) {
            match &car.tyre_change {
                None => mix.word(u32::MAX),
                Some(change) => {
                    mix.word(change.wheel.map_or(u32::MAX, u32::from));
                    mix.word(change.progress.to_bits());
                    mix.word(change.stage as u32);
                    mix.word(change.time_ms);
                }
            }
        }
    }
    if inputs.has(HudInput::Map)
        && let Some(map) = map
    {
        // The route is the race's; the cars and the map picture's part move.
        for f in [map.window.x, map.window.y] {
            mix.word(f.to_bits());
        }
        for car in &map.cars {
            mix.word(u32::from(car.slot));
            for f in [car.x, car.y, car.heading] {
                mix.word(f.to_bits());
            }
        }
    }
    mix.0
}

/// What the game keeps of a piece's last answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Cached<T> {
    pub value: T,
    /// The frame it was made on.
    pub frame: u64,
    /// What it was made for: the view's size, the player's style and the mods in force; any
    /// change of these makes the answer old.
    pub key: u64,
    pub valid: Valid,
    pub rate_divisor: u8,
    /// The snapshot's digest for the `UntilChange` mask it is valid for (0 for another kind).
    pub digest: u64,
}

impl<T> Cached<T> {
    pub fn made(
        value: T,
        frame: u64,
        key: u64,
        valid: Valid,
        rate_divisor: u8,
        cars: &[CarState],
        map: Option<&RaceMap>,
    ) -> Self {
        let digest = match valid {
            Valid::UntilChange(inputs) => change_digest(inputs, cars, map),
            _ => 0,
        };
        Cached {
            value,
            frame,
            key,
            valid,
            rate_divisor,
            digest,
        }
    }
}

/// Whether the piece is called on `frame`: there is no answer, it was made for another `key`, or
/// its time is up (with `engine_divisor`, the rate the game holds the mod to, and the list's own
/// divisor as a least number of frames between calls). `cars` and `map` are this frame's.
pub fn due<T>(
    cached: Option<&Cached<T>>,
    frame: u64,
    key: u64,
    engine_divisor: u8,
    cars: &[CarState],
    map: Option<&RaceMap>,
) -> bool {
    let Some(last) = cached else {
        return true;
    };
    // A frame count that went back is a new race.
    if last.key != key || frame < last.frame {
        return true;
    }
    let since = frame - last.frame;
    let slowest = u64::from(engine_divisor.max(last.rate_divisor).max(1));
    match last.valid {
        Valid::Static => false,
        Valid::Frames(n) => since >= u64::from(n).max(slowest),
        Valid::Every => since >= slowest,
        Valid::UntilChange(inputs) => {
            since >= slowest && change_digest(inputs, cars, map) != last.digest
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car(speed: f32, damage: u32) -> CarState {
        CarState {
            position: 1,
            speed,
            gear: 1,
            damage: vec![damage; 51],
            ..CarState::new(0)
        }
    }

    #[test]
    fn the_rate_is_halved_when_the_average_passes_the_cap_and_judged_again_afterwards() {
        let mut governor = Governor::new();
        for _ in 0..WINDOW_FRAMES * 2 {
            assert_eq!(governor.frame(SOFT_CAP_MICROS), None);
        }
        assert_eq!(governor.divisor(), 1);
        let mut halved = Vec::new();
        for _ in 0..WINDOW_FRAMES * 10 {
            halved.extend(governor.frame(SOFT_CAP_MICROS + 400));
        }
        // 1500 us over the cap by a fifth: halved, then halved again on a full window of its own.
        assert_eq!(halved, [2, 4, 8]);
        assert_eq!(governor.divisor(), MAX_RATE_DIVISOR);
    }

    #[test]
    fn a_new_race_puts_the_rate_back() {
        let mut governor = Governor::new();
        let halved = (0..WINDOW_FRAMES).find_map(|_| governor.frame(SOFT_CAP_MICROS + 1));
        assert_eq!((halved, governor.divisor()), (Some(2), 2));
        governor.new_race();
        assert_eq!(governor.divisor(), 1);
        // Judged by the new race's frames alone: a whole slow window halves it again.
        for _ in 0..WINDOW_FRAMES - 1 {
            assert_eq!(governor.frame(SOFT_CAP_MICROS + 1), None);
        }
        assert_eq!(governor.frame(SOFT_CAP_MICROS + 1), Some(2));
    }

    #[test]
    fn a_spike_does_not_halve_the_rate_but_a_slow_window_does() {
        let mut governor = Governor::new();
        governor.frame(60_000);
        for _ in 0..WINDOW_FRAMES - 1 {
            assert_eq!(governor.frame(100), None);
        }
        // The spike is still in the window: its average is 1099 us, under the cap.
        assert_eq!(governor.divisor(), 1);
        let mut governor = Governor::new();
        let mut now = None;
        for _ in 0..WINDOW_FRAMES {
            now = governor.frame(2000);
        }
        assert_eq!(now, Some(2));
    }

    #[test]
    fn the_digest_follows_the_masked_parts_only() {
        let (a, b) = (car(10.0, 0), car(20.0, 0));
        let one = |input, car: &CarState| {
            change_digest(HudInputs::of(&[input]), std::slice::from_ref(car), None)
        };
        assert_eq!(one(HudInput::Damage, &a), one(HudInput::Damage, &b));
        assert_ne!(one(HudInput::Speed, &a), one(HudInput::Speed, &b));
        assert_ne!(
            one(HudInput::Damage, &a),
            one(HudInput::Damage, &car(10.0, 3))
        );
        assert_ne!(
            one(HudInput::Damage, &a),
            change_digest(DAMAGE, &[a.clone(), a.clone()], None)
        );
        // The engine's figures, a message and a car that moved on the map each count for their
        // own input alone.
        let mut revved = a.clone();
        revved.engine = Some(rc2k_program::hud::Engine {
            rpm: 3000.0,
            gear: 2,
            idle_rpm: 900.0,
            red_line_rpm: 7000.0,
            max_rpm: 8000.0,
            gears: 6,
            car: 1,
        });
        let mut faster = revved.clone();
        faster.engine.as_mut().unwrap().rpm = 3100.0;
        assert_ne!(
            one(HudInput::Engine, &revved),
            one(HudInput::Engine, &faster)
        );
        assert_eq!(one(HudInput::Speed, &revved), one(HudInput::Speed, &faster));
        let mut told = a.clone();
        told.message = Some("GO!".into());
        assert_ne!(one(HudInput::Messages, &a), one(HudInput::Messages, &told));
        // The notices and the tyre change are told apart from the message.
        let mut paused = a.clone();
        paused.pause = Some("PAUSED".into());
        assert_ne!(one(HudInput::Pause, &a), one(HudInput::Pause, &paused));
        assert_eq!(
            one(HudInput::Messages, &a),
            one(HudInput::Messages, &paused)
        );
        let mut asked = a.clone();
        asked.quit_question = Some("Retire? (y/n)".into());
        assert_ne!(
            one(HudInput::QuitQuestion, &a),
            one(HudInput::QuitQuestion, &asked)
        );
        let mut changing = a.clone();
        changing.tyre_change = Some(rc2k_program::hud::TyreChange {
            wheel: Some(0),
            progress: 0.5,
            stage: rc2k_program::hud::TyreStage::Turning,
            time_ms: 0,
        });
        let mut later = changing.clone();
        later.tyre_change.as_mut().unwrap().progress = 0.6;
        assert_ne!(
            one(HudInput::TyreChange, &changing),
            one(HudInput::TyreChange, &later)
        );
        assert_eq!(one(HudInput::Pause, &changing), one(HudInput::Pause, &a));
        assert_eq!(one(HudInput::Times, &a), one(HudInput::Times, &told));
        let mut map = RaceMap::new(0.096, 2048.0, 2048.0);
        let on_map = |map: &RaceMap| {
            change_digest(
                HudInputs::of(&[HudInput::Map]),
                std::slice::from_ref(&a),
                Some(map),
            )
        };
        let before = on_map(&map);
        map.cars
            .push(rc2k_program::hud::MapCar::new(0, 5.0, 6.0, 0.0));
        assert_ne!(before, on_map(&map));
    }

    const DAMAGE: HudInputs = HudInputs::of(&[HudInput::Damage]);

    fn made(valid: Valid, rate: u8, frame: u64, cars: &[CarState]) -> Cached<()> {
        Cached::made((), frame, 7, valid, rate, cars, None)
    }

    #[test]
    fn what_is_asked_for_is_called_when_its_time_is_up() {
        let cars = [car(10.0, 0)];
        assert!(due::<()>(None, 5, 7, 1, &cars, None));
        // Every frame, every second frame by the game's rate, by the program's own.
        let every = made(Valid::Every, 1, 10, &cars);
        assert!(due(Some(&every), 11, 7, 1, &cars, None));
        assert!(!due(Some(&every), 11, 7, 2, &cars, None));
        assert!(due(Some(&every), 12, 7, 2, &cars, None));
        let slow = made(Valid::Every, 4, 10, &cars);
        assert!(!due(Some(&slow), 13, 7, 1, &cars, None));
        assert!(due(Some(&slow), 14, 7, 1, &cars, None));
        // Static: never, until the key changes (view size, style, mods) or a new race starts.
        let fixed = made(Valid::Static, 1, 10, &cars);
        assert!(!due(Some(&fixed), 5000, 7, 8, &cars, None));
        assert!(due(Some(&fixed), 5000, 8, 1, &cars, None));
        assert!(due(Some(&fixed), 3, 7, 1, &cars, None));
        // Frames(n).
        let some = made(Valid::Frames(30), 1, 10, &cars);
        assert!(!due(Some(&some), 39, 7, 1, &cars, None));
        assert!(due(Some(&some), 40, 7, 1, &cars, None));
    }

    #[test]
    fn until_change_calls_only_when_a_masked_figure_changed() {
        let cars = [car(10.0, 0)];
        let list = made(Valid::UntilChange(DAMAGE), 1, 10, &cars);
        // The speed changes every frame: no call.
        assert!(!due(Some(&list), 11, 7, 1, &[car(99.0, 0)], None));
        // A gauge moved: a call, at the game's rate.
        assert!(due(Some(&list), 11, 7, 1, &[car(10.0, 5)], None));
        assert!(!due(Some(&list), 11, 7, 2, &[car(10.0, 5)], None));
        assert!(due(Some(&list), 12, 7, 2, &[car(10.0, 5)], None));
    }
}
