//! What the platform's pads and wheels give the game and take from it: the devices with their
//! facts, a reading, an effect, and the backend that the SDL side (`platform::input`) registers
//! for the game's device layer to ask.

use std::sync::Mutex;

#[derive(Clone, Debug, Default)]
pub struct DeviceInfo {
    pub name: String,
    /// Its serial number, when it reports one.
    pub serial: Option<String>,
    pub instance: [u8; 16],
    pub product: [u8; 16],
    /// Its axes as the game's bits: 1 x, 2 y, 4 z, 8 rx, 0x10 ry, 0x20 rz.
    pub axes: u32,
    pub buttons: u32,
    pub hats: u32,
    pub force: bool,
    /// How the profiles see the device: a gamepad SDL knows, SDL's wheel type, or other.
    pub kind: ProfileKind,
    /// How many axes its profile numbers (`rc2k_core::input::profile::AXES` at most).
    pub profile_axes: u32,
    /// The family of button pictures a gamepad's make calls for; none for another controller.
    pub icon_family: Option<rc2k_core::input::icons::Family>,
}

/// What kind of controller a device is, for its profile.
pub use rc2k_core::input::profile::Kind as ProfileKind;

/// What a device reads now: the six axes from -32768 to 32767 (x, y, z, rx, ry, rz), the 32
/// buttons as bits, the four hats in hundredths of degrees or `u32::MAX` (centred).
#[derive(Clone, Copy, Debug)]
pub struct Reading {
    pub axes: [i32; 6],
    /// The axes as the profiles number them (`rc2k_core::input::profile`): a joystick's first
    /// eight, a gamepad's two sticks and then its triggers, each -32768 (at rest) .. 32767.
    pub profile_axes: [i32; rc2k_core::input::profile::AXES],
    pub buttons: u32,
    pub hats: [u32; 4],
    /// Whether the device is there to be read (a device that has gone reads at rest).
    pub present: bool,
}

impl Default for Reading {
    fn default() -> Self {
        Self {
            axes: [0; 6],
            profile_axes: [0; rc2k_core::input::profile::AXES],
            buttons: 0,
            hats: [u32::MAX; 4],
            present: false,
        }
    }
}

/// An effect as the game set it: its GUID's last byte's kind (`Kind`), its `DIEFFECT`'s
/// duration (microseconds, `u32::MAX` for ever), gain (0 .. 10000), first direction
/// (hundredths of degrees), envelope (attack level and time, fade level and time) and
/// type-specific dwords.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Effect {
    pub kind: Kind,
    pub duration: u32,
    pub gain: u32,
    pub direction: i32,
    pub envelope: Option<[u32; 4]>,
    pub params: Vec<i32>,
}

/// The standard effects (`GUID_ConstantForce` .. `GUID_Friction`: their GUIDs differ in the
/// first dword).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Kind {
    #[default]
    Constant,
    Ramp,
    Square,
    Sine,
    Triangle,
    SawUp,
    SawDown,
    Spring,
    Damper,
    Inertia,
    Friction,
}

/// What an effect on a device is doing after it is made or changed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EffectRun {
    /// Not running.
    Stopped,
    /// Running on from before.
    Playing,
    /// Started (again) now.
    Restarted,
}

impl EffectRun {
    /// What `start` (started now) and `playing` (running before) make of it.
    pub fn of(start: bool, playing: bool) -> EffectRun {
        if start {
            EffectRun::Restarted
        } else if playing {
            EffectRun::Playing
        } else {
            EffectRun::Stopped
        }
    }
}

/// A backend: the devices and their effects (device numbers are places in `devices`).
pub trait Backend: Send {
    fn devices(&mut self) -> Vec<DeviceInfo>;
    fn read(&mut self, device: usize) -> Reading;
    /// The effect `id` (made or changed) on the device, with what it does now.
    fn effect(&mut self, device: usize, id: u32, effect: &Effect, run: EffectRun);
    fn effect_gone(&mut self, device: usize, id: u32);
    fn gain(&mut self, device: usize, gain: u32);
    fn centring(&mut self, device: usize, on: bool);
    /// The device acquired (true) or given back.
    fn acquired(&mut self, device: usize, on: bool);
}

static BACKEND: Mutex<Option<Box<dyn Backend>>> = Mutex::new(None);

/// The backend the devices come from, set at the start.
pub fn set_backend(backend: Box<dyn Backend>) {
    *BACKEND
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(backend);
}

/// Runs `f` on the backend; `None` when none is set.
pub fn with_backend<R>(f: impl FnOnce(&mut dyn Backend) -> R) -> Option<R> {
    let mut b = BACKEND
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    b.as_mut().map(|b| f(b.as_mut()))
}
