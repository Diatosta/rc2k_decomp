//! A game controller as the game's device layer drives it, over the platform's pads
//! (`platform::pad_backend`: SDL's joysticks and haptics):
//! - `plugged_in` and `info_of` list what is plugged in and name a pad by its instance;
//! - a `Pad` is one of them opened: what it has (axes, buttons, force feedback), the range, dead
//!   zone and saturation its axes read in, `acquire` and `unacquire`, `read` (the axes scaled,
//!   the buttons), `profile_reading` (SDL's values as the profiles take them), the force
//!   feedback's gain and self-centring, and `make_effect`;
//! - a `PadEffect` is one of its force-feedback effects: it is handed to the platform with what
//!   it is doing each time it changes, and given back when it is dropped.

use crate::errors::BadInput;
pub use crate::platform::pad_backend::{DeviceInfo, Effect, InstanceId, Kind as EffectShape};
use crate::platform::pad_backend::{EffectRun, with_backend};
use rc2k_core::input::axis_scale::{AXES, AxisScale, FULL};
use rc2k_core::input::profile::RawInput;

/// Why a pad could not be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadError {
    /// No pad with that instance is plugged in.
    NotPlugged,
    /// The pad is not acquired, so it has no reading.
    NotAcquired,
    /// The pad has no force feedback to make an effect on.
    NoForceFeedback,
}

impl From<PadError> for BadInput {
    fn from(error: PadError) -> Self {
        BadInput(match error {
            PadError::NotPlugged => "a pad that is not plugged in",
            PadError::NotAcquired => "a reading of a pad that is not acquired",
            PadError::NoForceFeedback => "a force-feedback effect on a pad without force feedback",
        })
    }
}

/// Every pad plugged in now, in the platform's order (none when it has no pads).
pub fn plugged_in() -> Vec<DeviceInfo> {
    with_backend(|backend| backend.devices()).unwrap_or_default()
}

/// What the platform knows of the pad with this instance, when it is plugged in.
pub fn info_of(instance: &InstanceId) -> Option<DeviceInfo> {
    plugged_in()
        .into_iter()
        .find(|info| info.instance == *instance)
}

/// The axes a setting is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AxisSelection {
    /// Each of the six.
    All,
    /// One of them by number; a number past the six (a slider) selects none.
    One(usize),
}

impl AxisSelection {
    fn includes(self, axis: usize) -> bool {
        match self {
            AxisSelection::All => true,
            AxisSelection::One(one) => one == axis,
        }
    }
}

/// What a pad reads: the six axes in the ranges set for them, and the buttons as bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadState {
    pub axes: [i32; AXES],
    pub buttons: u32,
}

impl PadState {
    /// Axis `n` of the pad's eight as a word: the six axes, then the two sliders, which read 0.
    pub fn axis_word(&self, n: u32) -> u32 {
        self.axes.get(n as usize).map_or(0, |&axis| axis as u32)
    }
}

/// A pad opened. Acquired, it is read; the pad's effects stop when it is given back
/// (`unacquire`).
pub struct Pad {
    /// The pad's place in the platform's list.
    device: usize,
    info: DeviceInfo,
    acquired: bool,
    scales: [AxisScale; AXES],
    /// The number the next effect made on the pad gets.
    next_effect: u32,
}

impl Pad {
    /// The pad plugged in with this instance, opened; not acquired.
    pub fn open(instance: &InstanceId) -> Result<Pad, PadError> {
        let (device, info) = plugged_in()
            .into_iter()
            .enumerate()
            .find(|(_, info)| info.instance == *instance)
            .ok_or(PadError::NotPlugged)?;
        Ok(Pad {
            device,
            info,
            acquired: false,
            scales: [AxisScale::default(); AXES],
            next_effect: 0,
        })
    }

    /// How many axes it has.
    pub fn axis_count(&self) -> u32 {
        self.info.axes.count_ones()
    }

    /// How many buttons it has.
    pub fn button_count(&self) -> u32 {
        self.info.buttons
    }

    pub fn has_force_feedback(&self) -> bool {
        self.info.force
    }

    fn scales_of(&mut self, axes: AxisSelection) -> impl Iterator<Item = &mut AxisScale> {
        self.scales
            .iter_mut()
            .enumerate()
            .filter(move |(axis, _)| axes.includes(*axis))
            .map(|(_, scale)| scale)
    }

    /// The range the axes read in.
    pub fn set_range(&mut self, axes: AxisSelection, min: i32, max: i32) {
        for scale in self.scales_of(axes) {
            scale.min = min;
            scale.max = max;
        }
    }

    /// The axes' dead zone, out of 10000 (more is 10000).
    pub fn set_dead_zone(&mut self, axes: AxisSelection, dead_zone: u32) {
        for scale in self.scales_of(axes) {
            scale.dead_zone = dead_zone.min(FULL);
        }
    }

