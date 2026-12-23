//! The panels of the wall, fence and pole lines, and what puts a wall on faces picked.

use super::*;

/// Whether the Lines tool is up with a fence as the line being edited.
pub(in crate::editor) fn fence_is_edited(editor: &Editor) -> bool {
    editor.tool == Tool::Line && matches!(current(editor).map(|l| l.spec), Some(Spec::Wall(_)))
}

/// A texture clicked in the browser while the Lines tool is up and a fence is the line being
/// edited: it becomes the picture chosen in the fence's picture (as it would for faces). False when
/// no fence is being edited, so the click goes where it goes otherwise.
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
    let (column, layer) = super::wall_picture::chosen_cell(editor, &fence);
    edit(editor, |l, _| {
        l.spec = Spec::Wall(fence.with_texture_at(layer, column, texture));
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
             \"Take the look of the picked faces\", or press \
             \"Pick...\" in the Wall tab and click a texture in the Textures window.",
        );
    }
}

/// The wall line's settings by hand.
pub(super) fn wall_customised(ui: &Ui, editor: &mut Editor, fence: Wall) {
    let mut flow = crate::editor::flow::Flow::of_window(ui);
    flow.next_text(ui, "Kind:");
    ui.text("Kind:");
    let trees = tree_textures(editor);
    for preset in WallPreset::ALL {
        flow.next_label(ui, preset.label());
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
    super::wall_picture::section(ui, editor, fence);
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
    // A block with a board (the look "Road closed") has it on one edge, facing one way.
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
                "The board stands on the block's far edge, its front seen from the right of the way the line runs: this turns it to face the left.",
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

const ONE_SIDED_HELP: &str = "A thin wall is one face seen from both sides. On: it is seen from one side only, as the game's own walls are, with half the faces to draw. From behind it is not drawn.";

const TURNED_HELP: &str = "Which side a one-sided wall is seen from: by default the right-hand side as the line runs from its first point; turned, the left-hand side.";
