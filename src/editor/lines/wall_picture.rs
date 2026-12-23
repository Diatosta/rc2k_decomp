//! The picture of the wall being edited (the Wall tab): the wall as it repeats, every column of
//! pictures side by side and every layer on top of each other, in its own proportion. A click
//! chooses a picture of it; what is under the picture is about the one chosen: its texture, how it
//! lies, its column and its layer.

use super::*;
use crate::editor::flow::Flow;
use crate::editor::thumbs::Look as Thumb;
use crate::platform::ffi::imgui::ui::DrawListMut;
use rc2k_core::stage_edit::placement::{FaceAxis, Turn, flipped, turned_in_face};
use rc2k_core::stage_edit::wall_pattern::{Grid, LAYERS, MOST_COLUMNS};
use rc2k_core::stage_edit::wall_picture::{Room, WallPicture, face_places, lie_words};

/// The most the picture is high and one of its columns wide, in font sizes.
const MOST_HIGH_EMS: f32 = 12.0;
const MOST_COLUMN_EMS: f32 = 9.0;
const BEHIND: [f32; 4] = [0.16, 0.18, 0.21, 1.0];
const NO_PICTURE: [f32; 4] = [0.3, 0.3, 0.3, 1.0];
const CHOSEN_RIM: [f32; 4] = [1.0, 0.9, 0.1, 1.0];
const HOVER_RIM: [f32; 4] = [1.0, 1.0, 1.0, 0.8];
const POST: [f32; 4] = [0.0, 0.0, 0.0, 0.45];
/// The pictures of the pattern itself, and of its repeats after it (dimmed: they are the same ones).
pub(in crate::editor) const FULL: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const REPEATED: [f32; 4] = [1.0, 1.0, 1.0, 0.4];

/// The column and layer chosen in the picture, held to those `wall` has.
pub(in crate::editor) fn chosen_cell(editor: &Editor, wall: &Wall) -> (usize, usize) {
    let (column, layer) = editor.lines.wall_cell;
    (
        column.min(wall.columns() - 1),
        layer.min(wall.layer_count() - 1),
    )
}

/// The wall's picture and the settings of the picture chosen in it.
pub(super) fn section(ui: &Ui, editor: &mut Editor, wall: Wall) {
    picture(ui, editor, &wall);
    let (column, layer) = chosen_cell(editor, &wall);
    ui.text(format!(
        "Column {} of {}, layer {} of {} from the ground",
        column + 1,
        wall.columns(),
        layer + 1,
        wall.layer_count()
    ));
    {
        let _id = ui.push_id("wall cell");
        look_picker(
            ui,
            editor,
            PickTarget::FenceSides,
            "Picture",
            "none chosen",
            Look {
                texture: wall.texture_at(layer, column),
                ..Look::default()
            },
            |editor, look| {
                edit(editor, |l, _| {
                    l.spec = Spec::Wall(wall.with_texture_at(layer, column, look.texture));
                });
            },
        );
    }
    lie_row(ui, editor, wall, column, layer);
    column_row(ui, editor, wall, column);
    layer_row(ui, editor, wall, layer);
    crate::editor::wall_presets::take_picked_ui(ui, editor, wall);
}

/// The pictures of a wall drawn with their top left at `at`, the pattern's repeats in the tint
/// `repeats`: `cell` gives a column's and layer's picture and how it lies.
pub(in crate::editor) fn paint(
    list: &DrawListMut<'_>,
    at: [f32; 2],
    shown: &WallPicture,
    repeats: [f32; 4],
    cell: &dyn Fn(usize, usize) -> (Option<Thumb>, u8),
) {
    for place in 0..shown.drawn {
        let left = at[0] + place as f32 * shown.column;
        for (layer, &[top, high]) in shown.layers.iter().enumerate() {
            let (from, to) = (
                [left, at[1] + top],
                [left + shown.column, at[1] + top + high],
            );
            let (tile, order) = cell(place % shown.columns, layer);
            let Some(Thumb::Ready {
                page,
                top_left,
                bottom_right,
            }) = tile
            else {
                list.add_rect(from, to, NO_PICTURE).build();
                continue;
            };
            let uv = face_places(order).map(|p| {
                std::array::from_fn(|k| top_left[k] + (bottom_right[k] - top_left[k]) * p[k])
            });
            let tint = if place < shown.columns { FULL } else { repeats };
            list.add_image_quad(
                page,
                from,
                [to[0], from[1]],
                to,
                [from[0], to[1]],
                uv[0],
                uv[1],
                uv[3],
                uv[2],
                tint,
            );
        }
        list.add_line([left, at[1]], [left, at[1] + shown.height], POST)
            .build();
    }
}

