//! The outliner (F4): one window listing everything the player made, in groups: the lines (roads,
//! walls, poles), the objects, the sections, the reference pictures, the faces taken away, and the
//! entries of the open mode's document by the kind that made them. A click selects a thing and
//! brings it into view, an eye hides it from view (or shows it), a box filters the rows by name,
//! and every group says how many it holds. The rules (the groups, the rows a filter and the folds
//! leave, what hidden means) are `rc2k_core::stage_edit::outline`; this reads the editor into
//! them and carries out the clicks.
//!
//! The rows are drawn through a clipper, so a document of hundreds of entries or a stage with
//! thousands of faces taken away costs only the rows on the screen.

use super::state::{Editor, Tool};
use crate::platform::ffi::imgui::ui::{ListClipper, StyleColor, Ui};
use rc2k_core::stage_edit::image::UNIT;
use rc2k_core::stage_edit::outline::{
    self, Group, GroupId, Hidden, ItemId, Row, bounds, eye_hides, frame_distance, header_text,
    hidden_of,
};
use rc2k_core::stage_edit::pick::{Hit, taken_away_listed};
use std::collections::BTreeSet;

/// The pitch a camera is given when it is put before something (looking down a little).
const FRAME_PITCH: f64 = -0.5;
/// The colour of a thing hidden from view, of an entry the build left out, and of a group's header.
const DIMMED: [f32; 4] = [0.6, 0.6, 0.62, 1.0];
const SKIPPED: [f32; 4] = [1.0, 0.3, 0.3, 1.0];
const EYE: [f32; 4] = [0.85, 0.9, 1.0, 1.0];
const EYE_OFF: [f32; 4] = [0.55, 0.55, 0.6, 1.0];
/// The share of the window's width the names take; the details are in the rest.
const NAME_SHARE: f32 = 0.55;
/// The most characters of a filter.
const MOST_FILTER: usize = 64;

/// What the window keeps between frames.
#[derive(Default)]
pub struct State {
    pub open: bool,
    /// The filter box's text.
    filter: String,
    /// The groups folded up.
    collapsed: BTreeSet<GroupId>,
    /// The objects the player put, found again when the course or the lines change.
    objects: Option<ObjectsFound>,
}

/// The objects found, and what they were found for.
struct ObjectsFound {
    key: (u32, usize, usize),
    /// The object faces, with the kind of the object when the stage's table says.
    list: Vec<(u32, Option<u32>)>,
}

impl State {
    /// The window opened with `group` unfolded (the other places that listed these things link
    /// here).
    pub fn show(&mut self, group: GroupId) {
        self.open = true;
        self.collapsed.remove(&group);
        self.filter.clear();
    }
}

/// F4: the window opened or closed.
pub(super) fn toggle(editor: &mut Editor) {
    editor.outliner.open = !editor.outliner.open;
}

/// The objects the player put (faces added that are objects, not taken away and not made by a
/// line), found again when the course, the edits or the lines have changed.
fn find_objects(editor: &mut Editor) {
    let key = (
        editor.course_revision,
        editor.session.steps(),
        editor.session.lines().len(),
    );
    if editor
        .outliner
        .objects
        .as_ref()
        .is_some_and(|o| o.key == key)
    {
        return;
    }
    let owned: BTreeSet<u32> = editor
        .session
        .lines()
        .iter()
        .flat_map(|l| l.owned.iter().map(|o| o.face))
        .collect();
    let prefs = super::objects::stage_prefs(editor);
    let first = editor.session.base().faces as usize;
    let list = editor
        .image
        .faces
        .iter()
        .enumerate()
        .skip(first)
        .filter(|(n, face)| {
            rc2k_core::stage_edit::look::is_object(face)
                && !editor.session.is_removed(*n as u32)
                && !owned.contains(&(*n as u32))
        })
        .map(|(n, face)| {
            let kind = prefs
                .as_ref()
                .and_then(|p| p.slot_kind(face[1]))
                .filter(|&k| k != 0);
            (n as u32, kind)
        })
        .collect();
    editor.outliner.objects = Some(ObjectsFound { key, list });
}