    /// The axes' saturation, out of 10000 (more is 10000).
    pub fn set_saturation(&mut self, axes: AxisSelection, saturation: u32) {
        for scale in self.scales_of(axes) {
            scale.saturation = saturation.min(FULL);
        }
    }

    /// The force feedback's gain, out of 10000 (more is 10000).
    pub fn set_gain(&mut self, gain: u32) {
        with_backend(|backend| backend.gain(self.device, gain.min(FULL)));
    }

    /// The force feedback's self-centring on or off.
    pub fn set_centring(&mut self, on: bool) {
        with_backend(|backend| backend.centring(self.device, on));
    }

    fn set_acquired(&mut self, on: bool) {
        if self.acquired != on {
            self.acquired = on;
            with_backend(|backend| backend.acquired(self.device, on));
        }
    }

    /// The pad taken for reading (already acquired: nothing happens).
    pub fn acquire(&mut self) {
        self.set_acquired(true);
    }

    /// The pad given back: its effects stop (not acquired: nothing happens).
    pub fn unacquire(&mut self) {
        self.set_acquired(false);
    }

    /// What the pad reads now; refused while it is not acquired.
    pub fn read(&self) -> Result<PadState, PadError> {
        if !self.acquired {
            return Err(PadError::NotAcquired);
        }
        let reading = with_backend(|backend| backend.read(self.device)).unwrap_or_default();
        Ok(PadState {
            axes: std::array::from_fn(|n| self.scales[n].scaled(reading.axes[n])),
            buttons: reading.buttons,
        })
    }

    /// What an acquired pad reads now as the profiles take it (SDL's own values), none when it
    /// is not acquired or has gone.
    pub fn profile_reading(&self) -> Option<RawInput> {
        if !self.acquired {
            return None;
        }
        let reading = with_backend(|backend| backend.read(self.device)).unwrap_or_default();
        reading.present.then_some(RawInput {
            axes: reading.profile_axes,
            buttons: reading.buttons,
            hats: reading.hats,
        })
    }

    /// A force-feedback effect made on the pad, not running; refused on a pad with none.
    pub fn make_effect(&mut self, effect: Effect) -> Result<PadEffect, PadError> {
        if !self.info.force {
            return Err(PadError::NoForceFeedback);
        }
        let made = PadEffect {
            device: self.device,
            id: self.next_effect,
            effect,
            playing: false,
        };
        self.next_effect = self.next_effect.wrapping_add(1);
        made.hand_over(false);
        Ok(made)
    }
}

/// A force-feedback effect on a pad: the effect as the game set it, and whether it runs.
pub struct PadEffect {
    device: usize,
    /// The effect's number on its pad.
    id: u32,
    effect: Effect,
    playing: bool,
}

impl PadEffect {
    /// The effect handed to the platform as it stands, `start` for started (again) now.
    fn hand_over(&self, start: bool) {
        with_backend(|backend| {
            backend.effect(
                self.device,
                self.id,
                &self.effect,
                EffectRun::of(start, self.playing),
            );
        });
    }

    /// The type-specific parameters set; the effect is started (again) with them when `start`.
    pub fn set_type_specific(&mut self, params: Vec<i32>, start: bool) {
        self.effect.params = params;
        if start {
            self.playing = true;
        }
        self.hand_over(start);
    }

    /// The effect handed to the platform again as it stands.
    pub fn download(&self) {
        self.hand_over(false);
    }

    /// The effect started.
    pub fn start(&mut self) {
        self.playing = true;
        self.hand_over(true);
    }

    /// The effect stopped.
    pub fn stop(&mut self) {
        self.playing = false;
        self.hand_over(false);
    }
}

