//! The question the render dialog asks before a render that can make no video: there is no
//! `ffmpeg`, so the frames would be saved as numbered pictures, which is much slower and takes
//! much more room. The panel says so, says how to get `ffmpeg` on this system, and offers to save
//! the pictures anyway or to go back. Left / Right (or Up / Down) choose, Enter answers, Escape
//! goes back; a click or a tap on a button answers.

use crate::gfx::typefaces::fonts;
use crate::input::osk_draw::fill;
use crate::owners::Owners;
use crate::platform::pointer;
use crate::text::draw_text::{GameCanvas, draw_text_at};
use rc2k_core::input::scan_codes;
use rc2k_core::strings::own::id;

const SCREEN: u32 = 0x05081A;
const PANEL: u32 = 0x0C1238;
const BUTTON: u32 = 0x27347A;
const BUTTON_CHOSEN: u32 = 0xC8202A;
const MARGIN: i32 = 20;
const TEXT_UP: i32 = 12;

/// The text that says how to get `ffmpeg` on the system this program was built for.
const fn install_text() -> u32 {
    if cfg!(windows) {
        id::RENDER_INSTALL_WINDOWS
    } else if cfg!(target_os = "macos") {
        id::RENDER_INSTALL_MAC
    } else {
        id::RENDER_INSTALL_LINUX
    }
}

/// Which button is chosen.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Choice {
    Save,
    Cancel,
}

impl Choice {
    fn other(self) -> Self {
        match self {
            Self::Save => Self::Cancel,
            Self::Cancel => Self::Save,
        }
    }
}

/// The panel up until it is answered: whether the pictures are to be saved anyway (`false`: go
/// back, or the window was closed). `size` and `fps` are the render's, for the room the pictures
/// take.
pub fn ask(o: Owners<'static>, size: (u32, u32), fps: u32) -> bool {
    // Keys and pad answers from before are not answers.
    crate::input::take_key::take_key(o.input);
    crate::input::menu_pad::take_answer(o.input);
    let mut choice = Choice::Cancel;
    let mut was_down = true;
    // A tap on a button answers it (`input::touch_pages`).
    #[cfg(touch_screen)]
    let _taps = crate::input::touch_pages::InstallerPage::begin();
    loop {
        crate::shell::frame::pump_messages_now(o);
        if o.system.session.flags.quitting.is_set() {
            return false;
        }
        crate::gfx::surface::unlock_surface(o.gfx);
        let Some(locked) = crate::gfx::with_locked_surface::lock(o.gfx, o.system) else {
            return false;
        };
        let (buttons, panel) = draw(o, size, fps, choice);
        drop(locked);
        if !crate::shell::frame::show_frame_now(o) {
            return false;
        }
        crate::input::menu_pad::take_answer(o.input);
        match crate::input::take_key::take_key(o.input) {
            scan_codes::LEFT | scan_codes::RIGHT | scan_codes::UP | scan_codes::DOWN => {
                choice = choice.other();
            }
            scan_codes::ENTER | scan_codes::PAD_ENTER => return choice == Choice::Save,
            scan_codes::ESCAPE => return false,
            _ => {}
        }
        let rc2k_core::input::frame::Mouse {
            buttons: held,
            x,
            y,
        } = o.input.devices.mouse();
        let (x, y) = panel.point(x, y);
        let down = held & 1 != 0;
        let hit =
            |[l, t, w, h]: [i32; 4], x: i32, y: i32| x >= l && x < l + w && y >= t && y < t + h;
        if down && !was_down {
            for (which, place) in buttons {
                if hit(place, x, y) {
                    return which == Choice::Save;
                }
            }
        }
        was_down = down;
        #[cfg(touch_screen)]
        if let Some((tx, ty)) = crate::input::touch_pages::take_installer_tap() {
            let (tx, ty) = panel.point(tx as i32, ty as i32);
            for (which, place) in buttons {
                if hit(place, tx, ty) {
                    crate::input::touch_pages::tap_used();
                    return which == Choice::Save;
                }
            }
        }
    }
}

