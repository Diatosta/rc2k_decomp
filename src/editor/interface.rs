//! The editor's interface settings: how large its windows and text are, and the compact mode (the
//! shelf's "Interface" group, Ctrl+plus / Ctrl+minus / Ctrl+0). They are the editor's own and
//! outlive a session: kept in `var/rc2k_editor_ui.toml`. The size takes effect on the debug UI's font
//! scale (`debug::imgui_sdl` asks `font_scale` for each frame), where the font is drawn again at
//! the new size from its outlines, so no picture of the text is stretched.

use crate::platform::ffi::imgui::ui::{StyleStackToken, StyleVar, Ui};
use rc2k_core::stage_edit::favourites::{Favourite, Favourites};
use rc2k_core::stage_edit::ui_scale::{
    BANDS, COMPACT_PADDING, COMPACT_SPACING, LEAST_SCALE, MOST_SCALE, SHELF_GROUPS, UiSettings,
    WINDOWS,
};
use rc2k_core::stage_edit::window_places;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

/// The file the settings are kept in, in the game's own path form.
const FILE: &[u8] = b"var\\rc2k_editor_ui.toml";
const FILE_NAME: &str = "var/rc2k_editor_ui.toml";

/// The settings as they are now, and what the file said when it was read.
struct Store {
    settings: UiSettings,
    /// The size the slider shows while it is being dragged (the size is changed on its release, as
    /// the windows would otherwise change under the mouse).
    dragging: Option<f32>,
    /// Why the file was not read: the settings are then the first ones, and are not written over it.
    refused: Option<String>,
    /// What the last write said, when it failed.
    problem: Option<String>,
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);

fn path() -> PathBuf {
    crate::files::host_path(FILE)
}

fn read() -> Store {
    let (settings, refused) = match crate::files::capped_read::read_text_capped(
        &path(),
        crate::files::capped_read::MOST_SETTINGS_BYTES,
    ) {
        Ok(text) => match UiSettings::parse(&text) {
            Ok(settings) => (settings, None),
            Err(why) => (
                UiSettings::default(),
                Some(format!("{FILE_NAME}: {}", why.0)),
            ),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (UiSettings::default(), None),
        Err(e) => (
            UiSettings::default(),
            Some(format!("{FILE_NAME} cannot be read: {e}")),
        ),
    };
    if let Some(why) = &refused {
        crate::program_log::log(&format!("editor: {why}"));
    }
    Store {
        settings,
        dragging: None,
        refused,
        problem: None,
    }
}

/// The store, read from the file the first time it is asked for.
fn store() -> MutexGuard<'static, Option<Store>> {
    let mut guard = STORE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard.get_or_insert_with(read);
    guard
}

/// The settings now.
pub(super) fn settings() -> UiSettings {
    store()
        .as_ref()
        .map_or_else(UiSettings::default, |s| s.settings.clone())
}

/// What `read` makes of the settings now, without copying them (the bands and groups ask each
/// frame).
fn with_settings<R>(read: impl FnOnce(&UiSettings) -> R) -> R {
    match store().as_ref() {
        Some(s) => read(&s.settings),
        None => read(&UiSettings::default()),
    }
}

/// Whether the compact mode is on.
pub(super) fn compact() -> bool {
    settings().compact
}

/// The settings changed and written.
pub(super) fn change(settings: UiSettings) {
    let mut guard = store();
    let Some(store) = guard.as_mut() else {
        return;
    };
    store.settings = settings.clone();
    store.dragging = None;
    if let Some(why) = &store.refused {
        // The change holds for this session; the file is left as it is, and the window says so.
        if store.problem.is_none() {
            crate::program_log::log(&format!(
                "editor: a changed setting is not written (the settings file was refused): {why}"
            ));
            store.problem = Some(format!("not written: {why}"));
        }
        return;
    }
    store.problem = settings
        .to_text()
        .map_err(|e| e.0)
        .and_then(|text| {
            crate::files::write_file::write_whole_atomic(&path(), text.as_bytes())
                .map_err(|e| e.to_string())
        })
        .err();
    if let Some(why) = &store.problem {
        crate::program_log::log(&format!("editor: {FILE_NAME}: {why}"));
    }
}

