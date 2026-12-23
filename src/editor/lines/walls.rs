//! The panels of the wall, fence and pole lines, and what puts a wall on faces picked.

use super::*;

/// Whether the Lines tool is up with a fence as the line being edited.
pub(in crate::editor) fn fence_is_edited(editor: &Editor) -> bool {
    editor.tool == Tool::Line && matches!(current(editor).map(|l| l.spec), Some(Spec::Wall(_)))
}

/// A texture clicked in the browser while the Lines tool is up and a fence is the line being edited:
/// it becomes the fence's picture (as it would for faces). False when no fence is being edited, so the
/// click goes where it goes otherwise.
pub(in crate::editor) fn put_texture_on_fence(editor: &mut Editor, texture: u16) -> bool {
    if editor.tool != Tool::Line {
        return false;
    }
    let Some(Spec::Wall(fence)) = current(editor).map(|l| l.spec) else {
        return false;
    };
    if fence.thickness > 0 {
        // A block has a picture for its sides and one for its top: each is chosen in its own picker.
        editor.message = format!(
            "texture {texture} chosen: use it for the fence's Sides or its Top (the buttons below)"
        );
        return true;
    }
    edit(editor, |l, _| {
        l.spec = Spec::Wall(Wall { texture, ..fence });
    });
    true
}

/// The look of a wall line: the quick way, a look chosen by its picture (the settings by hand are in
/// the Wall tab).
pub(super) fn wall_look(ui: &Ui, editor: &mut Editor, fence: Wall) {
    crate::editor::wall_presets::section(ui, editor, Some(fence));
    if fence.texture == 0 {
        ui.text_colored(
            WARNING,
            "This wall has no picture yet. Choose a look above, or pick the wall to copy (Move tool, its faces) and press \
             \"Take the layers from the picked wall\", or press a \
             \"Pick...\" button in the Wall tab and click a texture in the Textures window.",
        );
    }
}

