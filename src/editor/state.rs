//! The editor's state while it is open: what the run loop (`run`) and the panel (`panel`) share.
//! The pure rules are `rc2k_core::stage_edit`.

use rc2k_core::stage_edit::build::Corner;
use rc2k_core::stage_edit::corner_picks;
use rc2k_core::stage_edit::edits::Base;
use rc2k_core::stage_edit::gaps::{self, Gap};
use rc2k_core::stage_edit::handle::Axis;
use rc2k_core::stage_edit::image::{
    CourseImage, FaceBytes, MARKER, Packed, Point, PointUsers, face_cell, is_drawn,
};
use rc2k_core::stage_edit::look::Look;
use rc2k_core::stage_edit::overlaps::{self, Overlap};
use rc2k_core::stage_edit::pad::PadTracker;
use rc2k_core::stage_edit::pick::Hit;
use rc2k_core::stage_edit::selection::COINCIDENT;
use rc2k_core::stage_edit::session::Session;
use rc2k_core::stage_edit::trouble::Where;
use rc2k_core::stage_edit::weld;
use rc2k_program::editor::calls::HostEditIn;
use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard};

/// What a click in the scene does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    /// Pick faces, move them.
    Move,
    /// Pick the corners of a new face.
    Face,
    /// Click the ground to stand a new object of any of the game's kinds on it.
    Object,
    /// Click the ground to lay a line of points that a wall, a fence or a row of objects is built along.
    Line,
    /// Drag over the ground to raise or lower it within a circle.
    Sculpt,
    /// The tool of a mod's mode that is open: its clicks go to the mod's program.
    Mod,
}

/// What the scene was made from: how the course file the stage was loaded from numbers the editor's
/// faces and points, and what of the editor's structure is in it. The scene shows the edits that
/// change a face's look or a point's place without a new load; the others show after one (`stale`).
#[derive(Clone, Debug)]
pub struct Built {
    /// Each face's number in the scene (`None`: not in it).
    pub faces: Vec<Option<u32>>,
    /// Each point's number in the scene.
    pub points: Vec<u32>,
    /// The scene's points left over for the points added while it shows the course (a course a
    /// mod's program built): the points after the last of `points` are put there, in order.
    pub spare: std::ops::Range<u32>,
    /// Each face's cell when the scene was made.
    pub cells: Vec<u32>,
    /// What structure the scene has.
    pub signature: Signature,
}

/// The parts of the editor's structure that only a new load can show: the added faces' corners, how many
/// points there are, and the objects taken away (their markers are not in the course the scene is made from).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signature {
    pub added_faces: Vec<[u32; 4]>,
    pub points: usize,
    pub markers_away: BTreeSet<u32>,
}

impl Signature {
    pub fn of(image: &CourseImage, base: Base, removed: impl Iterator<Item = u32>) -> Self {
        Self {
            added_faces: image
                .faces
                .iter()
                .skip(base.faces as usize)
                .map(|f| std::array::from_fn(|k| rc2k_core::stage_edit::image::dword(f, 4 + 4 * k)))
                .collect(),
            points: image.points.len(),
            markers_away: removed
                .filter(|&n| image.faces.get(n as usize).is_some_and(|f| f[0] == MARKER))
                .collect(),
        }
    }
}

impl Built {
    /// Whether the scene, as it was made, shows the structure `signature` has: the same faces,
    /// and no more points than it has places for (the points a course a mod's program built
    /// gains are put in the spare ones).
    pub fn shows(&self, signature: &Signature) -> bool {
        signature == &self.signature
            || (!self.spare.is_empty()
                && signature.added_faces == self.signature.added_faces
                && signature.markers_away == self.signature.markers_away
                && signature.points <= self.points.len() + self.spare.len())
    }

    /// The scene made from the course file as the stage has it: the numbers are the file's own.
    pub fn of_file(image: &CourseImage) -> Self {
        Self {
            faces: (0..image.faces.len() as u32).map(Some).collect(),
            points: (0..image.points.len() as u32).collect(),
            spare: 0..0,
            cells: image.faces.iter().map(|f| face_cell(image, f)).collect(),
            signature: Signature::of(image, Base::of(image), std::iter::empty()),
        }
    }

    /// The scene made from `packed`, the editor's `image` as a course file.
    pub fn of_packed(image: &CourseImage, base: Base, packed: &Packed, removed: &[u32]) -> Self {
        Self {
            faces: packed.faces.clone(),
            points: packed.points.clone(),
            spare: packed.spare_points.clone(),
            cells: image.faces.iter().map(|f| face_cell(image, f)).collect(),
            signature: Signature::of(image, base, removed.iter().copied()),
        }
    }
}

/// What the move tool moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The faces selected, with all their corner points.
    Faces,
    /// One corner point of the face picked.
    Corner,
}

/// A box begun with the left button: where it began (the window's pixels) and how it changes what
/// is chosen.
#[derive(Clone, Copy, Debug)]
pub struct Boxing {
    pub from: [f32; 2],
    pub combine: rc2k_core::stage_edit::selection::Combine,
    /// Shift was held (`combine` says Ctrl first when both were).
    pub shift: bool,
}

/// A drag of the move handle in progress: nothing is in the session until it ends.
#[derive(Clone, Debug)]
pub struct Drag {
    pub axis: Axis,
    /// The points being moved, with the place each had when the drag began.
    pub points: Vec<(u32, Point)>,
    /// The handle's place when the drag began, in units.
    pub origin: [f64; 3],
    /// Where along the axis the mouse was when the drag began (units from the origin).
    pub start: f64,
    /// How far the points have been dragged, in units.
    pub amount: f64,
}

/// What the editor's keys asked for since the panel last looked (the panel has the mouse and the
/// view they need).
#[derive(Clone, Copy, Debug, Default)]
pub struct Asks {
    /// G: grab the selection.
    pub grab: bool,
    /// H (true) or Alt+H (false): hide the picked faces, or show the hidden ones.
    pub hide: Option<bool>,
    /// X, Y or Z while grabbing: lock the grab to the axis.
    pub lock: Option<Axis>,
    /// Enter while grabbing: keep the move.
    pub keep: bool,
    /// A digit, a minus, a point or Backspace typed while grabbing along an axis.
    pub typed: bool,
    /// Ctrl+J (the corners), Ctrl+Shift+J (in pairs) or the collapse button: the merge menu.
    pub merge: Option<rc2k_core::stage_edit::weld::MergeKind>,
    /// Ctrl+E: extrude the picked edge; Ctrl+D: duplicate the picked faces (both from the mouse).
    pub extrude: bool,
    pub duplicate: bool,
}

/// A grab (G) in progress: the selection follows the mouse on a plane facing the camera, or only along
/// an axis once one is locked (X, Y, Z). Nothing is in the session until it is kept.
#[derive(Clone, Debug)]
pub struct Grab {
    /// The points being moved, with the place each had when the grab began.
    pub points: Vec<(u32, Point)>,
    /// A place of the plane the mouse moves the points on: their middle, or a place ahead of the view
    /// when the middle is behind it (`handle::grab_plane`), in units.
    pub origin: [f64; 3],
    /// The plane's normal (the way the camera looks).
    pub normal: [f64; 3],
    /// Where the mouse met the plane when the grab began.
    pub start: [f64; 3],
    pub lock: Option<Axis>,
    /// How far the points have been moved, in units.
    pub offset: [f64; 3],
    /// The distance typed along the locked axis, in metres: the move, whatever the mouse does.
    pub typed: rc2k_core::stage_edit::line_grab::Typed,
}

