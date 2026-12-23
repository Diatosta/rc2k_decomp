//! The looks of a road line's section in the Item panel (every look of a road line is a section's;
//! the ground's picture, the line's, is shown with them): the bands of texture, picture over and
//! turn, the sidewalks' rows, and the texture picking they use.

use super::*;

/// What a section's panel changes in the section: the editor and the change to make.
pub(super) type SetSection<'a> = &'a dyn Fn(&mut Editor, &dyn Fn(&mut RoadSection));

/// The edges drawn in the section's road picture (its grass, its painted line), left and right: those
/// kept with the section, else those measured now, which the next Apply keeps.
fn drawn_edges_row(ui: &Ui, editor: &mut Editor, section: &RoadSection, set: SetSection) {
    let table = editor.texture_table();
    let measured = section
        .run
        .textures(section.road.texture)
        .into_iter()
        .map(|t| {
            super::road_edges(editor, &table, t, section.road.kind & 7)
                .map_err(|why| format!("texture {t}: {why}"))
        })
        .try_fold(DrawnEdges::default(), |all, one| {
            Ok::<_, String>(all.widest(one?))
        });
    let (now, unread) = match (section.drawn_edges, measured) {
        (Some(kept), _) => (kept, None),
        (None, Ok(found)) => (found, None),
        (None, Err(why)) => (DrawnEdges::default(), Some(why)),
    };
    ui.text("Edges drawn in the picture:");
    let field = |name: &str, percent: u8| -> Option<u8> {
        ui.set_next_item_width(ui.current_font_size() * 9.0);
        let label = format!("{name} (%)##secedge{name}");
        let asked = crate::editor::number_field::input(ui, &label, i32::from(percent))?;
        let asked = asked.clamp(0, i32::from(drawn_edges::MOST)) as u8;
        (asked != percent).then_some(asked)
    };
    let (left, right) = (field("left", now.left), field("right", now.right));
    if left.is_some() || right.is_some() {
        set(editor, &|s| {
            s.drawn_edges = Some(DrawnEdges {
                left: left.unwrap_or(now.left),
                right: right.unwrap_or(now.right),
            });
        });
    }
    if let Some(why) = unread {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text(format!("Not measured ({why}): laid as no drawn edge."));
    }
    crate::editor::hint::note(
        ui,
        "Grass or a painted line at the picture's sides. At a junction it goes round the corners.",
        "How much of the picture's width is an edge drawn in it (grass, dirt, a painted line), in percent, on the driver's left and right. At a junction the drawn edge follows the kerbs into the side road, and the mouth shows the road's inside. Measured from the picture; type another number to correct it, 0 for no drawn edge. Another picture is measured again.",
    );
}