/// The groups of the window, in their order: those with nothing in them are left out of the rows.
fn groups(editor: &Editor) -> Vec<Group> {
    let mut groups = vec![Group::new(
        GroupId::Lines,
        "Lines",
        editor
            .session
            .lines()
            .iter()
            .map(|l| ItemId::Line(l.id))
            .collect(),
    )];
    let objects = if super::host_edits::takes_objects(editor) {
        // A mode that takes the objects keeps them as entries of its document.
        Vec::new()
    } else {
        editor
            .outliner
            .objects
            .as_ref()
            .map(|o| {
                o.list
                    .iter()
                    .map(|&(face, _)| ItemId::Object(face))
                    .collect()
            })
            .unwrap_or_default()
    };
    groups.push(Group::new(GroupId::Objects, "Objects", objects));
    groups.push(Group::new(
        GroupId::Sections,
        "Sections",
        (0..editor.sections.doc.items().len())
            .map(ItemId::Section)
            .collect(),
    ));
    groups.push(Group::new(
        GroupId::References,
        "Reference pictures",
        (0..editor.refs.list.items.len())
            .map(ItemId::Reference)
            .collect(),
    ));
    groups.push(Group::new(
        GroupId::TakenAway,
        "Faces taken away",
        taken_away_listed(
            editor.session.list().removed.keys().copied(),
            editor.image.faces.len(),
        )
        .into_iter()
        .map(ItemId::Face)
        .collect(),
    ));
    if let Some(open) = editor.modes.open.as_ref() {
        let kind_name = |kind: u16| {
            open.spec
                .kinds
                .iter()
                .find(|k| k.id == kind)
                .map_or_else(|| format!("kind {kind}"), |k| k.name.clone())
        };
        let made = outline::entry_groups(
            open.document.entries().iter().map(|e| (e.id, e.kind)),
            kind_name,
        );
        groups.extend(made);
    }
    groups
}

/// What a row shows of its thing.
struct Look {
    label: String,
    detail: String,
    /// Whether it is hidden from view; none: it has nothing to hide.
    hidden: Option<Hidden>,
    chosen: bool,
    /// Why the build left the thing out (it is drawn red, with the reason on hover).
    left_out: Option<String>,
}

/// The faces a line made.
fn line_faces(editor: &Editor, id: u32) -> impl Iterator<Item = u32> + '_ {
    editor
        .session
        .line(id)
        .into_iter()
        .flat_map(|l| l.owned.iter().map(|o| o.face))
}

