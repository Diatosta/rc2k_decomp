//! What the editor says: the status line's history (the Messages window), the full text of a cut
//! line on hover, and a refusal shown where the player is looking: beside the mouse for a few
//! seconds, with the place it is about ringed in the view.

use super::layout::Frame;
use super::panel::Screen;
use super::state::Editor;
use crate::platform::ffi::imgui::ui::{Condition, Ui, WindowFlags};
use rc2k_core::stage_edit::image::Point;
use rc2k_core::stage_edit::message_log::MessageLog;
use rc2k_core::stage_edit::trouble::Where;
use std::time::{Duration, Instant};

/// How long a refusal stays beside the mouse, and the last part of it in which it fades.
const TOAST: Duration = Duration::from_secs(4);
const FADE: f32 = 1.0;
/// Where the toast stands from the mouse, in font sizes, and the widest it is, in font sizes.
const TOAST_OFFSET: [f32; 2] = [1.2, 1.6];
const TOAST_WIDTH: f32 = 26.0;
const REFUSED: [f32; 4] = [1.0, 0.45, 0.4, 1.0];
const TOAST_FILL: [f32; 4] = [0.25, 0.04, 0.04, 0.92];
const RING: [f32; 4] = [1.0, 0.2, 0.2, 1.0];
const TIME: [f32; 4] = [0.6, 0.6, 0.6, 1.0];
const MESSAGE: [f32; 4] = [0.75, 0.95, 0.8, 1.0];

/// A refusal just made, shown beside the mouse.
pub(super) struct Toast {
    text: String,
    at: Instant,
}

/// The editor's saying: the history and the refusal on show.
#[derive(Default)]
pub(super) struct Status {
    pub log: MessageLog,
    /// The Messages window is open.
    pub window: bool,
    pub toast: Option<Toast>,
    /// The places the refusal on show is about (ringed in the view while it shows).
    pub rings: Vec<Point>,
    /// The place on a road line the last refusal is about.
    pub place: Option<Where>,
    /// How many refusals there have been (a step that may refuse sees whether it did).
    pub refusals: u32,
}

/// The local time of day.
fn clock() -> [u8; 3] {
    let t = crate::platform::os::local_time();
    [t.hour as u8, t.minute as u8, t.second as u8]
}

impl Status {
    /// An attempt that did not happen.
    pub fn refused(&mut self, why: &str, place: Option<Where>) {
        self.log.push_at(clock(), why, true, place);
        self.place = place;
        self.log.saw(why);
        self.toast = Some(Toast {
            text: why.to_owned(),
            at: Instant::now(),
        });
        self.rings.clear();
        self.refusals += 1;
    }

    /// A warning of a build: the build was made, and the history keeps what may be wrong with the
    /// place it is at (its entry shows the place again).
    pub fn warned(&mut self, text: &str, place: Where) {
        self.log
            .push_at(clock(), &format!("Warning: {text}"), false, Some(place));
    }

    /// A line that is for the history and not for the status line (what the editor did by itself).
    pub fn noted(&mut self, text: &str) {
        self.log.push(clock(), text, false);
    }
}

/// Keeps the status line's text when it changed, once a frame.
pub(super) fn track(editor: &mut Editor) {
    let line = editor.message.clone();
    editor.status.log.track(clock(), &line);
}

/// The refusal that just was is about these places: they are ringed in the view.
pub(super) fn ring(editor: &mut Editor, places: Vec<Point>) {
    editor.status.rings = places;
}

/// The rings round the places the refusal on show is about, while it shows.
pub(super) fn draw_rings(ui: &Ui, screen: &Screen, editor: &Editor) {
    let Some(toast) = &editor.status.toast else {
        return;
    };
    let fade = fade_of(toast);
    if fade <= 0.0 || editor.status.rings.is_empty() {
        return;
    }
    // Under the windows: a ring is not to cover what is written on them.
    let list = ui.get_background_draw_list();
    let r = ui.current_font_size() * 0.9;
    let colour = [RING[0], RING[1], RING[2], fade];
    for &place in &editor.status.rings {
        if let Some(at) = screen.on_window(place) {
            list.add_circle(at, r, colour)
                .thickness(ui.current_font_size() * 0.18)
                .build();
        }
    }
}

fn fade_of(toast: &Toast) -> f32 {
    let left = TOAST.as_secs_f32() - toast.at.elapsed().as_secs_f32();
    (left / FADE).min(1.0)
}

