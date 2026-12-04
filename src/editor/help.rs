//! The editor's help window (F1): the steps of "How to" and the keys.

use super::state::{Editor, SPEEDS};
use crate::platform::ffi::imgui::ui::{Condition, Ui};

/// The steps of "How to": each a short heading and what to do (the wiki's "How to" says the same).
const HOW_TO: [(&str, &str); 11] = [
    (
        "Fly",
        "W A S D fly, E up, Q down, Shift four times faster; the keypad + and - change the speed (it is shown in the keys list below), the mouse wheel moves the camera forward and back along the view; hold the right mouse button and move the mouse to turn. C puts the camera behind the car. P enters place mode: a click on the ground or the road puts the car there, facing along the course, and C then puts the camera behind it (P again or Escape leaves; a click on no face, on a wall or fence or past the stage's limits is refused).",
    ),
    (
        "The whole stage",
        "M (or the button) shows every face of the stage at once from above, with no draw distance: drag to pan, the wheel zooms, the right button turns and tilts, R fits the stage again, M goes back to the camera. Editing waits for the camera.",
    ),
    (
        "The windows",
        "The tool shelf on the left (T hides and shows it) has the tools, each with its key (1 Move, 2 New face, 3 New wall), the edits, the view switches, and the mod to save into. The Item panel on the right (N) has the selection's coordinates, which can be typed in place (a corner: x, y, z; several: their centre, and a change moves them all), the picked face's properties, the tool's options, the textures and the stage. The bar at the bottom says what was done or why it was refused, and the keys of the tool that is up. F1 (or the Help button) opens this window. Drag a window by its title to move it; the places are remembered.",
    ),
    (
        "Pick",
        "Click a face: the Item panel (N) says what it is (type, texture, surface). Shift+click adds to the selection, a drag draws a box that chooses every face (or corner) inside it that is not hidden behind others (Shift+drag adds, Ctrl+drag takes away), Alt+click again at the same place picks the next face under the cursor, Tab switches between picking faces and corners.",
    ),
    (
        "Take away",
        "With a face picked press Del (or the button) to take it away, again to put it back. Objects taken away show when the stage is loaded again.",
    ),
    (
        "Move",
        "Drag an axis of the handle, or nudge with the arrow keys (x, z) and Page Up / Down (y); Shift makes ten steps. The move tool's mode picks faces or one corner.",
    ),
    (
        "Add a face or a wall",
        "New face: 1. pick the New face tool (2). 2. Choose a texture (click one in the Textures section, or copy the picked face's look). 3. Click the ground for each corner round the edge. 4. Click the first corner again to close the face (or press Enter or Make the face); three corners make a triangle. New wall: 1. pick the New wall tool (3). 2. Choose a texture and a height. 3. Click the ground along the wall, point after point. 4. Press Enter or Make the wall. In these tools a drag draws a box that chooses faces (the first lends its lights); only clicks add corners and points, as their order is the shape. The status line at the bottom says what each click did, or why it was refused. Undo (Ctrl+Z) takes a new face or wall away whole.",
    ),
    (
        "Textures",
        "The Textures section of the Item panel shows the picked face's pictures and a grid of every texture of the game and the enabled mods (filter it, size it, hover for where a texture comes from): click one to put it on the selected faces, star it as a favourite, or right-click it to add it to a collection. A stage of a mod may add textures of other stages (a click does it) or of your own pictures.",
    ),
    (
        "Save",
        "Name the mod (the tool shelf) and press Save (Ctrl+S). The edits go into the mod as an edit list, or, for a stage of the mod's own, as the whole course. The game sees it when the editor is closed.",
    ),
    (
        "New stage",
        "On the advanced page open the list of stages and choose \"new stage\", name it in the form, and create it: flat ground with a straight road, or a copy of the stage it was looked from. It is saved in the mod at once.",
    ),
    (
        "Race it",
        "Close the editor (Esc), switch the mod on in the advanced options and choose the stage (or a rally of the mod) in the stage choice; a new stage is raced like any other.",
    ),
];

