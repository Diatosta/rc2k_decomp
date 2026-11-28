//! The graphics owner's draw surface, texture tables and picture buffers, as the drawing threads
//! and the platform's callbacks reach them: they have no owner to ask.

/// The graphics owner's draw surface, texture tables and picture buffers, as the drawing threads
/// and the platform's callbacks reach them: they have no owner to ask. Atomic cells, read while
/// the game's thread waits.
#[derive(Clone, Copy)]
pub struct Handles {
    pub surface: &'static crate::gfx::screen_state::DrawSurface,
    pub textures: &'static crate::gfx::texture_upload::Textures,
    /// The picture buffers the GPU draws a menu background from.
    pub pictures: &'static crate::gfx::picture::PictureBuffers,
}

impl Handles {
    /// The handles into `gfx`.
    pub fn of(gfx: &'static crate::gfx::owner::Gfx) -> Self {
        Handles {
            surface: &gfx.drawing.draw_surface,
            textures: &gfx.card.texture_tables,
            pictures: &gfx.pictures.buffers,
        }
    }
}

static HANDLES: std::sync::OnceLock<Handles> = std::sync::OnceLock::new();

#[cfg(test)]
thread_local! {
    /// The handles of this test thread's own graphics owner.
    static TEST_HANDLES: std::cell::Cell<Option<Handles>> = const { std::cell::Cell::new(None) };
}

/// Hands the platform the graphics owner's tables, once, where the game starts.
pub fn set_handles(gfx: &'static crate::gfx::owner::Gfx) {
    let _ = HANDLES.set(Handles::of(gfx));
}

/// A test thread's graphics owner is the one its platform calls reach.
#[cfg(test)]
pub fn use_in_this_test(gfx: &'static crate::gfx::owner::Gfx) {
    TEST_HANDLES.with(|h| h.set(Some(Handles::of(gfx))));
    let _ = HANDLES.set(Handles::of(gfx));
}

/// The handles; the game has set them before anything draws.
pub(crate) fn handles() -> Handles {
    #[cfg(test)]
    if let Some(own) = TEST_HANDLES.with(std::cell::Cell::get) {
        return own;
    }
    *HANDLES
        .get()
        .expect("the platform's handles are set where the game starts")
}

pub(crate) fn draw_surface() -> &'static crate::gfx::screen_state::DrawSurface {
    handles().surface
}

pub(crate) fn textures() -> &'static crate::gfx::texture_upload::Textures {
    handles().textures
}
