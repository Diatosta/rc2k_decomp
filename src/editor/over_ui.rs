//! The picture over a face's own (the second picture): which of a face's two pictures a click in the
//! texture list sets, and the opacity the second shows with at the picked corners (0 clear .. 255
//! full, or fading along the picked corners), and taking it away. A course a mod's program builds
//! is changed by the mode that takes these edits (`HostEdits::OVER`), or refused.

use super::panel::{looks_to_change, said};
use super::state::Editor;
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::stage_edit::over::{corner_opacities, opacity_at};
use rc2k_program::editor::calls::HostEditIn;
use rc2k_program::editor::fade;
use rc2k_program::editor::mode::HostEdits;
use std::collections::BTreeMap;

/// Which picture of a face a texture of the list is put on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextureTarget {
    /// The face's own picture (a picture over it stays as it is).
    #[default]
    Face,
    /// The picture over the face's own.
    Over,
}

/// The opacity the slider starts at.
pub const FIRST_OPACITY: i32 = 255;

/// The words before the switch of the target, and its two choices.
const TARGET_LABEL: &str = "A click puts a texture on:";
const TARGET_NAMES: [&str; 2] = ["Face's picture", "Picture over it"];

/// The width the switch of the target takes.
pub(super) fn target_width(ui: &Ui) -> f32 {
    ui.calc_text_size(TARGET_LABEL)[0]
        + TARGET_NAMES
            .iter()
            .map(|name| super::flow::label_width(ui, name) + ui.current_font_size() * 0.6)
            .sum::<f32>()
}