/// The wall line's settings by hand.
pub(super) fn wall_customised(ui: &Ui, editor: &mut Editor, fence: Wall) {
    ui.text("Kind:");
    let trees = tree_textures(editor);
    for preset in WallPreset::ALL {
        ui.same_line();
        let is = fence.with_preset(preset, &trees).is_ok_and(|w| w == fence);
        if ui.radio_button_bool(format!("{}##preset", preset.label()), is) {
            use_preset(editor, preset);
        }
        if ui.is_item_hovered() {
            crate::editor::hint::tip(
                ui,
                match preset {
                    WallPreset::Fence => "A thin fence: one face seen from both sides, 1.5 m high.",
                    WallPreset::Wall => {
                        "A wall: a solid block 2 m high and 0.4 m thick, centred on the line."
                    }
                    WallPreset::Stands => {
                        "Stands: a tall thick block (3 m high, 4 m thick) standing to the right of the line."
                    }
                    WallPreset::TreeWall => {
                        "A tree wall: layers of the Trees list piled up like the game's tree walls."
                    }
                },
            );
        }
    }
    {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_disabled("The picture, solid and snap stay when the kind changes.");
    }
    let thick = fence.thickness > 0;
    let sides = if thick { "Sides" } else { "Picture" };
    {
        let _id = ui.push_id("fence sides");
        look_picker(
            ui,
            editor,
            PickTarget::FenceSides,
            sides,
            "none chosen",
            Look {
                texture: fence.texture,
                ..Look::default()
            },
            |editor, look| {
                edit(editor, |l, _| {
                    l.spec = Spec::Wall(Wall {
                        texture: look.texture,
                        ..fence
                    });
                });
            },
        );
    }
    if thick {
        let _id = ui.push_id("fence top");
        look_picker(
            ui,
            editor,
            PickTarget::FenceTop,
            "Top",
            "like the sides",
            Look {
                texture: fence.top_texture,
                ..Look::default()
            },
            |editor, look| {
                edit(editor, |l, _| {
                    l.spec = Spec::Wall(Wall {
                        top_texture: look.texture,
                        ..fence
                    });
                });
            },
        );
        let _off = ui.begin_disabled_with_cond(fence.top_texture == 0);
        if ui.button("Top like the sides") {
            edit(editor, |l, _| {
                l.spec = Spec::Wall(Wall {
                    top_texture: 0,
                    ..fence
                });
            });
        }
        if ui.is_item_hovered() {
            crate::editor::hint::tip(ui, "Gives the top the same picture as the sides.");
        }
    }
    if let Some(mm) = metres_field(ui, "Height (m)##fenceh", fence.height) {
        edit(editor, |l, _| {
            l.spec = Spec::Wall(Wall {
                height: clamp_height(mm),
                ..fence
            });
        });
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(ui, "How tall the wall is.");
    }
    fence_bands(ui, editor, fence);
    crate::editor::wall_presets::pattern_ui(ui, editor, fence);
    if let Some(mm) = metres_field(ui, "Post spacing (m)##fences", fence.spacing) {
        edit(editor, |l, _| {
            l.spec = Spec::Wall(Wall {
                spacing: clamp_spacing(mm),
                ..fence
            });
        });
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            "How far apart the posts are along the wall. The pictures repeat between posts.",
        );
    }
    if let Some(mm) = metres_field(ui, "Thickness (m)##fencet", fence.thickness) {
        edit(editor, |l, _| {
            l.spec = Spec::Wall(Wall {
                thickness: clamp_thickness(mm),
                ..fence
            });
        });
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(ui, crate::editor::tool_ui::THICKNESS_HELP);
    }
    if thick && let Some(stands) = crate::editor::tool_ui::stands_ui(ui, fence.stands, false) {
        edit(editor, |l, _| {
            l.spec = Spec::Wall(Wall { stands, ..fence });
        });
    }
    if !thick {
        let mut one_sided = fence.one_sided;
        if ui.checkbox("One side only", &mut one_sided) {
            edit(editor, |l, _| {
                l.spec = Spec::Wall(Wall { one_sided, ..fence });
            });
        }
        if ui.is_item_hovered() {
            crate::editor::hint::tip(ui, ONE_SIDED_HELP);
        }
        if one_sided {
            let mut turned = fence.turned;
            if ui.checkbox("Face the other way", &mut turned) {
                edit(editor, |l, _| {
                    l.spec = Spec::Wall(Wall { turned, ..fence });
                });
            }
            if ui.is_item_hovered() {
                crate::editor::hint::tip(ui, TURNED_HELP);
            }
        }
    }
    // A block with boards (the look "Road closed") has them on one edge, facing one way.
    if thick && fence.board.is_some() {
        let mut turned = fence.turned;
        if ui.checkbox("Face the other way##boards", &mut turned) {
            edit(editor, |l, _| {
                l.spec = Spec::Wall(Wall { turned, ..fence });
            });
        }
        if ui.is_item_hovered() {
            crate::editor::hint::tip(
                ui,
                "The boards stand on the block's far edge, their fronts seen from the right of the way the line runs: this turns them to face the left.",
            );
        }
    }
    let mut solid = fence.solid;
    if ui.checkbox("Solid: the car meets a wall", &mut solid) {
        edit(editor, |l, _| {
            l.spec = Spec::Wall(Wall { solid, ..fence });
        });
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            "On: the car stops against the wall. Off: it is scenery only and the car drives through it.",
        );
    }
    let mut snap = fence.snap;
    if ui.checkbox("Snap to the ground's corners", &mut snap) {
        edit(editor, |l, _| {
            l.spec = Spec::Wall(Wall { snap, ..fence });
        });
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            "Keeps the wall on the ground's edges: each point goes to the nearest corner of the ground within the reach, and the wall follows the edges between points, so it cuts no face. A point with no corner in reach stays where it is (the wall runs straight to it); a stretch no edges join is ringed in red and refused. Off: a straight wall that cuts the faces it crosses.",
        );
    }
    if fence.snap {
        let typed = metres_field(ui, "Reach (m)##fencer", fence.reach);
        if ui.is_item_hovered() {
            crate::editor::hint::tip(
                ui,
                "How far each side of the line to look for ground corners and edges to snap to. A new wall starts with the size of the land's faces on a stage made here (16 m), 5 m on a game's stage.",
            );
        }
        if let Some(mm) = typed {
            edit(editor, |l, _| {
                l.spec = Spec::Wall(Wall {
                    reach: clamp_reach(mm),
                    ..fence
                });
            });
        }
    }
}

/// The stage's textures of the Trees list, the chosen texture first when it is one: the layers of a
/// tree wall.
pub(super) fn tree_textures(editor: &Editor) -> Vec<u16> {
    line_tool::trees_first(&editor.texture_table(), editor.chosen_texture)
}

