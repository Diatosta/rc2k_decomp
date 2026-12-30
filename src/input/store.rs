//! The input module's variables, records of named fields (the keyboard file's layouts are
//! `input::layouts`):
//! - `Devices` (`DEVICES`): the joystick settings (`JoystickSettings`), the key tables
//!   (`KeyTable`: down, now, before, pressed, repeat), the mouse word, the four device slots
//!   (`DeviceSlot`), the controllers' list and the command mailbox;
//! - `Keyboard` (`KEYBOARD`): the yes/no key, the built-in layout's tables, the silent keys'
//!   bitmap and the dead keys' list.
//!
//! A device slot is a record the input thread owns (`types::InputDevice`, behind a lock) and a
//! link (`DeviceLink`) of what the two threads share: the readings the game takes, the
//! effects' switch and the changes the game leaves for the effects. The controllers' list is
//! written by the input thread when it lists the pads and read by the game's menus: one lock.
//!
//! `ForceFeedback`: the force-feedback effects' clock, the race switch, the surfaces' effect
//! kinds and the effects' constants.
//!
//! Threads: the input thread polls and the game's thread reads (atomics and the locks above).
//! Lock order: a device slot's record, then the controllers' list or a link's readings; nothing
//! is taken while the list's or the readings' lock is held; the joystick settings' lock is a leaf
//! (copied out or changed, nothing taken inside it). The key tables, the mailbox and the other
//! single words are atomics and take no lock.

use crate::errors::BadInput;
use crate::input::key_table::KeyTable;
use crate::input::types::{CONTROLLERS, Controller, InputDevice};
use crate::memory::plain_buffer::PlainBuffer;
use crate::memory::session::{ConstFloat, GameThread};
use crate::memory::shared_record::SharedRecord;
use rc2k_core::input::acquire::Config;
use rc2k_core::input::devices::{DeviceCommand, Readings};
use rc2k_core::input::effects::EFFECTS;
use rc2k_core::input::frame::Mouse;
use rc2k_core::race::tyre_change::{Gauge, Stage};
use std::cell::Cell;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering::{self, Acquire, Relaxed, Release};
use std::sync::atomic::{AtomicU8, AtomicU32};
use std::sync::{Mutex, MutexGuard, PoisonError};

// ---- the devices ----

pub use crate::input::key_table::KEYS;

/// The devices the players drive with: two players' and the third's and fourth's.
pub const DEVICES: usize = 4;

/// What the game's thread asks of the input thread: one command waits at a time; the input
/// thread takes it (and so empties the box) at the start of a tick.
pub struct CommandMailbox(AtomicU32);

impl CommandMailbox {
    const fn new() -> Self {
        Self(AtomicU32::new(0))
    }

    /// Leaves `command`, in place of any waiting one.
    pub fn post(&self, command: DeviceCommand) {
        self.0.store(command.to_word(), Ordering::SeqCst);
    }

    /// Leaves `command` only when none waits; whether it was left.
    pub fn post_if_idle(&self, command: DeviceCommand) -> bool {
        self.0
            .compare_exchange(0, command.to_word(), Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }

    /// The waiting command, taken.
    pub fn take(&self) -> Result<Option<DeviceCommand>, BadInput> {
        DeviceCommand::from_word(self.0.swap(0, Ordering::SeqCst)).map_err(|e| BadInput(e.0))
    }
}

/// What the input thread and the game's thread share of one device.
pub struct DeviceLink {
    /// Whether its effects run: the input thread sets it, the game's thread looks before it
    /// asks for a change.
    effects_on: AtomicBool,
    /// A change each effect is asked for, left by the game's thread (`input::set_effect`) for
    /// the input thread to take (0: none).
    pending: [AtomicU32; EFFECTS],
    /// The device's last reading: the input thread writes it, the game's thread reads it.
    readings: Mutex<Readings>,
}

impl DeviceLink {
    const fn new() -> Self {
        Self {
            effects_on: AtomicBool::new(false),
            pending: [const { AtomicU32::new(0) }; EFFECTS],
            readings: Mutex::new(Readings::CLEARED),
        }
    }

