//! The right-click menu of the view: a right click that does not drag (the right button held and
//! moved is the camera's turn) opens a menu of what can be done to the selection, at the mouse. Its
//! first lines are the player's favourites (starred in the command palette) that are about what
//! was right-clicked; then the command table's menu commands (`rc2k_core::stage_edit::commands::MENU`)
//! and the open mod mode's commands. A command that cannot be run is greyed with its reason.
//!
//! The menu, and the menus it opens (the merge menu, a mod's popup), are kept by the keyboard as well
//! as the mouse (`rc2k_core::stage_edit::commands::menu_key`): Up and Down move the highlight,
//! Right or Enter runs the highlighted line, Left goes back and Escape closes. While one is open the
//! editor's own keys wait.

use super::commands::{Action, Entry, menu_lines, run_action};
use super::palette::{line, tail_width, text_width};
use super::state::Editor;
use crate::platform::ffi::imgui::ui::{Key, Ui};
use rc2k_core::stage_edit::commands::{Cmd, MenuKey, MenuMove, menu_key};
use rc2k_core::stage_edit::favourites::Clicked;
use rc2k_core::stage_edit::right_click::Press;
use rc2k_core::stage_edit::weld::strip_places;

const MENU: &str = "view menu";

/// The right button's state in the view.
pub struct State {
    /// The right button went down in the view and is still down.
    pub press: Option<Press>,
    /// The menu is to open at the next frame's draw.
    pub ask: bool,
    /// The menu is open.
    pub open: bool,
    /// What the right click that opened the menu was on.
    pub clicked: Clicked,
    /// The line the keyboard has highlighted.
    chosen: Option<usize>,
    /// Why the faces picked cannot be collapsed, worked out when the menu opened (the strip's test
    /// is too long to make at every frame of a large selection).
    collapse_why: Option<String>,
    /// The line just run opened a menu of its own (the merge menu): Left there comes back here.
    pub back: bool,
    /// The menu is to open again (Left in a menu it opened): asked at the next frame, as the menu
    /// left is closing in this one.
    pub reopen: bool,
    /// Frames the editor's own keys still wait after a menu closed: the game's keys come a frame
    /// after the menus' (the Escape or Enter that closed one is not the editor's too).
    pub quiet: u8,
}

impl Default for State {
    fn default() -> Self {
        Self {
            press: None,
            ask: false,
            open: false,
            clicked: Clicked::Ground,
            chosen: None,
            collapse_why: None,
            back: false,
            reopen: false,
            quiet: 0,
        }
    }
}

/// The menus' state in words, for the remote probe: whether the right-click menu is open, what it was
/// opened on and its highlighted line; whether the merge menu is open and its highlighted line.
#[cfg(all(debug_ui, feature = "remote"))]
pub(super) fn describe(editor: &Editor) -> String {
    format!(
        "menu {} on {} lit {:?}; merge menu {} lit {:?}",
        editor.context.open,
        editor.context.clicked.name(),
        editor.context.chosen,
        editor.merge_open,
        editor.merge_chosen
    )
}

/// The selection in words, the menu's first line.
fn header(editor: &Editor) -> String {
    if editor.tool == super::state::Tool::Line {
        let line = super::lines::current(editor);
        return match (editor.context.clicked, line) {
            (Clicked::LinePoint, Some(line)) => match editor.lines.selected.len() {
                1 => format!(
                    "point {} of {}",
                    editor.lines.selected.first().map_or(0, |k| k + 1),
                    line.label()
                ),
                n => format!("{} of {}", super::words::count(n, "point"), line.label()),
            },
            (Clicked::Line, Some(line)) => line.label(),
            _ => "the ground".to_owned(),
        };
    }
    let faces = super::panel::faces_to_act_on(editor);
    match faces.as_slice() {
        [] => "nothing picked".to_owned(),
        [one] => format!("face {one} picked"),
        many => format!("{} picked", super::words::count(many.len(), "face")),
    }
}

/// The frames the editor's keys wait after a menu closed.
const QUIET_FRAMES: u8 = 2;

/// A menu of the view closed: the keys that closed it are not the editor's too.
pub(super) fn closed(editor: &mut Editor) {
    editor.context.quiet = QUIET_FRAMES;
}

/// Whether the editor's own keys wait: a menu of the view is open, or one closed a moment ago. A
/// frame's call counts the moment down.
pub(super) fn keys_wait(editor: &mut Editor) -> bool {
    let quiet = editor.context.quiet > 0;
    editor.context.quiet = editor.context.quiet.saturating_sub(1);
    quiet || editor.context.open || editor.merge_open || editor.modes.popup.is_some()
}