/// The looks of a section by band (the sidewalk's is `sidewalk_band`): under each band's header its
/// texture, its picture over with the fade, and the turn of its picture. The ground's picture is the
/// line's (`ground`), shown here with the section's fade and turn of it: changing it changes it for
/// the whole line.
pub(super) fn section_bands(
    ui: &Ui,
    editor: &mut Editor,
    section: &RoadSection,
    ground: Look,
    point: usize,
    set: SetSection,
) {
    use crate::editor::lines_over_ui::{Shown, band_rows};
    let _id = ui.push_id("section bands");
    for band_of in Band::ALL {
        let look = match band_of {
            Band::Road => section.road,
            Band::Verge => section.verge,
            Band::Ground => ground,
        };
        let shown = Shown {
            look,
            fade: section.fades.of(band_of),
            turn: band_of
                .strip()
                .map_or(PictureTurn::default(), |strip| section.turns.of(strip)),
        };
        let change = band_rows(ui, editor, band_of, shown);
        if band_of == Band::Road {
            crate::editor::road_presets::run_band(ui, editor, section, point);
            drawn_edges_row(ui, editor, section, set);
        }
        let Some(change) = change else {
            continue;
        };
        if band_of == Band::Ground {
            // The ground's picture is the line's; its fade and turn are the section's. One step.
            edit(editor, |l, _| {
                if let (Change::Look(look) | Change::Over(look, _), Spec::Road(road)) =
                    (change, &mut l.spec)
                {
                    road.ground = look;
                }
                if let Some(s) = l.section_from_mut(point) {
                    match change {
                        Change::Over(_, fade) => {
                            s.fades = s.fades.with(Band::Ground, fade);
                        }
                        Change::Turn(turn) => {
                            if let Some(strip) = Band::Ground.strip() {
                                s.turns = s.turns.with(strip, turn);
                            }
                        }
                        Change::Look(_) => {}
                    }
                }
            });
            continue;
        }
        set(editor, &|s| match change {
            Change::Look(l) => match band_of {
                Band::Road => s.road = l,
                _ => s.verge = l,
            },
            Change::Over(l, fade) => {
                match band_of {
                    Band::Road => s.road = l,
                    _ => s.verge = l,
                }
                s.fades = s.fades.with(band_of, fade);
            }
            Change::Turn(turn) => {
                if let Some(strip) = band_of.strip() {
                    s.turns = s.turns.with(strip, turn);
                }
            }
        });
    }
    crate::editor::hint::note(
        ui,
        "The Ground band's picture is the whole line's.",
        "Every section lays the ground's one picture, the whole line's; a section sets how it fades and turns and the ground's widths.",
    );
}

/// The sidewalk band of a section that has sidewalks: the box that lets the two sides differ, then
/// the rows of one sidewalk (of both sides) or of each side's own.
pub(super) fn sidewalk_band(ui: &Ui, editor: &mut Editor, section: &RoadSection, set: SetSection) {
    use crate::editor::lines_over_ui::{band, row};
    let _id = ui.push_id("section sidewalk band");
    let Some(_table) = band(ui, "section", "Sidewalk") else {
        return;
    };
    row(ui, "Sides differ", || {
        let mut differ = section.sides_differ();
        if ui.checkbox("##differ", &mut differ) {
            set(editor, &|s| s.set_sides_differ(differ));
        }
        if ui.is_item_hovered() {
            crate::editor::hint::tip(
                ui,
                "Off: both sides have the one sidewalk. On: each side has its own picture, fade, turns, kerb and width (the left starts as a copy of the right).",
            );
        }
    });
    if section.sides_differ() {
        for (side, title) in [(0, "Right side"), (1, "Left side")] {
            crate::editor::lines_over_ui::sub_row(ui, title);
            walk_rows(ui, editor, section, side, set);
        }
    } else {
        walk_rows(ui, editor, section, 0, set);
    }
}