    pub fn effects_on(&self) -> bool {
        self.effects_on.load(Acquire)
    }

    pub fn set_effects_on(&self, on: bool) {
        self.effects_on.store(on, Release);
    }

    /// The change waiting for effect `effect` (0: none).
    pub fn pending(&self, effect: usize) -> u32 {
        self.pending[effect].load(Relaxed)
    }

    /// Leaves `request` for effect `effect`, in place of any waiting one.
    pub fn request(&self, effect: usize, request: u32) -> Result<(), BadInput> {
        self.pending
            .get(effect)
            .ok_or(BadInput("an effect past the six"))?
            .store(request, Relaxed);
        Ok(())
    }

    /// The change waiting for effect `effect`, taken (0: none).
    pub fn take_pending(&self, effect: usize) -> u32 {
        self.pending[effect].swap(0, Relaxed)
    }

    /// The device's last reading.
    pub fn readings(&self) -> Readings {
        *self.readings.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn set_readings(&self, readings: Readings) {
        *self.readings.lock().unwrap_or_else(PoisonError::into_inner) = readings;
    }
}

/// One of the four devices: the input thread's record and the link with the game's thread.
pub struct DeviceSlot {
    record: Mutex<InputDevice>,
    pub link: DeviceLink,
}

impl DeviceSlot {
    pub(super) const fn new(controller: u32) -> Self {
        Self {
            record: Mutex::new(InputDevice::new(controller)),
            link: DeviceLink::new(),
        }
    }

    /// The record, for the input thread (the game's thread takes it only to read or leave the
    /// controller number).
    pub fn record(&self) -> MutexGuard<'_, InputDevice> {
        self.record.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The record, unless the input thread has it just now: for the drawing, which does not wait.
    pub fn record_if_free(&self) -> Option<MutexGuard<'_, InputDevice>> {
        match self.record.try_lock() {
            Ok(record) => Some(record),
            Err(std::sync::TryLockError::Poisoned(e)) => Some(e.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => None,
        }
    }

    /// The record, locked, and the link: what the input thread's functions work on.
    pub fn lock(&self) -> Device<'_> {
        Device {
            record: self.record(),
            link: &self.link,
        }
    }
}

/// A device's record held with its link.
pub struct Device<'a> {
    pub record: MutexGuard<'a, InputDevice>,
    pub link: &'a DeviceLink,
}

/// The controllers listed: the input thread lists them, the menus read them.
pub struct ControllerList {
    entries: [Controller; CONTROLLERS],
    count: usize,
}

/// What `var\ral.cfg` says of the joysticks and the steering. The game's thread sets it when the
/// settings are read; the input thread reads it when it lists and acquires the pads and merges
/// the readings, and the game's thread reads the steering switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JoystickSettings {
    /// `joymode`, `joycode`, `joylowerdz`, `joyupperdz`, `alt2axcode` and `joyffgain`: the
    /// configuration a device is acquired with (`u32::MAX` where none is picked).
    pub config: Config,
    /// `nojoy`: no joysticks are listed.
    pub no_joysticks: bool,
    /// `noforcefeedback`: no pad is given force feedback.
    pub no_force_feedback: bool,
    /// `mergejoy`: one player on both devices.
    pub two_devices_one_player: bool,
    /// `nonlinearsteering`: the steering reading is squared.
    pub nonlinear_steering: bool,
}

impl JoystickSettings {
    /// The settings before the file is read: no configuration picked, every switch off.
    pub const START: Self = Self {
        config: Config {
            kind: 0,
            axis_code: u32::MAX,
            dead_zone: u32::MAX,
            end_zone: u32::MAX,
            axis_pick: u32::MAX,
            strength: u32::MAX,
        },
        no_joysticks: false,
        no_force_feedback: false,
        two_devices_one_player: false,
        nonlinear_steering: false,
    };
}

