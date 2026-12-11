//! The picture over a road line's strips (road, verge, sidewalk's top, ground) and how it fades
//! across each, and the kerb's angle: the parts of the road line's panel and of a section's that
//! set them. The rules are `rc2k_core::stage_edit::road_over`.

use super::lines::{look_cell, turn_combo};
use super::state::Editor;
use super::texture_pick::PickTarget;
use crate::platform::ffi::imgui::ui::{
    TableColumnFlags, TableColumnWidth, TableToken, TreeNodeFlags, Ui,
};
use rc2k_core::stage_edit::look::Look;
use rc2k_core::stage_edit::road_looks::{PictureTurn, Strip};
use rc2k_core::stage_edit::road_over::{Band, Fade, KERB_ANGLES};

/// Width of the labels' column of a band's table, in font sizes.
const LABEL_COLUMN: f32 = 8.0;

/// The header of a band of looks (road, verge, sidewalk, ground) of the panel's `context` (line,
/// section or box), open unless it was folded (the interface settings keep that), and the two-column table under it: labels, then widgets. `None` when it is
/// folded. The caller pushes an id of its own context, so that the same band of the Item panel and
/// of the point's section are two.
pub(super) fn band<'ui>(ui: &'ui Ui, context: &str, title: &str) -> Option<TableToken<'ui>> {
    // Folded or unfolded as the interface settings have it; a click is kept there.
    let was = super::interface::band_open(context, title);
    ui.set_next_item_open(was);
    let open = ui.collapsing_header(title, TreeNodeFlags::empty());
    if open != was {
        super::interface::set_band_open(context, title, open);
    }
    if !open {
        return None;
    }
    let table = ui.begin_table(title, 2)?;
    ui.table_setup_column(
        "label",
        TableColumnFlags::NONE,
        Some(TableColumnWidth::Fixed(
            ui.current_font_size() * LABEL_COLUMN,
        )),
    );
    ui.table_setup_column(
        "widget",
        TableColumnFlags::NONE,
        Some(TableColumnWidth::Stretch(1.0)),
    );
    Some(table)
}

/// One row of a band: the label, then what `widget` draws in the second column (an id of its own
/// from the label).
pub(super) fn row(ui: &Ui, label: &str, widget: impl FnOnce()) {
    ui.table_next_row();
    ui.table_next_column();
    ui.align_text_to_frame_padding();
    ui.text(label);
    ui.table_next_column();
    let _id = ui.push_id(label);
    widget();
}

/// A row of a band that only names what follows (a side of the road).
pub(super) fn sub_row(ui: &Ui, title: &str) {
    ui.table_next_row();
    ui.table_next_column();
    ui.text_disabled(title);
}

/// A band's row for a texture: its picture, the button that picks it in the browser and its number;
/// `extra` draws more beside the button and tells whether it was pressed, which is what this tells
/// too. `set` is given the new look when one is picked or typed.
pub(super) fn texture_row(
    ui: &Ui,
    editor: &mut Editor,
    target: PickTarget,
    label: &str,
    look: Look,
    set: impl FnMut(&mut Editor, Look),
    extra: impl FnOnce() -> bool,
) -> bool {
    let mut pressed = false;
    row(ui, label, || {
        pressed = look_cell(ui, editor, target, look, set, extra);
    });
    pressed
}

/// A row of a band for how a strip's picture is turned against the road.
pub(super) fn turn_row(
    ui: &Ui,
    label: &str,
    strip: Strip,
    now: PictureTurn,
    id: &str,
) -> Option<PictureTurn> {
    let mut chosen = None;
    row(ui, label, || chosen = turn_combo(ui, strip, now, id));
    chosen
}

/// The opacity rows of a strip's fade: at the edge nearer the road and at the one farther from it.
/// The new fade when one is moved.
pub(super) fn fade_rows(ui: &Ui, name: &str, fade: Fade) -> Option<Fade> {
    let mut changed = None;
    for (outer, label) in [(false, "Opacity near"), (true, "Opacity far")] {
        row(ui, label, || {
            let mut value = i32::from(fade.at(outer));
            ui.set_next_item_width(-1.0);
            if ui.slider(format!("##over{name}{outer}"), 0, 255, &mut value) {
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
                    format!(
                        "How much of the {name}'s picture over shows (0 none, 255 whole) at the edge {} the road; across the strip it goes from one to the other.",
                        if outer { "farther from" } else { "nearer to" }
                    ),
                );
            }
        });
    }
    changed
}