/// The windows' open state as the editor has it now, by the names of `WINDOWS`.
fn open_windows(editor: &super::state::Editor) -> [(&'static str, bool); 12] {
    [
        ("item", editor.panels.item),
        ("browser", editor.panels.browser),
        ("shelf", editor.panels.shelf),
        ("help", editor.panels.help),
        ("outliner", editor.outliner.open),
        ("sections", editor.sections.open),
        ("details", editor.details.open),
        ("messages", editor.status.window),
        ("paint", editor.paint.open),
        ("rallies", editor.rallies.open),
        ("objects", editor.objects_window.open),
        ("pacenotes", editor.pace.window.open),
    ]
}

/// Puts the windows as the settings say they were left (a new editor's first frame).
pub(super) fn restore(editor: &mut super::state::Editor) {
    let now = settings().windows;
    let on = |name: &str| now.has(&WINDOWS, name);
    editor.panels.item = on("item");
    editor.panels.browser = on("browser");
    editor.panels.shelf = on("shelf");
    editor.panels.help = on("help");
    editor.outliner.open = on("outliner");
    editor.sections.open = on("sections");
    editor.details.open = on("details");
    editor.status.window = on("messages");
    editor.paint.open = on("paint");
    editor.rallies.open = on("rallies");
    editor.objects_window.open = on("objects");
    editor.pace.window.open = on("pacenotes");
}

/// Keeps the windows' open state in the file when it changed (each frame; a workspace put on
/// changes the windows and so is kept as they stand).
pub(super) fn remember(editor: &super::state::Editor) {
    let now = settings();
    let windows = open_windows(editor)
        .into_iter()
        .fold(now.windows, |set, (name, open)| {
            set.with(&WINDOWS, name, open)
        });
    if windows != now.windows {
        change(UiSettings {
            windows,
            ..now.clone()
        });
    }
}

/// The movable windows' floats by the names of `window_places::NAMES` (one each: a window not named
/// there would not be remembered).
fn floats(
    editor: &mut super::state::Editor,
) -> [(&'static str, &mut super::float::Float); rc2k_core::stage_edit::window_places::NAMES.len()] {
    let p = &mut editor.panels;
    [
        ("shelf", &mut p.shelf_at),
        ("item", &mut p.item_at),
        ("browser", &mut p.browser_at),
        ("objects", &mut p.objects_at),
        ("help", &mut p.help_at),
        ("sections", &mut p.sections_at),
        ("details", &mut p.details_at),
        ("outliner", &mut p.outliner_at),
        ("rallies", &mut p.rallies_at),
        ("repair", &mut p.repair_at),
        ("map", &mut editor.overview_map.at),
        ("messages", &mut p.messages_at),
        ("pacenotes", &mut p.pace_at),
    ]
}

/// Keeps the places the player moved or resized windows to, written as soon as they let go.
pub(super) fn remember_places(editor: &mut super::state::Editor) {
    let now = settings();
    let places = floats(editor)
        .into_iter()
        .fold(now.places, |places, (name, float)| {
            float
                .take_settled()
                .map_or(places, |place| places.with(name, place))
        });
    if places != now.places {
        change(UiSettings { places, ..now });
    }
}

/// Forgets every remembered place (Reset the windows): they open at the layout's first places.
pub(super) fn forget_places(editor: &mut super::state::Editor) {
    for (_, float) in floats(editor) {
        float.forget_settled();
    }
    let now = settings();
    if now.places != Default::default() {
        change(UiSettings {
            places: Default::default(),
            ..now
        });
    }
}

/// Where the window `name` is first put and how large: the place the player left it at, kept on the
/// display, or else `first`.
pub(super) fn opening(
    name: &str,
    first: ([f32; 2], [f32; 2]),
    display: [f32; 2],
    bottom: f32,
) -> ([f32; 2], [f32; 2]) {
    let place = window_places::opening(
        settings().places.get(name),
        first_place(first),
        display,
        bottom,
    );
    (place.at, place.size)
}

/// Where the side panel `name` (the tool shelf, the Item panel) is first put and how large: as
/// `opening`, its width kept as a share of the display, at most a third of it.
pub(super) fn side_opening(
    name: &str,
    first: ([f32; 2], [f32; 2]),
    display: [f32; 2],
    bottom: f32,
) -> ([f32; 2], [f32; 2]) {
    let place = window_places::side_opening(
        settings().places.get(name),
        first_place(first),
        display,
        bottom,
    );
    (place.at, place.size)
}

/// The layout's first place of a window, as the remembered places are given.
fn first_place((at, size): ([f32; 2], [f32; 2])) -> window_places::Place {
    window_places::Place {
        at,
        size,
        seen: None,
    }
}

/// Whether a window of the table `WINDOWS` that the editor does not hold itself (the Junctions
/// palette) was left open.
pub(super) fn window_open(name: &str) -> bool {
    with_settings(|s| s.windows.has(&WINDOWS, name))
}

/// A window of the table `WINDOWS` opened or closed, and kept so.
pub(super) fn set_window_open(name: &str, open: bool) {
    let now = settings();
    let windows = now.windows.with(&WINDOWS, name, open);
    if windows != now.windows {
        change(UiSettings {
            windows,
            ..now.clone()
        });
    }
}

/// The commands starred in the palette.
pub(super) fn favourites() -> Favourites {
    with_settings(|s| s.favourites.clone())
}

/// `favourite` starred, or its star taken off, and kept so: whether it is a favourite now, or why
/// the list is not changed.
pub(super) fn toggle_favourite(favourite: &Favourite) -> Result<bool, String> {
    let now = settings();
    let favourites = now.favourites.toggled(favourite)?;
    let on = favourites.has(favourite);
    change(UiSettings { favourites, ..now });
    Ok(on)
}

/// The mod the new-stage form last put a stage into.
pub(super) fn last_stage_mod() -> Option<String> {
    settings().last_stage_mod
}

/// The mod a stage was just made in, kept to open the new-stage form on it next time.
pub(super) fn set_last_stage_mod(id: &str) {
    let now = settings();
    if now.last_stage_mod.as_deref() != Some(id) {
        change(UiSettings {
            last_stage_mod: Some(id.to_owned()),
            ..now
        });
    }
}

/// Whether the shelf's group `title` (of `SHELF_GROUPS`) is unfolded.
pub(super) fn group_open(title: &str) -> bool {
    with_settings(|s| s.shelf.has(&SHELF_GROUPS, title))
}

/// The shelf's group `title` unfolded or folded, and kept so.
pub(super) fn set_group_open(title: &str, open: bool) {
    let now = settings();
    let shelf = now.shelf.with(&SHELF_GROUPS, title, open);
    if shelf != now.shelf {
        change(UiSettings {
            shelf,
            ..now.clone()
        });
    }
}

/// The name in `BANDS` of the band `title` of the panel `context` ("line", "section", "box").
fn band_name(context: &str, title: &str) -> Option<&'static str> {
    BANDS
        .iter()
        .map(|(name, _)| *name)
        .find(|name| name.split_once(' ') == Some((context, title)))
}

/// Whether the band `title` of the panel `context` is unfolded (one that is not in `BANDS` is not).
pub(super) fn band_open(context: &str, title: &str) -> bool {
    band_name(context, title).is_some_and(|name| with_settings(|s| s.bands.has(&BANDS, name)))
}

/// The band `title` of the panel `context` unfolded or folded, and kept so.
pub(super) fn set_band_open(context: &str, title: &str, open: bool) {
    let Some(name) = band_name(context, title) else {
        return;
    };
    let now = settings();
    let bands = now.bands.with(&BANDS, name, open);
    if bands != now.bands {
        change(UiSettings { bands, ..now });
    }
}

/// The size changed by `steps` (the commands' and the keys' way).
pub(super) fn step_size(steps: i32) {
    change(settings().stepped(steps));
}

/// The first size given back.
pub(super) fn reset_size() {
    change(UiSettings {
        scale: UiSettings::default().scale,
        ..settings()
    });
}

/// The keys: Ctrl+plus and Ctrl+minus (the number row's or the keypad's) change the size by a step,
/// Ctrl+0 gives the first size back. `pressed` says whether a key went down this frame.
pub(super) fn take_keys(pressed: &dyn Fn(usize) -> bool) {
    use super::run::key;
    let steps = i32::from(pressed(key::EQUALS) || pressed(key::KEYPAD_PLUS))
        - i32::from(pressed(key::MINUS) || pressed(key::KEYPAD_MINUS));
    if steps != 0 {
        step_size(steps);
    }
    if pressed(key::ZERO) {
        reset_size();
    }
}

/// The ImGui font scale for a window of height `height` pixels while the editor is open.
pub(super) fn font_scale(height: f32) -> f32 {
    settings().font_scale(height)
}

/// The spacing styles the compact mode asks for, pushed for the editor's windows. The styles pop,
/// last pushed first, when it is dropped (the fields are in the order they pop in).
pub(super) struct CompactStyles<'ui> {
    _window: Option<StyleStackToken<'ui>>,
    _frame: Option<StyleStackToken<'ui>>,
    _spacing: Option<StyleStackToken<'ui>>,
}