/// The help window: the steps of "How to" and the keys.
pub(super) fn how_to_ui(ui: &Ui) {
    let _wrap = ui.push_text_wrap_pos(0.0);
    for (n, (heading, text)) in HOW_TO.iter().enumerate() {
        ui.text(format!("{}. {heading}: {text}", n + 1));
        ui.spacing();
    }
}

/// The keys and the gamepad's buttons, as paragraphs.
pub(super) fn keys_ui(ui: &Ui, editor: &Editor) {
    let _wrap = ui.push_text_wrap_pos(0.0);
    ui.text(format!(
        "Fly: W A S D, Q down, E up, Shift four times faster; the right mouse button turns. Speed {} units/s (keypad + and -); the mouse wheel moves the camera forward and back.",
        SPEEDS[editor.speed]
    ));
    ui.spacing();
    ui.text(
        "Place the car: P, then click the ground or the road; the car stands there on the slope, facing along the course; \
         the engine sound and C (camera behind the car) follow it. P again or Escape leaves; it is not saved, and the next race starts on the start line.",
    );
    ui.spacing();
    ui.text(
        "Whole stage: M. Left button pans, wheel zooms, right button turns and tilts; W A S D pan, \
         Q E zoom, the arrows turn and tilt, R fits the stage again.",
    );
    ui.spacing();
    ui.text(
        "Windows: N the Item panel, T the tool shelf, F1 this help. Tools: 1 Move, 2 New face, 3 New wall; \
         Enter makes the new face or wall.",
    );
    ui.spacing();
    ui.text(
        "Blender keys: Tab switches picking faces and corners (shown at the top right); G grabs the \
         selection and moves it with the mouse (X, Y, Z lock an axis, the same key lets it go; a click or \
         Enter keeps the move, Escape or a right click cancels it; one undo step); H hides the picked faces, \
         Alt+H shows them; Z shows the wireframe round the camera, V the gaps in red (edges no other face covers); \
         Shift+click adds to the selection; drag a box to choose what is inside (Shift adds, Ctrl takes away); \
         Alt+click again at the same place picks the next face under the cursor. \
         Merge: picking corners, click the first corner and then the second (Shift+click adds more), press Ctrl+J and choose At \
         first, At last or At middle (the end edges of two walls merge top with top, foot with foot).",
    );
    ui.spacing();
    ui.text(
        "Move: drag a handle axis, or nudge by the step with the arrow keys (x, z) and Page Up / Down (y), \
         Shift for ten steps; or type a coordinate in the Item panel.",
    );
    ui.spacing();
    ui.text(
        "New faces and walls: pick the tool, click the ground for each corner or point, then make it (Enter); \
         undo takes it away again. Taking an object away shows after the stage is loaded again.",
    );
    ui.spacing();
    ui.text(
        "Gamepad: the left stick flies, the right stick turns, the triggers go down / up, A picks at the cross, \
         B takes away, X next face, Y faces / corner (or makes the new face or wall), the shoulders undo / redo, the D-pad nudges x / z, \
         the stick presses y, Back the speed, Start saves, Back and Start together close.",
    );
}

/// The help window (F1): where it goes and what is in it.
pub(super) fn window(ui: &Ui, editor: &mut Editor, layout: &super::layout::Frame) {
    let mut open = true;
    let size = [
        (layout.width * 0.8).min(layout.scale * 760.0),
        layout.height * 0.8,
    ];
    let at = [
        (layout.width - size[0]) / 2.0,
        (layout.height - size[1]) / 2.0,
    ];
    ui.window("How to use the editor##edit_help")
        .opened(&mut open)
        .size(size, Condition::Appearing)
        .position(at, Condition::Appearing)
        .build(|| {
            how_to_ui(ui);
            ui.separator();
            ui.text("Keys and gamepad");
            keys_ui(ui, editor);
            super::mod_ui::help(ui, editor);
        });
    if !open {
        editor.panels.help = false;
    }
}
