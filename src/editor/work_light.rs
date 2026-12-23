//! The work light (View group, Alt+L): the editor's picture drawn brighter and with its fog thinned,
//! so that the work on a dark stage can be seen. The one place that decides the light the editor
//! shows: it is put on for the drawing (`scene::work_light`) and the light tables made again when it
//! changes. Nothing of it is in the stage, the mod or the joins, and it marks nothing unsaved; the
//! editor takes it off when it closes, so a test drive and a race are drawn in the stage's own
//! light. Like the other View switches it starts off with each editor session; a test drive
//! brings it back with the camera.

use super::state::Editor;
use crate::errors::Refused;
use crate::platform::ffi::imgui::ui::Ui;
use crate::race::owner::Race;
use rc2k_core::scene::work_light::{DEFAULT_PERCENT, LEAST_PERCENT, MOST_PERCENT, WorkLight};

/// The switch and its brightness.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Switch {
    pub on: bool,
    /// The brightness in percent (kept while the switch is off).
    pub percent: u8,
}

impl Default for Switch {
    fn default() -> Self {
        Self {
            on: false,
            percent: DEFAULT_PERCENT,
        }
    }
}

impl Switch {
    /// The work light drawn under, when it is on.
    fn shown(self) -> Option<WorkLight> {
        self.on.then(|| WorkLight::new(self.percent))
    }
}

/// The editor's work light put on (or taken off) for the drawing, and the light tables made again
/// when that changed. Each editor frame.
pub(super) fn show(
    race: &Race,
    scene: &crate::scene::owner::Scene,
    editor: &Editor,
) -> Result<(), Refused> {
    if crate::scene::work_light::set(editor.work_light.shown()) {
        crate::scene::fill_scene_light_tables::fill_scene_light_tables(race, scene)?;
    }
    Ok(())
}

/// The work light taken off as the editor closes. The editor's race ends with it, so its light
/// tables are not made again; the next race makes its own in the stage's light.
pub(super) fn finish() {
    crate::scene::work_light::set(None);
}

/// The command (Alt+L): the switch turned over.
pub(super) fn toggle(editor: &mut Editor) {
    editor.work_light.on = !editor.work_light.on;
    editor.message = if editor.work_light.on {
        format!(
            "work light on at {}% (the stage's own light is not changed)",
            editor.work_light.percent
        )
    } else {
        "work light off".to_owned()
    };
}

/// The View group's switch, and its brightness slider while it is on.
pub(super) fn section(ui: &Ui, editor: &mut Editor) {
    let label = format!(
        "Work light ({})",
        rc2k_core::stage_edit::commands::Cmd::WorkLight.key_name()
    );
    ui.checkbox(&label, &mut editor.work_light.on);
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Lights the editor's picture and thins its fog, to see the work on a dark stage. Only the view: the stage keeps its own light, in a test drive and a race too.",
        );
    }
    if !editor.work_light.on {
        return;
    }
    let mut percent = i32::from(editor.work_light.percent);
    ui.set_next_item_width(ui.content_region_avail()[0]);
    let moved = ui
        .slider_config(
            "##work light",
            i32::from(LEAST_PERCENT),
            i32::from(MOST_PERCENT),
        )
        .try_display_format("Brightness %d%%")
        .is_ok_and(|slider| slider.build(&mut percent));
    if moved {
        editor.work_light.percent =
            u8::try_from(percent).map_or(MOST_PERCENT, |p| WorkLight::new(p).percent());
    }
}