/// The switch of the target: where a texture clicked in the browser goes.
pub(super) fn target_choice(ui: &Ui, editor: &mut Editor) {
    ui.text(TARGET_LABEL);
    ui.same_line();
    for (n, (target, name, tip)) in [
        (
            TextureTarget::Face,
            TARGET_NAMES[0],
            "A click on a texture puts it on the selected faces' own picture; a picture over it stays.",
        ),
        (
            TextureTarget::Over,
            TARGET_NAMES[1],
            "A click on a texture puts it on a second picture laid over the face's own, showing by its opacity at each corner.",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        if n > 0 {
            ui.same_line();
        }
        if ui.radio_button_bool(name, editor.texture_target == target) {
            editor.texture_target = target;
        }
        tip_if_hovered(ui, tip);
    }
}

/// For the picture over a face, its opacity controls.
pub(super) fn over_controls(ui: &Ui, editor: &mut Editor) {
    // Greyed, with the reason on hover, while the picked face has no picture over it.
    let grey = match super::browser::picked_has_over(editor) {
        None => Some("Click a drawn face first."),
        Some(false) => Some(
            "The picked face has no picture over it: choose \"Picture over it\" in the browser and click a texture to put one.",
        ),
        Some(true) => None,
    };
    let _wrap = ui.push_text_wrap_pos(0.0);
    super::hint::note(
        ui,
        "Opacity of the picture over, at each picked corner.",
        "How much of the picture over shows at each picked corner (Tab picks corners): 0 clear, 255 full.",
    );
    // What the picked corners show now, and the field set to it whenever the pick or the opacities
    // there change (the lowest, when they differ); typing in the field changes neither.
    let points = editor.moving_points();
    let range = opacity_at(&editor.image, &editor.users, &points, |f| {
        !editor.session.is_removed(f)
    });
    ui.text_disabled(match range {
        None if points.is_empty() => "No corners picked.".to_owned(),
        None => "No picture over at the picked corners.".to_owned(),
        Some((low, high)) if low == high => format!("Opacity there: {low}"),
        Some((low, high)) => format!("Opacity there: mixed {low}..{high}"),
    });
    match range {
        Some(range) => {
            if editor.over_seen.as_ref() != Some(&(points.clone(), range)) {
                editor.over_opacity = i32::from(range.0);
                editor.over_seen = Some((points, range));
            }
        }
        None => editor.over_seen = None,
    }
    ui.set_next_item_width(ui.content_region_avail()[0] * 0.5);
    greyed_item(
        ui,
        grey,
        Some("The opacity to give the picked corners when you press Set (0 clear, 255 full)."),
        || {
            ui.slider("Opacity##over", 0, 255, &mut editor.over_opacity);
        },
    );
    ui.same_line();
    let set = greyed_item(
        ui,
        grey,
        Some("The picture over the face's own shows with this opacity at every picked corner."),
        || ui.button("Set"),
    );
    if set {
        set_opacity(editor, editor.over_opacity.clamp(0, 255) as u8);
    }
    let fade = greyed_item(
        ui,
        grey,
        Some(
            "The opacity goes from 0 at the first picked corner to full at the last, in step with each corner's place between them. Pick one edge's corners first and the other edge's last.",
        ),
        || ui.button("Fade along the picked corners"),
    );
    if fade {
        fade_along(editor);
    }
    let take_off = greyed_item(
        ui,
        grey,
        Some("Takes the second picture (and its opacity) off the selected faces."),
        || ui.button("Remove picture over it"),
    );
    if take_off {
        remove(editor);
    }
}

/// What `add` draws, greyed (with `grey`, the reason, on hover) or with the tooltip `tip`.
fn greyed_item<R>(ui: &Ui, grey: Option<&str>, tip: Option<&str>, add: impl FnOnce() -> R) -> R {
    let result = super::greyed::unless(ui, grey, add);
    if let (None, Some(tip)) = (grey, tip) {
        tip_if_hovered(ui, tip);
    }
    result
}

/// The tooltip `text`, wrapped, while the last item is hovered.
fn tip_if_hovered(ui: &Ui, text: &str) {
    if ui.is_item_hovered() {
        super::hint::tip(ui, text);
    }
}

/// A texture of the list put on the picture over the selected faces' own.
pub(super) fn put_texture(editor: &mut Editor, texture: u16) {
    let faces = looks_to_change(editor);
    if faces.is_empty() {
        editor.message = "select a drawn face first".to_owned();
        return;
    }
    if editor.mode_takes(HostEdits::OVER) {
        let Some(kind) = editor.texture_kind(usize::from(texture)) else {
            editor.refuse(format!("not changed: the course has no texture {texture}"));
            return;
        };
        editor.ask_mode(HostEditIn::OverTexture {
            texture,
            kind,
            faces,
        });
        return;
    }
    if editor.program_looks_refused("the picture over a face cannot be set in this course") {
        return;
    }
    let did = editor.session.set_over(&mut editor.image, &faces, texture);
    report(editor, did);
}

/// The picture over the selected faces' own taken away.
pub(super) fn remove(editor: &mut Editor) {
    let faces = looks_to_change(editor);
    if faces.is_empty() {
        editor.message = "select a drawn face first".to_owned();
        return;
    }
    if editor.mode_takes(HostEdits::OVER) {
        editor.ask_mode(HostEditIn::OverRemove { faces });
        return;
    }
    if editor.program_looks_refused("the picture over a face cannot be taken off in this course") {
        return;
    }
    let did = editor.session.remove_over(&mut editor.image, &faces);
    report(editor, did);
}

/// The opacity of the picture over the faces' own set at the picked corners.
fn set_opacity(editor: &mut Editor, value: u8) {
    if editor.mode_takes(HostEdits::OVER) {
        editor.ask_mode(HostEditIn::OverOpacity(value));
        return;
    }
    corners_opacity(editor, "set", |_| Some(value));
}

/// The opacity of the picture over the faces' own faded along the picked corners.
fn fade_along(editor: &mut Editor) {
    if editor.mode_takes(HostEdits::OVER) {
        editor.ask_mode(HostEditIn::OverFade);
        return;
    }
    let points = editor.moving_points();
    let places: Vec<[i32; 3]> = points
        .iter()
        .filter_map(|&p| editor.image.points.get(p as usize).copied())
        .collect();
    let Some(values) = fade::along(&places).filter(|v| v.len() == points.len()) else {
        editor.refuse("not changed: pick two corners at least, in two places, to fade between");
        return;
    };
    let by_point: BTreeMap<u32, u8> = points.into_iter().zip(values).collect();
    corners_opacity(editor, "fade", |p| by_point.get(&p).copied());
}

/// The picked corners' opacities, each point's from `value` (a point it gives none for stays).
fn corners_opacity(editor: &mut Editor, what: &str, value: impl Fn(u32) -> Option<u8>) {
    if editor.program_looks_refused(
        "the opacity of the picture over a face cannot be set in this course",
    ) {
        return;
    }
    let points = editor.moving_points();
    if points.is_empty() {
        editor.message = "pick corners (Tab) or faces first".to_owned();
        return;
    }
    let made = corner_opacities(
        &editor.image,
        &editor.users,
        &points,
        |f| !editor.session.is_removed(f),
        value,
    );
    if made.is_empty() {
        editor.message = format!("nothing to change: the corners have that opacity ({what})");
        return;
    }
    let did = editor.session.set_opacities(&mut editor.image, &made);
    report(editor, did);
}

/// What an edit of the picture over a face did.
fn report(
    editor: &mut Editor,
    did: Result<rc2k_core::stage_edit::session::Changed, rc2k_core::stage_edit::EditError>,
) {
    match did {
        Ok(changed) => said(editor, Some(changed), ""),
        Err(why) => editor.message = format!("not changed: {why}"),
    }
}
