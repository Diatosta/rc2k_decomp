//! The error dialog: what the player sees where the program used to end with nothing but a
//! line in `rc2k.log` (or a bare message box). A panel with the message and the ways on, drawn
//! with the game's own fonts on a plain screen, answered with the keyboard or the pad
//! (Up / Down choose, Enter confirms, Escape takes the last way).
//!
//! - `fatal` ends the program through it: the message, "Quit", the log kept.
//! - `working` tells the player of something that takes a moment, in the same panel with no way on.
//! - `notice` tells the player of a trouble the game has recovered from, and goes on after
//!   Enter. A notice raised before the window exists (the options file's) waits in a queue for
//!   `show_pending`, which the main loop runs once the screen is there.
//!
//! The dialog runs on the game's thread only, once the owners are published (`publish`); on any
//! other thread, before that, with `RC2K_NO_ERROR_DIALOG` set (the unattended checks; a `remote` test build needs
//! `RC2K_ERROR_DIALOG` to show it), or
//! when the window has been closed, nothing is drawn and the caller carries on as before.

pub(crate) mod recover;

use crate::gfx::typefaces::fonts;
use crate::owners::Owners;
use crate::platform::pointer;
use crate::text::draw_text::{GameCanvas, draw_text_at};
use rc2k_core::input::scan_codes;
use std::cell::Cell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// What the player chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Quit,
    Continue,
    MainMenu,
    Yes,
    No,
}

thread_local! {
    /// The owners, on the game's thread.
    #[cfg_attr(
        target_os = "android",
        allow(
            clippy::missing_const_for_thread_local,
            reason = "clippy reports an initializer that is already const when building for Android"
        )
    )]
    static OWNERS: Cell<Option<Owners<'static>>> = const { Cell::new(None) };
}

/// Notices raised before there was a window to show them in.
static PENDING: Mutex<Vec<Queued>> = Mutex::new(Vec::new());

/// A notice waiting for a screen: its text, or (from a thread that has no language to hand)
/// an own text and what goes in it, put together when it is shown.
enum Queued {
    Text(String),
    Own { id: u32, with: String },
}
/// Whether `PENDING` holds something (read each menu frame).
static WAITING: AtomicBool = AtomicBool::new(false);
/// A dialog is up: an error inside it must not open another.
static SHOWING: AtomicBool = AtomicBool::new(false);

/// Called once on the game's thread: the dialog may be drawn from here on.
pub(super) fn publish(o: Owners<'static>) {
    OWNERS.with(|owners| owners.set(Some(o)));
}

/// Whether the environment asks for no dialogs (unattended runs wait for no key).
fn disabled() -> bool {
    // The test builds (`remote`) are driven by scripts that wait for no key: they show it only
    // when asked to.
    std::env::var_os("RC2K_NO_ERROR_DIALOG").is_some()
        || (crate::remote::BUILT && std::env::var_os("RC2K_ERROR_DIALOG").is_none())
}

/// The owners if a dialog can be shown now.
fn ready() -> Option<Owners<'static>> {
    if disabled() || cfg!(test) {
        return None;
    }
    let o = OWNERS.with(Cell::get)?;
    (!o.system.session.flags.quitting.is_set()).then_some(o)
}

/// The own text `id` in the language in use, as text.
fn own(o: Owners<'static>, id: u32) -> String {
    rc2k_core::files::ansi::ansi_text(&crate::strings::append_string_by_id::own_text(
        o.strings, id,
    ))
}

/// The notice text for `id` with its "{}" replaced by `with`, in the language in use.
pub(super) fn text_with(id: u32, with: &str) -> String {
    let template = match OWNERS.with(Cell::get) {
        Some(o) => own(o, id),
        None => rc2k_core::files::ansi::ansi_text(
            rc2k_core::strings::own::text(id, None).unwrap_or_default(),
        ),
    };
    template.replace("{}", with)
}

/// A notice for the player: logged now; shown at once when a window is there, else when
/// `show_pending` runs.
pub fn notice(text: &str) {
    crate::program_log::log(&format!("notice: {text}"));
    let shown =
        ready().is_some_and(|o| show(o, DIALOG_NOTICE, text, &[Way::Continue], 0, 0).is_some());
    if !shown {
        queue(text);
    }
}

