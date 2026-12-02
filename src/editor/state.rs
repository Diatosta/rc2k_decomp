//! The editor's state while it is open: what the run loop (`run`) and the panel (`panel`) share.
//! The pure rules are `rc2k_core::stage_edit`.

use rc2k_core::stage_edit::image::CourseImage;
use rc2k_core::stage_edit::pick::Hit;
use rc2k_core::stage_edit::session::Session;
use std::sync::{Mutex, MutexGuard};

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
}

impl Editor {
    /// The face picked, if any.
    pub fn picked_face(&self) -> Option<u32> {
        self.hits.get(self.picked).map(|h| h.face)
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