/// The rows of the sidewalk of `side` of a section (0 the right; both sides' when they are alike):
/// the kerb's height and the width, the top's picture with its picture over, fade and turn, the
/// kerb's picture and turn, and the kerb's angle.
pub(super) fn walk_rows(
    ui: &Ui,
    editor: &mut Editor,
    section: &RoadSection,
    side: usize,
    set: SetSection,
) {
    use crate::editor::lines_over_ui::{kerb_angle_row, over_rows, row, texture_row, turn_row};
    use rc2k_core::stage_edit::road_looks::Strip;
    let walk = section.walk(side);
    let _id = ui.push_id(side as i32);
    // The sides' own targets for the left's pictures.
    let (top, over, kerb) = if side == 1 {
        (
            PickTarget::SectionSidewalkLeft,
            PickTarget::SectionSidewalkOverLeft,
            PickTarget::SectionKerbLeft,
        )
    } else {
        (
            PickTarget::SectionSidewalk,
            PickTarget::SectionSidewalkOver,
            PickTarget::SectionKerb,
        )
    };
    let change = |editor: &mut Editor, f: &dyn Fn(&mut SideWalk)| {
        set(editor, &|s| {
            let mut w = s.walk(side);
            f(&mut w);
            s.set_walk(side, w);
        });
    };
    for (label, value, id) in [
        ("Kerb height (m)", walk.kerb, 0),
        ("Width (m)", walk.width, 1),
    ] {
        row(ui, label, || {
            if let Some(mm) = metres_field(ui, &format!("##sidewalk{id}"), value) {
                change(editor, &|w| {
                    if id == 0 {
                        w.kerb = mm;
                    } else {
                        w.width = mm;
                    }
                });
            }
        });
    }
    texture_row(
        ui,
        editor,
        top,
        "Top texture",
        walk.look,
        |editor, look| change(editor, &|w| w.look = look),
        || false,
    );
    if let Some((look, fade)) = over_rows(ui, editor, over, "Sidewalk", walk.look, walk.fade) {
        change(editor, &|w| (w.look, w.fade) = (look, fade));
    }
    if let Some(turn) = turn_row(ui, "Top turn", Strip::Sidewalk, walk.turn, "secturn") {
        change(editor, &|w| w.turn = turn);
    }
    if texture_row(
        ui,
        editor,
        kerb,
        "Kerb texture",
        walk.kerb_look.unwrap_or(Look {
            texture: 0,
            ..walk.look
        }),
        |editor, look| change(editor, &|w| w.kerb_look = Some(look)),
        || {
            walk.kerb_look.is_some() && {
                ui.same_line();
                let pressed = ui.button("As the top");
                if ui.is_item_hovered() {
                    crate::editor::hint::tip(
                        ui,
                        "Gives the kerb the same picture as the sidewalk's top.",
                    );
                }
                pressed
            }
        },
    ) {
        change(editor, &|w| w.kerb_look = None);
    }
    if let Some(turn) = turn_row(ui, "Kerb turn", Strip::Kerb, walk.kerb_turn, "secturn") {
        change(editor, &|w| w.kerb_turn = turn);
    }
    if let Some(angle) = kerb_angle_row(ui, walk.kerb_angle) {
        change(editor, &|w| w.kerb_angle = angle);
    }
}

/// What the button that picks a texture for `target` says: `label`, or that the click is waited for.
pub(super) fn pick_label<'a>(editor: &Editor, target: PickTarget, label: &'a str) -> &'a str {
    if editor.texture_pick.armed() == Some(target) {
        "Picking... (Esc)"
    } else {
        label
    }
}

/// The "Pick..." button of the place `name`: it arms the texture browser (the next texture clicked
/// there is given to the place) and is lit while it waits. True when it was pressed.
pub(super) fn pick_button(ui: &Ui, editor: &Editor, target: PickTarget, label: &str) -> bool {
    let waiting = editor.texture_pick.armed() == Some(target);
    let _lit = waiting.then(|| ui.push_style_color(StyleColor::Button, PICKING));
    let pressed = ui.button(pick_label(editor, target, label));
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            "Then click a texture in the Textures window to put it here (Escape gives up).",
        );
    }
    pressed
}

/// A look's picture, its texture number and the button that picks its texture in the browser. `none`
/// says what texture 0 is.
pub(in crate::editor) fn look_picker(
    ui: &Ui,
    editor: &mut Editor,
    target: PickTarget,
    name: &str,
    none: &str,
    look: rc2k_core::stage_edit::look::Look,
    mut set: impl FnMut(&mut Editor, rc2k_core::stage_edit::look::Look),
) {
    look_thumb(ui, editor, look.texture);
    ui.same_line();
    ui.group(|| {
        ui.text(if look.texture == 0 {
            format!("{name}: {none}")
        } else {
            format!("{name}: texture {}", look.texture)
        });
        if pick_button(ui, editor, target, "Pick...") {
            editor.texture_pick.toggle(target);
            editor.panels.browser = true;
            // The water pictures come from the water list.
            if matches!(target, PickTarget::FordWater | PickTarget::StreamWater) {
                editor.browser.show_water();
            }
        }
    });
    take_picked(editor, target, look, &mut set);
    ui.set_next_item_width(ui.current_font_size() * 7.0);
    texture_number(ui, editor, "Texture number##look", look, &mut set);
}

