//! The object faces (in the race's buffers, `race::buffers_store`): a dword a face, written when
//! an object's shape is added (`scene::add_object_shape`), never while a drawing scope is open
//! (`session::DrawArc`, read through `FacesRef`).

/// The faces the table holds.
const FACES: usize = rc2k_core::scene::objects::FACES as usize;

/// The objects' faces (`scene::objects`, `scene::draw_object_faces`, `scene::list_object_faces`,
/// `race::frame_draw`).
#[derive(Clone)]
pub struct Faces {
    pub faces: [u32; FACES],
}

impl Faces {
    /// The faces, zeroed.
    pub const fn new() -> Self {
        Self { faces: [0; FACES] }
    }
}

/// The table as one reader finds it (the game's thread's own, or a drawing part's copy).
pub type FacesRef<'a> = crate::memory::drawn_table::DrawnTable<'a, Faces>;
