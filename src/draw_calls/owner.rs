//! The drawing layer's state in one struct, held by the graphics owner (`Gfx::draw_calls`).

use crate::draw_calls::handles::PresentedFrame;
use crate::draw_calls::settings_store::DrawSettings;
use crate::memory::session::GameThread;

/// The drawing layer's state.
pub struct DrawCalls {
    /// The 3D settings (the scene flag, the fog state, the texture figure): the game's thread
    /// alone reaches them. The render states and the texture a part's fans are noted with are
    /// each part's own (`draw_calls::states::render_cache`).
    pub settings: GameThread<DrawSettings>,
    /// Where the presented picture lies: the drawing threads read it too.
    pub presented: PresentedFrame,
}

impl DrawCalls {
    pub const fn new() -> Self {
        DrawCalls {
            settings: GameThread::new(DrawSettings::new()),
            presented: PresentedFrame::new(),
        }
    }
}
