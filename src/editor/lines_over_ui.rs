//! The picture over a road line's strips (road, verge, sidewalk's top, ground) and how it fades
//! across each, and the kerb's angle: the parts of the road line's panel and of a section's that
//! set them. The rules are `rc2k_core::stage_edit::road_over`.

use super::lines::look_picker;
use super::state::Editor;
use super::texture_pick::PickTarget;
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::stage_edit::look::Look;
use rc2k_core::stage_edit::road_over::{Fade, KERB_ANGLES};

/// The opacity sliders of a strip's fade: at the edge nearer the road and at the one farther from
/// it. The new fade when one is moved.
pub(super) fn fade_sliders(ui: &Ui, name: &str, fade: Fade) -> Option<Fade> {
    let mut changed = None;
    for (outer, label) in [(false, "near the road"), (true, "far from the road")] {
        let mut value = i32::from(fade.at(outer));
        ui.set_next_item_width(ui.current_font_size() * 9.0);
        if ui.slider(
            format!("{name} opacity {label}##over{name}{outer}"),
            0,
            255,
            &mut value,
        ) {
            let value = value.clamp(0, 255) as u8;
            changed = Some(if outer {
                Fade {
                    outer: value,
                    ..fade
                }
            } else {
                Fade {
                    inner: value,
                    ..fade
                }
            });
        }
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "How much of the picture over shows (0 none, 255 whole) at this edge of the strip; across the strip it goes from one to the other.",
            );
        }
    }
    changed
}

/// The picture over the strip `name` (its look is `look`, the over picture its second picture) and
/// the fade of it: the picker, the button that takes it away and the sliders. The new look and
/// fade when either changes.
pub(super) fn over_strip(
    ui: &Ui,
    editor: &mut Editor,
    target: PickTarget,
    name: &str,
    look: Look,
    fade: Fade,
) -> Option<(Look, Fade)> {
    let _id = ui.push_id(format!("over {name}").as_str());
    let mut changed = None;
    let shown = Look {
        texture: look.second_texture,
        ..look
    };
    look_picker(
        ui,
        editor,
        target,
        &format!("{name}, picture over"),
        "none",
        shown,
        |_, picked| {
            changed = Some((
                Look {
                    second_texture: picked.texture,
                    ..look
                },
                fade,
            ));
        },
    );
    if look.second_texture != 0 {
        if ui.button("No picture over") {
            changed = Some((look.without_second(), fade));
        }
        if let Some(fade) = fade_sliders(ui, name, fade) {
            changed = Some((look, fade));
        }
    }
    changed
}

/// The kerb's angle slider (degrees between the road and the kerb's face): the new angle when moved.
pub(super) fn kerb_angle(ui: &Ui, angle: i32) -> Option<i32> {
    let mut value = angle;
    ui.set_next_item_width(ui.current_font_size() * 9.0);
    let moved = ui.slider(
        "Kerb angle (degrees)##seckerbangle",
        *KERB_ANGLES.start(),
        *KERB_ANGLES.end(),
        &mut value,
    );
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "The angle between the road and the kerb's face: 90 is an upright step, 180 a face lying flat; Port Soderick's kerbs lean 127. The sidewalk's top begins where the face ends.",
        );
    }
    moved.then_some(value)
}