/// The key of a menu pressed this frame, if any.
pub(super) fn key_pressed(ui: &Ui) -> Option<MenuKey> {
    let any = |keys: &[Key]| keys.iter().any(|&k| ui.is_key_pressed(k));
    if any(&[Key::UpArrow]) {
        Some(MenuKey::Up)
    } else if any(&[Key::DownArrow]) {
        Some(MenuKey::Down)
    } else if any(&[Key::RightArrow, Key::Enter, Key::KeypadEnter]) {
        Some(MenuKey::Open)
    } else if any(&[Key::LeftArrow]) {
        Some(MenuKey::Back)
    } else if any(&[Key::Escape]) {
        Some(MenuKey::Close)
    } else {
        None
    }
}

/// Whether the mouse moved this frame: a line it is over is then the highlighted one (a still
/// mouse leaves the keyboard's highlight where it is).
pub(super) fn mouse_moved(ui: &Ui) -> bool {
    ui.io().mouse_delta() != [0.0, 0.0]
}

/// Why the picked faces cannot be collapsed, when they are not one strip.
fn collapse_why(editor: &Editor) -> Option<String> {
    let faces = super::panel::faces_to_act_on(editor);
    if faces.is_empty() {
        return None;
    }
    strip_places(&editor.image, &faces)
        .err()
        .map(|why| format!("not one strip: {why}"))
}

/// The menu, once a frame: opened when asked, a click on a line (or Enter on the highlighted one)
/// runs it.
pub(super) fn draw(ui: &Ui, editor: &mut Editor) {
    let ask = std::mem::take(&mut editor.context.ask);
    if std::mem::take(&mut editor.context.reopen) {
        editor.context.ask = true;
    }
    if ask {
        ui.open_popup(MENU);
        editor.context.chosen = None;
        editor.context.collapse_why = collapse_why(editor);
    }
    let mut run = None;
    let mut refused = None;
    let head = header(editor);
    let (favourites, rest) = if ui.is_popup_open(MENU) {
        let lines = menu_lines(
            editor,
            editor.context.clicked,
            &super::interface::favourites(),
        );
        (lines.favourites, lines.rest)
    } else {
        (Vec::new(), Vec::new())
    };
    let why = editor.context.collapse_why.clone();
    let entries: Vec<Entry> = favourites
        .iter()
        .chain(&rest)
        .cloned()
        .map(|mut e| {
            if e.action == Action::Stage(Cmd::Collapse) && e.why.is_none() {
                e.why.clone_from(&why);
            }
            e
        })
        .collect();
    let starred = favourites.len();
    let mut chosen = editor.context.chosen;
    ui.popup(MENU, || {
        ui.text_disabled(&head);
        ui.separator();
        // The keys line up at the right of the widest line.
        let pad = ui.clone_style().window_padding()[0];
        let gap = ui.current_font_size();
        let wide = entries
            .iter()
            .map(|e| text_width(ui, e) + gap + tail_width(ui, e, false))
            .fold(ui.calc_text_size(&head)[0], f32::max);
        let moved = mouse_moved(ui);
        for (n, entry) in entries.iter().enumerate() {
            if n == starred && starred > 0 {
                ui.separator();
            }
            if line(ui, entry, chosen == Some(n), n, pad + wide, false) {
                run = Some(entry.action);
            }
            if moved && ui.is_item_hovered() {
                chosen = Some(n);
            }
        }
        if let Some(key) = key_pressed(ui) {
            match menu_key(chosen, entries.len(), key) {
                MenuMove::Choose(n) => chosen = Some(n),
                MenuMove::Run(n) => match &entries[n].why {
                    None => {
                        run = Some(entries[n].action);
                        ui.close_current_popup();
                    }
                    Some(why) => refused = Some(format!("{}: {why}", entries[n].label)),
                },
                MenuMove::Back | MenuMove::Close => ui.close_current_popup(),
                MenuMove::Stay => {}
            }
        }
    });
    editor.context.chosen = chosen;
    let was_open = editor.context.open;
    editor.context.open = ui.is_popup_open(MENU);
    if was_open && !editor.context.open {
        closed(editor);
    }
    if let Some(why) = refused {
        editor.refuse(why);
    }
    if let Some(action) = run {
        // The merges open a menu of their own, which Left leaves for this one.
        editor.context.back = matches!(
            action,
            Action::Stage(Cmd::Collapse | Cmd::MergeCorners | Cmd::MergePairs)
        );
        run_action(editor, action);
    }
    // The ground's place a line would start at is the open menu's only.
    if !editor.context.open && !editor.context.ask {
        editor.lines.menu_place = None;
    }
}