/// A look's picture, the button that picks its texture in the browser (with `extra` beside it) and
/// its texture number, as the cell of a band's row: no name of its own, the row has it. True when
/// the button `extra` draws was pressed.
pub(in crate::editor) fn look_cell(
    ui: &Ui,
    editor: &mut Editor,
    target: PickTarget,
    look: rc2k_core::stage_edit::look::Look,
    mut set: impl FnMut(&mut Editor, rc2k_core::stage_edit::look::Look),
    extra: impl FnOnce() -> bool,
) -> bool {
    look_thumb(ui, editor, look.texture);
    ui.same_line();
    let mut pressed = false;
    ui.group(|| {
        if pick_button(ui, editor, target, "Pick...") {
            editor.texture_pick.toggle(target);
            editor.panels.browser = true;
        }
        pressed = extra();
        ui.set_next_item_width(ui.current_font_size() * 6.0);
        texture_number(ui, editor, "##look", look, &mut set);
    });
    take_picked(editor, target, look, &mut set);
    pressed
}

/// The picture of texture `texture` as a small square (an empty one when it has none to show).
pub(in crate::editor) fn look_thumb(ui: &Ui, editor: &Editor, texture: u16) {
    let table = editor.texture_table();
    let side = ui.current_font_size() * 2.5;
    match crate::editor::browser::id_of_texture(editor, &table, texture)
        .as_ref()
        .map(crate::editor::thumbs::look)
    {
        Some(crate::editor::thumbs::Look::Ready {
            page,
            top_left,
            bottom_right,
        }) => ui
            .image_config(page, [side, side])
            .uv0(top_left)
            .uv1(bottom_right)
            .build(),
        _ => ui.dummy([side, side]),
    }
}

/// Gives `set` the texture clicked in the browser for the armed place `target`, if one was.
pub(super) fn take_picked(
    editor: &mut Editor,
    target: PickTarget,
    look: rc2k_core::stage_edit::look::Look,
    set: &mut impl FnMut(&mut Editor, rc2k_core::stage_edit::look::Look),
) {
    if let Some(texture) = editor.texture_pick.take(target) {
        set(
            editor,
            rc2k_core::stage_edit::look::Look { texture, ..look },
        );
    }
}

/// The field of a look's texture number: the number asked for is given to `set` if the stage's
/// list has that texture.
pub(super) fn texture_number(
    ui: &Ui,
    editor: &mut Editor,
    label: &str,
    look: rc2k_core::stage_edit::look::Look,
    set: &mut impl FnMut(&mut Editor, rc2k_core::stage_edit::look::Look),
) {
    let asked = crate::editor::number_field::input(ui, label, i32::from(look.texture));
    if ui.is_item_hovered() {
        crate::editor::hint::tip(ui, "The picture's number in the stage's texture list.");
    }
    if let Some(number) = asked {
        let table = editor.texture_table();
        match line_tool::listed_texture(&table, number) {
            Some(texture) => set(
                editor,
                rc2k_core::stage_edit::look::Look { texture, ..look },
            ),
            None => editor.refuse(format!(
                "not changed: the stage's list has no texture {number}"
            )),
        }
    }
}

