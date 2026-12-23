//! The "next step" strip of a stage of a mod: a thin bar under the view's top edge, `1 Road`,
//! `2 Details`, `3 Map`, `4 Rally`, `5 Mod on`, `6 Test drive`. Each is a button that opens the
//! right tool or window and is ticked when its job is done; the next one is lit. The strip can be
//! folded to one line or hidden, and keeps either (`var/rc2k_editor_ui.toml`).

use super::layout::Frame;
use super::state::{Editor, Target, Tool};
use crate::platform::ffi::imgui::ui::{Condition, StyleColor, Ui, WindowFlags};
use rc2k_core::mods::id::{ContentId, ModId};
use rc2k_core::mods::rally::Rally;
use rc2k_core::mods::stage::{self, StageDef};
use rc2k_core::stage_edit::commands::Cmd;
use rc2k_core::stage_edit::next_steps::{
    Progress, STEPS, Step, details_are_set, rally_names_stage,
};
use std::time::{Duration, Instant};

/// How often the files the progress is read from are read again, when nothing was said in the
/// status line meanwhile.
const REREAD: Duration = Duration::from_millis(1500);

/// The strip's widest, in font sizes.
const WIDEST_EMS: f32 = 70.0;
/// The room at the right of the buttons for the fold and hide buttons, in font sizes.
const TAIL_EMS: f32 = 7.5;

/// What a done step's button starts with.
const TICK: &str = "[x] ";

/// A job done, and the step that is next.
const DONE: [f32; 4] = [0.18, 0.5, 0.28, 1.0];
const NEXT: [f32; 4] = [0.25, 0.45, 0.75, 1.0];

/// The settings' names of the two states kept (`ui_scale::WINDOWS`): on means hidden, folded.
const HIDDEN: &str = "steps_hidden";
const FOLDED: &str = "steps_folded";

/// What the strip keeps between frames.
#[derive(Default)]
pub struct State {
    progress: Progress,
    /// When, for which stage and with which status line the progress was read.
    read: Option<(Instant, String, String)>,
}

/// Whether the strip is hidden.
pub(super) fn hidden() -> bool {
    super::interface::window_open(HIDDEN)
}

/// The strip hidden or shown again, and kept so.
pub(super) fn set_hidden(hidden: bool) {
    super::interface::set_window_open(HIDDEN, hidden);
}

/// The jobs done, read from the stage's files in the mod (what is saved is what counts).
fn read_progress(editor: &Editor, name: &str) -> Progress {
    let mod_id = editor.mod_id.as_str();
    let (Ok(id), Ok(root)) = (ModId::new(mod_id), super::save::mods_root()) else {
        return Progress::default();
    };
    let folder = root.join(mod_id).join("stages").join(name);
    let manifest = super::save::read_text_limited(
        &folder.join(stage::MANIFEST),
        rc2k_core::mods::MOST_TEXT_BYTES as u64,
    )
    .ok()
    .and_then(|text| StageDef::parse(&id, name, &text).ok());
    let rallies: Vec<Rally> = super::save::read_rally_files(mod_id)
        .into_iter()
        .filter_map(|(rally, text)| Rally::parse(&id, &rally, &text.ok()?).ok())
        .collect();
    let on_the_list = crate::mods::rows()
        .iter()
        .any(|row| row.id == mod_id && row.enabled);
    Progress {
        road: super::lines::road_lines(editor)
            .iter()
            .any(|line| line.is_built()),
        details: manifest
            .as_ref()
            .is_some_and(|def| details_are_set(&def.details)),
        map: folder.join(stage::MAP).is_file(),
        rally: ContentId::new(id, name).is_ok_and(|content| rally_names_stage(&rallies, &content)),
        mod_on: on_the_list || super::save::switch_on_pending(mod_id),
    }
}

/// The progress now, read again when the status line changed or it has been a while.
fn progress(editor: &mut Editor, name: &str) -> Progress {
    let stale = match &editor.steps.read {
        Some((at, was_name, line)) => {
            at.elapsed() > REREAD || was_name != name || *line != editor.message
        }
        None => true,
    };
    if stale {
        editor.steps.progress = read_progress(editor, name);
        editor.steps.read = Some((Instant::now(), name.to_owned(), editor.message.clone()));
    }
    editor.steps.progress
}

/// Why a test drive cannot be made now, or `None`.
pub(super) fn test_drive_why(editor: &Editor) -> Option<String> {
    if editor.program.is_some() {
        return Some(
            "a course a mod's program builds is not driven from here: its mode builds it for a rally"
                .to_owned(),
        );
    }
    if editor.blank {
        return Some("make the stage first (the form's Create button)".to_owned());
    }
    if let Some(why) = super::repair_ui::why_refused(editor) {
        return Some(why);
    }
    let off = crate::mods::rows()
        .iter()
        .any(|row| row.id == editor.mod_id && !row.enabled)
        && !super::save::switch_on_pending(&editor.mod_id);
    off.then(|| {
        // The strip's "5 Mod on" button is a stage of a mod's; the key 5 is the Sculpt tool's.
        let how = match editor.target {
            Target::Stage(_) => {
                "the next-step strip's \"5 Mod on\" button, or the options menu's mods page"
            }
            _ => "the options menu's mods page (its last item)",
        };
        format!("the mod {} is off: switch it on with {how}", editor.mod_id)
    })
}

