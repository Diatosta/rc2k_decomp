//! SDL's events decoded into the few kinds the program looks at: the window closing, the focus,
//! keys, gamepad buttons and sticks, joysticks, typed text and fingers. The window's own keys
//! (Alt+Enter) and the controllers' bookkeeping (a pad added or removed, which controls the
//! player used last) are done here; what the events mean to the game is `shell::events`'.

use crate::ffi::sdl;
use sdl3_sys::everything::*;

/// A joystick's number as the system gives it.
pub type JoystickId = SDL_JoystickID;

/// A stick's direction, for the menus: the left stick's two axes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StickAxis {
    X,
    Y,
}

/// A gamepad button by what it is, whatever the pad's make.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadButton {
    DpadUp,
    DpadDown,
    DpadLeft,
    DpadRight,
    South,
    East,
    West,
    North,
    LeftShoulder,
    RightShoulder,
    Back,
    Start,
    /// The button in the middle (a handheld's MENU).
    Guide,
    LeftStick,
    RightStick,
    /// A button the program does not use.
    Other,
}

impl PadButton {
    fn from_sdl(button: SDL_GamepadButton) -> Self {
        match button {
            SDL_GAMEPAD_BUTTON_DPAD_UP => Self::DpadUp,
            SDL_GAMEPAD_BUTTON_DPAD_DOWN => Self::DpadDown,
            SDL_GAMEPAD_BUTTON_DPAD_LEFT => Self::DpadLeft,
            SDL_GAMEPAD_BUTTON_DPAD_RIGHT => Self::DpadRight,
            SDL_GAMEPAD_BUTTON_SOUTH => Self::South,
            SDL_GAMEPAD_BUTTON_EAST => Self::East,
            SDL_GAMEPAD_BUTTON_WEST => Self::West,
            SDL_GAMEPAD_BUTTON_NORTH => Self::North,
            SDL_GAMEPAD_BUTTON_LEFT_SHOULDER => Self::LeftShoulder,
            SDL_GAMEPAD_BUTTON_RIGHT_SHOULDER => Self::RightShoulder,
            SDL_GAMEPAD_BUTTON_BACK => Self::Back,
            SDL_GAMEPAD_BUTTON_START => Self::Start,
            SDL_GAMEPAD_BUTTON_GUIDE => Self::Guide,
            SDL_GAMEPAD_BUTTON_LEFT_STICK => Self::LeftStick,
            SDL_GAMEPAD_BUTTON_RIGHT_STICK => Self::RightStick,
            _ => Self::Other,
        }
    }

    /// The button's number in the order the profiles number a gamepad's buttons (see
    /// `input::PAD_BUTTONS`), if it has one.
    pub fn profile_number(self) -> Option<u8> {
        let sdl = match self {
            Self::South => SDL_GAMEPAD_BUTTON_SOUTH,
            Self::East => SDL_GAMEPAD_BUTTON_EAST,
            Self::West => SDL_GAMEPAD_BUTTON_WEST,
            Self::North => SDL_GAMEPAD_BUTTON_NORTH,
            Self::LeftShoulder => SDL_GAMEPAD_BUTTON_LEFT_SHOULDER,
            Self::RightShoulder => SDL_GAMEPAD_BUTTON_RIGHT_SHOULDER,
            Self::Back => SDL_GAMEPAD_BUTTON_BACK,
            Self::Start => SDL_GAMEPAD_BUTTON_START,
            Self::LeftStick => SDL_GAMEPAD_BUTTON_LEFT_STICK,
            Self::RightStick => SDL_GAMEPAD_BUTTON_RIGHT_STICK,
            _ => return None,
        };
        crate::input::PAD_BUTTONS
            .iter()
            .position(|&b| b == sdl)
            .map(|n| n as u8)
    }
}

/// SDL's scancodes (USB's numbering): the keys the program sends itself and the ones the game
/// maps to its keys; `A ..= Z`, `DIGIT_1 ..= DIGIT_9`,
/// `F1 ..= F10` and `PAD_1 ..= PAD_9` are runs of consecutive codes.
pub mod scancode {
    use sdl3_sys::everything::*;