/// `notice` of the own text `id` in the language in use, its "{}" replaced by `with`.
pub fn notice_with(id: u32, with: &str) {
    notice(&text_with(id, with));
}

/// The panel with the own text `id` in the language in use and no way on, drawn once, for work
/// that takes a moment (the page the player was on is drawn again afterwards), with `more` (a line
/// that names the mods whose edits the work includes, or none) under the text. Nothing is drawn
/// where no dialog can be (`ready`) or another is up; the work goes on all the same.
pub fn working_with(id: u32, more: &str) {
    let Some(o) = ready() else { return };
    if SHOWING.swap(true, Ordering::SeqCst) {
        return;
    }
    crate::shell::frame::pump_messages_now(o);
    crate::gfx::surface::unlock_surface(o.gfx);
    if let Some(locked) = crate::gfx::with_locked_surface::lock(o.gfx, o.system) {
        let title = own(o, DIALOG_NOTICE);
        draw(o, &title, &own(o, id), more, "", &[], 0);
        drop(locked);
        crate::shell::frame::show_frame_now(o);
    }
    SHOWING.store(false, Ordering::SeqCst);
}

/// `notice_with`, once for each `key` in the run.
pub fn notice_with_once(key: &str, id: u32, with: &str) {
    notice_once(key, &text_with(id, with));
}

/// A notice that waits for the next menu frame, where a panel over a running race would stall
/// it (a network race's), from a thread that is not the game's: the text is made in the language in
/// use when the notice is shown, not here.
pub(super) fn notice_own_later(key: &str, id: u32, with: &str) {
    if first_time(key) {
        crate::program_log::log(&format!("notice: {}", text_with(id, with)));
        queue_item(Queued::Own {
            id,
            with: with.to_string(),
        });
    }
}

/// `notice_own_later` for a notice that is wanted every time it happens (not once for the run).
pub(super) fn notice_own_each_time(id: u32, with: &str) {
    crate::program_log::log(&format!("notice: {}", text_with(id, with)));
    queue_item(Queued::Own {
        id,
        with: with.to_string(),
    });
}

/// `notice_once` for a thread that is not the game's (the audio thread's): the notice waits for
/// the game's thread to show it, in the language in use.
pub(super) fn notice_own_once(key: &str, id: u32, with: &str) {
    if OWNERS.with(Cell::get).is_some() {
        notice_once(key, &text_with(id, with));
    } else {
        notice_own_later(key, id, with);
    }
}

fn queue(text: &str) {
    queue_item(Queued::Text(text.to_string()));
}

fn queue_item(item: Queued) {
    if !cfg!(test) {
        PENDING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(item);
        WAITING.store(true, Ordering::SeqCst);
    }
}

/// Whether `key` is new in this run.
fn first_time(key: &str) -> bool {
    static TOLD: Mutex<std::collections::BTreeSet<String>> =
        Mutex::new(std::collections::BTreeSet::new());
    TOLD.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(key.to_string())
}

/// The player told that the picture `label` names (a mod's) cannot be held, and why: once for a
/// picture, and for one mod only as many notices as `picture_loss` allows, then one that says
/// the rest are in the log. From any thread.
pub(super) fn notice_picture_lost(label: &str, reason: &str) {
    use rc2k_core::gfx::picture_loss::{self, Telling, Told};
    static TOLD: Mutex<Told> = Mutex::new(Told::new());
    if !first_time(label) {
        return;
    }
    let mod_id = picture_loss::mod_of(label);
    let telling = TOLD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .next(mod_id);
    let with = match telling {
        Telling::Picture => picture_loss::detail(label, reason),
        Telling::Rest => picture_loss::detail(mod_id, picture_loss::REST_IN_LOG),
        Telling::LogOnly => {
            crate::program_log::log(&format!(
                "notice (not shown, the mod has had its notices): {}",
                picture_loss::detail(label, reason)
            ));
            return;
        }
    };
    let id = rc2k_core::strings::own::id::MOD_PICTURE_LOST;
    if OWNERS.with(Cell::get).is_some() {
        notice(&text_with(id, &with));
    } else {
        notice_own_each_time(id, &with);
    }
}