/// A move a mod's program is making entries of, shown where it will be until the course the program
/// builds for it is shown (the points go back where they were meanwhile, and then to their new
/// places, without it).
#[derive(Clone, Debug)]
pub struct Settling {
    /// The points moved, with the place each had.
    pub points: Vec<(u32, Point)>,
    /// How far they are moved, in the file's numbers.
    pub by: Point,
    /// Points that go each to a place of its own (a Sculpt stroke's), instead of by `by`.
    pub placed: std::collections::HashMap<u32, Point>,
}

/// The camera's flying speeds, in units a second (the keys step through them).
pub const SPEEDS: [f64; 5] = [5.0, 15.0, 40.0, 100.0, 300.0];

/// How far the camera looks down after a jump from the whole-stage view, in radians.
const JUMP_PITCH: f64 = -0.55;

/// The first of them.
pub const FIRST_SPEED: usize = 2;

/// The camera: a place in the course's units and the two turns, in radians (yaw about the
/// vertical axis, pitch up from the level).
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub place: [f64; 3],
    pub yaw: f64,
    pub pitch: f64,
}

/// What the panel says about the face picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    pub face: u32,
    /// What the face is, in words.
    pub lines: Vec<String>,
    /// The bytes behind it (type, textures, switches), for a second, dim line.
    pub details: Vec<String>,
}

/// What the editor's edits are saved as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// An edit list of a stage of the game, in a mod.
    Edits,
    /// A whole stage of a mod: its course file, with every edit in it.
    Stage(StageTarget),
    /// A course a mod's program builds, opened in one of the mod's modes (`Editor::program` says
    /// which): what is saved is the mode's document, never the course.
    Program,
}

impl Target {
    /// The folder's name of the stage of a mod, when it is one.
    pub fn stage_name(&self) -> Option<&str> {
        match self {
            Target::Stage(stage) => Some(&stage.name),
            Target::Edits | Target::Program => None,
        }
    }
}

/// The stage of a mod the editor works on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageTarget {
    /// The stage's name in its mod (its folder `stages/<name>`).
    pub name: String,
    /// What the stage choice shows it as.
    pub display: String,
}

/// How a new stage is made from the stage open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewKind {
    /// The course as it is in the editor now.
    Copy,
    /// Flat ground with a straight road, in the look of this stage's road and ground.
    Flat,
}

/// What the panel asks for a new stage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewStageForm {
    pub kind: NewKind,
    /// The stage's folder name: it follows the shown name until the player types one.
    pub name: String,
    /// The folder name was typed (it no longer follows the shown name).
    pub name_typed: bool,
    /// The stage's name as the game shows it: the one name the form asks for.
    pub display: String,
    /// The checkpoints between the start line and the finish line, for a flat stage.
    pub span: i32,
    /// The stage is to be made now (the run loop does it, where the race is).
    pub create: bool,
    /// The panel's form is to be shown open (the page's "new stage" choice opened the editor).
    pub show: bool,
    /// The game's stages the new stage may take its look from (course number and label), and the
    /// one it is shown with now; empty when the editor was not opened for a new stage.
    pub looks: Vec<(u32, String)>,
    /// The stage whose look the new stage is to take, chosen in the form, to be opened.
    pub look_change: Option<u32>,
    /// The mods the stage may go into, read when the form opens (`mods_read`).
    pub mods: Vec<rc2k_core::stage_edit::mod_choice::ModEntry>,
    pub mods_read: bool,
    /// The list's last entry is chosen: the id of a new mod is typed.
    pub new_mod: bool,
}

impl Default for NewStageForm {
    fn default() -> Self {
        Self {
            kind: NewKind::Flat,
            name: rc2k_core::stage_edit::new_stage::folder_name_of("New Stage"),
            name_typed: false,
            display: "New Stage".to_owned(),
            span: 120,
            create: false,
            show: false,
            looks: Vec::new(),
            look_change: None,
            mods: Vec::new(),
            mods_read: false,
            new_mod: false,
        }
    }
}

/// A whole stage as the editor holds it, kept so that a road line's Apply can be taken back and done
/// again: the course, the session with its own steps to undo and redo (the edits before the Apply are
/// undone one by one after it is taken back), what the course carries beyond the game's tables, and
/// the record of what the road lines laid.
#[derive(Clone)]
pub struct KeptStage {
    pub image: CourseImage,
    pub session: Session,
    pub extras: rc2k_core::race::extended_course::Extras,
    pub laid_reference: Option<Vec<u8>>,
}

impl rc2k_core::stage_edit::apply_history::Weigh for KeptStage {
    fn bytes(&self) -> usize {
        let extras = &self.extras;
        self.image.bytes()
            + self.session.bytes()
            + self.laid_reference.as_ref().map_or(0, Vec::len)
            + extras.textures.len()
                * (std::mem::size_of::<rc2k_core::race::extended_course::ExtraTexture>()
                    + rc2k_core::race::extended_course::RECORD_BYTES)
            + std::mem::size_of_val(extras.face_pictures.as_slice())
            + extras.pictures.len() * 4
    }
}

/// The stage a road line's Apply made (`road_apply::settle`), for the editor to go on from: its
/// course with the lines' faces, the edits that make them (no step to undo), what the course
/// carries, and the record of what the road lines laid.
pub struct NewStage {
    pub image: CourseImage,
    pub session: Session,
    pub extras: rc2k_core::race::extended_course::Extras,
    pub laid: Option<Vec<u8>>,
    /// The route map the roads' build made.
    pub map: Vec<u8>,
    /// The stage's lines are kept beside the course: the scene is made from the image, else from
    /// `file`.
    pub from_lines: bool,
    /// The new course file as the roads made it.
    pub file: Vec<u8>,
    /// The last of the stage's other lines that could not be built again, and why: the Item
    /// panel's bar says it for that line.
    pub refused: Option<(u32, String)>,
}

