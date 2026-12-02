//! The editor's state while it is open: what the run loop (`run`) and the panel (`panel`) share.
//! The pure rules are `rc2k_core::stage_edit`.

use rc2k_core::stage_edit::handle::Axis;
use rc2k_core::stage_edit::image::{CourseImage, FaceBytes, Point, PointUsers};
use rc2k_core::stage_edit::pad::PadTracker;
use rc2k_core::stage_edit::pick::Hit;
use rc2k_core::stage_edit::session::Session;
use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard};

/// What the move tool moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The faces selected, with all their corner points.
    Faces,
    /// One corner point of the face picked.
    Corner,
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

/// The camera's flying speeds, in units a second (the keys step through them).
pub const SPEEDS: [f64; 5] = [5.0, 15.0, 40.0, 100.0, 300.0];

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
    pub lines: Vec<String>,
}

/// The stage being edited.
pub struct Editor {
    pub stage: u32,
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
    /// The editor is to close.
    pub close: bool,
    /// The ghosts (faces taken away) are drawn.
    pub show_ghosts: bool,
    /// Which faces use each point.
    pub users: PointUsers,
    /// The faces the move tool moves (in `Faces` mode).
    pub selected: BTreeSet<u32>,
    pub mode: Mode,
    /// The corner point the move tool moves (in `Corner` mode).
    pub corner: Option<u32>,
    pub drag: Option<Drag>,
    /// The step of a nudge and of snapping, in units.
    pub step: f32,
    pub snap: bool,
    /// The points whose place in the scene may differ from the course file's (to be written back
    /// when they move again).
    pub written: BTreeSet<u32>,
    /// The scene's points are to be made to show the points as they are now.
    pub points_stale: bool,
    /// A gamepad is connected: the cursor at the middle of the screen is drawn.
    pub pad_seen: bool,
    pub pad: PadTracker,
}

impl Editor {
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
            Mode::Corner => self.corner.into_iter().collect(),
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
        self.image.points.get(point as usize).copied()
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
