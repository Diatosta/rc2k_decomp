//! The first-run tour: three small notes (fly the camera, pick a face, save), one at a time, each
//! beside the control it is about with a line to it. Shown the first time an editor opens; the
//! player goes on, closes it for now or asks for it not to come again (kept in the interface
//! settings). Help's "Show the tour again" brings it back. The state and the words are
//! `rc2k_core::stage_edit::tour`.

use super::layout::Frame;
use super::state::Editor;
use crate::platform::ffi::imgui::ui::{Condition, StyleColor, Ui, WindowFlags};
use rc2k_core::stage_edit::tour::{Answer, Outcome, Step, Tour};
use rc2k_core::stage_edit::ui_scale::UiSettings;
use std::sync::atomic::{AtomicBool, Ordering};

/// The note's width, in font heights.
const NOTE_EMS: f32 = 22.0;
/// The colour of the line from a note to the control, and of the note's rim.
const POINTER: [f32; 4] = [1.0, 0.8, 0.3, 1.0];

/// An editor has been opened since the program started: the tour is offered once a run, not at
/// each stage that is opened (and reopened by a change of the stage's look).
static OFFERED: AtomicBool = AtomicBool::new(false);

/// The places of the controls the notes point at, as the last frame drew them (the display's
/// pixels, the corners).
#[derive(Clone, Copy, Debug, Default)]
pub struct Anchors {
    /// The shelf's Save button.
    pub save: Option<([f32; 2], [f32; 2])>,
    /// The Item panel.
    pub item: Option<([f32; 2], [f32; 2])>,
}

/// The tour's state in the editor.
pub struct State {
    tour: Tour,
    pub(super) anchors: Anchors,
}

impl State {
    /// The tour of an editor just opened: shown unless the settings say it was seen or an editor was
    /// opened before in this run.
    pub fn opened(seen: bool) -> Self {
        let again = OFFERED.swap(true, Ordering::Relaxed);
        Self {
            tour: Tour::opened(seen || again),
            anchors: Anchors::default(),
        }
    }

    /// Help's button: the tour from its first note.
    pub(super) fn restart(&mut self) {
        self.tour.restart();
    }

    /// The note shown, if any.
    #[cfg(feature = "remote")]
    pub(super) fn step(&self) -> Option<Step> {
        self.tour.step()
    }
}

/// The corners of the item just drawn, for a note to point at.
pub(super) fn corners_of_item(ui: &Ui) -> ([f32; 2], [f32; 2]) {
    (ui.item_rect_min(), ui.item_rect_max())
}

/// The tour's note, if one is shown: a small window beside the control it is about, and the line.
pub(super) fn window(ui: &Ui, editor: &mut Editor, frame: &Frame) {
    let Some(step) = editor.tour.tour.step() else {
        return;
    };
    if editor.map.is_some() || !super::run::scene_live() {
        return;
    }
    // A new stage's form is answered first: the tour waits until the stage is made (or the form
    // is closed), so the two are never open over each other.
    if editor.blank || editor.form.show {
        return;
    }
    let em = frame.em();
    let width = em * NOTE_EMS;
    let gap = em * 2.0;
    let free = frame.free_area(editor.panels.shelf, editor.panels.item);
    // Where the note goes, and the place on the control its line ends at.
    let (put, target) = match step {
        Step::Fly => (
            [free.x + (free.width - width) / 2.0, frame.top() + em],
            None,
        ),
        Step::Pick => match editor.tour.anchors.item {
            Some((min, max)) => (
                [min[0] - width - gap, min[1] + (max[1] - min[1]) * 0.25],
                Some([min[0], min[1] + (max[1] - min[1]) * 0.12]),
            ),
            None => ([free.x + em, frame.top() + em * 8.0], None),
        },
        Step::Save => match editor.tour.anchors.save {
            // Beside the shelf, not over it: the line crosses to the button.
            Some((min, max)) => (
                [free.x + em, min[1] + em * 3.0],
                Some([max[0], (min[1] + max[1]) / 2.0]),
            ),
            None => ([free.x + em, frame.top() + em * 8.0], None),
        },
    };
    let last = step.next().is_none();
    let mut answer = None;
    let mut open = true;
    let mut rect = None;
    ui.window(format!("{}##edit_tour", step.title()))
        .opened(&mut open)
        .flags(
            WindowFlags::ALWAYS_AUTO_RESIZE
                | WindowFlags::NO_COLLAPSE
                | WindowFlags::NO_SAVED_SETTINGS
                | WindowFlags::NO_MOVE,
        )
        .position(put, Condition::Always)
        .build(|| {
            {
                let _wrap = ui.push_text_wrap_pos(ui.cursor_pos()[0] + width);
                ui.text(step.text());
            }
            ui.spacing();
            let lit = ui.push_style_color(StyleColor::Button, [0.25, 0.45, 0.75, 1.0]);
            if ui.button(if last { "Done" } else { "Next" }) {
                answer = Some(Answer::Next);
            }
            drop(lit);
            ui.same_line();
            if ui.button("Don't show again") {
                answer = Some(Answer::NeverAgain);
            }
            rect = Some((ui.window_pos(), ui.window_size()));
        });
    if !open {
        answer = Some(Answer::Close);
    }
    if let (Some((at, size)), Some(target)) = (rect, target) {
        // From the note's edge nearest the control to the control.
        let from = if target[0] >= at[0] + size[0] {
            [at[0] + size[0], at[1] + size[1] * 0.4]
        } else {
            [at[0], at[1] + size[1] * 0.4]
        };
        let list = ui.get_foreground_draw_list();
        list.add_line(from, target, POINTER).thickness(2.5).build();
        list.add_circle(target, em * 0.35, POINTER)
            .filled(true)
            .build();
    }
    if let Some(answer) = answer
        && editor.tour.tour.answer(answer) == Outcome::Seen
    {
        super::interface::change(UiSettings {
            tour_seen: true,
            ..super::interface::settings()
        });
    }
}