/// The stage being edited.
pub struct Editor {
    /// The game's stage the scene is of: for a stage of a mod, its base stage.
    pub stage: u32,
    pub target: Target,
    pub form: NewStageForm,
    /// What the stage sets itself over its base stage's (the "Stage details" window).
    pub details: super::details_ui::State,
    /// The details are to be written into the stage's manifest (the run loop does it).
    pub details_save: bool,
    /// The menu picture and the minimap of the stage (the Stage details window's buttons).
    pub pictures: super::menu_picture::State,
    /// The stage's measure with the game's driver (the Stage details window's button).
    pub measure: super::measure_ui::State,
    /// The course is a new stage's, flat and not yet made into a stage of a mod: saving asks for the
    /// form first.
    pub blank: bool,
    /// The blank stage has just been loaded: the camera is to be put behind its car.
    pub fresh_blank: bool,
    /// The course file the editor is to begin again from (a stage of a mod just saved or made).
    pub rebase: Option<Vec<u8>>,
    /// The save of the stage being written on its thread, and the one that waits for it.
    pub save_job: super::save_job::State,
    /// The route maps the roads' builds made, and which one the stage's folder holds.
    pub maps: rc2k_core::stage_edit::stage_save::MapsKept,
    /// The stage the editor is to go on from as it was kept (a road line's Apply taken back or done
    /// again), with its history of edits.
    pub rebase_kept: Option<Box<KeptStage>>,
    /// The stage a road line's Apply made, which the editor is to go on from.
    pub new_stage: Option<Box<NewStage>>,
    /// The knife being drawn (Shift+K), and the cut it asked for, made where the course's texture
    /// records can be read.
    pub knife: Option<super::knife_ui::Knife>,
    pub knife_cut: Option<super::knife_ui::Pending>,
    /// Faces being extruded or duplicated, following the mouse until they are laid.
    pub copying: Option<super::face_copy_ui::Copying>,
    /// What a mode's edit will make and is to be picked once the course is built again (the
    /// knife's pieces): instead of what is picked now.
    pub follow_picks: Option<super::kept_picks::PickNames>,
    /// What was picked when `rebase` was asked for, to be found again in the course it holds
    /// (`None`: what is picked as the course is made again).
    pub rebase_picks: Option<super::kept_picks::PickNames>,
    /// `rebase` is a program's second phase that kept the first phase's numbering: its faces are
    /// packed into cell runs for the engine, the editor keeps the numbers.
    pub rebase_unpacked: bool,
    /// The lines of the stage just saved (kept beside the course `rebase` holds): the editor goes on
    /// with them.
    pub rebase_lines: Option<rc2k_core::stage_edit::line_sidecar::Sidecar>,
    /// The stage whose lines on the disk could not be opened (they are the player's work and are
    /// never written over or taken away while they are unread).
    pub lines_unread: Option<String>,
    /// The stage as it was before each road line Apply that is still to be undone, and as it was
    /// after the ones undone (to redo), within a budget of bytes: the oldest are let go, and said.
    pub apply_history: rc2k_core::stage_edit::apply_history::History<KeptStage>,
    /// Whether a road line's Apply (or its undo or redo) changed the stage since the last save: the
    /// session starts again with each, so it cannot tell.
    pub road_work_unsaved: bool,
    /// Edits of the stage the last road line Apply could not place in the new stage.
    pub carry_notes: Vec<String>,
    /// How many edits the last Apply could not place (`carry_notes` lists the first of them).
    pub carry_count: usize,
    /// The hand work the last Apply kept where it was: what Forget takes out of the stage.
    pub carry_stuck: Vec<rc2k_core::stage_edit::road_carry::Stuck>,
    /// What the road lines laid at the stage's last Apply, as a course file: what hand work is told
    /// from at the next one (None for a stage whose lines were not saved with it).
    pub laid_reference: Option<Vec<u8>>,
    /// The notes about junctions and the land from the last Apply (pictures that could not be
    /// cut to their part).
    pub build_notes: Vec<String>,
    /// What the last build (a road line's Apply, or a line's of the other kinds) was laid with that
    /// may look or drive wrong: each is ringed in the view where it is, and listed in the Lines
    /// panel. Kept beside the build, not in it.
    pub build_warnings: Vec<rc2k_core::stage_edit::trouble::Warning>,
    /// Objects a step moved that the course does not show moved yet: (where the course shows it,
    /// where the steps asked so far put it).
    pub moving: Vec<([i32; 3], [i32; 3])>,
    /// A tool's edit being told to a mode in several calls (`host_edits::Job`).
    pub laying: Option<super::host_edits::Job>,
    /// The document's entries each line made in a course a mod's program builds, by the line (this
    /// session's lines only: a line is not kept in the document).
    pub line_entries: std::collections::BTreeMap<u32, BTreeSet<u32>>,
    /// The line the panel ends with is to stay through the next load of the scene.
    pub keep_message: bool,
    /// The kinds of `localdat`'s 256 textures (0 for none).
    pub base_table: [u32; rc2k_core::race::faces::BYTE_TEXTURES],
    /// The textures past them, which only the extended course format has, and the pictures for them.
    pub extras: rc2k_core::race::extended_course::Extras,
    /// The picture file the panel's input names (a PCX or PNG), and one asked to be added to the
    /// stage as a texture, to be made by the next frame.
    pub picture_path: String,
    pub add_picture: Option<String>,
    /// What a mod's picture says of its record (`mods::added`), laid over the record of the texture
    /// it is made like when `add_picture` is made.
    pub add_says: rc2k_core::mods::picture_surface::Says,
    /// A change of how the picture lies on the selected faces, made by the next frame (it reads the
    /// course info for the textures' records).
    pub picture_op: Option<super::picture_ui::Op>,
    /// How the mirrored repeat stands over the selected faces' pictures, across and up/down (kept by
    /// each frame, which has the race to read the textures' records from, for the Picture section).
    pub picture_mirror: [super::item_panel::Stand; 2],
    /// The Picture section's buttons that cannot work on the selected faces, each with the reason
    /// (made by each frame, as `picture_mirror` is).
    pub picture_why: Vec<(super::picture_ui::Op, String)>,
    /// A texture a mod's mode was asked to add to the course's table (its kind, and whether it is put
    /// on the selected faces): chosen when the course built again has it.
    pub choose_after_build: Option<(u32, bool)>,
    /// The course file as the game holds it.
    pub image: CourseImage,
    pub session: Session,
    pub camera: Camera,
    pub speed: usize,
    /// The faces under the cursor at the last click, nearest first, and which is picked.
    pub hits: Vec<Hit>,
    pub picked: usize,
    pub facts: Option<Facts>,
    /// The edits changed since the scene was last made to show them.
    pub scene_stale: bool,
    /// The faces hidden in the scene now.
    pub hidden: std::collections::BTreeSet<u32>,
    /// The mod the edits are saved into.
    pub mod_id: String,
    /// The line the panel ends with.
    pub message: String,
    /// The camera is to be put behind the car.
    pub behind_car: bool,
    /// Place mode: the next click puts the car there.
    pub placing: bool,
    /// A place the click asked the car to be put at (the points' fixed point), for the frame.
    pub place_request: Option<rc2k_core::stage_edit::image::Point>,
    /// The editor is to close.
    pub close: bool,
    /// The question about unsaved edits is on screen (a way out was asked for).
    pub confirm_close: bool,
    /// The question about going back to the mod's file is on screen (the mode's document).
    pub confirm_revert: bool,
    /// The question about saving into a mod the editor did not make is on screen.
    pub foreign_ask: Option<super::foreign_mod::Ask>,
    /// The shelf's "New mod..." window, while it is open: what was typed into it.
    pub new_mod: Option<rc2k_core::mods::new_mod_form::Form>,
    /// The mods the player said yes to saving into, in this session.
    pub foreign_allowed: Vec<String>,
    /// The question took this frame's Escape itself (the popup's own), so the keys must not take it
    /// again as a way out.
    pub escape_eaten: bool,
    /// The ghosts (faces taken away) are drawn.
    pub show_ghosts: bool,
    /// Which faces use each point.
    pub users: PointUsers,
    /// The faces the move tool moves (in `Faces` mode).
    pub selected: BTreeSet<u32>,
    pub mode: Mode,
    /// The corner points the move tool moves (in `Corner` mode): every point a face uses that
    /// stands at a picked place (`sync_corners`).
    pub corners: Vec<u32>,
    /// A box being drawn with the left button, if one is.
    pub boxing: Option<Boxing>,
    /// The last box that was let go (its two corners in window pixels, and when): drawn fading, so
    /// that a quick drag, or a slow frame, still shows what was boxed.
    pub boxed: Option<([f32; 2], [f32; 2], std::time::Instant)>,
    pub drag: Option<Drag>,
    /// The step of a nudge and of snapping, in units.
    pub step: f32,
    pub snap: bool,
    /// The points a drag had moved in the scene at the last frame (to be written back as they are
    /// if the drag is given up).
    pub written: BTreeSet<u32>,
    /// The points whose place the scene is to be made to show (a step moved them).
    pub touched: BTreeSet<u32>,
    /// The scene's points are to be made to show the points as they are now.
    pub points_stale: bool,
    /// A gamepad is connected: the cursor at the middle of the screen is drawn.
    pub pad_seen: bool,
    /// The pad was the last thing used to drive the editor (the mouse has not moved or clicked
    /// since): only then is its cursor at the middle of the screen drawn.
    pub pad_driving: bool,
    pub pad: PadTracker,
    /// What a click does.
    pub tool: Tool,
    /// How the scene numbers the editor's faces and points.
    pub built: Built,
    /// What the scene will be made from at the next load, kept for after the stage has loaded.
    pub pending: Option<Built>,
    /// The scene has to be made again to show the edits (a new load).
    pub stale: bool,
    /// The structure is to be looked at again (a step was taken).
    pub check_structure: bool,
    /// The scene is to be made again now.
    pub reload: bool,
    /// When the last edit was made (the scene is made again once the player stops).
    pub last_edit: std::time::Instant,
    /// Where the camera was (x, z) when the car's checkpoint was last made the nearest to it.
    pub route_at: Option<[f64; 2]>,
    /// The faces whose look the scene is to be made to show.
    pub looks_dirty: BTreeSet<u32>,
    /// The faces whose corners (the points they use) the scene is to be made to show.
    pub corners_dirty: BTreeSet<u32>,
    /// The objects whose place or turn the scene is to be made to show.
    pub objects_dirty: BTreeSet<u32>,
    /// The corners picked for a new face.
    pub new_corners: Vec<Corner>,
    /// Where a New face corner clicked over empty space at the mouse would land.
    pub free_hover: Option<super::free_corner_ui::Hover>,
    /// The New object tool: the object it puts down, the way it is turned, the game's objects.
    pub objects: super::objects::ObjectTool,
    /// The Objects window: its filter and group.
    pub objects_window: super::objects_ui::ObjectsWindow,
    /// The Lines tool: the line being edited and its chosen points.
    pub lines: super::lines::LineTool,
    /// The place under the mouse (the status bar tells its height).
    pub hover: super::hover::Hover,
    /// The models of the objects on the course, which picking meets them on.
    pub object_shapes: super::object_shapes::ObjectShapes,
    /// The Sculpt tool: its settings and the stroke in progress.
    pub sculpt: super::sculpt::SculptTool,
    /// Paint mode and the eyedropper.
    pub paint: super::paint::PaintTool,
    /// The stage's settings as the editor opened it: its table of objects and picture lists before
    /// the session's own edits are laid on them.
    pub prefs_bytes: Vec<u8>,
    /// What new faces look like (the texture is chosen from the stage's).
    pub new_look: Look,
    /// The light (0..255) the Light section sets, and the step it darkens or lightens by.
    pub light_value: i32,
    /// The picked corners and their lights the Light field was last set from.
    pub light_seen: Option<(Vec<u32>, (u8, u8))>,
    pub light_step: i32,
    /// The lamp light (0..255) the Light section's Set lamp light gives, where a mode takes it.
    pub lamp_value: i32,
    /// Which picture of a face a texture of the list is put on, and the opacity (0..255) the picture
    /// over the face's own is set to.
    /// The text the "Go to view" field holds.
    pub goto_view: String,
    pub texture_target: super::over_ui::TextureTarget,
    pub over_opacity: i32,
    /// The picked corners and the opacities of the picture over there that the Opacity field was
    /// last set from.
    pub over_seen: Option<(Vec<u32>, (u8, u8))>,
    /// The textures the stage's faces use.
    pub textures: Vec<TextureEntry>,
    /// The texture chosen in the list.
    pub chosen_texture: Option<u16>,
    /// The "Pick..." button that waits for the next texture clicked in the browser.
    pub texture_pick: super::texture_pick::TexturePick,
    /// The texture to add to the stage's table (a stage of the game, and the number of the texture
    /// in its table) as the panel's inputs have it.
    pub add_from: (i32, i32),
    /// An adding the panel asked for, to be made by the next frame.
    pub add_texture: Option<(u32, u32)>,
    /// The texture added by the next frame (a texture of the browser that the stage's table has
    /// not) is then put on the selected faces.
    pub put_after_add: bool,
    /// The selected faces are made light shafts once the texture added by the next frame is in the
    /// table.
    pub shaft_after_add: bool,
    /// The selected faces are made light shafts once the course a mod's mode builds again has the
    /// shaft texture its program was asked to add to the table.
    pub shaft_after_build: bool,
    /// The texture browser's own state (the filter, the lists of favourites and collections).
    pub browser: super::browser::Browser,
    /// The camera is to be put before this face.
    pub look_at: Option<u32>,
    /// The whole-stage view, while it is open.
    pub map: Option<super::overview::Map>,
    /// What the whole-stage view draws, kept while the course does not change.
    pub map_cache: Option<super::overview::Cache>,
    /// The map window (Shift+M): the whole stage from above beside the 3D view.
    pub overview_map: super::overview_map::State,
    /// A grab (G) in progress.
    pub grab: Option<Grab>,
    /// A turn or a scale of the selection (R) in progress.
    pub turn_scale: Option<super::turn_scale_ui::TurnScaling>,
    /// A move a mod's program is still making the course of.
    pub settling: Option<Settling>,
    /// Where the objects a mod's program is still putting or moving will stand: they are picked
    /// once the course shows them.
    pub follow_objects: Vec<Point>,
    /// The corners picked in `Corner` mode, one for each place and in the order picked (a click, a
    /// box and a mod's selection all pick through `pick_corner` and `corner_picks`).
    pub merge_picks: Vec<rc2k_core::stage_edit::weld::Corner>,
    /// The merge menu (Ctrl+J, Ctrl+Shift+J, the collapse button) is to be opened by the next
    /// frame, for what it merges, and whether it is open.
    /// The command palette (Ctrl+Space).
    pub palette: super::palette::State,
    /// The right-click menu of the view.
    pub context: super::context_menu::State,
    pub merge_ask: Option<rc2k_core::stage_edit::weld::MergeKind>,
    pub merge_open: bool,
    /// What the open merge menu merges.
    pub merge_kind: rc2k_core::stage_edit::weld::MergeKind,
    /// The merge menu's line the keyboard has highlighted.
    pub merge_chosen: Option<usize>,
    /// The merge menu was opened from the right-click menu: Left goes back to it.
    pub merge_back: bool,
    /// The pairs of places a hovered merge button or menu entry would merge, drawn as lines.
    pub preview: Vec<[Point; 2]>,
    /// What the keys asked for.
    pub asks: Asks,
    /// The faces hidden from view (H), which edits nothing: the scene does not show them.
    pub view_hidden: BTreeSet<u32>,
    /// The mouse wheel's values not yet taken for a step of the flying speed.
    pub wheel_sum: f32,
    /// Whether the camera is orthographic, and what the last frame drew.
    pub views: super::views::Views,
    /// The reference pictures of the orthographic views.
    pub refs: super::reference_images::State,
    /// Why the last attempt to make a new face or wall (or to pick for one) was refused; shown
    /// beside the buttons until something else is done.
    pub refusal: Option<String>,
    /// The history of what was said and the refusal on show beside the mouse.
    pub(super) status: super::status::Status,
    /// The wireframe (Z) is drawn round the camera.
    pub wireframe: bool,
    /// The gaps (V) are drawn in red round the camera.
    pub show_gaps: bool,
    /// The overlaps (B) are drawn in magenta, and counted over the whole course.
    pub show_overlaps: bool,
    /// The work light (Alt+L): the picture drawn brighter, the stage's light kept.
    pub work_light: super::work_light::Switch,
    /// The road network overlay (View section).
    pub network_view: super::network_overlay::NetworkView,
    /// The faces lying on each other over the whole course, found again after an edit while the
    /// overlaps are shown (`None`: not found yet or stale).
    pub overlap_all: Option<Vec<Overlap>>,
    /// The pair the last jump (next, previous) went to, in `overlap_all`.
    pub overlap_at: Option<usize>,
    /// The faces and gaps found round `Nearby::centre`; made again after an edit and when the
    /// camera has moved away.
    pub nearby: Option<Nearby>,
    /// An edit was made: the faces and gaps near the camera are found again.
    pub nearby_stale: bool,
    /// Which of the editor's windows are shown.
    pub panels: Panels,
    /// Where the last click in the scene was (the window's pixels): Alt+click there again picks
    /// the next face under it.
    pub last_click: [f32; 2],
    /// The window's own close was asked for: the program leaves once the editor has closed.
    pub quit_after: bool,
    /// How many times the course the editor holds changed since it was opened (an edit, an undo, a
    /// move in a drag): what a mod's overlay drawing is good for is counted by it.
    pub course_revision: u32,
    /// The overlays the mods' editor modes offer.
    pub mod_overlays: super::mod_overlays::ModOverlays,
    /// The modes the mods offer, and the one that is open with its document.
    pub modes: super::mode::ModState,
    /// The course is one a mod's program built (`Target::Program`): how it is rebuilt after an edit.
    pub program: Option<super::program::ProgramCourse>,
    /// The stage's sections (the Sections window, the preview and what is saved).
    pub sections: super::sections_ui::State,
    /// The stage's pace notes (what is saved in its `pacenotes.toml`).
    pub pace: super::pace_notes::State,
    /// The record properties of the object kinds (the Item panel's section) and their changes.
    pub kind_props: super::kind_props::State,
    /// The outliner window (F4).
    pub outliner: super::outliner::State,
    /// The Rallies window: the rallies of the mod the edits are saved into.
    pub rallies: super::rallies_ui::State,
    /// What is being put right, when the stage is one of a mod the game refuses.
    pub repair: Option<super::repair_ui::State>,
    /// The "next step" strip's progress.
    pub steps: super::steps::State,
    /// A test drive was asked for: the frame saves, and the editor closes to race the stage.
    pub test_drive: bool,
    /// The second view (F3).
    pub inset: super::inset::State,
    /// The first-run tour's notes and where the controls they point at were drawn.
    pub tour: super::tour::State,
    /// The help window's search.
    pub help_search: super::help::Search,
}