/// The wall being edited is made as `preset` says (one step); a tree wall takes its layers from the
/// stage's textures of the Trees list, the chosen texture first when it is one.
pub(super) fn use_preset(editor: &mut Editor, preset: WallPreset) {
    let Some(Spec::Wall(wall)) = current(editor).map(|l| l.spec) else {
        return;
    };
    let trees = tree_textures(editor);
    match wall.with_preset(preset, &trees) {
        Ok(now) => {
            edit(editor, |l, _| l.spec = Spec::Wall(now));
            editor.message = format!("the wall is made as {}", preset.label().to_lowercase());
        }
        Err(why) => editor.refuse(format!("not changed: {}", why.0)),
    }
}

/// The wall of the faces picked (the first one that is an upright wall), made into the settings a
/// wall line is given: its height, picture and layers, as a thin wall. `base` keeps the rest.
pub(super) fn wall_taken_from(editor: &Editor, faces: &[u32], base: Wall) -> Option<Wall> {
    use rc2k_core::stage_edit::build::bands_of_wall;
    let found = faces
        .iter()
        .find_map(|&f| bands_of_wall(&editor.image, &editor.users, f).ok())?;
    Some(line_tool::wall_taken_from(&found, base))
}

/// The faces picked that are drawn and not taken away.
pub(in crate::editor) fn picked_faces(editor: &Editor) -> Vec<u32> {
    line_tool::standing_faces(
        &editor.image,
        &editor.session,
        editor.selected.iter().copied(),
    )
}

/// The settings of a new wall line: the look of the wall whose faces are picked when there is one
/// (said in the second part), else the chosen picture or the new faces' picture.
pub(in crate::editor) fn new_wall(editor: &Editor) -> (Wall, Option<String>) {
    let plain = Wall {
        texture: editor.chosen_texture.unwrap_or(editor.new_look.texture),
        reach: rc2k_core::stage_edit::lines::new_wall_reach(
            rc2k_core::stage_edit::new_stage::made_here(&editor.image),
        ),
        ..Wall::default()
    };
    match wall_taken_from(editor, &picked_faces(editor), plain) {
        Some(taken) => (taken, Some("it has the look of the picked wall".to_owned())),
        None => match crate::editor::wall_presets::remembered_on(editor, plain) {
            Some((laid, said)) => (laid, Some(said)),
            None => (plain, None),
        },
    }
}

/// A new wall line through the corners, at the foot, of the faces selected: in order along a
/// wall's foot, or through the lowest corner of each place of other faces.
pub(in crate::editor) fn wall_from_faces(editor: &mut Editor) {
    let faces = picked_faces(editor);
    if faces.is_empty() {
        editor.refuse("no line made: select faces first (a wall's faces, or the ground's)");
        return;
    }
    // In order along a wall's foot, or through the lowest corner of each place of other faces.
    let run = rc2k_core::stage_edit::build::wall_foot_line(&editor.image, &faces)
        .unwrap_or_else(|| line_tool::feet_run(&editor.image, &faces, |n| editor.shown(n)));
    let id = editor.next_line_id();
    let (wall, took) = new_wall(editor);
    let line = match line_tool::line_through(id, wall, &run) {
        Ok(line) => line,
        Err(why) => {
            editor.refuse(why);
            return;
        }
    };
    let message = line_tool::line_through_message(&line, faces.len(), took.as_deref());
    let mut lines = editor.session.lines().to_vec();
    lines.push(line);
    editor.lines.current = Some(id);
    editor.lines.selected.clear();
    set_lines(editor, lines);
    editor.refusal = None;
    editor.message = message;
}