/// How one thing is shown. None: the thing is gone (the lists changed under the frame).
fn look(editor: &Editor, id: &ItemId) -> Option<Look> {
    match *id {
        ItemId::Line(n) => {
            let line = editor.session.line(n)?;
            let made = line.owned.len();
            Some(Look {
                label: if line.is_built() {
                    line.label()
                } else {
                    format!("{} (not applied)", line.label())
                },
                detail: format!(
                    "{}, {}",
                    super::words::count(line.points.len(), "point"),
                    super::words::count(made, "face"),
                ),
                hidden: (made > 0).then(|| hidden_of(line_faces(editor, n), &editor.view_hidden)),
                chosen: editor.tool == Tool::Line && editor.lines.current == Some(n),
                left_out: None,
            })
        }
        ItemId::Object(face) => {
            let kind = editor
                .outliner
                .objects
                .as_ref()?
                .list
                .iter()
                .find(|(f, _)| *f == face)
                .and_then(|(_, k)| *k);
            let bytes = editor.image.faces.get(face as usize)?;
            let label = match kind {
                Some(kind) => editor
                    .objects
                    .catalogue
                    .entry(kind)
                    .map_or_else(|| format!("Object {kind}"), super::objects::Entry::name),
                None => format!("Object (slot {})", bytes[1]),
            };
            let detail = editor.shown_place(bytes).map_or_else(String::new, |p| {
                let m = |c: i32| f64::from(c) / f64::from(UNIT);
                format!("x {:.1}, z {:.1}", m(p[0]), m(p[2]))
            });
            Some(Look {
                label,
                detail,
                hidden: Some(hidden_of([face], &editor.view_hidden)),
                chosen: editor.selected.contains(&face),
                left_out: None,
            })
        }
        ItemId::Section(n) => {
            let section = editor.sections.doc.items().get(n)?;
            Some(Look {
                label: section.shown_name(n),
                detail: format!("from checkpoint {}", section.start),
                hidden: None,
                chosen: editor.sections.open && editor.sections.selected == n,
                left_out: None,
            })
        }
        ItemId::Reference(n) => {
            let r = editor.refs.list.items.get(n)?;
            let file = r.path.rsplit(['/', '\\']).next().unwrap_or(&r.path);
            Some(Look {
                label: format!("{}: {file}", r.side.name()),
                detail: format!("{:.0} m wide, opacity {:.2}", r.width, r.opacity),
                hidden: Some(if r.visible { Hidden::No } else { Hidden::All }),
                chosen: false,
                left_out: None,
            })
        }
        ItemId::Face(face) => Some(Look {
            label: format!("face {face}"),
            detail: String::new(),
            hidden: Some(hidden_of([face], &editor.view_hidden)),
            chosen: editor.selected.contains(&face),
            left_out: None,
        }),
        ItemId::Entry(id) => {
            let open = editor.modes.open.as_ref()?;
            let entry = open.document.entry(id)?;
            let label = open
                .spec
                .kinds
                .iter()
                .find(|k| k.id == entry.kind)
                .map_or_else(
                    || format!("kind {}", entry.kind),
                    |k| rc2k_core::stage_edit::document::view::title(k, &entry.payload),
                );
            Some(Look {
                label,
                detail: String::new(),
                hidden: None,
                chosen: open.chosen.contains(&id),
                left_out: open.skipped.get(&id).cloned(),
            })
        }
    }
}

/// What a click asked for.
enum Act {
    /// A thing chosen (with Ctrl: added to the choice, where things are chosen several at once: faces,
    /// objects and entries).
    Choose(ItemId, bool),
    Eye(ItemId),
    GroupEye(GroupId),
    Fold(GroupId),
}

/// The faces and pictures a group's eye acts on, found when it is clicked.
fn group_faces(editor: &Editor, group: &Group) -> Vec<u32> {
    group
        .items
        .iter()
        .flat_map(|item| match *item {
            ItemId::Line(n) => line_faces(editor, n).collect::<Vec<u32>>(),
            ItemId::Object(f) | ItemId::Face(f) => vec![f],
            _ => Vec::new(),
        })
        .collect()
}

/// Whether a group has things with an eye.
fn has_eyes(id: GroupId) -> bool {
    matches!(
        id,
        GroupId::Lines | GroupId::Objects | GroupId::References | GroupId::TakenAway
    )
}