/// Which of the editor's windows are shown (N, T and F1 switch them), and whether they are to be
/// put back inside the display.
#[derive(Clone, Copy, Debug)]
pub struct Panels {
    /// The right panel (N): the selection, the face, the tool's options, the textures.
    pub item: bool,
    /// The texture browser's window (K).
    pub browser: bool,
    /// The left tool shelf (T).
    pub shelf: bool,
    /// The help window (F1).
    pub help: bool,
    /// The topic the help window shows (its place in the list: the editor's, then the modes').
    pub help_topic: usize,
    /// The display's size and the text's size when the windows were last placed.
    pub placed_for: [f32; 2],
    pub placed_em: f32,
    /// The display changed: all are put back at their first places.
    pub refit: bool,
    /// The windows' places, kept on the display.
    pub shelf_at: super::float::Float,
    pub item_at: super::float::Float,
    pub browser_at: super::float::Float,
    pub help_at: super::float::Float,
    pub sections_at: super::float::Float,
    pub details_at: super::float::Float,
    pub outliner_at: super::float::Float,
    pub rallies_at: super::float::Float,
    pub repair_at: super::float::Float,
    pub pace_at: super::float::Float,
    pub objects_at: super::float::Float,
    pub messages_at: super::float::Float,
    /// The height the foot of the Item panel (what comes and goes under its fixed rows) took the
    /// frame before: the room kept for it under the panel's body.
    pub item_foot: f32,
    /// The bottom of the steps strip over the view this frame (0 while it is not drawn): windows
    /// that open at the top of the view start under it.
    pub strip_bottom: f32,
}

