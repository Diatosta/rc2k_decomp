//! What the editor's one table of commands (`rc2k_core::stage_edit::commands`) needs from the
//! editor: the rule that says why a command cannot be run now (the rules that grey the buttons), the
//! doing of it (the one place the shelf, the keys, the palette and the right-click menu all run it
//! from), and the entries the palette and the menu list, the open mod mode's commands among them.

use super::mode::Request;
use super::picture_ui::{Op, SHIFT_SHARE};
use super::state::{Editor, Target, Tool};
use rc2k_core::programs::editor::ui::{command_enabled, disabled_reason};
use rc2k_core::stage_edit::commands::{Cmd, Kind, MENU};
use rc2k_core::stage_edit::favourites::{Clicked, Favourite, Favourites, applies, mode_applies};
use rc2k_core::stage_edit::light::LightEdit;
use rc2k_core::stage_edit::line_menu;
use rc2k_core::stage_edit::placement::{MirrorAxis, Turn};
use rc2k_core::stage_edit::weld::MergeKind;
use rc2k_program::editor::mode::HostEdits;

/// What an entry of the palette or the menu does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    /// A command of the table.
    Stage(Cmd),
    /// The command of this number of the open mode.
    ModCommand(usize),
    /// The tool of this number of the open mode.
    ModTool(usize),
}

/// A line of the palette or the menu.
#[derive(Clone, Debug)]
pub(super) struct Entry {
    pub action: Action,
    pub label: String,
    pub group: String,
    pub key: String,
    pub help: String,
    /// Why it cannot be run now.
    pub why: Option<String>,
    /// What starring it in the palette keeps (`None`: it cannot be a favourite, as a mode's tool).
    pub favourite: Option<Favourite>,
}

/// The lines of the right-click menu: the favourites about what was clicked, then the rest.
pub(super) struct MenuLines {
    pub favourites: Vec<Entry>,
    pub rest: Vec<Entry>,
}

/// The picture op a command is, when it is one.
pub(super) fn op_of(cmd: Cmd) -> Option<Op> {
    Some(match cmd {
        Cmd::LayFromAbove => Op::FromAbove,
        Cmd::LayAlong => Op::LayAlong,
        Cmd::TurnLeft => Op::Turn(Turn::Left),
        Cmd::TurnRight => Op::Turn(Turn::Right),
        Cmd::FlipAlong => Op::Flip { along: true },
        Cmd::FlipAcross => Op::Flip { along: false },
        Cmd::RepeatTwice => Op::Repeat(2.0),
        Cmd::RepeatHalf => Op::Repeat(0.5),
        Cmd::MirrorAcross => Op::Mirror(MirrorAxis::Across, true),
        Cmd::MirrorUpDown => Op::Mirror(MirrorAxis::UpDown, true),
        Cmd::ShiftLeft => Op::Shift([-SHIFT_SHARE, 0.0]),
        Cmd::ShiftRight => Op::Shift([SHIFT_SHARE, 0.0]),
        Cmd::ShiftUp => Op::Shift([0.0, -SHIFT_SHARE]),
        Cmd::ShiftDown => Op::Shift([0.0, SHIFT_SHARE]),
        _ => return None,
    })
}

/// What the command is called now: a few say what they would do.
pub(super) fn label(editor: &Editor, cmd: Cmd) -> String {
    match cmd {
        Cmd::TakeAway => {
            let faces = super::panel::faces_to_take_away(editor);
            if editor.mode_takes(HostEdits::HIDE) {
                "Delete".to_owned()
            } else if !faces.is_empty() && faces.iter().all(|&f| editor.session.is_removed(f)) {
                "Put back".to_owned()
            } else {
                cmd.label().to_owned()
            }
        }
        Cmd::PlaceCar if editor.placing => "Leave place mode".to_owned(),
        Cmd::WholeStage if editor.map.is_some() => "Back to the camera".to_owned(),
        _ => cmd.label().to_owned(),
    }
}