/// What a step's button does.
fn take(editor: &mut Editor, step: Step) {
    match step {
        Step::Road => {
            editor.tool = Tool::Line;
            editor.panels.item = true;
            editor.message =
                "draw the stage's road: click the ground for each point, Enter applies it"
                    .to_owned();
        }
        Step::Details => {
            editor.details.open = true;
            editor.message =
                "the stage's details: description, length, surfaces and times".to_owned();
        }
        Step::Map => {
            editor.details.open = true;
            editor.message = "Stage details has the Make the map button".to_owned();
        }
        Step::Rally => {
            editor.rallies.open = true;
            editor.message = "the Rallies window: make a rally with this stage in it".to_owned();
        }
        Step::ModOn => {
            super::save::switch_on_when_read(&editor.mod_id);
            editor.steps.read = None;
            editor.message = format!(
                "the mod {} is switched on when the editor is closed (a test drive does it too)",
                editor.mod_id
            );
        }
        Step::TestDrive => super::commands::run(editor, Cmd::TestDrive),
    }
}

/// The strip, over the top of the view between the shelf and the Item panel.
pub(super) fn window(ui: &Ui, editor: &mut Editor, frame: &Frame) {
    editor.panels.strip_bottom = 0.0;
    if hidden() {
        return;
    }
    let Target::Stage(stage) = &editor.target else {
        return;
    };
    let name = stage.name.clone();
    if editor.blank || editor.map.is_some() || editor.program.is_some() {
        return;
    }
    let done = progress(editor, &name);
    let next = done.next();
    let em = frame.em();
    // Laid each frame between the panels where they stand, so a panel moved or a display changed
    // never leaves the strip under one.
    let area = frame.between_panels(&editor.panels);
    let width = area.width.min(WIDEST_EMS * em);
    let chosen_folded = super::interface::window_open(FOLDED);
    // Between panels too close for the six buttons' names, the strip says only the next step.
    let style = ui.clone_style();
    let each_room =
        (width - em * TAIL_EMS - style.item_spacing()[0] * 6.0 - style.window_padding()[0] * 2.0)
            / STEPS.len() as f32;
    let widest = STEPS
        .iter()
        .map(|step| ui.calc_text_size(step.label())[0])
        .fold(0.0, f32::max)
        + style.frame_padding()[0] * 2.0;
    let narrow = each_room < widest;
    let folded = chosen_folded || narrow;
    let mut act = None;
    let mut fold = false;
    let mut hide = false;
    // Its bottom from the row's height, not from the window's size: an auto-sized window takes its
    // new size a frame late, the frame a changed display puts the other windows in their places.
    let bottom = area.y + ui.frame_height() + style.window_padding()[1] * 2.0;
    ui.window("##edit_steps")
        .flags(
            WindowFlags::NO_TITLE_BAR
                | WindowFlags::NO_RESIZE
                | WindowFlags::NO_MOVE
                | WindowFlags::NO_SCROLLBAR
                | WindowFlags::NO_COLLAPSE
                | WindowFlags::NO_SAVED_SETTINGS
                | WindowFlags::ALWAYS_AUTO_RESIZE,
        )
        .position(
            [area.x + (area.width - width) / 2.0, area.y],
            Condition::Always,
        )
        .bg_alpha(0.85)
        .build(|| {
            if folded {
                ui.text(format!("Next: {}", next.label()));
            } else {
                let spacing = ui.clone_style().item_spacing()[0];
                let padding = ui.clone_style().window_padding()[0];
                let each =
                    (width - em * TAIL_EMS - spacing * 6.0 - padding * 2.0) / STEPS.len() as f32;
                // The tick goes before the name when every button has the room for it.
                let longest = STEPS
                    .iter()
                    .filter(|&&step| step != Step::TestDrive)
                    .map(|step| ui.calc_text_size(format!("{TICK}{}", step.label()))[0])
                    .fold(0.0, f32::max);
                let tick_fits = each >= longest + ui.clone_style().frame_padding()[0] * 2.0;
                for (n, &step) in STEPS.iter().enumerate() {
                    if n > 0 {
                        ui.same_line();
                    }
                    let ticked = done.done(step);
                    let tint = if ticked {
                        Some(DONE)
                    } else {
                        (step == next).then_some(NEXT)
                    };
                    let _lit = tint.map(|colour| ui.push_style_color(StyleColor::Button, colour));
                    let label = if ticked && tick_fits {
                        format!("{TICK}{}", step.label())
                    } else {
                        step.label().to_owned()
                    };
                    let off = (step == Step::TestDrive)
                        .then(|| test_drive_why(editor))
                        .flatten();
                    let pressed = super::greyed::unless(ui, off.as_deref(), || {
                        ui.button_with_size(&label, [each.max(1.0), 0.0])
                    });
                    if off.is_none() && ui.is_item_hovered() {
                        let note = if ticked {
                            format!("Done. {}", step.about())
                        } else {
                            step.about().to_owned()
                        };
                        super::hint::tip(ui, note);
                    }
                    if pressed {
                        act = Some(step);
                    }
                }
            }
            if !narrow {
                ui.same_line();
                if ui.small_button(if folded { "Open" } else { "Fold" }) {
                    fold = true;
                }
            }
            ui.same_line();
            if ui.small_button("Hide") {
                hide = true;
            }
            if ui.is_item_hovered() {
                super::hint::tip(
                    ui,
                    "Hides the strip. The Interface group of the tool shelf, or the command palette (Ctrl+Space), brings it back.",
                );
            }
        });
    editor.panels.strip_bottom = bottom;
    if fold {
        super::interface::set_window_open(FOLDED, !chosen_folded);
    }
    if hide {
        set_hidden(true);
    }
    if let Some(step) = act {
        take(editor, step);
    }
}