impl Default for Panels {
    fn default() -> Self {
        Self {
            item: true,
            browser: false,
            shelf: true,
            help: false,
            help_topic: 0,
            placed_for: [0.0; 2],
            placed_em: 0.0,
            refit: false,
            shelf_at: Default::default(),
            item_at: Default::default(),
            browser_at: Default::default(),
            help_at: Default::default(),
            sections_at: Default::default(),
            details_at: Default::default(),
            outliner_at: Default::default(),
            rallies_at: Default::default(),
            repair_at: Default::default(),
            pace_at: Default::default(),
            objects_at: Default::default(),
            messages_at: Default::default(),
            item_foot: 0.0,
            strip_bottom: 0.0,
        }
    }
}

/// The faces drawn as the wireframe lie within this many metres of the camera on the plan, and
/// the gaps are looked for within `GAP_RADIUS`.
const WIRE_RADIUS: f64 = 70.0;
const GAP_RADIUS: f64 = 60.0;

/// The metres the camera may move before the faces near it are found again.
const REFRESH_AFTER: f64 = 12.0;

/// The most faces the wireframe draws.
pub const MOST_WIRE: usize = 6000;

/// What the wireframe and the gaps show, found for a camera place.
#[derive(Clone, Debug)]
pub struct Nearby {
    /// Where the camera was on the plan.
    pub centre: (f64, f64),
    /// The drawn faces not taken away round the camera.
    pub wire: Vec<u32>,
    /// The gaps among them, when they are shown.
    pub gaps: Vec<Gap>,
    /// The gaps were looked for (an empty list is then an answer).
    pub gaps_looked: bool,
}