/// The label with its key after it.
pub(super) fn label_with_key(editor: &Editor, cmd: Cmd) -> String {
    let key = cmd.key_name();
    if key.is_empty() {
        label(editor, cmd)
    } else {
        format!("{} ({key})", label(editor, cmd))
    }
}

/// Why `cmd` cannot be run now, or `None`: the rules that grey the buttons, one place.
pub(super) fn why_not(editor: &Editor, cmd: Cmd) -> Option<String> {
    let info = cmd.info();
    if info.edits && editor.map.is_some() {
        return Some("editing waits for the camera (M leaves the whole-stage view)".to_owned());
    }
    if super::line_menu_ui::is_own(cmd) {
        return super::line_menu_ui::why_not(editor, cmd);
    }
    let faces = super::panel::faces_to_act_on(editor);
    let no_face = || Some("no face is picked".to_owned());
    match cmd {
        Cmd::Save => super::panel::save_unavailable(editor).map(str::to_owned),
        Cmd::Undo => (!editor.can_undo()).then(|| "nothing to undo".to_owned()),
        Cmd::Redo => (!editor.can_redo()).then(|| "nothing to redo".to_owned()),
        Cmd::TakeAway if editor.tool == Tool::Line => editor
            .lines
            .selected
            .is_empty()
            .then(|| "choose a point of a line first".to_owned()),
        Cmd::TakeAway if super::panel::corners_decide(editor) => {
            super::panel::faces_to_take_away(editor)
                .is_empty()
                .then(|| "no face has all its corners picked".to_owned())
        }
        Cmd::TakeAway | Cmd::Hide if faces.is_empty() => no_face(),
        Cmd::SelectNone => (!editor.has_selection()).then(|| "nothing is picked".to_owned()),
        Cmd::Grab if editor.tool == Tool::Line => editor
            .lines
            .selected
            .is_empty()
            .then(|| "choose a point of a line first".to_owned()),
        Cmd::Grab => editor
            .moving_points()
            .is_empty()
            .then(|| "pick faces or corners first".to_owned()),
        Cmd::TurnScale => (!super::turn_scale_ui::takes_r(editor)
            && editor.tool != Tool::Object
            && super::panel::selected_objects(editor).is_empty())
        .then(|| "pick faces, corners or objects first (the Move tool)".to_owned()),
        Cmd::MergeCorners => (editor.merge_picks.len() < 2).then(|| {
            "pick two corners first (Tab for corners, click one, Shift+click the other)".to_owned()
        }),
        Cmd::MergePairs => (editor.merge_picks.len() < 4)
            .then(|| "pick two rows of corners first (four corners at least)".to_owned()),
        Cmd::Collapse => editor
            .selected
            .is_empty()
            .then(|| "pick a strip of faces first".to_owned()),
        Cmd::CopyPicture => {
            (editor.selected.len() < 2).then(|| "select two or more faces (Shift+click)".to_owned())
        }
        Cmd::WallLineFromFaces => super::lines::picked_faces(editor)
            .is_empty()
            .then(|| "select faces first (a wall's faces, or the ground's)".to_owned()),
        Cmd::ReverseLine => super::lines::why_not_reversed(editor),
        Cmd::JoinLines => super::lines_join_ui::why_not_joined(editor),
        Cmd::TestDrive => super::steps::test_drive_why(editor),
        Cmd::PaintMode | Cmd::Eyedropper => None,
        Cmd::Darken | Cmd::Lighten => {
            if !matches!(editor.tool, Tool::Move | Tool::Mod) {
                Some("the Move tool (1) is for dressing faces".to_owned())
            } else if editor.moving_points().is_empty() && !editor.mode_takes(HostEdits::LIGHT) {
                Some("pick corners (Tab) or faces first".to_owned())
            } else {
                None
            }
        }
        Cmd::FrameFace => editor
            .picked_face()
            .is_none()
            .then(|| "no face is picked".to_owned()),
        Cmd::ShowProblem => (!super::problem_spot::has_place(editor))
            .then(|| "no refusal of a road line has a place to show".to_owned()),
        Cmd::NextPlace | Cmd::PreviousPlace => {
            super::mode_places::why_not(editor).map(str::to_owned)
        }
        Cmd::StageDetails | Cmd::SectionsWindow | Cmd::MakeMap
            if matches!(editor.target, Target::Program) =>
        {
            Some("this course is built by a mod's program: its page and looks are those of the stages it joins".to_owned())
        }
        Cmd::PaceNotesWindow | Cmd::AddPaceNote => {
            super::pace_notes_ui::why_not(editor).map(str::to_owned)
        }
        Cmd::PlayPaceNote => super::pace_notes_ui::play_why(editor),
        Cmd::NewStageWindow => (!super::stage_ui::form_applies(editor))
            .then(|| "a new stage is made from a stage of the game that is open".to_owned()),
        Cmd::ApplyLine => (editor.tool != Tool::Line || editor.lines.current.is_none())
            .then(|| "no line is being edited: the Lines tool (4) with a line chosen".to_owned()),
        Cmd::StartRoad => super::lines::road_unavailable(editor).map(str::to_owned),
        Cmd::PointBox => (editor.tool != Tool::Line)
            .then(|| "the Lines tool (4) has the road point's box".to_owned()),
        cmd => match op_of(cmd) {
            Some(op) => picture_why(editor, op),
            None => None,
        },
    }
}