/// The window's contents.
pub(super) fn body(ui: &Ui, editor: &mut Editor) {
    find_objects(editor);
    let groups = groups(editor);
    {
        let _width = ui.push_item_width(-1.0);
        ui.input_text("##outline_filter", &mut editor.outliner.filter)
            .hint("filter by name")
            .build();
    }
    if editor.outliner.filter.chars().count() > MOST_FILTER {
        editor.outliner.filter = editor.outliner.filter.chars().take(MOST_FILTER).collect();
    }
    let rows = {
        let view: &Editor = editor;
        outline::rows(
            &groups,
            &view.outliner.collapsed,
            &view.outliner.filter,
            |item| look(view, item).map_or_else(String::new, |l| l.label),
        )
    };
    let footer = ui.text_line_height_with_spacing() * 2.2;
    let mut acts = Vec::new();
    ui.child_window("outline rows")
        .size([0.0, (ui.content_region_avail()[1] - footer).max(footer)])
        .border(true)
        .build(ui, || {
            if rows.is_empty() {
                ui.text_disabled(if editor.outliner.filter.trim().is_empty() {
                    "Nothing made yet: lines, objects, reference pictures and the faces taken away are listed here."
                } else {
                    "Nothing has that name."
                });
            }
            let pitch = ui.text_line_height_with_spacing();
            let clipper = ListClipper::new(rows.len()).items_height(pitch).begin(ui);
            for at in clipper.iter() {
                let _id = ui.push_id(at as i32);
                match rows[at] {
                    Row::Header { group, shown } => {
                        draw_header(ui, editor, &groups[group], shown, &mut acts);
                    }
                    Row::Item { group, item } => {
                        draw_item(ui, editor, &groups[group].items[item], &mut acts);
                    }
                }
            }
        });
    ui.text_disabled("Click: select and bring into view | eye: hide | Alt+H shows all hidden");
    for act in acts {
        carry_out(editor, &groups, act);
    }
}

fn draw_header(ui: &Ui, editor: &Editor, group: &Group, shown: usize, acts: &mut Vec<Act>) {
    let folded =
        editor.outliner.collapsed.contains(&group.id) && editor.outliner.filter.trim().is_empty();
    let state = if has_eyes(group.id) {
        match group.id {
            GroupId::References => {
                let all =
                    !group.items.is_empty() && editor.refs.list.items.iter().all(|r| !r.visible);
                let any = editor.refs.list.items.iter().any(|r| !r.visible);
                Some(if all {
                    Hidden::All
                } else if any {
                    Hidden::Part
                } else {
                    Hidden::No
                })
            }
            _ => {
                let faces = group_faces(editor, group);
                (!faces.is_empty()).then(|| hidden_of(faces, &editor.view_hidden))
            }
        }
    } else {
        None
    };
    if eye(ui, "##group_eye", state) {
        acts.push(Act::GroupEye(group.id));
    }
    ui.same_line();
    let text = format!(
        "{} {}",
        if folded { ">" } else { "v" },
        header_text(&group.title, group.items.len(), shown)
    );
    if ui.selectable_config(format!("{text}##group")).build() {
        acts.push(Act::Fold(group.id));
    }
}

fn draw_item(ui: &Ui, editor: &Editor, id: &ItemId, acts: &mut Vec<Act>) {
    let Some(look) = look(editor, id) else {
        return;
    };
    if eye(ui, "##eye", look.hidden) {
        acts.push(Act::Eye(*id));
    }
    ui.same_line();
    let dim = look.hidden == Some(Hidden::All);
    let width = ui.content_region_avail()[0];
    let colour = if look.left_out.is_some() {
        Some(SKIPPED)
    } else if dim {
        Some(DIMMED)
    } else {
        None
    };
    let _colour = colour.map(|c| ui.push_style_color(StyleColor::Text, c));
    let clicked = ui
        .selectable_config(format!("{}##item", look.label))
        .selected(look.chosen)
        .size([
            if look.detail.is_empty() {
                width
            } else {
                width * NAME_SHARE
            },
            0.0,
        ])
        .build();
    drop(_colour);
    if let Some(why) = &look.left_out
        && ui.is_item_hovered()
    {
        super::hint::tip(ui, format!("Did not apply: {why}"));
    }
    if clicked {
        acts.push(Act::Choose(*id, ui.io().key_ctrl()));
    }
    if !look.detail.is_empty() {
        ui.same_line();
        ui.text_disabled(&look.detail);
    }
}

