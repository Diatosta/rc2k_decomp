//! Module input's owner: the input stores in one struct, handed by reference to the code that
//! uses them.

use crate::input::layouts::Layouts;
use crate::input::store::{Devices, ForceFeedback, Keyboard};
use crate::memory::session::GameThread;
use rc2k_core::drive::controls::HeldOver;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicBool, AtomicU32};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The devices a race can number (`drive::device_axes`).
const RACE_DEVICES: usize = 8;

/// The input's state.
pub struct Input {
    /// The input devices, the key tables and the settings kept with them.
    pub devices: Devices,
    /// The force feedback's clock and effects.
    pub force_feedback: ForceFeedback,
    /// The keyboard layouts the game types with.
    layouts: Mutex<Layouts>,
    /// The answer a gamepad button gave to a yes / no question, for the question to take
    /// (`input::menu_pad::note_answer`).
    pub menu_answer: AtomicU32,
    /// Which shoulder button gave the last Tab to the menus (1 left, 2 right): both give the
    /// key, a page that scrolls tells them apart here (`take_shoulder`).
    shoulder: std::sync::atomic::AtomicU8,
    /// The right stick's vertical axis as last seen (-32768 .. 32767, down positive), for a
    /// page that scrolls with it (`scroll_stick`).
    scroll_axis: std::sync::atomic::AtomicI32,
    /// How many times the pad's A, B or Start (or a wheel's first two buttons) went down: what a
    /// loop that ends on any key reads for the pad (`pad_pressed_since`).
    pad_presses: AtomicU32,
    /// How many times Start went down (the network wait's way out).
    pad_starts: AtomicU32,
    /// Whether the key or button for the names over the cars was pressed over the replay viewer's
    /// still picture (`take_names_press`).
    names_press: AtomicBool,
    /// Whether the controller's control for the names is held, as the replay viewer last saw it.
    names_held: AtomicBool,
    /// While a controller's binding is learnt and the pad's Back is held: when it went down
    /// (ms, plus one; 0 when it is up).
    pub learn_back_since: std::sync::atomic::AtomicU64,
    /// The controller each of the four players chose, by what it is (`input::device_ids`):
    /// kept while it is not plugged in, so the player has it back when it is.
    pub chosen_devices: Mutex<[Option<rc2k_core::input::device_id::DeviceId>; 4]>,
    /// Each player's profiles, one for every controller the player has used
    /// (`input::profiles`).
    pub profiles: Mutex<[Vec<rc2k_core::input::profile::Profile>; 4]>,
    /// Whose profile each of the race's two device records reads through: the number of the
    /// player's record, set when the race takes the players' controls.
    pub race_players: [AtomicU32; 4],
    /// The profile each device record reads through in the race, taken when the race sets the
    /// device up (`input::set_up_device`).
    pub race_profiles: Mutex<[Option<rc2k_core::input::profile::Profile>; 4]>,
    /// Whether the controller each race device drives with is still there (the input thread's).
    pub in_use: Mutex<[rc2k_core::input::in_use::InUse; 4]>,
    /// A bit for each race device whose controller has gone while the player drove with it, until
    /// it is back or the race has taken it (`take_lost_controllers`).
    lost_controllers: AtomicU32,
    /// The keys of each race device held since a stopped race went on (`race_goes_on`).
    held_over: Mutex<[HeldOver; RACE_DEVICES]>,
    /// A player's profile as it was when the controller's bindings page was entered, for its
    /// "cancel changes" item to put back.
    pub profile_undo: Mutex<Option<(u32, rc2k_core::input::profile::Profile)>>,
    /// The first device's reading when the controller page began learning a control.
    pub learn_rest: Mutex<Option<rc2k_core::input::profile::RawInput>>,
    /// Set by the input thread when it has listed controllers, for the game's thread to give
    /// the players theirs (`input::device_ids::give_chosen`).
    pub devices_listed: std::sync::atomic::AtomicBool,
    /// The keyboard: only the game's thread reaches it (the input thread polls the devices,
    /// the keys come from the window's events).
    keyboard: GameThread<Keyboard>,
}

/// The pad's presses at one moment (`Input::pad_marker`).
#[derive(Clone, Copy)]
pub struct PadMarker {
    presses: u32,
    starts: u32,
}

impl Input {
    /// A shoulder button went down (1 left, 2 right).
    pub fn note_shoulder(&self, side: u8) {
        self.shoulder
            .store(side, std::sync::atomic::Ordering::Relaxed);
    }

    /// The side of the shoulder button that gave the last Tab (1 left, 2 right; 0 for a
    /// keyboard's), once.
    pub fn take_shoulder(&self) -> u8 {
        self.shoulder.swap(0, std::sync::atomic::Ordering::Relaxed)
    }

    /// The key or button for the names over the cars was pressed over the viewer's still picture.
    pub fn note_names_press(&self) {
        self.names_press.store(true, Relaxed);
    }

    /// Whether it was pressed since the last call, once.
    pub fn take_names_press(&self) -> bool {
        self.names_press.swap(false, Relaxed)
    }

    /// The controller's control for the names is held or not (`held`): whether it went down just
    /// now.
    pub fn names_control_newly_held(&self, held: bool) -> bool {
        !self.names_held.swap(held, Relaxed) && held
    }

