//! The frame's work vector: three floats the contact steps and the faces' normals work in place
//! (`race::normalise_work_vector`), kept between them as bits. It is not a per-frame buffer: the
//! value the last step left is where the next stage load's normals start (a triangle with points
//! past the scene's keeps the vector before it), so it has to survive between steps.

/// The work vector.
pub struct FrameScratch {
    /// Three floats' bits (`physics::face_contact`, `physics::wall_push_back`, `race::norms`,
    /// `drive::drive_computer_car`); taken in place.
    pub work_vector: [u32; 3],
}

impl FrameScratch {
    pub const fn new() -> Self {
        Self {
            work_vector: [0; 3],
        }
    }
}