/// An eye button, the width of two letters: open when the thing is shown, struck out when it is
/// hidden, half open (a hollow pupil) when some of it is. Nothing drawn, and no button, for a thing
/// with nothing to hide. True when it was clicked.
fn eye(ui: &Ui, id: &str, state: Option<Hidden>) -> bool {
    let height = ui.text_line_height();
    let size = [height * 1.5, height];
    let at = ui.cursor_screen_pos();
    let Some(state) = state else {
        ui.dummy(size);
        return false;
    };
    let clicked = ui.invisible_button(id, size);
    if ui.is_item_hovered() {
        super::hint::tip(
            ui,
            match state {
                Hidden::All => "Hidden from view: click to show",
                _ => "Click to hide from view",
            },
        );
    }
    let colour = if state == Hidden::All { EYE_OFF } else { EYE };
    let (centre, half, lid) = (
        [at[0] + size[0] / 2.0, at[1] + size[1] / 2.0],
        size[0] * 0.42,
        height * 0.3,
    );
    let list = ui.get_window_draw_list();
    // The lids: two arcs meeting at the corners of the eye.
    const STEPS: usize = 8;
    for side in [-1.0f32, 1.0] {
        let mut last = [centre[0] - half, centre[1]];
        for k in 1..=STEPS {
            let x = -1.0 + 2.0 * k as f32 / STEPS as f32;
            let next = [centre[0] + x * half, centre[1] + side * lid * (1.0 - x * x)];
            list.add_line(last, next, colour).thickness(1.3).build();
            last = next;
        }
    }
    list.add_circle(centre, lid * 0.55, colour)
        .filled(state == Hidden::No)
        .thickness(1.3)
        .build();
    if state == Hidden::All {
        list.add_line(
            [centre[0] - half, centre[1] + lid * 1.1],
            [centre[0] + half, centre[1] - lid * 1.1],
            colour,
        )
        .thickness(1.6)
        .build();
    }
    clicked
}

/// A face picked (the way a click in the view does), for the faces listed.
fn pick_face(editor: &mut Editor, face: u32) {
    editor.hits = vec![Hit {
        face,
        distance: 0.0,
    }];
    editor.picked = 0;
    editor.selected = std::iter::once(face).collect();
    editor.sync_corners();
}

/// The camera put before a box `extent` units across with its middle at `middle` (metres), as a
/// look at it from where the camera looks now; an orthographic view keeps its direction and scale.
fn bring_into_view(editor: &mut Editor, middle: [f64; 3], extent: f64) {
    editor.map = None;
    if let Some(ortho) = editor.views.ortho.as_mut() {
        ortho.target = middle;
        return;
    }
    editor.camera.pitch = FRAME_PITCH;
    let ahead = super::run::forward(&editor.camera);
    let distance = frame_distance(extent);
    for k in 0..3 {
        editor.camera.place[k] = middle[k] - ahead[k] * distance;
    }
}

/// A line chosen and the camera put before it.
fn choose_line(editor: &mut Editor, id: u32) {
    editor.tool = Tool::Line;
    super::lines::choose_line(editor, id);
    let Some(line) = editor.session.line(id).cloned() else {
        return;
    };
    let ground = super::lines::ground_of(editor);
    let unit = f64::from(UNIT);
    let places = line
        .points
        .iter()
        .map(|p| super::lines::world(&ground, p, 0.0).map(|c| f64::from(c) / unit));
    if let Some((middle, extent)) = bounds(places) {
        bring_into_view(editor, middle, extent);
    }
}