    pub const UP: i32 = SDL_SCANCODE_UP.0;
    pub const DOWN: i32 = SDL_SCANCODE_DOWN.0;
    pub const LEFT: i32 = SDL_SCANCODE_LEFT.0;
    pub const RIGHT: i32 = SDL_SCANCODE_RIGHT.0;
    pub const RETURN: i32 = SDL_SCANCODE_RETURN.0;
    pub const ESCAPE: i32 = SDL_SCANCODE_ESCAPE.0;
    pub const TAB: i32 = SDL_SCANCODE_TAB.0;
    pub const A: i32 = SDL_SCANCODE_A.0;
    pub const Z: i32 = SDL_SCANCODE_Z.0;
    pub const DIGIT_1: i32 = SDL_SCANCODE_1.0;
    pub const DIGIT_9: i32 = SDL_SCANCODE_9.0;
    pub const DIGIT_0: i32 = SDL_SCANCODE_0.0;
    pub const BACKSPACE: i32 = SDL_SCANCODE_BACKSPACE.0;
    pub const SPACE: i32 = SDL_SCANCODE_SPACE.0;
    pub const MINUS: i32 = SDL_SCANCODE_MINUS.0;
    pub const EQUALS: i32 = SDL_SCANCODE_EQUALS.0;
    pub const LEFT_BRACKET: i32 = SDL_SCANCODE_LEFTBRACKET.0;
    pub const RIGHT_BRACKET: i32 = SDL_SCANCODE_RIGHTBRACKET.0;
    pub const BACKSLASH: i32 = SDL_SCANCODE_BACKSLASH.0;
    pub const NON_US_HASH: i32 = SDL_SCANCODE_NONUSHASH.0;
    pub const SEMICOLON: i32 = SDL_SCANCODE_SEMICOLON.0;
    pub const APOSTROPHE: i32 = SDL_SCANCODE_APOSTROPHE.0;
    pub const GRAVE: i32 = SDL_SCANCODE_GRAVE.0;
    pub const COMMA: i32 = SDL_SCANCODE_COMMA.0;
    pub const PERIOD: i32 = SDL_SCANCODE_PERIOD.0;
    pub const SLASH: i32 = SDL_SCANCODE_SLASH.0;
    pub const CAPS_LOCK: i32 = SDL_SCANCODE_CAPSLOCK.0;
    pub const F1: i32 = SDL_SCANCODE_F1.0;
    pub const F10: i32 = SDL_SCANCODE_F10.0;
    pub const F11: i32 = SDL_SCANCODE_F11.0;
    pub const F12: i32 = SDL_SCANCODE_F12.0;
    pub const SCROLL_LOCK: i32 = SDL_SCANCODE_SCROLLLOCK.0;
    pub const INSERT: i32 = SDL_SCANCODE_INSERT.0;
    pub const HOME: i32 = SDL_SCANCODE_HOME.0;
    pub const PAGE_UP: i32 = SDL_SCANCODE_PAGEUP.0;
    pub const DELETE: i32 = SDL_SCANCODE_DELETE.0;
    pub const END: i32 = SDL_SCANCODE_END.0;
    pub const PAGE_DOWN: i32 = SDL_SCANCODE_PAGEDOWN.0;
    pub const NUM_LOCK: i32 = SDL_SCANCODE_NUMLOCKCLEAR.0;
    pub const PAD_DIVIDE: i32 = SDL_SCANCODE_KP_DIVIDE.0;
    pub const PAD_MULTIPLY: i32 = SDL_SCANCODE_KP_MULTIPLY.0;
    pub const PAD_MINUS: i32 = SDL_SCANCODE_KP_MINUS.0;
    pub const PAD_PLUS: i32 = SDL_SCANCODE_KP_PLUS.0;
    pub const PAD_ENTER: i32 = SDL_SCANCODE_KP_ENTER.0;
    pub const PAD_1: i32 = SDL_SCANCODE_KP_1.0;
    pub const PAD_9: i32 = SDL_SCANCODE_KP_9.0;
    pub const PAD_0: i32 = SDL_SCANCODE_KP_0.0;
    pub const PAD_PERIOD: i32 = SDL_SCANCODE_KP_PERIOD.0;
    pub const NON_US_BACKSLASH: i32 = SDL_SCANCODE_NONUSBACKSLASH.0;
    pub const APPLICATION: i32 = SDL_SCANCODE_APPLICATION.0;
    pub const BACK: i32 = SDL_SCANCODE_AC_BACK.0;
    pub const LEFT_CTRL: i32 = SDL_SCANCODE_LCTRL.0;
    pub const LEFT_SHIFT: i32 = SDL_SCANCODE_LSHIFT.0;
    pub const LEFT_ALT: i32 = SDL_SCANCODE_LALT.0;
    pub const LEFT_GUI: i32 = SDL_SCANCODE_LGUI.0;
    pub const RIGHT_CTRL: i32 = SDL_SCANCODE_RCTRL.0;
    pub const RIGHT_SHIFT: i32 = SDL_SCANCODE_RSHIFT.0;
    pub const RIGHT_ALT: i32 = SDL_SCANCODE_RALT.0;
    pub const RIGHT_GUI: i32 = SDL_SCANCODE_RGUI.0;
}

/// An event the program looks at.
pub enum Event {
    Quit,
    Focus(bool),
    /// A window's size changed.
    Resized,
    /// Ctrl+F11: the debug window opens or closes.
    ToggleDebugUi,
    /// Alt+Enter: the window goes to full screen or back.
    ToggleWindowMode,
    Key {
        scancode: i32,
        down: bool,
    },
    Pad {
        id: JoystickId,
        button: PadButton,
        down: bool,
    },
    Stick {
        axis: StickAxis,
        value: i16,
    },
    /// The right stick's vertical axis (a page that scrolls reads it).
    ScrollStick(i32),
    /// A joystick that is not a gamepad (a wheel): its hat, buttons and first axis.
    Joystick {
        id: JoystickId,
        input: sdl::JoystickInput,
    },
    /// Typed text (UTF-8).
    Text(String),
    /// A finger on the touch screen.
    #[cfg(touch_screen)]
    Finger {
        id: u64,
        phase: rc2k_core::input::menu_touch::Phase,
        x: f32,
        y: f32,
    },
    Other,
}