pub(super) fn pole_options(ui: &Ui, editor: &mut Editor, poles: Poles) {
    editor.objects.catalogue.step();
    if let Some(progress) = editor.objects.catalogue.progress() {
        ui.text(progress);
    }
    ui.text(match editor.objects.catalogue.entry(poles.kind) {
        Some(entry) => format!("Object: {}", entry.name()),
        None if poles.kind == 0 => "Object: none chosen".to_owned(),
        None => format!("Object: {}", poles.kind),
    });
    if let Some(kind) = editor.objects.kind.filter(|&k| k != poles.kind)
        && ui.button(format!("Use object {kind} (chosen in the Objects window)"))
    {
        edit(editor, |l, _| {
            l.spec = Spec::Poles(Poles { kind, ..poles });
        });
    }
    if let Some(mm) = metres_field(ui, "Spacing (m)##polesp", poles.spacing) {
        edit(editor, |l, _| {
            l.spec = Spec::Poles(Poles {
                spacing: clamp_spacing(mm),
                ..poles
            });
        });
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(ui, "How far apart the objects stand along the line.");
    }
    if let Some(mm) = metres_field(ui, "Offset to the left (m)##poleso", poles.offset) {
        edit(editor, |l, _| {
            l.spec = Spec::Poles(Poles {
                offset: clamp_offset(mm),
                ..poles
            });
        });
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            "How far to the left of the line the objects stand (negative: to the right).",
        );
    }
    let mut turn = poles.turn;
    ui.set_next_item_width(ui.current_font_size() * 8.0);
    if ui.slider("Turn (degrees)##polest", -180, 180, &mut turn) {
        edit(editor, |l, _| l.spec = Spec::Poles(Poles { turn, ..poles }));
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(ui, "Turns each object about its upright axis.");
    }
    let mut across = poles.across;
    if ui.checkbox("Faces across the line", &mut across) {
        edit(editor, |l, _| {
            l.spec = Spec::Poles(Poles { across, ..poles });
        });
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(ui, "On: each object faces across the line. Off: along it.");
    }
    ui.separator();
    crate::editor::objects_ui::item_part(ui, editor);
}

/// A fence's bands above the first, one row each (height in metres, texture), and the button that
/// takes them from the wall selected in the course.
pub(super) fn fence_bands(ui: &Ui, editor: &mut Editor, fence: Wall) {
    use rc2k_core::stage_edit::build::{MOST_BANDS, bands_of_wall};
    let used = fence.more_bands().len();
    ui.text(format!("Layers above the first: {used}"));
    for k in 0..used {
        let _id = ui.push_id(1000 + k as i32);
        let band = fence.more[k];
        if let Some(mm) = metres_field(ui, "high (m)", band.height) {
            edit(editor, |l, _| {
                l.spec = Spec::Wall(line_tool::with_layer_height(fence, k, mm));
            });
        }
        if ui.is_item_hovered() {
            crate::editor::hint::tip(ui, "How tall this layer is.");
        }
        let mut number = i32::from(band.texture);
        ui.set_next_item_width(ui.current_font_size() * 7.0);
        ui.input_int("texture", &mut number);
        if ui.is_item_hovered() {
            crate::editor::hint::tip(
                ui,
                "The picture of this layer, by its number in the stage's texture list.",
            );
        }
        if ui.is_item_deactivated_after_edit() {
            let table = editor.texture_table();
            match line_tool::listed_texture(&table, number) {
                Some(t) => edit(editor, |l, _| {
                    l.spec = Spec::Wall(line_tool::with_layer_texture(fence, k, t));
                }),
                None => editor.refuse(format!(
                    "not changed: the stage's list has no texture {number}"
                )),
            }
        }
        if ui.button("Take this layer away") {
            edit(editor, |l, _| {
                l.spec = Spec::Wall(line_tool::without_layer(fence, k));
            });
        }
    }
    {
        let _off = ui.begin_disabled_with_cond(used + 1 >= MOST_BANDS);
        if pick_button(ui, editor, PickTarget::WallLayer, "Add a layer: pick...") {
            editor.texture_pick.toggle(PickTarget::WallLayer);
            editor.panels.browser = true;
        }
        if let Some(texture) = editor.texture_pick.take(PickTarget::WallLayer) {
            edit(editor, |l, _| {
                l.spec = Spec::Wall(line_tool::with_layer_added(fence, used, texture));
            });
        }
    }
    let wall = editor
        .selected
        .iter()
        .next()
        .copied()
        .or_else(|| editor.picked_face());
    let _off = ui.begin_disabled_with_cond(wall.is_none());
    if ui.button("Take the layers from the picked wall")
        && let Some(face) = wall
    {
        match bands_of_wall(&editor.image, &editor.users, face) {
            Ok(_) => {
                if let Some(now) = wall_taken_from(editor, &[face], fence) {
                    edit(editor, |l, _| l.spec = Spec::Wall(now));
                }
            }
            Err(why) => editor.refuse(format!("no layers taken: {why}")),
        }
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            "Copies the layers' heights and pictures from the wall you picked (Move tool).",
        );
    }
}

const ONE_SIDED_HELP: &str = "A thin wall is one face seen from both sides. On: it is seen from one side only, as the game's own walls are, with half the faces to draw. From behind it is not drawn.";

const TURNED_HELP: &str = "Which side a one-sided wall is seen from: by default the right-hand side as the line runs from its first point; turned, the left-hand side.";
