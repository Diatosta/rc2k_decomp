//! SDL's events under the game: closing the window sets the quit switch, and the keys and
//! buttons the menus know become the game's pending key.

use crate::input::menu_pad::{PadContext, PadEdge};
use crate::platform::event::{Event, JoystickId, PadButton, StickAxis, scancode};
use crate::platform::ffi::sdl;
use crate::program_log::log;
use rc2k_core::input::profile::{MenuControl, hat};

/// Set by `restore_window` (any thread): the window is restored at the next pump, on the
/// thread that made it.
static RESTORE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The game's window restored if it is minimised (`IsIconic` / `ShowWindow(SW_RESTORE)`),
/// at the next pump of SDL's events.
pub fn restore_window() {
    RESTORE.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// The window restored if asked and minimised (on the window's thread).
fn restore_if_asked() {
    if !RESTORE.swap(false, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let Ok(screen) = crate::shell::screen::SCREEN.lock() else {
        return;
    };
    if let Some(screen) = screen.as_ref() {
        crate::shell::screen::input_window(screen.window).restore_if_minimised();
    }
}

/// How long the game has to leave after its window is closed.
const LEAVING_GRACE: std::time::Duration = std::time::Duration::from_secs(5);

/// Set while the installer runs: its copy goes on to its end after a close (a half-copied
/// install would be worse), so the watch below stays off.
static NO_CLOSE_WATCH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The installer's: no ending `LEAVING_GRACE` after a close.
pub fn keep_running_after_close() {
    NO_CLOSE_WATCH.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Set while the installer copies: a close then waits for the copy's end (`QUIT_ASKED`),
/// so its progress is still drawn and shown.
static HOLD_QUIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static QUIT_ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The installer's copy begins (`true`) or ends: a close during it sets the quit switch at
/// its end.
pub fn hold_quit(system: &crate::system::owner::System, on: bool) {
    use std::sync::atomic::Ordering::Relaxed;
    HOLD_QUIT.store(on, Relaxed);
    if !on && QUIT_ASKED.swap(false, Relaxed) {
        log("platform: the copy has ended: the quit switch is set");
        system.session.flags.quitting.set(true);
        end_if_not_left();
    }
}

/// The program is to leave: the menus, races and films look at the quit switch (the window was
/// closed).
pub fn quit(system: &crate::system::owner::System) {
    system.session.flags.quitting.set(true);
    end_if_not_left();
}

/// After the window's closing: the menus, races and films look at the quit switch and leave (fixed
/// bug: "Closing the window leaves the game running"). A safety net for a loop that still does not:
/// if the program is running `LEAVING_GRACE` after the first close, it ends, saving nothing: the
/// game's thread may be in the tables a save reads.
fn end_if_not_left() {
    static WATCHING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if NO_CLOSE_WATCH.load(std::sync::atomic::Ordering::Relaxed)
        || WATCHING.swap(true, std::sync::atomic::Ordering::Relaxed)
    {
        return;
    }
    let started = std::thread::Builder::new()
        .name("window closed".into())
        .spawn(|| {
            std::thread::sleep(LEAVING_GRACE);
            crate::standalone::finish(
                "the window was closed and the game had not left 5 s later",
                0,
            )
        });
    if started.is_err() {
        log("platform: the window-closed watch did not start");
    }
}

/// SDL's events: the window's closing, and the keys the menus take.
pub fn pump(o: crate::owners::Owners<'static>) {
    let data = o.data;
    let (input, system) = (o.input, o.system);
    restore_if_asked();
    // Controllers plugged in or out: the players given the ones they chose.
    crate::input::device_ids::after_listing(input, data);
    crate::remote::poll(&o, &o.race.course);
    // The browser's gamepads copied into SDL's virtual ones (the page's API is not on this thread).
    #[cfg(web)]
    {
        crate::platform::ffi::web::run_queued_calls();
        crate::platform::web_pads::poll();
        if crate::platform::ffi::web::left_full_screen() {
            crate::platform::window_mode::set(crate::platform::window_mode::WindowMode::Window);
        }
    }
    while let Some(event) = crate::platform::event::next(crate::debug::imgui_sdl::event) {
        match event {
            Event::Quit if HOLD_QUIT.load(std::sync::atomic::Ordering::Relaxed) => {
                log("platform: the window was closed during the copy: quitting at its end");
                QUIT_ASKED.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            Event::Quit => {
                log("platform: the window was closed: the quit switch is set");
                quit(system);
            }
            Event::Resized => {
                #[cfg(not(handheld))]
                crate::shell::window_follow::note_resize(u64::from(crate::platform::os::ticks()));
            }
            Event::Focus(focused) => {
                // The input thread reads the devices (and does not sleep a second a tick) while
                // the window is focused.
                system.session.flags.window_focused.set(focused);
                log(&format!(
                    "platform: the window {} the focus ({})",
                    if focused { "has" } else { "lost" },
                    pad_report()
                ));
                if !focused {
                    // A button let go while another window had the focus is never reported.
                    reset_menu_pad();
                }
                // Fingers on the screen when the app is sent away or comes back may never
                // be lifted for it (a system gesture took them).
                #[cfg(touch_screen)]
                crate::shell::touch_menu::release_all();
            }
            Event::ToggleDebugUi => crate::debug::overlay::toggle_ui(),
            Event::ToggleWindowMode => {
                crate::platform::window_mode::set(crate::platform::window_mode::toggled());
                #[cfg(not(handheld))]
                crate::shell::window_follow::change_window_mode(o);
                #[cfg(handheld)]
                super::screen::apply_window_mode();
            }
            // The letter of a Ctrl shortcut is not typed too.
            Event::Text(_) if input.devices.is_ctrl_shortcut() => {}
            Event::Text(text) => crate::input::typed_text::typed_by_keyboard(&text),
            Event::Key { scancode, down } => {
                if down && matches!(scancode, 40 | 88) {
                    crate::input::typed_text::note_confirm(false);
                }
                let key = game_key(scancode);
                if key == 0 {
                    continue;
                }
                // The key-down table starts at the pending key and is indexed by the game's key
                // code (0xFF: down); a key that goes down, or repeats, is the pending key, as the
                // key thread makes it.
                if down
                    && key == rc2k_core::input::scan_codes::V
                    && input.devices.is_ctrl_shortcut()
                {
                    crate::input::typed_text::pasted(crate::platform::ffi::sdl_clipboard::text);
                }
                if down {
                    let taken = crate::menu::replay_viewer::names_key::key_down(&o, key);
                    input
                        .devices
                        .set_key_state(key, crate::input::key_table::DOWN);
                    if taken {
                        continue;
                    }
                    crate::input::take_key::pending_key(input)
                        .store(key, std::sync::atomic::Ordering::SeqCst);
                } else {
                    input.devices.set_key_state(key, 0);
                }
            }
            Event::Pad { id, button, down } => {
                if PAD_EVENTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) == 0
                    || !pad_seen(id)
                {
                    log(&format!(
                        "platform: the menus' first button event from {}",
                        crate::platform::ffi::sdl_input::joystick_name_for_id(id, "a joystick")
                    ));
                }
                if let Some(moved) = as_profiled(id, button, down) {
                    if crate::menu::replay_viewer::names_key::control_moved(&o, id, moved) {
                        continue;
                    }
                    bound_menu_controls(input, id, moved, driving(o.race));
                }
                pad_button(driving(o.race), input, system, id, button, down);
            }
            // In a race the stick steers (the game's own devices): only the menus and the
            // replay viewer take it.
            Event::ScrollStick(value) => input.note_scroll_stick(value),
            Event::Stick { axis, value } => {
                let axis = match axis {
                    StickAxis::X => crate::input::menu_pad::StickAxis::X,
                    StickAxis::Y => crate::input::menu_pad::StickAxis::Y,
                };
                if !driving(o.race) {
                    let now = u64::from(crate::platform::os::ticks());
                    if let Some(action) = lock_menu_pad().stick(axis, value, now) {
                        menu_action(input, action);
                    }
                }
            }
            // In a race a joystick's axes and hat drive the car; its menu buttons still answer the
            // race's questions (leave the stage?), as a gamepad's do.
            Event::Joystick { id, input: what } => {
                // A gamepad's joystick sends these beside its gamepad events, numbered as the
                // device's own report has it: its menu controls come from the gamepad events
                // (`as_profiled`), numbered as the profiles are.
                if crate::platform::ffi::sdl_input::is_gamepad(id) {
                    continue;
                }
                if crate::menu::replay_viewer::names_key::control_moved(&o, id, what) {
                    continue;
                }
                // A wheel's enter and back buttons end what ends on any key, in a race too.
                if let sdl::JoystickInput::Button(1..=2, true) = what {
                    input.note_pad_press(false);
                }
                let driving = driving(o.race);
                if !driving || matches!(what, sdl::JoystickInput::Button(..)) {
                    joystick_in_menus(input, id, what, driving);
                }
            }
            #[cfg(touch_screen)]
            Event::Finger { id, phase, x, y } => {
                let now = u64::from(crate::platform::os::ticks());
                touch_finger(&o, id, phase, x, y, now);
            }
            Event::Other => {}
        }
    }
    // Steam took the controller (Steam Input is on for the application it runs as): said once.
    if crate::platform::input::take_steam_took_pad() {
        crate::notices::notice_own_once(
            "steam-input",
            rc2k_core::strings::own::id::STEAM_INPUT,
            "",
        );
    }
    let now = u64::from(crate::platform::os::ticks());
    #[cfg(phone)]
    {
        // Player 1's controls changed hands (a controller used, a finger down in a race, a
        // controller gone): the game's device for the car follows.
        if crate::platform::touch::take_source_change() {
            crate::input::device_ids::source_changed(o.data, input, o.race, driving(o.race));
        }
        crate::platform::touch::update(touch_controls_live(o.race), now);
    }
    #[cfg(touch_screen)]
    touch_tick(&o, now);
    #[cfg(not(handheld))]
    crate::shell::window_follow::follow(o, now);
    if let Some(action) = lock_menu_pad().tick(now) {
        menu_action(input, action);
    }
    sync_text_input();
    sync_pointer();
}

/// The system's mouse pointer hidden while the window covers the display (the game has no use for
/// it), shown over a window and while the debug UI, which is worked with the mouse, is
/// open.
fn sync_pointer() {
    static HIDDEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let covers = crate::shell::screen::SCREEN.lock().is_ok_and(|screen| {
        screen
            .as_ref()
            .is_some_and(|s| crate::shell::screen::input_window(s.window).is_full_screen())
    });
    let hide = covers && !crate::debug::imgui_sdl::is_open();
    if HIDDEN.swap(hide, std::sync::atomic::Ordering::Relaxed) != hide {
        sdl::show_pointer(!hide);
        log(&format!(
            "platform: the mouse pointer {}",
            if hide { "hidden" } else { "shown" }
        ));
    }
}

/// SDL's text input on while a text field is edited and off after (a screen keyboard, where
/// the system has one, shows with it).
fn sync_text_input() {
    let screen = crate::shell::screen::SCREEN.lock();
    let window = screen
        .as_ref()
        .ok()
        .and_then(|screen| screen.as_ref())
        .map(|screen| crate::shell::screen::input_window(screen.window));
    let has_keyboard =
        || window.is_some_and(crate::platform::ffi::sdl::Window::has_screen_keyboard);
    if let Some(on) = crate::input::typed_text::sync(has_keyboard)
        && let Some(window) = window
    {
        window.set_text_input(on);
    }
    if let Some(window) = window
        && crate::input::typed_text::text_mode()
    {
        // Fields that do not say where they are sit about the middle of the screen.
        window.set_text_input_area(crate::input::typed_text::field_y().unwrap_or(300));
    }
}

/// Whether a race is being driven: the pad and the wheel are then the player's controls. In the
/// replay viewer a race is loaded, but its list is a menu: the pad works it as it works the menus.
pub(crate) fn driving(race: &crate::race::owner::Race) -> bool {
    race.course.in_race() && !race.shared.replay_file().hold_car_revs
}

/// Whether the race's own touch controls are live: a race is driven by a player (not the
/// credits' demonstration race between the films, nor a replay played back) and no pause or
/// question (`drive::pause_until_key`, `drive::quit_question`, which set `scene_switch`) waits
/// for an answer. While one does, a finger is the menus' gestures: a tap is Enter (any key, yes),
/// a double tap Escape (no).
#[cfg(touch_screen)]
pub(crate) fn touch_controls_live(race: &crate::race::owner::Race) -> bool {
    driving(race)
        && race.shared.work().in_credits == 0
        && !rc2k_core::drive::replay_frames::plays_inputs(race.course.replay_mode())
        && !race.shared.vars().scene_switch
}

/// What the race waits for while its touch controls are off: the quit question's yes and no, or
/// the plain pause's key. A finger then presses the answer buttons drawn over the frame (and
/// nothing else answers: a tap elsewhere does nothing).
#[cfg(phone)]
pub(crate) fn touch_asked(
    race: &crate::race::owner::Race,
) -> Option<rc2k_core::input::touch::Asked> {
    use rc2k_core::input::touch::Asked;
    if !driving(race) || !race.shared.vars().scene_switch {
        return None;
    }
    Some(if crate::drive::quit_question::asking() {
        Asked::YesNo
    } else {
        Asked::Resume
    })
}

/// Whether a confirming key or pad button is held down now (the keyboard's Enter, the pad's
/// south button or START).
pub(crate) fn confirm_held(input: &crate::input::owner::Input) -> bool {
    input
        .devices
        .keys_down
        .byte(usize::from(rc2k_core::input::scan_codes::ENTER))
        == crate::input::key_table::DOWN
        || lock_menu_pad().confirm_held()
}

/// How many gamepad button events the window has delivered, for the log.
static PAD_EVENTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The pad's state for the log: the button events delivered so far and the buttons held.
pub(crate) fn pad_report() -> String {
    format!(
        "{} pad button events so far, {}",
        PAD_EVENTS.load(std::sync::atomic::Ordering::Relaxed),
        lock_menu_pad().describe()
    )
}

/// The joysticks SDL lists now, in the log (with what the moment is): when a library such as
/// Steam's client takes over the controllers, this shows which devices are left.
#[cfg(steam_support)]
pub(crate) fn log_pads(moment: &str) {
    use crate::platform::ffi::sdl_input as sdl;
    let list = sdl::joystick_ids().unwrap_or_default();
    let names: Vec<String> = list
        .iter()
        .map(|&id| {
            format!(
                "\"{}\"{}",
                sdl::joystick_name_for_id(id, "a joystick"),
                if sdl::is_gamepad(id) {
                    " (a gamepad)"
                } else {
                    ""
                }
            )
        })
        .collect();
    log(&format!(
        "platform: {moment}: {} joysticks: {}",
        names.len(),
        names.join(", ")
    ));
}

/// Whether a pad was seen sending events before; notes it.
fn pad_seen(id: JoystickId) -> bool {
    static SEEN: std::sync::Mutex<Vec<JoystickId>> = std::sync::Mutex::new(Vec::new());
    let mut seen = SEEN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if seen.contains(&id) {
        true
    } else {
        seen.push(id);
        false
    }
}

/// The menus' pad forgets every held button (see `MenuPad::reset`).
pub(crate) fn reset_menu_pad() {
    lock_menu_pad().reset();
}

/// The confirming pad buttons held now are given up on (see `MenuPad::give_up_confirm`).
pub(crate) fn give_up_held_confirm() -> bool {
    lock_menu_pad().give_up_confirm()
}

/// The pad buttons held now do nothing until they are let go (see `MenuPad::give_up_held`).
pub(crate) fn give_up_held_buttons() {
    lock_menu_pad().give_up_held();
}

/// The menus' side of the gamepads.
fn lock_menu_pad() -> std::sync::MutexGuard<'static, crate::input::menu_pad::MenuPad> {
    static PAD: std::sync::OnceLock<std::sync::Mutex<crate::input::menu_pad::MenuPad>> =
        std::sync::OnceLock::new();
    PAD.get_or_init(Default::default)
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A gamepad's button, for the menus.
#[cfg_attr(
    not(handheld),
    allow(
        unused_variables,
        reason = "only the handheld's way out sets the quit switch"
    )
)]
fn pad_button(
    driving: bool,
    input: &crate::input::owner::Input,
    system: &crate::system::owner::System,
    pad: JoystickId,
    button: PadButton,
    down: bool,
) {
    use crate::input::menu_pad::PadButton as B;
    // The handheld's way out: it has no window to close.
    #[cfg(handheld)]
    {
        use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
        static GUIDE: AtomicBool = AtomicBool::new(false);
        if button == PadButton::Guide {
            GUIDE.store(down, Relaxed);
        } else if button == PadButton::Start && down && GUIDE.load(Relaxed) {
            log("platform: MENU + START: the quit switch is set");
            system.session.flags.quitting.set(true);
            end_if_not_left();
            return;
        }
    }
    // The on-screen keyboard's own buttons: Start is done, Back cancels.
    if down
        && (button == PadButton::Start || button == PadButton::Back)
        && crate::input::typed_text::osk().is_some()
    {
        let asks = if button == PadButton::Start {
            crate::input::typed_text::Asks::Done
        } else {
            crate::input::typed_text::Asks::Cancel
        };
        osk_asks(input, asks);
        return;
    }
    let button = match button {
        PadButton::DpadUp => B::DpadUp,
        PadButton::DpadDown => B::DpadDown,
        PadButton::DpadLeft => B::DpadLeft,
        PadButton::DpadRight => B::DpadRight,
        PadButton::South => B::South,
        PadButton::East => B::East,
        PadButton::West => B::West,
        PadButton::Start => B::Start,
        // In a race the shoulders may be bound to the car's controls.
        PadButton::LeftShoulder if !driving => B::LeftShoulder,
        PadButton::RightShoulder if !driving => B::RightShoulder,
        _ => return,
    };
    // A control the pad's profile binds is taken from its bound button instead.
    if let Some(control) = menu_control_of(button)
        && menu_map(input, pad).is_some_and(|map| map.is_bound(control))
    {
        return;
    }
    if down && matches!(button, B::South | B::East | B::Start) {
        input.note_pad_press(button == B::Start);
    }
    if down {
        match button {
            B::LeftShoulder => input.note_shoulder(1),
            B::RightShoulder => input.note_shoulder(2),
            _ => {}
        }
    }
    let in_race = driving;
    let now = u64::from(crate::platform::os::ticks());
    if let Some(action) =
        lock_menu_pad().button(button, PadEdge::of(down), PadContext::of(in_race), now)
    {
        menu_action(input, action);
    }
}

/// A joystick that is not a gamepad (a wheel) in the menus: its hat is the pad's cross (its axes
/// move nothing: a wheel turned while choosing would wander through the items), its second button
/// enters and its third goes back. Each button press is logged, so a
/// wheel whose buttons are numbered otherwise can be told.
fn joystick_in_menus(
    input: &crate::input::owner::Input,
    id: JoystickId,
    what: sdl::JoystickInput,
    in_race: bool,
) {
    use crate::input::menu_pad::PadButton;
    use sdl::JoystickInput as J;
    let now = u64::from(crate::platform::os::ticks());
    bound_menu_controls(input, id, what, in_race);
    let map = menu_map(input, id);
    let given_up = |control| map.is_some_and(|map| map.is_bound(control));
    let action = match what {
        J::Hat(0, bits) => {
            let bits = bits & !map.map_or(0, |map| map.moves_bound());
            lock_menu_pad().hat(bits, now)
        }
        J::Hat(..) => None,
        J::Button(n, down) => {
            // Logged so a player can tell which number a button is; not in a race, where the
            // buttons shift gears and the like.
            if down && !in_race {
                log(&format!(
                    "platform: {} button {} in the menus{}",
                    crate::platform::ffi::sdl_input::joystick_name_for_id(id, "a joystick"),
                    n + 1,
                    match n {
                        ENTER_BUTTON => " (enter)",
                        BACK_BUTTON => " (back)",
                        _ => "",
                    }
                ));
            }
            let button = match n {
                // The second and third buttons: cross and circle on a wheel with a PlayStation
                // pad's faces (square is the first).
                ENTER_BUTTON if !given_up(MenuControl::Enter) => PadButton::South,
                BACK_BUTTON if !given_up(MenuControl::Back) => PadButton::East,
                _ => return,
            };
            lock_menu_pad().button(button, PadEdge::of(down), PadContext::of(in_race), now)
        }
    };
    if let Some(action) = action {
        menu_action(input, action);
    }
}

/// A raw joystick's second and third buttons (0-based) are the menus' enter and back.
const ENTER_BUTTON: u8 = 1;
const BACK_BUTTON: u8 = 2;

/// The menu bindings of the controller `id` (see `input::profiles::menu_map_of`).
fn menu_map(
    input: &crate::input::owner::Input,
    id: JoystickId,
) -> Option<rc2k_core::input::profile::MenuMap> {
    let name = crate::platform::ffi::sdl_input::joystick_name_for_id(id, "");
    crate::input::profiles::menu_map_of(input, &name)
}

/// The menu control a gamepad button stands for by default (the pad's Start, which leaves a
/// race, and the shoulders' use in a race are not bindable).
fn menu_control_of(button: crate::input::menu_pad::PadButton) -> Option<MenuControl> {
    use crate::input::menu_pad::PadButton as B;
    Some(match button {
        B::South => MenuControl::Enter,
        B::East => MenuControl::Back,
        B::West => MenuControl::Third,
        B::LeftShoulder | B::RightShoulder => MenuControl::Tab,
        B::DpadUp => MenuControl::Up,
        B::DpadDown => MenuControl::Down,
        B::DpadLeft => MenuControl::Left,
        B::DpadRight => MenuControl::Right,
        B::Start => return None,
    })
}

/// What a gamepad's button moved, as the profile numbers it (`PAD_BUTTONS`, the cross as hat 0):
/// the learning reads the pad through that numbering, so a raw joystick number (which differs by
/// model: a DualSense's L3 / R3 among them) would miss. None for a button the profiles do not have.
fn as_profiled(id: JoystickId, button: PadButton, down: bool) -> Option<sdl::JoystickInput> {
    use std::collections::HashMap;
    static CROSS: std::sync::Mutex<Option<HashMap<JoystickId, u8>>> = std::sync::Mutex::new(None);
    let bit = match button {
        PadButton::DpadUp => Some(hat::UP),
        PadButton::DpadRight => Some(hat::RIGHT),
        PadButton::DpadDown => Some(hat::DOWN),
        PadButton::DpadLeft => Some(hat::LEFT),
        _ => None,
    };
    if let Some(bit) = bit {
        let mut cross = CROSS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let bits = cross
            .get_or_insert_with(HashMap::new)
            .entry(id)
            .or_insert(0);
        if down {
            *bits |= bit;
        } else {
            *bits &= !bit;
        }
        Some(sdl::JoystickInput::Hat(0, *bits))
    } else {
        button
            .profile_number()
            .map(|n| sdl::JoystickInput::Button(n, down))
    }
}

/// The menu controls the controller's profile binds to what moved: each is pressed or let go as
/// the pad's button that stands for it.
fn bound_menu_controls(
    input: &crate::input::owner::Input,
    id: JoystickId,
    what: sdl::JoystickInput,
    in_race: bool,
) {
    use crate::input::menu_pad::PadButton as B;
    let Some(map) = menu_map(input, id) else {
        return;
    };
    let now = u64::from(crate::platform::os::ticks());
    let mut pressed: Vec<(MenuControl, bool)> = Vec::new();
    match what {
        sdl::JoystickInput::Button(n, down) => {
            if n < 32 {
                pressed.extend(map.on_button(n).map(|c| (c, down)));
            }
        }
        sdl::JoystickInput::Hat(hat, bits) => {
            let (newly, gone) = lock_menu_pad().bound_hat_changes(hat, bits);
            for (control, bit) in map.on_hat(hat) {
                if newly & bit != 0 {
                    pressed.push((control, true));
                } else if gone & bit != 0 {
                    pressed.push((control, false));
                }
            }
        }
    }
    for (control, down) in pressed {
        let button = match control {
            MenuControl::Enter => B::South,
            MenuControl::Back => B::East,
            MenuControl::Third => B::West,
            MenuControl::Tab => B::LeftShoulder,
            MenuControl::Up => B::DpadUp,
            MenuControl::Down => B::DpadDown,
            MenuControl::Left => B::DpadLeft,
            MenuControl::Right => B::DpadRight,
        };
        if down && matches!(button, B::South | B::East) {
            input.note_pad_press(false);
        }
        if let Some(action) =
            lock_menu_pad().button(button, PadEdge::of(down), PadContext::of(in_race), now)
        {
            menu_action(input, action);
        }
    }
}

/// What a menu takes: the key of the action, as the pending key (not the held-key table: the
/// race's keyboard controls are not the pad's).
pub(crate) fn menu_action(
    input: &crate::input::owner::Input,
    action: crate::input::menu_pad::MenuAction,
) {
    use crate::input::menu_pad::{MenuAction as A, note_answer};
    use crate::input::yes_no_key::{NO, THIRD, YES};
    // The on-screen keyboard takes the moves and the south, east and west buttons.
    if crate::input::typed_text::osk().is_some() {
        let step = match action {
            A::Up => Some((0, -1)),
            A::Down => Some((0, 1)),
            A::Left => Some((-1, 0)),
            A::Right => Some((1, 0)),
            _ => None,
        };
        if let Some((dx, dy)) = step {
            crate::input::typed_text::osk_step(dx, dy);
            return;
        }
        match action {
            A::Enter => {
                if let Some(asks) = crate::input::typed_text::osk_press() {
                    osk_asks(input, asks);
                }
                return;
            }
            // The east button (B on an Xbox pad) cancels the field, the west one (X) deletes.
            A::Back => {
                osk_asks(input, crate::input::typed_text::Asks::Cancel);
                return;
            }
            A::Third => {
                osk_asks(input, crate::input::typed_text::Asks::Backspace);
                return;
            }
            _ => {}
        }
    }
    if action == A::Enter {
        crate::input::typed_text::note_confirm(true);
    }
    let scancode = match action {
        A::Up => scancode::UP,
        A::Down => scancode::DOWN,
        A::Left => scancode::LEFT,
        A::Right => scancode::RIGHT,
        A::Enter => {
            note_answer(input, YES);
            scancode::RETURN
        }
        A::Back => {
            note_answer(input, NO);
            scancode::ESCAPE
        }
        A::Third => {
            note_answer(input, THIRD);
            // Also a key the menus ignore, so that what waits for any key (the films, the
            // messages, the pauses) takes this button as it takes the others.
            crate::input::take_key::pending_key(input).store(
                rc2k_core::menu::keys::IGNORED,
                std::sync::atomic::Ordering::SeqCst,
            );
            return;
        }
        A::Tab => scancode::TAB,
        A::LeaveRace | A::LeaveRaceEnd => {
            let state = if action == A::LeaveRace {
                crate::input::key_table::DOWN
            } else {
                0
            };
            input
                .devices
                .set_key_state(game_key(scancode::ESCAPE), state);
            return;
        }
    };
    let key = game_key(scancode);
    crate::input::take_key::pending_key(input).store(key, std::sync::atomic::Ordering::SeqCst);
}

/// SDL's scan code (USB's numbering) as the game's key code: DirectInput's for
/// 1 .. 0x58, and the key thread's own numbers for the extended keys it
/// looks at (0x9C .. 0xDD become 0x60 .. 0x7A). 0: a key the game does not know.
fn game_key(scancode: i32) -> u8 {
    use rc2k_core::input::scan_codes as k;
    const LETTERS: [u8; 26] = [
        k::A,
        k::B,
        k::C,
        k::D,
        k::E,
        k::F,
        k::G,
        k::H,
        k::I,
        k::J,
        k::K,
        k::L,
        k::M,
        k::N,
        k::O,
        k::P,
        k::Q,
        k::R,
        k::S,
        k::T,
        k::U,
        k::V,
        k::W,
        k::X,
        k::Y,
        k::Z,
    ];
    const KEYPAD: [u8; 10] = [
        k::PAD_1,
        k::PAD_2,
        k::PAD_3,
        k::PAD_4,
        k::PAD_5,
        k::PAD_6,
        k::PAD_7,
        k::PAD_8,
        k::PAD_9,
        k::PAD_0,
    ];
    use crate::platform::event::scancode as sc;
    match scancode {
        sc::A..=sc::Z => LETTERS[(scancode - sc::A) as usize],
        sc::DIGIT_1..=sc::DIGIT_9 => (scancode - sc::DIGIT_1 + i32::from(k::DIGIT_1)) as u8,
        sc::DIGIT_0 => k::DIGIT_0,
        sc::RETURN => k::ENTER,
        // A phone's back button is the escape key too.
        sc::ESCAPE | sc::BACK => k::ESCAPE,
        sc::BACKSPACE => k::BACKSPACE,
        sc::TAB => k::TAB,
        sc::SPACE => k::SPACE,
        sc::MINUS => k::MINUS,
        sc::EQUALS => k::EQUALS,
        sc::LEFT_BRACKET => k::LEFT_BRACKET,
        sc::RIGHT_BRACKET => k::RIGHT_BRACKET,
        sc::BACKSLASH | sc::NON_US_HASH => k::BACKSLASH,
        sc::SEMICOLON => k::SEMICOLON,
        sc::APOSTROPHE => k::APOSTROPHE,
        sc::GRAVE => k::GRAVE,
        sc::COMMA => k::COMMA,
        sc::PERIOD => k::PERIOD,
        sc::SLASH => k::SLASH,
        sc::CAPS_LOCK => k::CAPS_LOCK,
        sc::F1..=sc::F10 => (scancode - sc::F1 + i32::from(k::F1)) as u8,
        sc::F11 => k::F11,
        sc::F12 => k::F12,
        sc::SCROLL_LOCK => k::SCROLL_LOCK,
        sc::INSERT => k::INSERT,
        sc::HOME => k::HOME,
        sc::PAGE_UP => k::PAGE_UP,
        sc::DELETE => k::DELETE,
        sc::END => k::END,
        sc::PAGE_DOWN => k::PAGE_DOWN,
        sc::RIGHT => k::RIGHT,
        sc::LEFT => k::LEFT,
        sc::DOWN => k::DOWN,
        sc::UP => k::UP,
        sc::NUM_LOCK => k::NUM_LOCK,
        sc::PAD_DIVIDE => k::PAD_DIVIDE,
        sc::PAD_MULTIPLY => k::PAD_MULTIPLY,
        sc::PAD_MINUS => k::PAD_MINUS,
        sc::PAD_PLUS => k::PAD_PLUS,
        sc::PAD_ENTER => k::PAD_ENTER,
        sc::PAD_1..=sc::PAD_9 => KEYPAD[(scancode - sc::PAD_1) as usize],
        sc::PAD_0 => k::PAD_0,
        sc::PAD_PERIOD => k::PAD_PERIOD,
        sc::NON_US_BACKSLASH => k::BESIDE_LEFT_SHIFT,
        sc::APPLICATION => k::MENU,
        sc::LEFT_CTRL => k::LEFT_CTRL,
        sc::LEFT_SHIFT => k::LEFT_SHIFT,
        sc::LEFT_ALT => k::LEFT_ALT,
        sc::LEFT_GUI => k::LEFT_WINDOWS,
        sc::RIGHT_CTRL => k::RIGHT_CTRL,
        sc::RIGHT_SHIFT => k::RIGHT_SHIFT,
        sc::RIGHT_ALT => k::RIGHT_ALT,
        sc::RIGHT_GUI => k::RIGHT_WINDOWS,
        _ => 0,
    }
}

/// What the on-screen keyboard asks, as the keys the field already takes.
fn osk_asks(input: &crate::input::owner::Input, asks: crate::input::typed_text::Asks) {
    use crate::input::typed_text::Asks;
    let key = match asks {
        Asks::Nothing => return,
        Asks::Backspace => rc2k_core::input::scan_codes::BACKSPACE,
        Asks::Done => rc2k_core::input::scan_codes::ENTER,
        Asks::Cancel => rc2k_core::input::scan_codes::ESCAPE,
    };
    if asks == Asks::Backspace {
        crate::input::typed_text::osk_erased();
    } else {
        crate::input::typed_text::osk_close();
    }
    crate::input::take_key::pending_key(input).store(key, std::sync::atomic::Ordering::SeqCst);
}

/// A single tap waiting for its double-tap window is let through once the window is over.
#[cfg(touch_screen)]
fn touch_tick(o: &crate::owners::Owners<'static>, now: u64) {
    let window = {
        let screen = crate::shell::screen::SCREEN.lock();
        screen
            .as_ref()
            .ok()
            .and_then(|screen| screen.as_ref())
            .map(|screen| crate::shell::screen::input_window(screen.window))
    };
    #[cfg(phone)]
    if touch_asked(o.race).is_some() {
        return;
    }
    if let Some(window) = window
        && !touch_controls_live(o.race)
    {
        crate::shell::touch_menu::tick(o, window, now);
    }
}

/// A finger on the touch screen: in the menus a gesture or a tap (`shell::touch_menu`).
#[cfg(touch_screen)]
fn touch_finger(
    o: &crate::owners::Owners<'static>,
    id: u64,
    phase: rc2k_core::input::menu_touch::Phase,
    x: f32,
    y: f32,
    now: u64,
) {
    let window = {
        let screen = crate::shell::screen::SCREEN.lock();
        screen
            .as_ref()
            .ok()
            .and_then(|screen| screen.as_ref())
            .map(|screen| crate::shell::screen::input_window(screen.window))
    };
    let Some(window) = window else {
        // No window to size the gestures by: a lifting still takes its finger off the list.
        if phase == rc2k_core::input::menu_touch::Phase::Up {
            crate::shell::touch_menu::forget(id);
        }
        return;
    };
    if touch_controls_live(o.race) {
        crate::shell::touch_menu::release_all();
        #[cfg(phone)]
        crate::platform::touch::finger(window, id, phase, x, y, now);
        return;
    }
    #[cfg(phone)]
    if let Some(asked) = touch_asked(o.race) {
        crate::shell::touch_menu::release_all();
        let answer = crate::platform::touch::answer_finger(window, asked, id, phase, x, y);
        match answer {
            Some(rc2k_core::input::touch::Answer::Yes) => {
                menu_action(o.input, crate::input::menu_pad::MenuAction::Enter);
            }
            Some(rc2k_core::input::touch::Answer::No) => {
                menu_action(o.input, crate::input::menu_pad::MenuAction::Back);
            }
            None => {}
        }
        return;
    }
    set_viewer_sideways(o.race);
    crate::shell::touch_menu::finger(o, window, id, phase, x, y, now);
}

/// In the replay viewer (a replay is shown, `driving` is false) a sideways drag gives the key on
/// the finger's side, so a drag to the right is Right (the replay goes on), as on the save code
/// page; the menus' carousels keep the finger-follows-content direction. Set only when the
/// viewer is entered or left, so the page that sets it for itself is left alone.
#[cfg(touch_screen)]
fn set_viewer_sideways(race: &crate::race::owner::Race) {
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    static IN_VIEWER: AtomicBool = AtomicBool::new(false);
    let viewing = race.course.in_race() && race.shared.replay_file().hold_car_revs;
    if IN_VIEWER.swap(viewing, Relaxed) != viewing {
        crate::input::touch_pages::set_direct_sideways(viewing);
    }
}