/// The rows of the picture over the strip `name` (its look is `look`, the over picture its second
/// picture): the picture with the button that takes it away, and the fade's rows when there is one.
/// The new look and fade when either changes.
pub(super) fn over_rows(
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
    let mut picked_over = None;
    let cleared = texture_row(
        ui,
        editor,
        target,
        "Picture over",
        shown,
        |_, picked| picked_over = Some(picked.texture),
        || {
            look.second_texture != 0 && {
                ui.same_line();
                ui.button("No picture over")
            }
        },
    );
    if let Some(texture) = picked_over {
        changed = Some((
            Look {
                second_texture: texture,
                ..look
            },
            fade,
        ));
    }
    if cleared {
        changed = Some((look.without_second(), fade));
    }
    if look.second_texture != 0
        && let Some(fade) = fade_rows(ui, name, fade)
    {
        changed = Some((look, fade));
    }
    changed
}

/// The kerb's angle row (degrees between the road and the kerb's face): the new angle when moved.
pub(super) fn kerb_angle_row(ui: &Ui, angle: i32) -> Option<i32> {
    let mut value = angle;
    let mut moved = false;
    row(ui, "Kerb angle", || {
        ui.set_next_item_width(-1.0);
        moved = ui.slider(
            "##seckerbangle",
            *KERB_ANGLES.start(),
            *KERB_ANGLES.end(),
            &mut value,
        );
        if ui.is_item_hovered() {
            super::hint::tip(
                ui,
                "The angle between the road and the kerb's face, in degrees: 90 is an upright step, 180 a face lying flat; Port Soderick's kerbs lean 127. The sidewalk's top begins where the face ends.",
            );
        }
    });
    moved.then_some(value)
}

/// Whose looks a panel's bands set: a road line's (the Item panel) or a section's (the point's).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Owner {
    Line,
    Section,
}

impl Owner {
    /// The context the band headers are kept under (`rc2k_core::stage_edit::ui_scale::BANDS`).
    fn context(self) -> &'static str {
        match self {
            Owner::Line => "line",
            Owner::Section => "section",
        }
    }

    /// The id the turn combos of this owner's bands are made under.
    fn turn_id(self) -> &'static str {
        match self {
            Owner::Line => "roadturn",
            Owner::Section => "secturn",
        }
    }

    /// The places the texture browser gives to: the band's texture and its picture over.
    fn targets(self, band: Band) -> (PickTarget, PickTarget) {
        match (self, band) {
            (Owner::Line, Band::Road) => (PickTarget::LineRoad, PickTarget::LineRoadOver),
            (Owner::Line, Band::Verge) => (PickTarget::LineVerge, PickTarget::LineVergeOver),
            (Owner::Line, Band::Ground) => (PickTarget::LineGround, PickTarget::LineGroundOver),
            (Owner::Section, Band::Road) => (PickTarget::SectionRoad, PickTarget::SectionRoadOver),
            (Owner::Section, Band::Verge) => {
                (PickTarget::SectionVerge, PickTarget::SectionVergeOver)
            }
            // A section sets no ground picture: nothing is picked there.
            (Owner::Section, Band::Ground) => (PickTarget::LineGround, PickTarget::LineGroundOver),
        }
    }
}

/// What a band shows of its owner.
#[derive(Clone, Copy)]
pub(super) struct Shown {
    /// The band's look, with the rows of its texture and picture over; `None` where the owner
    /// sets no picture of the band (a section's ground, which has the fade and the turn only).
    pub look: Option<Look>,
    /// The fade of the picture over.
    pub fade: Fade,
    /// Whether the fade's rows are shown when there is no look (the picture over is the line's).
    pub fade_shown: bool,
    /// The turn of the band's picture.
    pub turn: PictureTurn,
}

/// What a band's rows changed.
#[derive(Clone, Copy)]
pub(super) enum Change {
    Look(Look),
    Over(Look, Fade),
    Fade(Fade),
    Turn(PictureTurn),
}

/// One band of looks under its header: the texture, the picture over with its fade, and the turn
/// of its picture, as far as `shown` has them. What changed, when something did.
pub(super) fn band_rows(
    ui: &Ui,
    editor: &mut Editor,
    owner: Owner,
    band_of: Band,
    shown: Shown,
) -> Option<Change> {
    let _id = ui.push_id(owner.context());
    let _table = band(ui, owner.context(), band_of.title())?;
    let (pick, over) = owner.targets(band_of);
    let mut changed = None;
    match shown.look {
        Some(look) => {
            texture_row(
                ui,
                editor,
                pick,
                "Texture",
                look,
                |_, picked| changed = Some(Change::Look(picked)),
                || false,
            );
            if let Some((look, fade)) =
                over_rows(ui, editor, over, band_of.title(), look, shown.fade)
            {
                changed = Some(Change::Over(look, fade));
            }
        }
        None => {
            if shown.fade_shown
                && let Some(fade) = fade_rows(ui, band_of.title(), shown.fade)
            {
                changed = Some(Change::Fade(fade));
            }
        }
    }
    if let Some(strip) = band_of.strip()
        && let Some(turn) = turn_row(ui, "Picture turn", strip, shown.turn, owner.turn_id())
    {
        changed = Some(Change::Turn(turn));
    }
    changed
}
