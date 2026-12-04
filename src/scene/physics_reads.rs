//! What the physics reads of the scene: the loaded objects' kinds and slots, the objects' sizes
//! and part middles, the light tables and the marks mask. All of it is read only; each table is
//! the scene's own, borrowed as it is used.

use crate::memory::session::DrawPlain;
use crate::scene::light_tables_store::LightTables;
use crate::scene::light_work_store::LightWork;
use crate::scene::object_slots_store::{LoadedSlots, SlotShapes};
use crate::scene::object_tables_store::ObjectKinds;
use std::cell::RefCell;

/// The scene's tables the physics steps read (`Scene::physics_reads`).
#[derive(Clone, Copy)]
pub struct PhysicsReads<'a> {
    /// Each loaded object's kind.
    pub object_kinds: &'a DrawPlain<ObjectKinds>,
    /// Each object slot's first point and point count.
    pub object_slots: &'a DrawPlain<SlotShapes>,
    /// The loaded slots' part middles and reaches.
    pub loaded_slots: &'a RefCell<LoadedSlots>,
    /// The four tables of 256 colours.
    pub light_tables: &'a DrawPlain<LightTables>,
    /// The lights' work variables (the marks mask).
    pub light_work: &'a RefCell<LightWork>,
}