/// The pictures a new sidewalk starts with: the stage's textures of the kerb's face, the sidewalk's
/// top and the grass over it, brought in from a game stage that has them when the stage has not.
pub(super) fn default_sidewalk_pictures(
    editor: &mut Editor,
) -> Option<line_tool::SidewalkPictures> {
    use rc2k_core::stage_edit::road_sections::{
        KERB_KIND, OVER_FROM, PICTURES_FROM, SIDEWALK_KIND,
    };
    let slot_of = |editor: &Editor, kind: u32| {
        editor
            .texture_table()
            .iter()
            .skip(1)
            .position(|&k| k == kind)
            .and_then(|p| u16::try_from(p + 1).ok())
    };
    let (from, kerb_from, top_from) = PICTURES_FROM;
    for (kind, source) in [(KERB_KIND, kerb_from), (SIDEWALK_KIND, top_from)] {
        if slot_of(editor, kind).is_none() {
            crate::editor::run::bring_texture(editor, from, source as u32);
        }
    }
    // The grass over the sidewalk: its kind is the game stage's table's, found there.
    let over_kind = match crate::editor::load::stage_prefs_file(from) {
        Ok(prefs) => prefs
            .texture_kinds()
            .get(OVER_FROM)
            .copied()
            .filter(|&kind| kind != 0),
        Err(why) => {
            // The sidewalk is made without the grass over it, and the player is told.
            editor.refuse(format!(
                "the grass over the sidewalk is left out: the settings of stage {from} cannot be read ({why:?}; see rc2k.log)"
            ));
            None
        }
    };
    let over = over_kind.and_then(|kind| {
        if slot_of(editor, kind).is_none() {
            crate::editor::run::bring_texture(editor, from, OVER_FROM as u32);
        }
        slot_of(editor, kind)
    });
    Some(line_tool::SidewalkPictures {
        kerb: slot_of(editor, KERB_KIND)?,
        top: slot_of(editor, SIDEWALK_KIND)?,
        over,
    })
}

/// The pictures a new bridge starts with: the stage's textures of the arch (a picture whose opening is
/// see-through) and of plain stone, brought in from the game stage that has them when the stage has
/// not. `None` when one cannot be had (the reason is in the editor's message).
pub(super) fn default_bridge_pictures(
    editor: &mut Editor,
) -> Option<rc2k_core::stage_edit::stream_bridge::Pictures> {
    use rc2k_core::stage_edit::stream_bridge::{ARCH_KIND, PICTURES_FROM, STONE_KIND};
    let slot_of = |editor: &Editor, kind: u32| {
        editor
            .texture_table()
            .iter()
            .skip(1)
            .position(|&k| k == kind)
            .and_then(|p| u16::try_from(p + 1).ok())
    };
    let (from, arch_from, stone_from) = PICTURES_FROM;
    for (kind, source) in [(ARCH_KIND, arch_from), (STONE_KIND, stone_from)] {
        if slot_of(editor, kind).is_none() {
            crate::editor::run::add_texture(editor, from, source as u32);
        }
    }
    Some(rc2k_core::stage_edit::stream_bridge::Pictures {
        arch: slot_of(editor, ARCH_KIND)?,
        stone: slot_of(editor, STONE_KIND)?,
    })
}

/// The choice of how the picture of `strip` is turned against the road, as wide as the cell it is
/// in: the new turn when one is chosen.
pub(in crate::editor) fn turn_combo(
    ui: &Ui,
    strip: rc2k_core::stage_edit::road_looks::Strip,
    now: rc2k_core::stage_edit::road_looks::PictureTurn,
    id: &str,
) -> Option<rc2k_core::stage_edit::road_looks::PictureTurn> {
    use rc2k_core::stage_edit::road_looks::PictureTurn;
    let names = PictureTurn::ALL.map(PictureTurn::name);
    let mut at = PictureTurn::ALL.iter().position(|t| *t == now).unwrap_or(0);
    let name = strip.name();
    ui.set_next_item_width(-1.0);
    let chosen = ui.combo_simple_string(format!("##{id}{name}"), &mut at, &names);
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            format!(
                "How the {name}'s picture lies against the road: along it (as the game lays it), across it, or either one mirrored."
            ),
        );
    }
    chosen.then(|| PictureTurn::ALL[at])
}