impl Drop for PadEffect {
    fn drop(&mut self) {
        with_backend(|backend| backend.effect_gone(self.device, self.id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::pad_backend::{Backend, Reading, set_backend};
    use std::sync::{Mutex, Once};

    /// What the fake platform was asked, in order.
    static CALLS: Mutex<Vec<String>> = Mutex::new(Vec::new());
    /// The tests share the fake platform: one at a time.
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    fn calls() -> Vec<String> {
        std::mem::take(&mut *CALLS.lock().unwrap())
    }

    fn note(call: String) {
        CALLS.lock().unwrap().push(call);
    }

    /// Two pads: a stick without force feedback and a wheel with it, the wheel's axes at the
    /// ends.
    struct Fake;

    impl Backend for Fake {
        fn devices(&mut self) -> Vec<DeviceInfo> {
            vec![
                DeviceInfo {
                    instance: [1; 16],
                    axes: 0b11,
                    buttons: 4,
                    ..DeviceInfo::default()
                },
                DeviceInfo {
                    instance: [2; 16],
                    axes: 0b111,
                    buttons: 12,
                    force: true,
                    ..DeviceInfo::default()
                },
            ]
        }

        fn read(&mut self, _device: usize) -> Reading {
            Reading {
                axes: [-32768, 32767, 0, 0, 0, 0],
                buttons: 0b101,
                present: true,
                ..Reading::default()
            }
        }

        fn effect(&mut self, device: usize, id: u32, effect: &Effect, run: EffectRun) {
            note(format!("effect {device} {id} {:?} {run:?}", effect.params));
        }

        fn effect_gone(&mut self, device: usize, id: u32) {
            note(format!("gone {device} {id}"));
        }

        fn gain(&mut self, device: usize, gain: u32) {
            note(format!("gain {device} {gain}"));
        }

        fn centring(&mut self, device: usize, on: bool) {
            note(format!("centring {device} {on}"));
        }

        fn acquired(&mut self, device: usize, on: bool) {
            note(format!("acquired {device} {on}"));
        }
    }

    /// The fake platform installed, and the tests made to take turns with it.
    fn platform() -> std::sync::MutexGuard<'static, ()> {
        static INSTALL: Once = Once::new();
        let turn = ONE_AT_A_TIME
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        INSTALL.call_once(|| set_backend(Box::new(Fake)));
        calls();
        turn
    }

    /// A pad is opened by its instance; one not plugged in is refused.
    #[test]
    fn a_pad_is_opened_by_its_instance() {
        let _platform = platform();
        let wheel = Pad::open(&[2; 16]).unwrap();
        assert_eq!(
            (
                wheel.axis_count(),
                wheel.button_count(),
                wheel.has_force_feedback()
            ),
            (3, 12, true)
        );
        assert_eq!(Pad::open(&[3; 16]).err(), Some(PadError::NotPlugged));
        assert_eq!(info_of(&[1; 16]).map(|info| info.buttons), Some(4));
        assert!(info_of(&[9; 16]).is_none());
    }

    /// A pad reads only while it is acquired, in the ranges set; acquiring twice tells the
    /// platform once.
    #[test]
    fn a_pad_reads_while_acquired_in_its_ranges() {
        let _platform = platform();
        let mut pad = Pad::open(&[1; 16]).unwrap();
        assert_eq!(pad.read(), Err(PadError::NotAcquired));
        assert!(pad.profile_reading().is_none());
        pad.set_range(AxisSelection::All, -256, 0x100);
        pad.set_range(AxisSelection::One(1), -10, 10);
        pad.acquire();
        pad.acquire();
        let state = pad.read().unwrap();
        assert_eq!((state.axes[0], state.axes[1], state.axes[2]), (-256, 10, 0));
        assert_eq!(state.buttons, 0b101);
        assert_eq!(pad.profile_reading().map(|raw| raw.buttons), Some(0b101));
        pad.unacquire();
        pad.unacquire();
        assert_eq!(calls(), ["acquired 0 true", "acquired 0 false"]);
    }

    /// A number past the six axes (a slider) selects none; the settings are capped at 10000.
    #[test]
    fn a_slider_selects_no_axis_and_settings_are_capped() {
        let _platform = platform();
        let mut pad = Pad::open(&[1; 16]).unwrap();
        pad.set_dead_zone(AxisSelection::One(6), 5000);
        pad.set_dead_zone(AxisSelection::One(0), 20000);
        pad.set_saturation(AxisSelection::All, 70000);
        assert_eq!(pad.scales[0].dead_zone, FULL);
        assert!(pad.scales[1..].iter().all(|scale| scale.dead_zone == 0));
        assert!(pad.scales.iter().all(|scale| scale.saturation == FULL));
        assert_eq!(
            PadState {
                axes: [1, 2, 3, 4, 5, 6],
                buttons: 0
            }
            .axis_word(5),
            6
        );
        assert_eq!(
            PadState {
                axes: [1; AXES],
                buttons: 0
            }
            .axis_word(7),
            0
        );
    }

    /// An effect is handed over with what it does each time it changes, and given back when it
    /// is dropped; a pad without force feedback makes none.
    #[test]
    fn an_effect_is_handed_over_as_it_changes() {
        let _platform = platform();
        assert_eq!(
            Pad::open(&[1; 16])
                .unwrap()
                .make_effect(Effect::default())
                .err(),
            Some(PadError::NoForceFeedback)
        );
        let mut wheel = Pad::open(&[2; 16]).unwrap();
        wheel.set_gain(20000);
        wheel.set_centring(false);
        let mut effect = wheel.make_effect(Effect::default()).unwrap();
        effect.download();
        effect.start();
        effect.set_type_specific(vec![7], false);
        effect.set_type_specific(vec![8], true);
        effect.stop();
        drop(effect);
        assert_eq!(
            calls(),
            [
                "gain 1 10000",
                "centring 1 false",
                "effect 1 0 [] Stopped",
                "effect 1 0 [] Stopped",
                "effect 1 0 [] Restarted",
                "effect 1 0 [7] Playing",
                "effect 1 0 [8] Restarted",
                "effect 1 0 [8] Stopped",
                "gone 1 0",
            ]
        );
    }
}
