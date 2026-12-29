//! Typed text: the characters the text fields take.
//!
//! While a field is being edited SDL's text input is on, and the characters it reports (UTF-8,
//! turned into Windows-1252; one the code page lacks is dropped) wait in a queue that the field
//! takes from. Each field asks for its characters every time it runs (`take`); text input stays
//! on while some field asked in the last moments, and ends with the editing. With text input on,
//! the printable keys are not read as scan codes (no letter twice); Escape, Enter, Backspace and
//! the others still come as keys.
//!
//! A field entered from a controller shows an on-screen keyboard (`rc2k_core::input::osk`),
//! unless the system has a screen keyboard of its own: the keyboard types into the same queue
//! and gives Backspace and Enter as keys. Typing on a physical keyboard closes it.

use rc2k_core::input::osk::Osk;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long after a field's last ask text input stays on.
const FIELD_GRACE: Duration = Duration::from_millis(500);

/// The most characters waiting.
const QUEUE_MOST: usize = 64;
/// The echo keeps the last characters typed, as many as the longest field holds.
const ECHO_MOST: usize = rc2k_core::net::editing::TEXT_LEN;

#[derive(Default)]
struct State {
    asked_at: Option<Instant>,
    active: bool,
    queue: VecDeque<u8>,
    /// The last menu confirmation came from a controller.
    confirmed_by_pad: bool,
    osk: Option<Osk>,
    /// What the on-screen keyboard typed into the field since it opened, shown in its panel.
    echo: Vec<u8>,
    /// When a field last asked for its text to be shown as stars.
    secret_at: Option<Instant>,
    /// Where a field that is not a menu's item was last drawn (its y), and when.
    field_at: Option<(Instant, i32)>,
}

fn state() -> std::sync::MutexGuard<'static, State> {
    static STATE: Mutex<State> = Mutex::new(State {
        asked_at: None,
        active: false,
        queue: VecDeque::new(),
        confirmed_by_pad: false,
        osk: None,
        echo: Vec::new(),
        secret_at: None,
        field_at: None,
    });
    STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What a field gets when it asks.
pub struct Typed {
    /// The characters typed since the last ask, in order (the installed language's letters).
    pub chars: Vec<u8>,
}

/// A field's ask, once each time it runs.
pub fn take() -> Typed {
    let mut st = state();
    st.asked_at = Some(Instant::now());
    Typed {
        chars: st.queue.drain(..).collect(),
    }
}

/// Whether characters wait for the field.
pub fn waiting() -> bool {
    !state().queue.is_empty()
}

fn push(st: &mut State, text: &str) {
    for c in text.chars() {
        if let Some(byte) = rc2k_core::strings::letters::installed().typed(c)
            && st.queue.len() < QUEUE_MOST
        {
            st.queue.push_back(byte);
        }
    }
}

/// Text SDL reported from the keyboard (or a screen keyboard): queued while a field is being
/// edited; our own keyboard closes.
pub fn typed_by_keyboard(text: &str) {
    let mut st = state();
    if st.active {
        st.osk = None;
        push(&mut st, text);
    }
}

/// The clipboard's text pasted (Ctrl+V) into the field being edited, if one is: its first line,
/// without the spaces around it.
pub fn pasted(clipboard: impl FnOnce() -> Option<String>) {
    if text_mode()
        && let Some(text) = clipboard()
    {
        typed_by_keyboard(first_line(&text));
    }
}

fn first_line(text: &str) -> &str {
    text.trim().lines().next().unwrap_or_default().trim_end()
}

/// Who last confirmed in the menus: a controller (true) or the keyboard. A field entered next
/// shows the on-screen keyboard when it was a controller.
pub fn note_confirm(from_pad: bool) {
    state().confirmed_by_pad = from_pad;
}

/// Text input started or ended as the fields ask. Returns what the window's text input should
/// now be, when it changed.
pub fn sync(screen_keyboard: impl FnOnce() -> bool) -> Option<bool> {
    let mut st = state();
    let wanted = st.asked_at.is_some_and(|at| at.elapsed() < FIELD_GRACE);
    if wanted == st.active {
        return None;
    }
    st.active = wanted;
    st.queue.clear();
    st.osk = (wanted && st.confirmed_by_pad && !screen_keyboard()).then(Osk::default);
    st.echo.clear();
    Some(wanted)
}