/// The input thread's and the settings' variables.
pub struct Devices {
    /// The joystick settings of `var\ral.cfg`.
    pub joystick: SharedRecord<JoystickSettings>,
    /// The dead key pending (`key_to_char`).
    pub dead_key: AtomicU8,
    /// What the window's messages keep, by scan code; its first
    /// byte the pending key of `input::take_key`.
    pub keys_down: KeyTable,
    /// The frame's copy.
    pub keys_now: KeyTable,
    /// Last frame's.
    pub keys_before: KeyTable,
    /// The keys that went down this frame, or auto-repeat.
    pub keys_pressed: KeyTable,
    /// The frames a key has been held.
    pub key_repeat: KeyTable,
    /// The mouse, packed (`Mouse::unpack`): buttons, x << 8, y << 20. Nothing writes it in this
    /// program (taps are another path), so a read gives no buttons and the origin.
    mouse_word: AtomicU32,
    slots: [DeviceSlot; DEVICES],
    /// Each device's tyre change gauge (`race::tyre_change_gauge`): the game's thread alone
    /// keeps it.
    tyre_gauges: GameThread<[Cell<Gauge>; DEVICES]>,
    controllers: Mutex<ControllerList>,
    /// What the game's thread asks the input thread to do (`input::device_command`).
    pub commands: CommandMailbox,
    /// The race's players as the device commands see them: written by the game's thread before
    /// it posts the race's start command, read by the input thread (which does not reach the
    /// race's view).
    race_player_count: AtomicU32,
}

/// The effects' parameter rows (four values each) the surface effect blends between.
pub const EFFECT_ROWS: [[u32; 4]; 14] = [
    [0x30, 0x64, 0x0, 0x226],
    [0x10, 0x32, 0x20, 0x14A],
    [0x1E, 0x64, 0x96, 0xC8],
    [0x20, 0x50, 0x80, 0xB4],
    [0x32, 0x4B, 0x64, 0x96],
    [0x23, 0x64, 0x80, 0xC8],
    [0xA, 0x64, 0x20, 0x12C],
    [0x28, 0x5A, 0x8C, 0x10E],
    [0x0, 0x190, 0x0, 0x320],
    [0x64, 0x50, 0xC8, 0x50],
    [0x7D, 0x14, 0xFA, 0xFA],
    [0x21, 0x64, 0x8C, 0xFA],
    [0x64, 0x64, 0xFA, 0xC8],
    [0x20, 0x32, 0x96, 0x50],
];

impl Devices {
    pub const fn new() -> Self {
        Devices {
            joystick: SharedRecord::new(JoystickSettings::START),
            dead_key: AtomicU8::new(0),
            keys_down: KeyTable::new(),
            keys_now: KeyTable::new(),
            keys_before: KeyTable::new(),
            keys_pressed: KeyTable::new(),
            key_repeat: KeyTable::new(),
            mouse_word: AtomicU32::new(0),
            slots: [
                DeviceSlot::new(0),
                DeviceSlot::new(1),
                DeviceSlot::new(2),
                DeviceSlot::new(3),
            ],
            tyre_gauges: GameThread::new(
                [const {
                    Cell::new(Gauge {
                        gauge: 0,
                        stage: Stage::Running,
                        clock: 0,
                    })
                }; DEVICES],
            ),
            controllers: Mutex::new(ControllerList {
                entries: [Controller::UNLISTED; CONTROLLERS],
                count: 0,
            }),
            commands: CommandMailbox::new(),
            race_player_count: AtomicU32::new(1),
        }
    }
}

impl Devices {
    /// The key table the device bindings read, as one table of 0x100 bytes: a key code past 0x7F
    /// reads the frame's table.
    pub fn key_table(&self) -> [u8; 0x100] {
        let mut table = [0u8; 0x100];
        table[..KEYS].copy_from_slice(&self.keys_down.snapshot());
        table[KEYS..].copy_from_slice(&self.keys_now.snapshot());
        table
    }