/// The picture itself: drawn, hovered and clicked.
fn picture(ui: &Ui, editor: &mut Editor, wall: &Wall) {
    let em = ui.current_font_size();
    let grid = wall.grid();
    let shown = WallPicture::new(
        wall.columns(),
        wall.spacing,
        &grid.heights,
        Room {
            width: ui.content_region_avail()[0].max(em),
            height: em * MOST_HIGH_EMS,
            column: em * MOST_COLUMN_EMS,
        },
    );
    let at = ui.cursor_screen_pos();
    let end = [at[0] + shown.width, at[1] + shown.height];
    let pressed = ui.invisible_button("##wall picture", [shown.width, shown.height.max(1.0)]);
    let mouse = ui.io().mouse_pos();
    let under = ui
        .is_item_hovered()
        .then(|| shown.cell_at([mouse[0] - at[0], mouse[1] - at[1]]))
        .flatten();
    let chosen = chosen_cell(editor, wall);
    let table = editor.texture_table();
    let slots = crate::editor::preset_pictures::slot_table(editor);
    let list = ui.get_window_draw_list();
    {
        // The columns drawn past the width are cut, and the whole to what the panel shows.
        let _clip = list.push_clip_rect(at, end, true);
        list.add_rect(at, end, BEHIND).filled(true).build();
        paint(&list, at, &shown, REPEATED, &|column, layer| {
            let (texture, order) = grid.columns[column][layer];
            let record = slots.get(usize::from(texture)).and_then(|s| s.record);
            let tile = crate::editor::browser::id_of_texture(editor, &table, texture)
                .map(|id| crate::editor::thumbs::tile(&id, record));
            (tile, order)
        });
        let rim = |(column, layer): (usize, usize), colour: [f32; 4]| {
            let [top, high] = shown.layers[layer];
            let left = at[0] + column as f32 * shown.column;
            list.add_rect(
                [left + 1.0, at[1] + top + 1.0],
                [left + shown.column - 1.0, at[1] + top + high - 1.0],
                colour,
            )
            .thickness(2.0)
            .build();
        };
        if let Some(cell) = under {
            rim(cell, HOVER_RIM);
        }
        rim(chosen, CHOSEN_RIM);
    }
    if let Some((column, layer)) = under {
        let (texture, order) = grid.columns[column][layer];
        let named = match texture {
            0 => "no picture".to_owned(),
            n => format!("texture {n}, {}", lie_words(order)),
        };
        crate::editor::hint::tip(
            ui,
            format!(
                "Column {}, layer {} from the ground: {named}. Click to choose it.",
                column + 1,
                layer + 1
            ),
        );
        if pressed {
            editor.lines.wall_cell = (column, layer);
        }
    }
}

/// How the chosen picture lies, and the buttons that turn and mirror it.
fn lie_row(ui: &Ui, editor: &mut Editor, wall: Wall, column: usize, layer: usize) {
    let order = wall.order_at(layer, column);
    let lay = |editor: &mut Editor, order: u8| {
        edit(editor, |l, _| {
            let mut now = wall;
            now.pattern.orders[column][layer] = order;
            l.spec = Spec::Wall(now);
        });
    };
    let mut flow = Flow::of_window(ui);
    let turn = "Turns this picture a quarter to the right.";
    if row_button(ui, &mut flow, "Turn", false, turn) {
        lay(editor, turned_in_face(order, Turn::Right));
    }
    let mirror = "Mirrors this picture left to right.";
    if row_button(ui, &mut flow, "Mirror", false, mirror) {
        lay(editor, flipped(order, FaceAxis::Side));
    }
    flow.next_text(ui, lie_words(order));
    ui.text_disabled(lie_words(order));
}

/// The wall made of `grid` as `change` leaves it, one step; the cell chosen is `then`.
fn change_grid(
    editor: &mut Editor,
    wall: Wall,
    then: (usize, usize),
    change: impl FnOnce(&mut Grid) -> bool,
) {
    let mut grid = wall.grid();
    if change(&mut grid) {
        edit(editor, |l, _| l.spec = Spec::Wall(wall.with_grid(&grid)));
        editor.lines.wall_cell = then;
    }
}