/// `notice`, once for each `key` in the run: a file that fails every time it is asked for (a
/// picture of the menus) tells the player once.
pub(super) fn notice_once(key: &str, text: &str) {
    if first_time(key) {
        notice(text);
    }
}

/// The last part of a path (either kind of slash), as text.
pub fn file_name(path: &[u8]) -> String {
    let name = path
        .rsplit(|&b| b == b'\\' || b == b'/')
        .next()
        .unwrap_or(path);
    rc2k_core::files::ansi::ansi_text(name)
}

/// The notices that waited for a window, shown now.
pub(super) fn show_pending() {
    if !WAITING.load(Ordering::SeqCst) {
        return;
    }
    // Only the game's thread shows them, once the screen is there.
    let Some(o) = ready() else {
        return;
    };
    WAITING.store(false, Ordering::SeqCst);
    let waiting = std::mem::take(
        &mut *PENDING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    );
    for item in waiting {
        let text = match item {
            Queued::Text(text) => text,
            Queued::Own { id, with } => text_with(id, &with),
        };
        let _ = show(o, DIALOG_NOTICE, &text, &[Way::Continue], 0, 0);
    }
}

/// An error that ends the program: shown with "Quit" when the dialog can be, and returns after
/// the player has answered. The caller ends the program as it did before.
pub fn fatal(text: &str) {
    if let Some(o) = ready()
        && show(o, DIALOG_ERROR, text, &[Way::Quit], 0, 0).is_none()
        && !text.is_empty()
    {
        // Too early for the game's fonts or the screen: the system's own box says it.
        crate::platform::os::message_box(
            crate::platform::os::Icon::Warning,
            b"Rally Championship",
            &rc2k_core::files::ansi::ansi_bytes(text),
        );
    }
}

/// A question with Yes and No, shown with its own title, No chosen to begin with and also
/// what Escape and a closed window answer. Yes cannot be chosen for `hold_secs` seconds from
/// the question's appearing: it is shown dimmed with the seconds left, and the keys pass it
/// over. True only for a Yes. No for a screen that cannot
/// show the dialog (nothing is asked, so nothing is done).
pub(crate) fn ask_yes(title_id: u32, question_id: u32, hold_secs: u32) -> bool {
    let Some(o) = ready() else {
        crate::program_log::log("error_dialog: a question could not be shown: no");
        return false;
    };
    ask_yes_text(title_id, &own(o, question_id), hold_secs)
}

/// `ask_yes` with the question's text made by the caller.
pub fn ask_yes_text(title_id: u32, text: &str, hold_secs: u32) -> bool {
    let Some(o) = ready() else {
        crate::program_log::log(&format!("question: {text}"));
        crate::program_log::log("error_dialog: a question could not be shown: no");
        return false;
    };
    crate::program_log::log(&format!("question: {text}"));
    let answer = show(o, title_id, text, &[Way::Yes, Way::No], 1, hold_secs) == Some(Way::Yes);
    crate::program_log::log(&format!(
        "question: answered {}",
        if answer { "yes" } else { "no" }
    ));
    answer
}

/// A trouble the game goes back to the main menu from: shown with "Main menu" and "Quit".
/// True when the player chose to go on at the main menu (also where no dialog can be shown:
/// an unattended run goes on).
pub(super) fn ask_back(text: &str) -> bool {
    crate::program_log::log(&format!("error: {text}"));
    // The trouble's own words are the program's (English); the lead-in is in the language in use.
    let shown = text_with(rc2k_core::strings::own::id::BACK_TO_MENU, text);
    ready().and_then(|o| show(o, DIALOG_NOTICE, &shown, &[Way::MainMenu, Way::Quit], 0, 0))
        != Some(Way::Quit)
}

const DIALOG_ERROR: u32 = rc2k_core::strings::own::id::DIALOG_ERROR;
const DIALOG_NOTICE: u32 = rc2k_core::strings::own::id::DIALOG_NOTICE;