    /// Device `n`'s slot; refused: a device past the four.
    pub fn slot(&self, n: usize) -> Result<&DeviceSlot, BadInput> {
        self.slots
            .get(n)
            .ok_or(BadInput("an input device past the table"))
    }

    /// The four slots.
    pub fn slots(&self) -> &[DeviceSlot; DEVICES] {
        &self.slots
    }

    /// Key `key`'s state in that table (the window's messages write it: `DOWN` or 0).
    pub fn set_key_state(&self, key: u8, state: u8) {
        let key = key as usize;
        if key < KEYS {
            self.keys_down.set_byte(key, state);
        } else {
            self.keys_now.set_byte(key - KEYS, state);
        }
    }

    /// Whether key `key` of that table is down.
    fn is_key_down(&self, key: u8) -> bool {
        let key = key as usize;
        if key < KEYS {
            self.keys_down.is_down(key)
        } else {
            self.keys_now.is_down(key - KEYS)
        }
    }

    /// Whether a Ctrl key is held without an Alt key (with one it is AltGr, which types letters).
    pub fn is_ctrl_shortcut(&self) -> bool {
        use rc2k_core::input::scan_codes as k;
        let held = |keys: [u8; 2]| keys.into_iter().any(|key| self.is_key_down(key));
        held([k::LEFT_CTRL, k::RIGHT_CTRL]) && !held([k::LEFT_ALT, k::RIGHT_ALT])
    }

    /// The mouse.
    pub fn mouse(&self) -> Mouse {
        Mouse::unpack(self.mouse_word.load(Relaxed))
    }

    /// The race's players, as the device commands count them.
    pub fn race_player_count(&self) -> u32 {
        self.race_player_count.load(Relaxed)
    }

    /// The race's players set, before the race's start command is posted.
    pub fn set_race_player_count(&self, players: u32) {
        self.race_player_count.store(players, Relaxed);
    }

    /// Device `n`'s tyre change gauge, from the game's thread; refused: a device past the four.
    pub fn tyre_gauge(&self, n: usize) -> Result<Gauge, BadInput> {
        Ok(self
            .tyre_gauges
            .get()
            .get(n)
            .ok_or(BadInput("an input device past the table"))?
            .get())
    }

    /// Device `n`'s tyre change gauge set, from the game's thread.
    pub fn set_tyre_gauge(&self, n: usize, gauge: Gauge) -> Result<(), BadInput> {
        self.tyre_gauges
            .get()
            .get(n)
            .ok_or(BadInput("an input device past the table"))?
            .set(gauge);
        Ok(())
    }

    fn list(&self) -> MutexGuard<'_, ControllerList> {
        self.controllers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// How many controllers are listed.
    pub fn controller_count(&self) -> u32 {
        self.list().count as u32
    }

    /// Controller `n`'s entry (any of the table's 16: one not listed is blank).
    pub fn controller(&self, n: usize) -> Option<Controller> {
        self.list().entries.get(n).copied()
    }

    /// The controllers listed, in order.
    pub fn listed_controllers(&self) -> Vec<Controller> {
        let list = self.list();
        list.entries[..list.count].to_vec()
    }

    /// Entry `slot` written as `entry`; the table's count grows by one when `slot` is the next
    /// place.
    pub fn list_controller(&self, slot: usize, entry: Controller) {
        let mut list = self.list();
        list.entries[slot] = entry;
        if slot == list.count {
            list.count += 1;
        }
    }
}

// ---- the keyboard ----

/// The built-in layout and the dead keys.
pub struct Keyboard {
    /// One bit per key; the keys set type nothing.
    pub silent_keys: [u32; 4],
    /// The dead keys' list {dead key, base, plain result, shifted result}.
    pub compose: PlainBuffer<0x6C>,
    /// The built-in layout's plain table.
    pub plain: PlainBuffer<0x80>,
    /// Its shifted table.
    pub shifted: PlainBuffer<0x80>,
    /// Its key names' table.
    pub key_names: PlainBuffer<0x100>,
}