impl<'ui> CompactStyles<'ui> {
    /// The styles pushed, when the compact mode is on.
    pub(super) fn push(ui: &'ui Ui) -> Self {
        if !compact() {
            return Self {
                _window: None,
                _frame: None,
                _spacing: None,
            };
        }
        let style = ui.clone_style();
        let shrink = |v: [f32; 2], by: f32| [v[0] * by, v[1] * by];
        let spacing = ui.push_style_var(StyleVar::ItemSpacing(shrink(
            style.item_spacing(),
            COMPACT_SPACING,
        )));
        let frame = ui.push_style_var(StyleVar::FramePadding(shrink(
            style.frame_padding(),
            COMPACT_PADDING,
        )));
        let window = ui.push_style_var(StyleVar::WindowPadding(shrink(
            style.window_padding(),
            COMPACT_PADDING,
        )));
        Self {
            _window: Some(window),
            _frame: Some(frame),
            _spacing: Some(spacing),
        }
    }
}

/// The shelf's "Interface" group.
pub(super) fn group(ui: &Ui) {
    let (now, shown, refused, problem) = {
        let guard = store();
        let Some(store) = guard.as_ref() else {
            return;
        };
        (
            store.settings.clone(),
            store.dragging.unwrap_or(store.settings.scale),
            store.refused.clone(),
            store.problem.clone(),
        )
    };
    let mut size = shown;
    ui.set_next_item_width(ui.content_region_avail()[0] * 0.55);
    let moved = ui
        .slider_config("Size", LEAST_SCALE, MOST_SCALE)
        .try_display_format("%.2fx")
        .is_ok_and(|slider| slider.build(&mut size));
    let released = ui.is_item_deactivated_after_edit();
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "How large the editor's text and windows are (Ctrl+plus, Ctrl+minus, Ctrl+0). Takes effect when the slider is let go.",
        );
    }
    if moved && let Some(store) = store().as_mut() {
        store.dragging = Some(size);
    }
    if released {
        change(UiSettings {
            scale: UiSettings::snapped(size),
            ..now.clone()
        });
    }
    let mut follow = now.follow_height;
    if ui.checkbox("Follow the window's height", &mut follow) {
        change(UiSettings {
            follow_height: follow,
            ..now.clone()
        });
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "On: the text grows with the window's height and Size multiplies that. Off: Size is the whole size (1.00x is the 13 pixel text the windows were laid out for).",
        );
    }
    let mut compact = now.compact;
    if ui.checkbox("Compact", &mut compact) {
        change(UiSettings {
            compact,
            ..now.clone()
        });
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "Tighter spacing between the controls, and the grey help notes shortened to a mark: hover it for the note.",
        );
    }
    let mut strip = !super::steps::hidden();
    if ui.checkbox("Next-step strip", &mut strip) {
        super::steps::set_hidden(!strip);
    }
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            "The strip along the top of the view for a stage of a mod: road, details, map, rally, mod on, test drive.",
        );
    }
    ui.text_disabled(format!("Text is {:.0} pixels high", ui.current_font_size()));
    if let Some(why) = refused.or(problem) {
        let _wrap = ui.push_text_wrap_pos(0.0);
        ui.text_colored(super::layout::REFUSED, format!("Not saved: {why}"));
    }
}