/// One frame of the panel; where its two buttons are (for the mouse and touch).
fn draw(
    o: Owners<'static>,
    size: (u32, u32),
    fps: u32,
    choice: Choice,
) -> ([(Choice, [i32; 4]); 2], crate::gfx::ui_scale::Panel) {
    use crate::gfx::button_hints::width_of;
    let mut canvas = GameCanvas::new(o.gfx);
    let view = crate::gfx::ui_scale::View::now(o);
    let (w, h) = (view.width, view.height);
    fill(o, [0, 0, view.screen.0, view.screen.1], SCREEN);
    let own = |n: u32| {
        rc2k_core::files::ansi::ansi_text(&crate::strings::append_string_by_id::own_text(
            o.strings, n,
        ))
    };
    let measure = |s: &str| {
        width_of(
            fonts::LIST,
            &rc2k_core::files::ansi::ansi_bytes(s),
            &mut GameCanvas::new(o.gfx),
        )
    };
    let compact = h < 560;
    let line_h = if compact { 26 } else { 30 };
    let button_h = if pointer::is_touch() && !compact {
        56
    } else if compact {
        26
    } else {
        32
    };
    let panel_w = (w - 40).min(720);
    let inner = panel_w - 2 * MARGIN;
    let megabytes = rc2k_core::race::render_pictures::picture_megabytes_per_second(size, fps);
    let question = own(id::RENDER_PICTURES_ASK).replace("{}", &megabytes.to_string());
    let how = own(install_text());
    let title = rc2k_core::fatal::wrap_lines(&own(id::RENDER_PICTURES_TITLE), inner, &measure);
    let mut lines = rc2k_core::fatal::wrap_lines(&question, inner, &measure);
    lines.push(String::new());
    lines.extend(rc2k_core::fatal::wrap_lines(&how, inner, &measure));
    let keys = rc2k_core::fatal::wrap_lines(&own(id::RENDER_KEYS), inner, &measure);
    let panel_h = (MARGIN * 2
        + line_h * (title.len() as i32 + 1)
        + line_h * lines.len() as i32
        + line_h / 2
        + button_h
        + line_h / 2
        + line_h * keys.len() as i32)
        .min(h - 10);
    let panel = view.panel(panel_w, panel_h);
    let (left, top) = panel.origin();
    fill(o, [left, top, panel_w, panel_h], PANEL);
    let put = |text: &str, x: i32, y: i32, canvas: &mut GameCanvas| {
        let mut bytes = rc2k_core::files::ansi::ansi_bytes(text);
        bytes.push(0);
        let _ = draw_text_at(fonts::LIST, &bytes[..], x, y - TEXT_UP, canvas);
    };
    let mut y = top + MARGIN;
    for line in &title {
        put(line, left + MARGIN, y + line_h / 2, &mut canvas);
        y += line_h;
    }
    y += line_h;
    for line in &lines {
        put(line, left + MARGIN, y + line_h / 2, &mut canvas);
        y += line_h;
    }
    y += line_h / 2;
    let gap = pointer::by_style(10, 24);
    let half = (inner - gap) / 2;
    let mut places = [(Choice::Save, [0; 4]); 2];
    for (n, (which, label)) in [
        (Choice::Save, id::RENDER_PICTURES_SAVE),
        (Choice::Cancel, id::RENDER_CANCEL),
    ]
    .into_iter()
    .enumerate()
    {
        let x = left + MARGIN + n as i32 * (half + gap);
        let place = [x, y, half, button_h];
        fill(
            o,
            place,
            if choice == which {
                BUTTON_CHOSEN
            } else {
                BUTTON
            },
        );
        let text = own(label);
        put(
            &text,
            x + (half - measure(&text)) / 2,
            y + button_h / 2,
            &mut canvas,
        );
        places[n] = (which, place);
    }
    y += button_h + line_h / 2;
    for line in &keys {
        put(
            line,
            left + (panel_w - measure(line)) / 2,
            y + line_h / 2,
            &mut canvas,
        );
        y += line_h;
    }
    panel.finish(o, SCREEN);
    (places, panel)
}