/// Colours (0xRRGGBB): the plain screen, the panel, a way on and the one chosen.
const SCREEN: u32 = 0x05081A;
const PANEL: u32 = 0x0C1238;
const WAY: u32 = 0x27347A;
const WAY_CHOSEN: u32 = 0xC8202A;
/// A way that cannot be chosen yet.
const WAY_HELD: u32 = 0x3A3C46;

const MARGIN: i32 = 20;
const LINE_H: i32 = 30;
/// A way's row: its button's height and the row's pitch. On a touch screen the buttons are
/// taller (1.6 lines) with a gap of half a button between them, so a finger does not hit the
/// next one.
const WAY_BUTTON_H: pointer::ByStyle = pointer::ByStyle::new(34, 48);
const WAY_H: pointer::ByStyle = pointer::ByStyle::new(40, 72);
const _: () = assert!(
    WAY_BUTTON_H.touch * 2 >= LINE_H * 3
        && (WAY_H.touch - WAY_BUTTON_H.touch) * 2 >= WAY_BUTTON_H.touch
);
/// The font's own top offset puts its letters a little below the y they are given.
const TEXT_UP: i32 = 12;

/// The answer a key gives with `ways` and `chosen`: (the way chosen, the way confirmed).
fn after_key(key: u8, chosen: usize, ways: &[Way]) -> (usize, Option<Way>) {
    match key {
        scan_codes::UP => (chosen.saturating_sub(1), None),
        scan_codes::DOWN => ((chosen + 1).min(ways.len() - 1), None),
        scan_codes::ENTER | scan_codes::PAD_ENTER => (chosen, Some(ways[chosen])),
        scan_codes::ESCAPE => (chosen, ways.last().copied()),
        _ => (chosen, None),
    }
}

fn way_text(o: Owners<'static>, way: Way) -> String {
    use rc2k_core::strings::own::id;
    own(
        o,
        match way {
            Way::Quit => id::DIALOG_QUIT,
            Way::Continue => id::DIALOG_CONTINUE,
            Way::MainMenu => id::DIALOG_MENU,
            Way::Yes => id::DIALOG_YES,
            Way::No => id::DIALOG_NO,
        },
    )
}

/// The dialog up until a way is confirmed. `ways` is not empty.
/// The way chosen; none when there was no screen to draw on yet.
fn show(
    o: Owners<'static>,
    title_id: u32,
    message: &str,
    ways: &[Way],
    chosen: usize,
    hold_secs: u32,
) -> Option<Way> {
    if SHOWING.swap(true, Ordering::SeqCst) {
        // Another dialog is up: the way chosen to begin with (never a Yes that nobody gave).
        return Some(ways[chosen]);
    }
    let answer = run(o, title_id, message, ways, chosen, hold_secs);
    SHOWING.store(false, Ordering::SeqCst);
    answer
}