impl Editor {
    /// The number a new line takes: past every line's, and past the numbers `line_entries` keeps
    /// (a line taken away whose entries a mode's document still holds: a new line with its number
    /// would take those entries away as its own at its first Apply).
    pub fn next_line_id(&self) -> u32 {
        rc2k_core::stage_edit::line_tool::next_id(
            self.session.lines(),
            self.line_entries.keys().copied(),
        )
    }

    /// The faces and gaps near the camera found again when an edit or the camera's moving has made
    /// them stale, or a view has just been turned on.
    pub fn refresh_nearby(&mut self) {
        self.refresh_overlaps();
        if !self.wireframe && !self.show_gaps {
            self.nearby = None;
            // The overlaps have taken the edit into account; nothing else looks at it.
            self.nearby_stale = false;
            return;
        }
        let focus = self.views.focus(&self.camera);
        let centre = (focus[0], focus[2]);
        let stale = self.nearby_stale
            || self.nearby.as_ref().is_none_or(|n| {
                let (dx, dz) = (n.centre.0 - centre.0, n.centre.1 - centre.1);
                dx * dx + dz * dz > REFRESH_AFTER * REFRESH_AFTER
                    || (self.show_gaps && n.gaps.is_empty() && !n.gaps_looked)
            });
        if !stale {
            return;
        }
        self.nearby_stale = false;
        let wire = gaps::faces_near(&self.image, centre, WIRE_RADIUS, |n| {
            !self.session.is_removed(n)
        });
        let found = if self.show_gaps {
            gaps::gaps(&self.image, centre, GAP_RADIUS, &wire)
        } else {
            Vec::new()
        };
        self.nearby = Some(Nearby {
            centre,
            wire,
            gaps: found,
            gaps_looked: self.show_gaps,
        });
    }
}

impl Editor {
    /// The faces lying on each other over the whole course found again when an edit has made them
    /// stale (while they are shown), and dropped when they are not shown.
    fn refresh_overlaps(&mut self) {
        if !self.show_overlaps {
            self.overlap_all = None;
            self.overlap_at = None;
            return;
        }
        if self.nearby_stale {
            self.overlap_all = None;
        }
        if self.overlap_all.is_some() {
            return;
        }
        let faces: Vec<u32> = (0..self.image.faces.len() as u32)
            .filter(|n| !self.session.is_removed(*n) && !self.view_hidden.contains(n))
            .collect();
        self.overlap_all = Some(overlaps::overlaps(
            &self.image,
            (0.0, 0.0),
            f64::INFINITY,
            &faces,
        ));
        self.overlap_at = None;
    }
}

/// A texture the stage's faces use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextureEntry {
    pub texture: u16,
    /// How many faces use it.
    pub faces: u32,
    /// A face that does.
    pub example: u32,
    /// The surfaces it has.
    pub surfaces: Vec<u8>,
}

impl Editor {
    /// The course changed: the scene is to show it, and the mods' overlays are asked again.
    pub fn course_changed(&mut self) {
        self.course_revision = self.course_revision.wrapping_add(1);
    }

    /// The flying speed `by` steps faster (slower when negative), said in the panel.
    pub fn step_speed(&mut self, by: i32) {
        self.speed = self
            .speed
            .saturating_add_signed(by as isize)
            .min(SPEEDS.len() - 1);
        self.message = format!("flying speed {} units/s", SPEEDS[self.speed]);
    }

    /// The fly camera put at `place` (units), the whole-stage view left for it: the heading is
    /// kept and the camera looks a little down.
    pub fn jump_to(&mut self, place: [f64; 3]) {
        self.views.leave();
        self.camera.place = place;
        self.camera.pitch = JUMP_PITCH;
        self.map = None;
        self.map_cache = None;
        self.message = format!(
            "the camera is at {:.1}, {:.1}, {:.1} (M for the whole stage again)",
            place[0], place[1], place[2]
        );
    }

    /// A grab given up: the points go back where they were.
    pub fn cancel_grab(&mut self) {
        if self.grab.take().is_some() {
            self.points_stale = true;
            self.course_changed();
            self.message = "grab cancelled".to_owned();
        }
    }

    /// Whether the stage is being made again: a course or a stage to go on from is waiting for the
    /// run loop. Undo and redo of an Apply wait for it.
    pub fn remaking(&self) -> bool {
        self.rebase.is_some() || self.rebase_kept.is_some() || self.new_stage.is_some()
    }

    /// What the course open is called in the panels' lines: its stage ("Stage 41 Clocaenog Mid"),
    /// or a course a mod's program built, by its target and mod ("Course manx_back of connected"):
    /// the stage the editor keeps then is only where the built course is loaded, not where its
    /// faces come from.
    pub fn course_title(&self) -> String {
        match &self.program {
            Some(program) => format!("Course {} of {}", program.target, program.mod_id),
            None => format!("Stage {}", super::words::stage(self.stage)),
        }
    }

    /// Whether the editor's own edits (moving, taking away, new faces, looks) are refused: a course a
    /// mod's program built is changed by the mod's document alone, since another build would number
    /// its faces otherwise. The reason is told.
    pub fn host_edits_refused(&mut self) -> bool {
        let Some(program) = &self.program else {
            return false;
        };
        let taken: Vec<&str> = self
            .modes
            .open
            .as_ref()
            .map(|open| open.spec.host_edits.words().collect())
            .unwrap_or_default();
        let why = if taken.is_empty() {
            format!(
                "this edit cannot be made in a course built by a mod's program ({}): no mode open \
                 takes the editor's edits",
                program.mod_id
            )
        } else {
            format!(
                "this edit cannot be made in a course built by a mod's program ({}): it has no entry \
                 kind for it. Possible here: {}",
                program.mod_id,
                taken.join(", ")
            )
        };
        self.refuse(why);
        true
    }

    /// Whether the open mode takes over the editor's own edit `edit` (a bit of `HostEdits`): it is
    /// asked for, and its program makes entries of it, instead of the editor making it. Only a
    /// course a mod's program builds is changed by a mode's document alone.
    pub fn mode_takes(&self, edit: u16) -> bool {
        self.program.is_some()
            && self
                .modes
                .open
                .as_ref()
                .is_some_and(|open| open.spec.host_edits.takes(edit))
    }

    /// Asks the open mode's program to make entries of an edit it takes over.
    pub fn ask_mode(&mut self, edit: HostEditIn) {
        self.modes
            .requests
            .push(super::mode::Request::HostEdit(edit));
    }

    /// Whether a change of the faces' looks is refused because a mod's program builds the course:
    /// the reason names what the mode offers instead (`instead`).
    pub fn program_looks_refused(&mut self, instead: &str) -> bool {
        let Some(program) = &self.program else {
            return false;
        };
        let why = format!(
            "not changed: this course is built by a mod's program ({}); {instead}",
            program.mod_id
        );
        self.refuse(why);
        true
    }