/// One click carried out.
fn carry_out(editor: &mut Editor, groups: &[Group], act: Act) {
    match act {
        Act::Fold(group) => {
            if !editor.outliner.collapsed.remove(&group) {
                editor.outliner.collapsed.insert(group);
            }
        }
        Act::Choose(item, add) => choose(editor, item, add),
        Act::Eye(item) => {
            let faces: Vec<u32> = match item {
                ItemId::Line(n) => line_faces(editor, n).collect(),
                ItemId::Object(f) | ItemId::Face(f) => vec![f],
                ItemId::Reference(n) => {
                    toggle_reference(editor, n);
                    return;
                }
                _ => return,
            };
            let hide = eye_hides(hidden_of(faces.iter().copied(), &editor.view_hidden));
            set_hidden(editor, &faces, hide);
        }
        Act::GroupEye(id) => {
            let Some(group) = groups.iter().find(|g| g.id == id) else {
                return;
            };
            if id == GroupId::References {
                let hide = editor.refs.list.items.iter().any(|r| r.visible);
                for r in &mut editor.refs.list.items {
                    r.visible = !hide;
                }
                editor.refs.dirty = true;
                return;
            }
            let faces = group_faces(editor, group);
            let hide = eye_hides(hidden_of(faces.iter().copied(), &editor.view_hidden));
            set_hidden(editor, &faces, hide);
        }
    }
}

fn toggle_reference(editor: &mut Editor, n: usize) {
    if let Some(r) = editor.refs.list.items.get_mut(n) {
        r.visible = !r.visible;
        editor.refs.dirty = true;
    }
}

/// `faces` hidden from view or shown again (the view only: nothing is edited), as H does.
fn set_hidden(editor: &mut Editor, faces: &[u32], hide: bool) {
    if faces.is_empty() {
        return;
    }
    if hide {
        editor.view_hidden.extend(faces.iter().copied());
        // What is hidden cannot stay picked: the point of hiding is to reach what is behind it.
        editor.selected.retain(|f| !editor.view_hidden.contains(f));
        editor.hits.clear();
        editor.picked = 0;
        editor.sync_corners();
    } else {
        for f in faces {
            editor.view_hidden.remove(f);
        }
    }
    editor.scene_stale = true;
    editor.course_changed();
    editor.message = format!(
        "{} {} (Alt+H shows all hidden)",
        super::words::count(faces.len(), "face"),
        if hide {
            "hidden from view"
        } else {
            "shown again"
        }
    );
}

/// A thing chosen and brought into view.
fn choose(editor: &mut Editor, item: ItemId, add: bool) {
    match item {
        ItemId::Line(n) => choose_line(editor, n),
        ItemId::Object(face) | ItemId::Face(face) if add => {
            // Ctrl+click adds the face to the faces picked, or lets it go when it is among them;
            // the camera stays where it is.
            let chosen = rc2k_core::stage_edit::selection::toggled(&editor.selected, face);
            pick_face(editor, face);
            editor.selected = chosen;
            editor.message = format!(
                "{} picked",
                super::words::count(editor.selected.len(), "face")
            );
        }
        ItemId::Object(face) | ItemId::Face(face) => {
            pick_face(editor, face);
            super::run::look_at_face(editor, face);
            editor.message = if editor.session.is_removed(face) {
                format!("face {face}: taken away")
            } else {
                format!("face {face}")
            };
        }
        ItemId::Section(n) => {
            editor.sections.selected = n;
            editor.sections.section_source = 0;
            editor.sections.open = true;
            let place = editor
                .sections
                .doc
                .items()
                .get(n)
                .and_then(|s| editor.sections.places.get(s.start as usize))
                .cloned();
            if let Some(place) = place {
                super::mod_ui::focus(editor, place);
            }
        }
        ItemId::Reference(n) => {
            let Some(r) = editor.refs.list.items.get(n) else {
                return;
            };
            let (side, middle) = (r.side, r.world_point(r.centre));
            editor.map = None;
            editor.views.go_to(&mut editor.camera, side);
            if let Some(ortho) = editor.views.ortho.as_mut() {
                ortho.target = middle;
            }
        }
        ItemId::Entry(id) => {
            super::mod_panel::choose_entry(editor, id, add);
            super::mod_panel::go_to_entry(editor, id);
        }
    }
}