fn run(
    o: Owners<'static>,
    title_id: u32,
    message: &str,
    ways: &[Way],
    first: usize,
    hold_secs: u32,
) -> Option<Way> {
    let title = own(o, title_id);
    let log_line = if title_id == DIALOG_ERROR {
        own(o, rc2k_core::strings::own::id::DIALOG_LOG)
    } else {
        String::new()
    };
    let keys_line = own(
        o,
        if pointer::is_touch() {
            rc2k_core::strings::own::id::DIALOG_KEYS_TOUCH
        } else {
            rc2k_core::strings::own::id::DIALOG_KEYS
        },
    );
    let base: Vec<String> = ways.iter().map(|&w| way_text(o, w)).collect();
    // A Yes held back is open from `hold_secs` seconds after the dialog is first drawn.
    let started = std::time::Instant::now();
    let hold = std::time::Duration::from_secs(u64::from(hold_secs));
    // Keys and pad answers from before are not answers.
    crate::input::take_key::take_key(o.input);
    crate::input::menu_pad::take_answer(o.input);
    crate::input::typed_text::osk_close();
    // A tap on the dialog is for its ways (`input::touch_pages`).
    #[cfg(touch_screen)]
    let _taps = crate::input::touch_pages::InstallerPage::begin();
    #[cfg(touch_screen)]
    let _ = crate::input::touch_pages::take_installer_tap();
    let mut chosen = first;
    let mut drawn = false;
    // What the player is given when the window closes or the screen goes: the last way.
    let gone = |drawn: bool| drawn.then(|| ways[ways.len() - 1]);
    loop {
        crate::shell::frame::pump_messages_now(o);
        if o.system.session.flags.quitting.is_set() {
            return gone(drawn);
        }
        crate::gfx::surface::unlock_surface(o.gfx);
        let Some(locked) = crate::gfx::with_locked_surface::lock(o.gfx, o.system) else {
            return gone(drawn);
        };
        let left = hold.saturating_sub(started.elapsed());
        let held: Vec<bool> = ways
            .iter()
            .map(|&w| w == Way::Yes && !left.is_zero())
            .collect();
        // Each way's label and whether it is held back (a held one shows the seconds left).
        let labels: Vec<(String, bool)> = base
            .iter()
            .zip(&held)
            .map(|(label, &held)| {
                let text = if held {
                    format!("{label} ({})", left.as_secs_f32().ceil() as u32)
                } else {
                    label.clone()
                };
                (text, held)
            })
            .collect();
        let (text_drawn, drawn_rects, panel) =
            draw(o, &title, message, &log_line, &keys_line, &labels, chosen);
        drop(locked);
        if !text_drawn && !drawn {
            return None;
        }
        drawn = true;
        if !crate::shell::frame::show_frame_now(o) {
            return gone(drawn);
        }
        crate::input::menu_pad::take_answer(o.input);
        let key = crate::input::take_key::take_key(o.input);
        #[cfg(touch_screen)]
        if let Some((x, y)) = crate::input::touch_pages::take_installer_tap()
            // The tap, like the mouse, where the panel was laid out.
            && let (x, y) = panel.point(x as i32, y as i32)
            && let Some(way) = tapped_way(&drawn_rects, &held, ways, x as f32, y as f32)
        {
            crate::input::touch_pages::tap_used();
            return Some(way);
        }
        #[cfg(not(touch_screen))]
        let _ = (drawn_rects, panel);
        let (now, done) = after_key(key, chosen, ways);
        // A way held back is passed over.
        if !held[now] {
            chosen = now;
        }
        if let Some(way) = done {
            return Some(way);
        }
    }
}

fn draw(
    o: Owners<'static>,
    title: &str,
    message: &str,
    log_line: &str,
    keys_line: &str,
    labels: &[(String, bool)],
    chosen: usize,
) -> (bool, Vec<[i32; 4]>, crate::gfx::ui_scale::Panel) {
    use crate::gfx::button_hints::width_of;
    use crate::input::osk_draw::fill;
    let mut canvas = GameCanvas::new(o.gfx);
    // Laid out on the virtual screen, enlarged to the real one at the end.
    let view = crate::gfx::ui_scale::View::now(o);
    let (w, h) = (view.width, view.height);
    // The background at the real size, the panel on the virtual screen.
    fill(o, [0, 0, view.screen.0, view.screen.1], SCREEN);
    let panel_w = (w - 40).min(720);
    // A canvas is only a handle on the game's fonts: one for each measure.
    let measure = |s: &str| {
        width_of(
            fonts::LIST,
            &rc2k_core::files::ansi::ansi_bytes(s),
            &mut GameCanvas::new(o.gfx),
        )
    };
    let inner = panel_w - 2 * MARGIN;
    let body: Vec<String> = {
        let mut lines = Vec::new();
        for part in [message, log_line] {
            if part.is_empty() {
                continue;
            }
            lines.extend(rc2k_core::fatal::wrap_lines(part, inner, &measure));
            lines.push(String::new());
        }
        lines
    };
    let (way_button_h, way_h) = (WAY_BUTTON_H.get(), WAY_H.get());
    let panel_h = (MARGIN
        + LINE_H * 2
        + body.len() as i32 * LINE_H
        + labels.len() as i32 * way_h
        + LINE_H
        + MARGIN)
        .min(h - 20);
    let panel = view.panel(panel_w, panel_h);
    let (left, top) = panel.origin();
    fill(o, [left, top, panel_w, panel_h], PANEL);
    let all_drawn = Cell::new(true);
    let put = |text: &str, x: i32, y: i32, canvas: &mut GameCanvas| {
        let mut bytes = rc2k_core::files::ansi::ansi_bytes(text);
        bytes.push(0);
        if draw_text_at(fonts::LIST, &bytes[..], x, y - TEXT_UP, canvas).is_err() {
            // The fonts are not built yet (a start-up that failed early).
            all_drawn.set(false);
        }
    };
    let mut y = top + MARGIN;
    put(title, left + MARGIN, y + LINE_H / 2, &mut canvas);
    y += LINE_H * 2;
    for line in &body {
        if y + LINE_H > top + panel_h - labels.len() as i32 * way_h - LINE_H {
            break;
        }
        put(line, left + MARGIN, y + LINE_H / 2, &mut canvas);
        y += LINE_H;
    }
    let mut y = top + panel_h - MARGIN - LINE_H - labels.len() as i32 * way_h;
    let mut rects = Vec::new();
    for (n, (label, held)) in labels.iter().enumerate() {
        let colour = if *held {
            WAY_HELD
        } else if n == chosen {
            WAY_CHOSEN
        } else {
            WAY
        };
        let rect = [left + MARGIN, y, inner, way_button_h];
        rects.push(rect);
        fill(o, rect, colour);
        let x = left + (panel_w - measure(label)) / 2;
        put(label, x, y + way_button_h / 2, &mut canvas);
        y += way_h;
    }
    let x = left + (panel_w - measure(keys_line)) / 2;
    put(
        keys_line,
        x,
        top + panel_h - MARGIN - LINE_H / 2,
        &mut canvas,
    );
    panel.finish(o, SCREEN);
    (all_drawn.get(), rects, panel)
}