/// A finger's change as an event (touch screens only).
#[cfg(touch_screen)]
fn finger_event(event: &sdl::PolledEvent) -> Option<Event> {
    let (id, phase, x, y) = event.finger()?;
    Some(Event::Finger { id, phase, x, y })
}

#[cfg(not(touch_screen))]
fn finger_event(_: &sdl::PolledEvent) -> Option<Event> {
    None
}

/// What the game is told of an event the UI took: nothing, except that a key was let go (see
/// `next`).
fn taken_event(key: Option<(i32, bool)>) -> Event {
    match key {
        Some((scancode, false)) => Event::Key {
            scancode,
            down: false,
        },
        _ => Event::Other,
    }
}

/// SDL's next event, if there is one. `overlay_takes` is asked first, for every event except
/// the window's own keys: when it takes the event (the debug window's keyboard and mouse) the
/// game does not see it.
pub fn next(overlay_takes: impl FnOnce(&sdl::PolledEvent) -> bool) -> Option<Event> {
    let event = sdl::poll_event()?;
    // Ctrl+F11, in the race and in the menus (which never run `input::update`), and
    // whatever has the UI's keyboard.
    if event.is_fresh_ctrl_key_down(SDL_SCANCODE_F11) {
        return Some(Event::ToggleDebugUi);
    }
    // Alt+Enter: the window to full screen and back (the graphics page's "screen" row).
    if event.is_fresh_alt_key_down(SDL_SCANCODE_RETURN) {
        return Some(Event::ToggleWindowMode);
    }
    // The debug UI's first: what it takes the game does not see.
    if overlay_takes(&event) {
        // A key let go always reaches the game's record of held keys: the key went down before
        // the UI wanted the keyboard (Ctrl, then Ctrl+S opening a text field), and a release the
        // game never saw would leave the key held for good (every shortcut then reads as Ctrl's).
        return Some(taken_event(event.key()));
    }
    let kind = event.kind();
    // A window's close button: the OpenGL backend's window may be the only one shown, and SDL
    // sends its quit only when the last of all its windows closes.
    Some(
        if kind == SDL_EVENT_QUIT || kind == SDL_EVENT_WINDOW_CLOSE_REQUESTED {
            Event::Quit
        } else if kind == SDL_EVENT_WINDOW_RESIZED {
            Event::Resized
        } else if kind == SDL_EVENT_WINDOW_FOCUS_GAINED {
            Event::Focus(true)
        } else if kind == SDL_EVENT_WINDOW_FOCUS_LOST || kind == SDL_EVENT_WILL_ENTER_BACKGROUND {
            // A phone's app sent to the background (the system takes the GPU from it).
            Event::Focus(false)
        } else if kind == SDL_EVENT_DID_ENTER_FOREGROUND {
            Event::Focus(true)
        } else if kind == SDL_EVENT_JOYSTICK_ADDED {
            #[cfg(phone)]
            crate::touch::pad_added(event.joystick_id());
            crate::input::pad_added(event.joystick_id());
            Event::Other
        } else if kind == SDL_EVENT_JOYSTICK_REMOVED {
            #[cfg(phone)]
            crate::touch::pad_removed(event.joystick_id());
            crate::input::pad_removed(event.joystick_id());
            Event::Other
        } else if let Some(finger) = finger_event(&event) {
            finger
        } else if let Some((id, button, down)) = event.gamepad_button() {
            #[cfg(phone)]
            if down {
                crate::touch::pad_used(id);
            }
            Event::Pad {
                id,
                button: PadButton::from_sdl(button),
                down,
            }
        } else if let Some((axis, value)) = event.gamepad_axis() {
            // A stick pushed well off its rest, or a trigger pressed, is the controller used.
            #[cfg(phone)]
            if value.unsigned_abs() > 16000
                && let Some(id) = event.gamepad_axis_joystick()
            {
                crate::touch::pad_used(id);
            }
            let axis = match axis {
                SDL_GAMEPAD_AXIS_LEFTX => StickAxis::X,
                SDL_GAMEPAD_AXIS_LEFTY => StickAxis::Y,
                SDL_GAMEPAD_AXIS_RIGHTY => return Some(Event::ScrollStick(value.into())),
                _ => return Some(Event::Other),
            };
            Event::Stick { axis, value }
        } else if let Some((id, input)) = event.joystick_input() {
            Event::Joystick { id, input }
        } else if let Some(text) = event.text() {
            Event::Text(text)
        } else if let Some((scancode, down)) = event.key() {
            Event::Key { scancode, down }
        } else {
            Event::Other
        },
    )
}

#[cfg(test)]
mod taken_tests {
    use super::*;

    #[test]
    fn a_release_the_ui_took_still_reaches_the_game() {
        assert!(matches!(
            taken_event(Some((224, false))),
            Event::Key {
                scancode: 224,
                down: false
            }
        ));
        assert!(matches!(taken_event(Some((224, true))), Event::Other));
        assert!(matches!(taken_event(None), Event::Other));
    }
}