    /// An attempt that did not happen: the reason is shown beside the buttons, and in the message.
    pub fn refuse(&mut self, why: impl Into<String>) {
        self.refuse_at(why, None);
    }

    /// An attempt that did not happen, about a place of a road line: the place is marked in the
    /// view, kept with the message in the history, and the status line shows it when clicked.
    pub fn refuse_at(&mut self, why: impl Into<String>, place: Option<Where>) {
        let why = why.into();
        self.message = why.clone();
        self.status.refused(&why, place);
        if place.is_some() {
            self.lines.preview.set_place(place);
        }
        self.refusal = Some(why);
    }

    /// The stage's texture table: the kinds of its 256 textures, then those of the textures past
    /// them.
    pub fn texture_table(&self) -> Vec<u32> {
        self.texture_kinds().collect()
    }

    /// The kind of texture number `texture` (the table's entry), without making the table.
    pub fn texture_kind(&self, texture: usize) -> Option<u32> {
        self.texture_kinds().nth(texture)
    }

    /// The table's kinds in order.
    pub fn texture_kinds(&self) -> impl Iterator<Item = u32> + '_ {
        self.texture_entries().map(|(kind, _)| kind)
    }

    /// The table's entries in order: each its kind, with its own record when it has one (the
    /// textures past the first 256 may; the first 256 are laid by their kinds' records).
    pub fn texture_entries(
        &self,
    ) -> impl Iterator<Item = (u32, Option<rc2k_core::stage_edit::placement::Record>)> + '_ {
        self.tables().texture_entries(self.session.list())
    }

    /// The stage's tables beside its course and its edits, as a line is built against them.
    pub fn tables(&self) -> rc2k_core::stage_edit::line_tool::other_lines::StageTables<'_> {
        rc2k_core::stage_edit::line_tool::other_lines::StageTables {
            base: &self.base_table,
            extras: &self.extras,
            prefs: &self.prefs_bytes,
            edits: matches!(self.target, Target::Edits),
            program: self.program.is_some(),
        }
    }

    /// What an extended course carries: the extra textures, with the pictures their kinds name. A
    /// course a program built lists none: the program names the pictures its textures need
    /// (in sheets and extra pictures), and the stage's lists have no room for the textures' own.
    pub fn extras_to_save(&self) -> Result<rc2k_core::race::extended_course::Extras, String> {
        let mut extras = self.extras_with_numbers();
        extras.named(&crate::mods::assets())?;
        Ok(extras)
    }

    /// `extras_to_save` with the added models and pictures as the game's numbers for them now (what
    /// the scene is made from; never written to a file).
    pub fn extras_with_numbers(&self) -> rc2k_core::race::extended_course::Extras {
        self.tables().extras_with_numbers(self.session.list())
    }

    /// The object slots and skins the scene's file carries for the session's own edits taken out of
    /// `extras` (the scene was made with them; they are the session's to keep or take back).
    pub fn drop_session_tables(&mut self) {
        let own = self.session.list().extras();
        // The list's own textures are the last the scene has: they are the session's.
        let (have, kept) = (self.extras.textures.len(), own.textures.len());
        if have >= kept && self.extras.textures[have - kept..] == own.textures[..] {
            self.extras.textures.truncate(have - kept);
        }
        self.extras
            .object_slots
            .retain(|e| !own.object_slots.contains(e));
        self.extras.skins.retain(|e| !own.skins.contains(e));
        self.extras.pictures.retain(|p| !own.pictures.contains(p));
    }

    /// The face's number in the scene, if it is there.
    pub fn scene_face(&self, face: u32) -> Option<u32> {
        self.built.faces.get(face as usize).copied().flatten()
    }

    /// The point's number in the scene: the one the scene was made with, or a spare one for a point
    /// added since.
    pub fn scene_point(&self, point: u32) -> Option<u32> {
        let made = self.built.points.len() as u32;
        match point.checked_sub(made) {
            None => self.built.points.get(point as usize).copied(),
            Some(n) => {
                let slot = self.built.spare.start.checked_add(n)?;
                (slot < self.built.spare.end).then_some(slot)
            }
        }
    }

    /// Whether a click, a box or a row pick may take the face: not one taken away, not one hidden
    /// from the view.
    pub fn pickable(&self, face: u32) -> bool {
        rc2k_core::stage_edit::pick::pickable(
            self.session.is_removed(face),
            self.view_hidden.contains(&face),
        )
    }

    /// The face picked, if any.
    pub fn picked_face(&self) -> Option<u32> {
        self.hits.get(self.picked).map(|h| h.face)
    }

    /// The points of the picked face a corner can be chosen among: a drawn face's corners, the one
    /// point a marker stands at.
    pub fn picked_points(&self) -> Vec<u32> {
        self.picked_face()
            .and_then(|f| self.image.faces.get(f as usize))
            .map_or_else(Vec::new, |face| self.image.face_points(face))
    }

    /// The points the move tool moves now, in order.
    pub fn moving_points(&self) -> Vec<u32> {
        match self.mode {
            Mode::Corner => self.corners.clone(),
            Mode::Faces => {
                let mut points: Vec<u32> = Vec::new();
                for &face in &self.selected {
                    if let Some(bytes) = self.image.faces.get(face as usize) {
                        for p in self.image.face_points(bytes) {
                            if !points.contains(&p) {
                                points.push(p);
                            }
                        }
                    }
                }
                points
            }
        }
    }

    /// The faces that move with the moving points without being the ones chosen: the faces that
    /// share a point with them.
    pub fn followers(&self) -> Vec<u32> {
        let chosen: BTreeSet<u32> = match self.mode {
            Mode::Faces => self.selected.clone(),
            Mode::Corner => self.picked_face().into_iter().collect(),
        };
        let mut faces = BTreeSet::new();
        for p in self.moving_points() {
            faces.extend(
                self.users
                    .of(p)
                    .iter()
                    .copied()
                    .filter(|f| !chosen.contains(f)),
            );
        }
        faces.into_iter().collect()
    }

    /// A way out of the editor asked for: it closes, or asks first when edits are unsaved.
    pub fn request_close(&mut self) {
        use rc2k_core::stage_edit::closing::{OnRequest, on_request};
        // A save being written is waited for: what it could not write is unsaved, and asked about.
        super::save_job::wait(self);
        match on_request(self.unsaved()) {
            OnRequest::Close => self.close = true,
            OnRequest::Ask => self.confirm_close = true,
        }
    }

    /// A face to pick `point` through: one that uses it, is drawn, and is neither taken away nor
    /// hidden in the view.
    pub fn face_of_point(&self, point: u32) -> Option<u32> {
        self.users.of(point).iter().copied().find(|f| {
            !self.session.is_removed(*f)
                && !self.view_hidden.contains(f)
                && self.image.faces.get(*f as usize).is_some_and(is_drawn)
        })
    }

    /// The picks start again from the corner at `point` alone.
    pub fn choose_corner(&mut self, point: u32) {
        self.merge_picks.clear();
        let face = self
            .face_of_point(point)
            .or_else(|| self.picked_face())
            .unwrap_or(0);
        self.pick_corner(face, point);
    }

    /// The corner at `point` picked through `face`, unless a corner at its place is picked already
    /// (`false` then).
    pub fn pick_corner(&mut self, face: u32, point: u32) -> bool {
        let added = corner_picks::add_new(
            &self.image.points,
            &mut self.merge_picks,
            &[weld::Corner { face, point }],
        ) == 1;
        self.sync_corners();
        added
    }

    /// Whether anything is picked: faces, corners or the face under the cursor.
    pub fn has_selection(&self) -> bool {
        !self.selected.is_empty() || !self.merge_picks.is_empty() || self.picked_face().is_some()
    }

    /// Lets go of everything picked: the faces, the corners and the face under the cursor.
    pub fn let_go_selection(&mut self) {
        self.selected.clear();
        self.hits.clear();
        self.picked = 0;
        self.drop_picks();
    }

    /// Nothing picked.
    pub fn drop_picks(&mut self) {
        self.merge_picks.clear();
        self.corners.clear();
    }

    /// The corner picks after an edit: those whose point is still in the course and used by a face
    /// that is not taken away stay picked (a merged place once), and `corners` follow.
    pub fn keep_corner_picks(&mut self) {
        let users = &self.users;
        let session = &self.session;
        let kept = corner_picks::kept_after_edit(&self.image.points, &self.merge_picks, |p| {
            users.of(p).iter().any(|f| !session.is_removed(*f))
        });
        self.merge_picks = kept;
        self.sync_corners();
    }

    /// `corners` made again from the picks: the points a face uses that stand at a picked place, in
    /// the order the places were picked (a place's own point among them).
    pub fn sync_corners(&mut self) {
        let valid: Vec<&weld::Corner> = self
            .merge_picks
            .iter()
            .filter(|c| (c.point as usize) < self.image.points.len())
            .collect();
        let places: Vec<Point> = valid
            .iter()
            .map(|c| self.image.points[c.point as usize])
            .collect();
        let used = |p: u32| {
            self.users
                .of(p)
                .iter()
                .any(|f| !self.session.is_removed(*f))
        };
        let mut corners: Vec<u32> = Vec::new();
        for (pick, standing) in valid.iter().zip(corner_picks::standing_at(
            &self.image.points,
            &places,
            COINCIDENT,
        )) {
            for p in std::iter::once(pick.point).chain(standing.into_iter().filter(|&p| used(p))) {
                if !corners.contains(&p) {
                    corners.push(p);
                }
            }
        }
        self.corners = corners;
    }

    /// Where a point is shown: its place in the image, or where a drag has it now.
    pub fn shown(&self, point: u32) -> Option<Point> {
        if let Some(drag) = &self.drag
            && let Some(&(_, base)) = drag.points.iter().find(|(p, _)| *p == point)
        {
            let mut at = base;
            at[drag.axis.index()] = at[drag.axis.index()]
                .saturating_add(rc2k_core::stage_edit::handle::to_fixed(drag.amount));
            return Some(at);
        }
        if let Some(at) = self.sculpt.shown(point) {
            return Some(at);
        }
        if let Some(at) = self.turn_scale.as_ref().and_then(|t| t.shown(point)) {
            return Some(at);
        }
        if let Some(grab) = &self.grab
            && let Some(&(_, base)) = grab.points.iter().find(|(p, _)| *p == point)
        {
            let fixed = grab.offset.map(rc2k_core::stage_edit::handle::to_fixed);
            return Some(std::array::from_fn(|k| base[k].saturating_add(fixed[k])));
        }
        if let Some(settling) = &self.settling
            && let Some(&at) = settling.placed.get(&point)
        {
            return Some(at);
        }
        if let Some(settling) = &self.settling
            && let Some(&(_, base)) = settling.points.iter().find(|(p, _)| *p == point)
        {
            return Some(std::array::from_fn(|k| {
                base[k].saturating_add(settling.by[k])
            }));
        }
        self.image.points.get(point as usize).copied()
    }

    /// The `points` are moved by `by`, a mod's program making the course of it: they are shown
    /// moved until the course is shown (a move that follows one not yet shown adds to it).
    pub fn settle_move(&mut self, points: &[u32], by: Point) {
        let mut moved: Vec<(u32, Point)> = Vec::new();
        let mut total = by;
        if let Some(settling) = self.settling.take() {
            let same = settling.points.len() == points.len()
                && points
                    .iter()
                    .all(|p| settling.points.iter().any(|(q, _)| q == p));
            if same {
                total = std::array::from_fn(|k| settling.by[k].saturating_add(by[k]));
                moved = settling.points;
            }
        }
        if moved.is_empty() {
            moved = points
                .iter()
                .filter_map(|&p| Some((p, *self.image.points.get(p as usize)?)))
                .collect();
        }
        self.settling = Some(Settling {
            points: moved,
            by: total,
            placed: std::collections::HashMap::new(),
        });
        self.points_stale = true;
        self.course_changed();
    }

    /// The points go each to the place given (a Sculpt stroke's), a mod's program making the course
    /// of it: they are shown there until the course is shown.
    pub fn settle_points(&mut self, targets: &[(u32, Point)]) {
        let points = targets
            .iter()
            .filter_map(|&(p, _)| Some((p, *self.image.points.get(p as usize)?)))
            .collect();
        self.settling = Some(Settling {
            points,
            by: [0; 3],
            placed: targets.iter().copied().collect(),
        });
        self.points_stale = true;
        self.course_changed();
    }

    /// A drawn face's corners where they are shown.
    pub fn shown_corners(&self, face: &FaceBytes) -> Vec<Point> {
        self.image
            .corner_numbers(face)
            .into_iter()
            .filter_map(|p| self.shown(p))
            .collect()
    }

    /// A face's place for a marker (its one point) where it is shown.
    pub fn shown_place(&self, face: &FaceBytes) -> Option<Point> {
        self.image
            .face_points(face)
            .first()
            .and_then(|&p| self.shown(p))
    }
}

static EDITOR: Mutex<Option<Editor>> = Mutex::new(None);

/// The editor, locked; `None` inside while it is closed.
pub fn lock() -> MutexGuard<'static, Option<Editor>> {
    EDITOR
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Whether the editor is open.
pub fn active() -> bool {
    lock().is_some()
}

pub(super) fn open(editor: Editor) {
    *lock() = Some(editor);
}

pub(super) fn close() {
    *lock() = None;
}

/// The editor closed, taken out whole (to be kept through a test drive).
pub(super) fn take() -> Option<Editor> {
    lock().take()
}

/// The window's close asked for: the editor closes as Escape would (asking about unsaved edits),
/// and the program leaves after it. `false` when the editor is not open or is busy this moment.
pub(super) fn window_closed() -> bool {
    let Ok(mut guard) = EDITOR.try_lock() else {
        return false;
    };
    let Some(editor) = guard.as_mut() else {
        return false;
    };
    editor.quit_after = true;
    editor.request_close();
    true
}