/// Why the picture op cannot be made on the selected faces (the section's buttons' rule).
fn picture_why(editor: &Editor, op: Op) -> Option<String> {
    if !matches!(editor.tool, Tool::Move | Tool::Mod) {
        return Some("the Move tool (1) is for dressing faces".to_owned());
    }
    if super::panel::looks_to_change(editor).is_empty() {
        return Some("select a drawn face first".to_owned());
    }
    editor
        .picture_why
        .iter()
        .find(|(of, _)| *of == op)
        .map(|(_, why)| why.clone())
}

/// Makes `cmd` happen (it has been found fit: `why_not` said nothing; if it is run anyway the
/// action's own refusal says why in the status line).
pub(super) fn run(editor: &mut Editor, cmd: Cmd) {
    if super::line_menu_ui::is_own(cmd) {
        super::line_menu_ui::run(editor, cmd);
        return;
    }
    if let Some(op) = op_of(cmd) {
        // The mirrors are switches: a command on a picture that has the mirror puts it off.
        editor.picture_op = Some(match op {
            Op::Mirror(axis, _) => Op::Mirror(
                axis,
                editor.picture_mirror[axis as usize] != super::item_panel::Stand::On,
            ),
            op => op,
        });
        return;
    }
    match cmd {
        Cmd::Save => {
            super::panel::save_now(editor);
        }
        Cmd::Undo => super::panel::undo(editor),
        Cmd::Redo => super::panel::redo(editor),
        Cmd::Help => {
            editor.panels.help = !editor.panels.help;
            if editor.panels.help {
                editor.panels.help_topic = super::help::topic_of_tool(editor);
            }
        }
        Cmd::CloseEditor => editor.request_close(),
        Cmd::ToolMove => editor.tool = Tool::Move,
        Cmd::ToolFace => editor.tool = Tool::Face,
        Cmd::ToolObject => editor.tool = Tool::Object,
        Cmd::ToolLines => editor.tool = Tool::Line,
        Cmd::ToolSculpt => editor.tool = Tool::Sculpt,
        Cmd::TakeAway => {
            if editor.tool == Tool::Line {
                super::lines::delete_selected(editor);
            } else {
                super::panel::toggle_removed(editor);
            }
        }
        Cmd::Hide => editor.asks.hide = Some(true),
        Cmd::ShowHidden => editor.asks.hide = Some(false),
        Cmd::SelectNone => {
            editor.let_go_selection();
            editor.message = "selection let go".to_owned();
        }
        Cmd::SwitchPicking => super::panel::switch_mode(editor),
        Cmd::Grab => editor.asks.grab = true,
        Cmd::TurnScale => {
            if super::turn_scale_ui::takes_r(editor) {
                super::turn_scale_ui::begin(editor);
            } else {
                super::panel::begin_turn(editor);
            }
        }
        Cmd::Knife => super::knife_ui::begin(editor),
        Cmd::Split => super::face_copy_ui::split(editor),
        Cmd::Extrude => editor.asks.extrude = true,
        Cmd::Duplicate => editor.asks.duplicate = true,
        Cmd::MergeCorners => editor.asks.merge = Some(MergeKind::Corners),
        Cmd::MergePairs => editor.asks.merge = Some(MergeKind::Pairs),
        Cmd::Collapse => editor.asks.merge = Some(MergeKind::Collapse),
        Cmd::CopyPicture => super::panel::copy_picture(editor),
        Cmd::WallLineFromFaces => {
            let before = editor.session.lines().len();
            super::lines::wall_from_faces(editor);
            if editor.session.lines().len() > before {
                editor.tool = Tool::Line;
            }
        }
        Cmd::ReverseLine => super::lines::reverse_current(editor),
        Cmd::JoinLines => super::lines_join_ui::join_current(editor),
        Cmd::PaintMode => {
            editor.message =
                "hold X and sweep the left button over the faces (the wheel sets the brush)"
                    .to_owned();
        }
        Cmd::Eyedropper => {
            editor.message =
                "hold I and click a face to take its look; the clicks after give it".to_owned();
        }
        Cmd::Darken | Cmd::Lighten => {
            let step = editor.light_step.clamp(1, 128) as i16;
            let by = if cmd == Cmd::Darken { -step } else { step };
            super::panel::light_corners(editor, LightEdit::Step(by));
        }
        Cmd::Wireframe => {
            editor.wireframe = !editor.wireframe;
            editor.nearby_stale = true;
            editor.message = format!("wireframe {}", if editor.wireframe { "on" } else { "off" });
        }
        Cmd::Gaps => {
            editor.show_gaps = !editor.show_gaps;
            editor.nearby = None;
            editor.message = format!(
                "gaps {}",
                if editor.show_gaps {
                    "shown in red"
                } else {
                    "hidden"
                }
            );
        }
        Cmd::Overlaps => super::overlaps::toggle(editor),
        Cmd::WorkLight => super::work_light::toggle(editor),
        Cmd::WholeStage => editor.toggle_map(),
        Cmd::MapWindow => editor.overview_map.toggle(),
        Cmd::FrameFace => editor.look_at = editor.picked_face(),
        Cmd::ShowProblem => super::problem_spot::show(editor),
        Cmd::NextPlace => super::mode_places::go_next(editor, true),
        Cmd::PreviousPlace => super::mode_places::go_next(editor, false),
        Cmd::BehindCar => editor.behind_car = true,
        Cmd::PlaceCar => super::place_car::toggle(editor),
        Cmd::FasterFlying => editor.step_speed(1),
        Cmd::SlowerFlying => editor.step_speed(-1),
        Cmd::PointBox => editor.lines.point_box.focus = Some(super::point_box::BoxField::First),
        Cmd::ItemPanel => editor.panels.item = !editor.panels.item,
        Cmd::Shelf => editor.panels.shelf = !editor.panels.shelf,
        Cmd::Browser => editor.panels.browser = !editor.panels.browser,
        Cmd::Rallies => super::rallies_ui::toggle(editor),
        Cmd::TestDrive => match super::steps::test_drive_why(editor) {
            Some(why) => editor.refuse(format!("no test drive: {why}")),
            None => editor.test_drive = true,
        },
        Cmd::NextSteps => super::steps::set_hidden(!super::steps::hidden()),
        Cmd::StageDetails => editor.details.open = !editor.details.open,
        Cmd::SectionsWindow => editor.sections.open = !editor.sections.open,
        Cmd::OutlinerWindow => super::outliner::toggle(editor),
        Cmd::MessagesWindow => editor.status.window = !editor.status.window,
        Cmd::JunctionsWindow => {
            let open = super::interface::window_open("junctions");
            super::interface::set_window_open("junctions", !open);
        }
        Cmd::NewStageWindow => editor.form.show = !editor.form.show,
        Cmd::MakeMap => editor.pictures.ask = true,
        Cmd::ApplyLine => {
            if let Some(id) = editor.lines.current {
                super::lines::apply(editor, id);
            }
        }
        Cmd::StartRoad | Cmd::StartWalls | Cmd::StartPoles | Cmd::StartStream => {
            let kind = match cmd {
                Cmd::StartRoad => super::lines::NewLine::Road,
                Cmd::StartPoles => super::lines::NewLine::Poles,
                Cmd::StartStream => super::lines::NewLine::Stream,
                _ => super::lines::NewLine::Walls,
            };
            super::line_menu_ui::start(editor, kind);
        }
        Cmd::BiggerInterface => super::interface::step_size(1),
        Cmd::SmallerInterface => super::interface::step_size(-1),
        Cmd::ResetInterface => super::interface::reset_size(),
        Cmd::ObjectsWindow => editor.objects_window.open = !editor.objects_window.open,
        Cmd::PaceNotesWindow => super::pace_notes_ui::toggle(editor),
        Cmd::AddPaceNote => super::pace_notes_ui::add_here(editor),
        Cmd::PlayPaceNote => super::pace_notes_ui::play_selected(editor),
        Cmd::ResetWindows => {
            super::interface::forget_places(editor);
            editor.panels.refit = true;
            editor.message = "the windows are back at their first places".to_owned();
        }
        // The Lines tool's menu commands were run above.
        Cmd::PointSplit
        | Cmd::PointStartLine
        | Cmd::PointFinishLine
        | Cmd::JunctionTLeft
        | Cmd::JunctionTRight
        | Cmd::JunctionForkLeft
        | Cmd::JunctionForkRight
        | Cmd::JunctionCrossroads
        | Cmd::JunctionSquareLeft
        | Cmd::JunctionSquareRight
        | Cmd::SideRoadHere
        | Cmd::SectionHere
        | Cmd::BendRadius
        | Cmd::DeletePoints
        | Cmd::TakeLineAway
        | Cmd::SelectWholeLine
        | Cmd::WallAlongRoad
        | Cmd::TieStartHere
        | Cmd::TieEndHere => {}
        // The picture ops were done above.
        Cmd::LayFromAbove
        | Cmd::LayAlong
        | Cmd::TurnLeft
        | Cmd::TurnRight
        | Cmd::FlipAlong
        | Cmd::FlipAcross
        | Cmd::MirrorAcross
        | Cmd::MirrorUpDown
        | Cmd::RepeatTwice
        | Cmd::RepeatHalf
        | Cmd::ShiftLeft
        | Cmd::ShiftRight
        | Cmd::ShiftUp
        | Cmd::ShiftDown => {}
    }
}