    /// The right stick's vertical axis moved to `value`.
    pub fn note_scroll_stick(&self, value: i32) {
        self.scroll_axis
            .store(value, std::sync::atomic::Ordering::Relaxed);
    }

    /// Which way the right stick leans: -1 up, 1 down, 0 within its dead zone.
    pub fn scroll_stick(&self) -> i32 {
        const LEAN: i32 = 16000;
        match self.scroll_axis.load(std::sync::atomic::Ordering::Relaxed) {
            v if v <= -LEAN => -1,
            v if v >= LEAN => 1,
            _ => 0,
        }
    }
    /// Notes one reading of race device `device` (`InUse::read`): a controller that goes while
    /// the player drives with it is kept as lost until the race takes it or it is back.
    pub fn note_in_use(
        &self,
        device: usize,
        controller: bool,
        raw: Option<&rc2k_core::input::profile::RawInput>,
        key_down: bool,
    ) {
        use rc2k_core::input::in_use::Change;
        let mut all = self.in_use.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(in_use) = all.get_mut(device) else {
            return;
        };
        match in_use.read(controller, raw, key_down) {
            Some(Change::Lost) => {
                self.lost_controllers.fetch_or(1 << device, Relaxed);
            }
            Some(Change::Back) => {
                self.lost_controllers.fetch_and(!(1 << device), Relaxed);
            }
            None => {}
        }
    }

    /// Race device `device` is set up anew: what it read before counts no more.
    pub fn forget_in_use(&self, device: usize) {
        let mut all = self.in_use.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(in_use) = all.get_mut(device) {
            *in_use = rc2k_core::input::in_use::InUse::new();
        }
        self.lost_controllers.fetch_and(!(1 << device), Relaxed);
    }

    /// A stopped race goes on: what its devices hold now was pressed for the question or the pause.
    pub fn race_goes_on(&self) {
        *self.held_over() = [HeldOver::race_goes_on(); RACE_DEVICES];
    }

    /// The keys word of race device `device`'s next reading as its car is to have it.
    pub fn heard_keys(&self, device: u32, keys: u32) -> u32 {
        self.held_over()
            .get_mut(device as usize)
            .map_or(keys, |held| held.heard(keys))
    }

    fn held_over(&self) -> MutexGuard<'_, [HeldOver; RACE_DEVICES]> {
        self.held_over
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The race devices (a bit each) whose controller has gone since the last call and is not
    /// back, once.
    pub fn take_lost_controllers(&self) -> u32 {
        self.lost_controllers.swap(0, Relaxed)
    }

    /// The pad's presses so far: a loop that ends on any key notes this at its start.
    pub fn pad_marker(&self) -> PadMarker {
        PadMarker {
            presses: self.pad_presses.load(Relaxed),
            starts: self.pad_starts.load(Relaxed),
        }
    }

    /// Whether A, B or Start (or a wheel's first two buttons) went down since `marker`.
    pub fn pad_pressed_since(&self, marker: PadMarker) -> bool {
        self.pad_presses.load(Relaxed) != marker.presses
    }

    /// Whether Start went down since `marker`.
    pub fn pad_start_since(&self, marker: PadMarker) -> bool {
        self.pad_starts.load(Relaxed) != marker.starts
    }

    /// A pad's A, B or Start (or a wheel's first two buttons) went down; `start`: it was Start.
    pub fn note_pad_press(&self, start: bool) {
        self.pad_presses.fetch_add(1, Relaxed);
        if start {
            self.pad_starts.fetch_add(1, Relaxed);
        }
    }

    /// The keyboard layouts.
    pub fn layouts(&self) -> MutexGuard<'_, Layouts> {
        self.layouts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The keyboard layout and the typed-key state.
    pub fn keyboard(&self) -> &Keyboard {
        self.keyboard.get()
    }
}

impl Input {
    /// The state at start-up: every store in its first state.
    pub const fn new() -> Self {
        Self {
            devices: Devices::new(),
            force_feedback: ForceFeedback::new(),
            layouts: Mutex::new(Layouts::new()),
            menu_answer: AtomicU32::new(crate::input::menu_pad::NO_ANSWER),
            shoulder: std::sync::atomic::AtomicU8::new(0),
            scroll_axis: std::sync::atomic::AtomicI32::new(0),
            pad_presses: AtomicU32::new(0),
            pad_starts: AtomicU32::new(0),
            names_press: AtomicBool::new(false),
            names_held: AtomicBool::new(false),
            learn_back_since: std::sync::atomic::AtomicU64::new(0),
            chosen_devices: Mutex::new([const { None }; 4]),
            profiles: Mutex::new([const { Vec::new() }; 4]),
            race_players: [
                AtomicU32::new(0),
                AtomicU32::new(1),
                AtomicU32::new(2),
                AtomicU32::new(3),
            ],
            race_profiles: Mutex::new([const { None }; 4]),
            in_use: Mutex::new([const { rc2k_core::input::in_use::InUse::new() }; 4]),
            lost_controllers: AtomicU32::new(0),
            held_over: Mutex::new([HeldOver::NONE; RACE_DEVICES]),
            profile_undo: Mutex::new(None),
            learn_rest: Mutex::new(None),
            devices_listed: std::sync::atomic::AtomicBool::new(false),
            keyboard: GameThread::new(Keyboard::new()),
        }
    }
}
