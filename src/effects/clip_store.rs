//! The clip's variables: `ClipScreen`.

/// The clip's screen edges.
pub struct ClipScreen {
    /// The screen's middle x, middle x less one, middle y and middle y less one
    /// (`effects::init_marks` sets them; `effects::clip_quad` clips against the settings' edge).
    pub edges: [f32; 4],
}

impl ClipScreen {
    pub const fn new() -> Self {
        Self {
            edges: [400.0, 399.0, 300.0, 299.0],
        }
    }
}