/// Makes an entry's action happen.
pub(super) fn run_action(editor: &mut Editor, action: Action) {
    match action {
        Action::Stage(cmd) => run(editor, cmd),
        Action::ModCommand(index) => editor.modes.requests.push(Request::Command {
            index,
            modifiers: 0,
        }),
        Action::ModTool(n) => editor.modes.requests.push(Request::Tool(n)),
    }
}

/// The entry of a command of the table.
fn stage_entry(editor: &Editor, cmd: Cmd) -> Entry {
    let info = cmd.info();
    let hold = (info.kind == Kind::Hold).then_some("hold the key; the palette cannot do it");
    Entry {
        action: Action::Stage(cmd),
        label: label(editor, cmd),
        group: info.group.name().to_owned(),
        key: cmd.key_name(),
        help: info.help.to_owned(),
        why: why_not(editor, cmd).or_else(|| hold.map(str::to_owned)),
        favourite: Some(Favourite::Stage(cmd)),
    }
}

/// The entry of a command of the table in the right-click menu on `clicked`: as the palette's, with
/// the Lines tool's labels of what it does there.
fn menu_entry(editor: &Editor, cmd: Cmd, clicked: Clicked) -> Entry {
    let mut entry = stage_entry(editor, cmd);
    if let Some(label) = super::line_menu_ui::label(editor, cmd, clicked) {
        entry.label = label;
    }
    entry
}