impl Keyboard {
    pub const fn new() -> Self {
        use crate::memory::session::with_runs;
        Self {
silent_keys: [0x20000000, 0x5400400, 96, 18],
compose: PlainBuffer::new(with_runs::<108>(&[(0, b"\x01a\xe1\xc1\x01e\xe9\xc9\x01i\xed\xcd\x01o\xf3\xd3\x01u\xfa\xda\x01y\xfd\xdd\x04a\xe0\xc0\x04e\xe8\xc8\x04i\xec\xcc\x04o\xf2\xd2\x04u\xf9\xd9\x02a\xe2\xc2\x02e\xea\xca\x02i\xee\xce\x02o\xf4\xd4\x02u\xfb\xdb\x06a\xe4\xc4\x06e\xeb\xcb\x06i\xef\xcf\x06o\xf6\xd6\x06u\xfc\xdc\x06y\x9f\xff\x03a\xe5\xc5\x05a\xe3\xc3\x05o\xf5\xd5\x05n\xf1\xd1")])),
plain: PlainBuffer::new(with_runs::<128>(&[(2, b"1234567890-=\x00\x00qwertyuiop[]\x00\x00asdfghjkl;'`\x00#zxcvbnm,./\x00*\x00 "), (74, b"-\x00\x00\x00+\x00\x00\x00\x00\x00\x00\x00\\"), (98, b"/")])),
shifted: PlainBuffer::new(with_runs::<128>(&[(2, b"!\"\xa3$%^&*()_+\x00\x00QWERTYUIOP{}\x00\x00ASDFGHJKL:@\xac\x00~ZXCVBNM<>?\x00*\x00 "), (71, b"789-456+1230.\x00\x00|"), (98, b"/")])),
key_names: PlainBuffer::new(with_runs::<256>(&[(2, b"\x05\x00\x06\x00\x07\x00\x08\x00\x09\x00\x0a\x00\x0b\x00\x0c\x00\x0d\x00\x0e\x00\x0f\x00\x10\x00\x11\x00\x12\x00\x13\x00\x14\x00\x15\x00\x16\x00\x17\x00\x18\x00\x19\x00\x1a\x00\x1b\x00\x1c\x00\x1d\x00\x1e\x00\x1f\x00 \x00!\x00\"\x00#\x00$\x00%\x00&\x00'\x00(\x00)\x00*\x00+\x00,\x00-\x00.\x00/\x000\x001\x002\x003\x004\x005\x006\x007\x008\x009\x00:\x00;\x00<\x00=\x00>\x00?\x00@\x00A\x00B\x00C\x00D\x00E\x00F\x00G\x00H\x00I\x00J\x00K\x00L\x00M\x00N\x00O\x00P\x00Q\x00R\x00S\x00T\x00U\x00V\x00W\x00X\x00\x00\x00Y\x00Z\x00["), (192, b"\\\x00]\x00^\x00_\x00`\x00a\x00b\x00c\x00d\x00e\x00f\x00g\x00h\x00i\x00j\x00\x00\x00k\x00l")])),
}
    }
}

/// The force-feedback effects' clock, surface kinds and constants.
pub struct ForceFeedback {
    /// The tick count the effects were last brought up to date at (the input thread's).
    last_time: AtomicU32,
    /// The effects run in a race: the input thread's commands switch it, the game's thread
    /// looks before it asks for a "set".
    race_on: AtomicBool,
    /// A surface's effect kind, 16 of them.
    pub surface_effect_kinds: [u32; 16],
    /// 10.0.
    pub effect_ten: ConstFloat,
    /// 162.97.
    pub effect_angle_scale: ConstFloat,
    /// 256.0.
    pub effect_full: ConstFloat,
    /// 0.1.
    pub effect_tenth: ConstFloat,
}