/// The way a tap at (`x`, `y`) in the frame's pixels lands on, if it can be chosen: a held way
/// (a Yes not yet open) and anything outside the ways' rectangles answer nothing.
#[cfg(any(touch_screen, test))]
fn tapped_way(rects: &[[i32; 4]], held: &[bool], ways: &[Way], x: f32, y: f32) -> Option<Way> {
    rects.iter().enumerate().find_map(|(n, r)| {
        let inside = x >= r[0] as f32
            && x < (r[0] + r[2]) as f32
            && y >= r[1] as f32
            && y < (r[1] + r[3]) as f32;
        (inside && !held[n]).then(|| ways[n])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_move_confirm_and_leave() {
        let ways = [Way::Continue, Way::Quit];
        assert_eq!(after_key(scan_codes::DOWN, 0, &ways), (1, None));
        assert_eq!(after_key(scan_codes::DOWN, 1, &ways), (1, None));
        assert_eq!(after_key(scan_codes::UP, 0, &ways), (0, None));
        assert_eq!(after_key(scan_codes::ENTER, 1, &ways), (1, Some(Way::Quit)));
        assert_eq!(
            after_key(scan_codes::ESCAPE, 0, &ways),
            (0, Some(Way::Quit))
        );
        assert_eq!(after_key(0, 0, &ways), (0, None));
        assert_eq!(
            after_key(scan_codes::PAD_ENTER, 0, &[Way::Quit]),
            (0, Some(Way::Quit))
        );
    }

    #[test]
    fn taps_answer_only_on_open_ways() {
        let rects = [[10, 10, 100, 30], [10, 50, 100, 30]];
        let ways = [Way::Yes, Way::No];
        assert_eq!(
            tapped_way(&rects, &[false, false], &ways, 20.0, 20.0),
            Some(Way::Yes)
        );
        assert_eq!(tapped_way(&rects, &[true, false], &ways, 20.0, 20.0), None);
        assert_eq!(
            tapped_way(&rects, &[true, false], &ways, 20.0, 60.0),
            Some(Way::No)
        );
        assert_eq!(tapped_way(&rects, &[false, false], &ways, 5.0, 20.0), None);
        assert_eq!(tapped_way(&rects, &[false, false], &ways, 20.0, 45.0), None);
    }

    #[test]
    fn nothing_is_shown_without_a_window() {
        notice("a notice in a test");
        working_with(rc2k_core::strings::own::id::STAGE_PAGE_BUILDING, "");
        fatal("an error in a test");
        assert!(PENDING.lock().unwrap().is_empty());
    }
}