/// The open mode's tools and commands, as entries.
fn mode_entries(editor: &Editor) -> Vec<Entry> {
    let Some(open) = &editor.modes.open else {
        return Vec::new();
    };
    let have = super::mod_ui::counts(editor);
    let group = open.spec.label.clone();
    let mut entries = Vec::new();
    for (n, tool) in open.spec.tools.iter().enumerate() {
        entries.push(Entry {
            action: Action::ModTool(n),
            label: tool.label.clone(),
            group: group.clone(),
            key: tool.key.map_or_else(String::new, |k| k.name()),
            help: if tool.tip.is_empty() {
                tool.hint.clone()
            } else {
                tool.tip.clone()
            },
            why: None,
            favourite: None,
        });
    }
    for (index, command) in open.spec.commands.iter().enumerate() {
        let enabled = command_enabled(command.enabled_when, have);
        entries.push(Entry {
            action: Action::ModCommand(index),
            label: command.label.clone(),
            group: group.clone(),
            key: command.key.map_or_else(String::new, |k| k.name()),
            help: command.tip.clone(),
            why: (!enabled).then(|| disabled_reason(command.enabled_when)),
            favourite: Some(Favourite::Mode {
                mode: open.spec.id.clone(),
                command: command.id.clone(),
            }),
        });
    }
    entries
}