/// A button of a row that breaks where the panel is narrow, greyed when `off`, with its tip.
fn row_button(ui: &Ui, flow: &mut Flow, label: &str, off: bool, help: &str) -> bool {
    flow.next_button(ui, label);
    let pressed = {
        let _off = ui.begin_disabled_with_cond(off);
        ui.button(label)
    };
    if ui.is_item_hovered() {
        crate::editor::hint::tip(ui, help);
    }
    pressed
}

/// The buttons of the chosen column: moved along the wall, another added after it, taken away.
fn column_row(ui: &Ui, editor: &mut Editor, wall: Wall, column: usize) {
    let (_, layer) = chosen_cell(editor, &wall);
    let columns = wall.columns();
    let _id = ui.push_id("wall column");
    let mut flow = Flow::of_window(ui);
    ui.align_text_to_frame_padding();
    flow.next_text(ui, "Column:");
    ui.text("Column:");
    let mut button =
        |label: &str, off: bool, help: &str| row_button(ui, &mut flow, label, off, help);
    if button("Add", columns >= MOST_COLUMNS, COLUMN_HELP) {
        change_grid(editor, wall, (column + 1, layer), |g| {
            g.repeat_column(column)
        });
    }
    if button(
        "Take away",
        columns < 2,
        "This column is taken out of the pattern.",
    ) {
        change_grid(editor, wall, (column.saturating_sub(1), layer), |g| {
            g.take_column(column)
        });
    }
    if button(
        "Left",
        column == 0,
        "This column changes places with the one before it.",
    ) {
        change_grid(editor, wall, (column - 1, layer), |g| {
            g.swap_columns(column, column - 1)
        });
    }
    if button(
        "Right",
        column + 1 >= columns,
        "This column changes places with the one after it.",
    ) {
        change_grid(editor, wall, (column + 1, layer), |g| {
            g.swap_columns(column, column + 1)
        });
    }
}

const COLUMN_HELP: &str = "The pictures repeat along the wall in columns, each one post spacing wide: this adds a column after the chosen one, with its pictures (4 columns at most).";

/// The chosen layer's height and its buttons: moved up and down, another added over it, taken away.
fn layer_row(ui: &Ui, editor: &mut Editor, wall: Wall, layer: usize) {
    let (column, _) = chosen_cell(editor, &wall);
    let layers = wall.layer_count();
    let _id = ui.push_id("wall layer");
    let mut flow = Flow::of_window(ui);
    ui.align_text_to_frame_padding();
    flow.next_text(ui, "Layer:");
    ui.text("Layer:");
    let add = "Add above...";
    flow.next_button(ui, pick_label(editor, PickTarget::WallLayer, add));
    {
        let _off = ui.begin_disabled_with_cond(layers >= LAYERS);
        if pick_button(ui, editor, PickTarget::WallLayer, add) {
            editor.texture_pick.toggle(PickTarget::WallLayer);
            editor.panels.browser = true;
        }
    }
    if let Some(texture) = editor.texture_pick.take(PickTarget::WallLayer) {
        change_grid(editor, wall, (column, layer + 1), |g| {
            g.add_layer_over(layer, texture)
        });
    }
    let mut button =
        |label: &str, off: bool, help: &str| row_button(ui, &mut flow, label, off, help);
    if button(
        "Take away",
        layers < 2,
        "This layer is taken away: the ones above it come down.",
    ) {
        change_grid(editor, wall, (column, layer.saturating_sub(1)), |g| {
            g.take_layer(layer)
        });
    }
    if button(
        "Down",
        layer == 0,
        "This layer changes places with the one under it.",
    ) {
        change_grid(editor, wall, (column, layer - 1), |g| {
            g.swap_layers(layer, layer - 1)
        });
    }
    if button(
        "Up",
        layer + 1 >= layers,
        "This layer changes places with the one over it.",
    ) {
        change_grid(editor, wall, (column, layer + 1), |g| {
            g.swap_layers(layer, layer + 1)
        });
    }
    let label = if layers == 1 {
        "Height (m)##wallh"
    } else {
        "Layer height (m)##wallh"
    };
    if let Some(mm) = metres_field(ui, label, wall.layer_height(layer)) {
        edit(editor, |l, _| {
            l.spec = Spec::Wall(wall.with_layer_height(layer, clamp_height(mm)));
        });
    }
    if ui.is_item_hovered() {
        crate::editor::hint::tip(
            ui,
            if layers == 1 {
                "How tall the wall is."
            } else {
                "How tall the chosen layer is."
            },
        );
    }
}