impl ForceFeedback {
    /// Whether the effects run in a race.
    pub fn race_on(&self) -> bool {
        self.race_on.load(Acquire)
    }

    pub fn set_race_on(&self, on: bool) {
        self.race_on.store(on, Release);
    }

    /// The tick count the effects were last updated at.
    pub fn last_time(&self) -> u32 {
        self.last_time.load(Relaxed)
    }

    pub fn set_last_time(&self, tick_count: u32) {
        self.last_time.store(tick_count, Relaxed);
    }

    pub const fn new() -> Self {
        ForceFeedback {
            last_time: AtomicU32::new(0),
            race_on: AtomicBool::new(false),
            surface_effect_kinds: [0, 1, 2, 3, 6, 9, 4, 0xD, 0xC, 8, 0xA, 7, 0xB, 0, 0, 0],
            effect_ten: ConstFloat::new(10.0),
            effect_angle_scale: ConstFloat::new(162.97466),
            effect_full: ConstFloat::new(256.0),
            effect_tenth: ConstFloat::new(0.1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A change left for an effect waits there, in place of an earlier one, until it is taken;
    /// an effect past the six is refused.
    #[test]
    fn a_link_holds_one_change_per_effect() {
        let link = DeviceLink::new();
        assert!(!link.effects_on());
        link.request(2, 0x12).unwrap();
        link.request(2, 0x34).unwrap();
        assert_eq!((link.pending(2), link.pending(1)), (0x34, 0));
        assert_eq!(link.take_pending(2), 0x34);
        assert_eq!(link.take_pending(2), 0);
        assert!(link.request(EFFECTS, 1).is_err());
        link.set_effects_on(true);
        assert!(link.effects_on());
    }

    /// The readings are one value, whole to the reader.
    #[test]
    fn a_link_holds_a_whole_reading() {
        let link = DeviceLink::new();
        assert_eq!(link.readings(), Readings::CLEARED);
        let read = Readings {
            steering: 1,
            brake: 2,
            throttle: 3,
            bits: 4,
        };
        link.set_readings(read);
        assert_eq!(link.readings(), read);
    }

    /// An entry written at the next place is counted; one written over an earlier place only
    /// replaces it; a blank place past the count is there to read, not counted.
    #[test]
    fn the_controller_list_counts_what_is_listed() {
        let devices = Devices::new();
        assert_eq!(devices.controller_count(), 0);
        let entry = |axes| Controller {
            axes,
            ..Controller::UNLISTED
        };
        devices.list_controller(0, entry(2));
        devices.list_controller(1, entry(3));
        devices.list_controller(0, entry(4));
        assert_eq!(devices.controller_count(), 2);
        let axes: Vec<u32> = devices
            .listed_controllers()
            .iter()
            .map(|c| c.axes)
            .collect();
        assert_eq!(axes, [4, 3]);
        assert_eq!(devices.controller(5).map(|c| c.axes), Some(0));
        assert!(devices.controller(CONTROLLERS).is_none());
    }

    /// The four slots start with their controller numbers 0 to 3; a fifth is refused.
    #[test]
    fn the_slots_start_numbered() {
        let devices = Devices::new();
        for n in 0..DEVICES {
            assert_eq!(devices.slot(n).unwrap().record().controller, n as u32);
        }
        assert!(devices.slot(DEVICES).is_err());
    }

    /// The row the surface effect falls back to with the engine's vibration off shakes with no
    /// magnitude at either end of the speed blend and has periods to blend (a period of 0 is a
    /// division the effect refuses).
    #[test]
    fn the_silent_row_has_no_magnitude() {
        let row = EFFECT_ROWS[rc2k_core::input::feedback::SILENT_KIND as usize];
        assert_eq!((row[0], row[2]), (0, 0));
        assert!(row[1] != 0 && row[3] != 0);
    }
}