/// Text input is on (a field is being edited and asked recently).
pub fn text_mode() -> bool {
    state().active
}

/// The on-screen keyboard, if shown.
pub fn osk() -> Option<Osk> {
    state().osk
}

/// A field that is not a menu's item says where it is drawn (its top y on the 800x600 screen),
/// each frame it is edited, so the on-screen keyboard keeps off it.
pub fn note_field_y(y: i32) {
    state().field_at = Some((Instant::now(), y));
}

/// A field says, each frame it is edited, that its text is shown as stars: the keyboard's echo
/// of it is too.
pub fn note_secret() {
    state().secret_at = Some(Instant::now());
}

/// Where the field being edited is, if it said so lately.
pub fn field_y() -> Option<i32> {
    state()
        .field_at
        .filter(|(at, _)| at.elapsed() < FIELD_GRACE)
        .map(|(_, y)| y)
}

/// What the on-screen keyboard has typed into the field, and whether to show it as stars.
pub(super) fn osk_echo() -> (Vec<u8>, bool) {
    let st = state();
    let secret = st.secret_at.is_some_and(|at| at.elapsed() < FIELD_GRACE);
    (st.echo.clone(), secret)
}

/// A character of the keyboard's was deleted.
pub fn osk_erased() {
    state().echo.pop();
}

/// What the on-screen keyboard asks of the game after a move or press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asks {
    Nothing,
    /// Backspace as the game's key code.
    Backspace,
    /// Enter: the field is done.
    Done,
    /// Escape: the field's cancel.
    Cancel,
}

/// The cursor moved, if the keyboard is shown; whether it was.
pub fn osk_step(dx: i32, dy: i32) -> bool {
    let mut st = state();
    match st.osk.as_mut() {
        Some(osk) => {
            osk.step(dx, dy);
            true
        }
        None => false,
    }
}

/// The key under the cursor pressed, if the keyboard is shown: a character goes in the queue.
pub fn osk_press() -> Option<Asks> {
    let mut st = state();
    let press = st.osk.as_mut()?.press();
    use rc2k_core::input::osk::Press;
    Some(match press {
        Press::Type(c) => {
            if st.queue.len() < QUEUE_MOST {
                st.queue.push_back(c);
                if st.echo.len() == ECHO_MOST {
                    st.echo.remove(0);
                }
                st.echo.push(c);
            }
            Asks::Nothing
        }
        Press::Backspace => Asks::Backspace,
        Press::Done => Asks::Done,
        Press::Nothing => Asks::Nothing,
    })
}

/// The keyboard closed (and the field's done or cancelled by the caller).
pub fn osk_close() {
    state().osk = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paste_is_its_first_line_without_spaces_around() {
        assert_eq!(first_line(" 203.0.113.7 \r\nhello"), "203.0.113.7");
        assert_eq!(first_line("\n"), "");
    }

    #[test]
    fn queue_and_keyboard() {
        // One test: the state is the process's.
        let t = take();
        assert!(!text_mode() && t.chars.is_empty());
        note_confirm(true);
        assert_eq!(sync(|| false), Some(true));
        assert!(osk().is_some());
        assert!(osk_step(1, 0));
        assert_eq!(osk_press(), Some(Asks::Nothing));
        // what the keyboard typed is echoed, and a deleted character leaves it
        assert_eq!(osk_echo().0, [b'2']);
        osk_erased();
        assert!(osk_echo().0.is_empty());
        // the echo keeps only the newest characters, as many as a field holds
        for _ in 0..ECHO_MOST + 5 {
            assert_eq!(osk_press(), Some(Asks::Nothing));
            let _ = take();
        }
        assert_eq!(osk_echo().0.len(), ECHO_MOST);
        while !osk_echo().0.is_empty() {
            osk_erased();
        }
        note_field_y(300);
        assert_eq!(field_y(), Some(300));
        assert!(!osk_echo().1);
        note_secret();
        assert!(osk_echo().1);
        typed_by_keyboard("a\u{3B1}\u{e7}");
        assert!(osk().is_none());
        let t = take();
        assert!(text_mode());
        assert_eq!(t.chars, [b'a', 0xE7]);
        assert!(take().chars.is_empty());
        assert_eq!(osk_press(), None);
    }
}