/// The refusal beside the mouse, for a few seconds.
pub(super) fn draw_toast(ui: &Ui, editor: &mut Editor) {
    let Some(toast) = &editor.status.toast else {
        return;
    };
    let fade = fade_of(toast);
    if fade <= 0.0 {
        editor.status.toast = None;
        editor.status.rings.clear();
        return;
    }
    // A refusal about a place is ringed there, and it is in the status line and the panel: the box
    // at the mouse is for the one that has no place.
    if !editor.status.rings.is_empty() || editor.status.place.is_some() {
        return;
    }
    let size = ui.current_font_size();
    let mouse = ui.mouse_pos();
    let [width, height] = ui.io().display_size();
    let lines = wrap(ui, &toast.text, size * TOAST_WIDTH);
    let wide = lines
        .iter()
        .map(|l| ui.calc_text_size(l)[0])
        .fold(0.0_f32, f32::max);
    let line_height = ui.text_line_height();
    let high = line_height * lines.len() as f32 + size * 0.8;
    let mut at = [
        mouse[0] + size * TOAST_OFFSET[0],
        mouse[1] + size * TOAST_OFFSET[1],
    ];
    // Kept inside the display.
    at[0] = at[0].min(width - wide - size).max(0.0);
    if at[1] + high > height {
        at[1] = (mouse[1] - high - size * 0.5).max(0.0);
    }
    let list = ui.get_foreground_draw_list();
    let tint = |c: [f32; 4]| [c[0], c[1], c[2], c[3] * fade];
    list.add_rect(
        at,
        [at[0] + wide + size * 0.8, at[1] + high],
        tint(TOAST_FILL),
    )
    .filled(true)
    .rounding(size * 0.3)
    .build();
    list.add_rect(at, [at[0] + wide + size * 0.8, at[1] + high], tint(REFUSED))
        .rounding(size * 0.3)
        .build();
    for (n, line) in lines.iter().enumerate() {
        list.add_text(
            [
                at[0] + size * 0.4,
                at[1] + size * 0.4 + line_height * n as f32,
            ],
            tint(REFUSED),
            line,
        );
    }
}

/// `text` word-wrapped to `wide` pixels (a draw list has no wrapping of its own).
pub(super) fn wrap(ui: &Ui, text: &str, wide: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let tried = if line.is_empty() {
            word.to_owned()
        } else {
            format!("{line} {word}")
        };
        if !line.is_empty() && ui.calc_text_size(&tried)[0] > wide {
            lines.push(std::mem::replace(&mut line, word.to_owned()));
        } else {
            line = tried;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// The Messages window: the last messages, newest first, each with its time; refusals in red.
pub(super) fn window(ui: &Ui, editor: &mut Editor, frame: &Frame, refit: bool) {
    if !editor.status.window {
        return;
    }
    let when = if refit {
        Condition::Always
    } else {
        Condition::Appearing
    };
    let mut open = true;
    let size = [
        (frame.width * 0.5).min(frame.scale * 720.0),
        frame.height * 0.4,
    ];
    let (first_at, first_size) = frame.first_of(
        "messages",
        [
            frame.width * 0.25,
            frame.height - size[1] - frame.scale * 70.0,
        ],
        size,
    );
    let (at, put) = frame.place(&editor.panels.messages_at, ui, first_at, when);
    let (size, grown) = frame.sized(&editor.panels.messages_at, first_size, when);
    let drawn = ui
        .window("Messages##edit_messages")
        .opened(&mut open)
        .flags(WindowFlags::NO_SAVED_SETTINGS | editor.panels.messages_at.flags())
        .size(size, grown)
        .position(at, put)
        .build(|| {
            editor.panels.messages_at.track(ui);
            ui.text_disabled(format!(
                "The last {} things the editor said, newest first.",
                editor.status.log.len()
            ));
            ui.separator();
            let _wrap = ui.push_text_wrap_pos(0.0);
            let mut again = None;
            for (n, entry) in editor.status.log.newest_first().enumerate() {
                let _id = ui.push_id(n as i32);
                ui.text_colored(TIME, entry.time());
                ui.same_line();
                let colour = if entry.refused { REFUSED } else { MESSAGE };
                ui.text_colored(colour, &entry.text);
                // A refusal about a place on a road line: its place is shown again from here.
                if let Some(place) = entry.place {
                    ui.same_line();
                    if ui.small_button("Show the problem") {
                        again = Some(place);
                    }
                }
            }
            if let Some(place) = again {
                super::problem_spot::show_again(editor, place);
            }
        });
    editor.panels.messages_at.collapsed = drawn.is_none();
    if !open {
        editor.status.window = false;
    }
}