/// Every entry of the palette: the table's commands, then the open mode's.
pub(super) fn palette_entries(editor: &Editor) -> Vec<Entry> {
    Cmd::all()
        .map(|cmd| stage_entry(editor, cmd))
        .chain(mode_entries(editor))
        .collect()
}

/// The lines of the right-click menu on `clicked`: first the favourites about it (the table's and
/// the open mode's, in the order they were starred), then the table's menu commands and the open
/// mode's commands that are not among them.
pub(super) fn menu_lines(editor: &Editor, clicked: Clicked, favourites: &Favourites) -> MenuLines {
    let mode = mode_entries(editor);
    let rules: Vec<_> = editor
        .modes
        .open
        .as_ref()
        .map(|open| open.spec.commands.iter().map(|c| c.enabled_when).collect())
        .unwrap_or_default();
    let mut starred = Vec::new();
    for favourite in favourites.iter() {
        match favourite {
            Favourite::Stage(cmd) if applies(*cmd, clicked) => {
                starred.push(menu_entry(editor, *cmd, clicked));
            }
            Favourite::Stage(_) => {}
            Favourite::Mode { .. } => {
                let found = mode
                    .iter()
                    .find(|e| e.favourite.as_ref() == Some(favourite));
                if let Some(entry) = found
                    && let Action::ModCommand(index) = entry.action
                    && rules
                        .get(index)
                        .is_some_and(|&rule| mode_applies(rule, clicked))
                {
                    starred.push(entry.clone());
                }
            }
        }
    }
    // The Lines tool has a menu of its own for what was clicked; the other tools the table's.
    let listed: &[Cmd] = if editor.tool == Tool::Line && editor.map.is_none() {
        line_menu::commands(clicked)
    } else {
        &MENU
    };
    let rest = listed
        .iter()
        .map(|&cmd| menu_entry(editor, cmd, clicked))
        .chain(
            mode.into_iter()
                .filter(|e| matches!(e.action, Action::ModCommand(_))),
        )
        .filter(|e| !starred.iter().any(|s| s.action == e.action))
        .collect();
    MenuLines {
        favourites: starred,
        rest,
    }
}
