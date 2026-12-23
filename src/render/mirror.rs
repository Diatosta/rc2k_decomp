//! The rear-view mirror's picture kept on the card.
//!
//! The game takes the mirror's picture from the frame into a system texture (the capture), copies
//! that into the texture the mirror's slot names (the copy) and loads the copy into the video
//! texture the mirror is drawn from (the load), the first at the end of a view, the other two at
//! the start of the next frame. A card that holds the frame does the three on itself: the picture
//! is stretched into a texture of its own and goes from one to the next without leaving the card,
//! where reading it back would wait for the whole frame's drawing. Then the system textures'
//! pixels are not written (they are stale) and the game's copy and load of them are left out.
//! The software renderer, and a card that cannot keep the picture (`capture`), leave all of it
//! to the game, which reads the picture back.

use super::*;
use backend::Running;

/// Whether the last capture was kept on the card.
static ON_CARD: AtomicBool = AtomicBool::new(false);

/// The system texture the captures were made for and are copied into.
static DESTINATION: AtomicU32 = AtomicU32::new(u32::MAX);

/// What a backend does with the mirror's picture: kept on the card, or not.
pub(super) trait MirrorBackend {
    /// The frame's end, then its picture stretched to `size` pixels into a texture of the
    /// backend's own: whether it is kept (no waiting for the card).
    fn capture_mirror(&mut self, target: &Target, canvas: &mut [u8], size: (u32, u32)) -> bool;
    /// The last capture becomes what a load takes.
    fn copy_mirror(&mut self);
    /// What a copy took loaded into the video texture `video` (`size` pixels): whether it was.
    fn load_mirror(&mut self, video: TextureId, size: (u32, u32)) -> bool;
}

/// The backend that holds the frame, if one does.
fn with_backend<R>(f: impl FnOnce(&mut dyn MirrorBackend) -> R) -> Option<R> {
    if !gpu_frame::holds_frame() {
        return None;
    }
    let mut running = backend::lock();
    match running.as_mut()? {
        Running::Gl(gl) => Some(f(gl)),
        #[cfg(not(handheld))]
        Running::Vulkan(gpu) => Some(f(&mut **gpu)),
    }
}

/// The frame's picture stretched to `size` (width, height) pixels, each the frame's pixel at its
/// place scaled down in whole numbers, kept on the card for the mirror (`destination` is the
/// system texture it is for). Whether the card keeps it: if not the caller brings the picture
/// back (`stretched_frame`) and the game's copy and load of it stand.
pub fn capture(target: &Target, size: (u32, u32), destination: u32) -> bool {
    let kept = with_backend(|backend| {
        target.with_canvas(|canvas| backend.capture_mirror(target, canvas, size))
    })
    .unwrap_or(false);
    DESTINATION.store(destination, Relaxed);
    ON_CARD.store(kept, Relaxed);
    kept
}

/// A capture is left to the game (`capture` is not asked, or declined): the game's own pixels
/// are the picture from here. Always `false`, as `capture` says when it declines.
pub fn leave_to_game() -> bool {
    ON_CARD.store(false, Relaxed);
    false
}

/// The game's copy of the mirror's picture into the system texture `destination`: whether the
/// card does it (then the game leaves its own out).
pub fn copy(destination: u32) -> bool {
    if !kept_for(destination) {
        return false;
    }
    with_backend(|backend| backend.copy_mirror()).is_some()
}

/// The game's load of system texture `system` into the video texture `video` (`size` pixels,
/// its first level `id`): whether the card does it (then the game leaves its own out). When the
/// card holds the picture for `system`, the game's copy of it was left out, so its bytes are stale:
/// a card that cannot load the picture ends the program.
pub fn load(system: u32, video: TextureId, size: (u32, u32)) -> bool {
    if !kept_for(system) {
        return false;
    }
    // A lost device has lost the picture too; nothing is drawn from it before the next capture.
    if !with_backend(|backend| backend.load_mirror(video, size)).unwrap_or(false) && !device_lost()
    {
        crate::fatal::raise::end(
            "render::mirror",
            crate::errors::BadInput("the mirror's picture is on the card but could not be loaded"),
        );
    }
    true
}

/// The textures are released (a race's or a menu's end, a screen mode set): a picture the card
/// kept is for none of them any more, and a later texture given the same number is the game's.
pub fn forget() {
    ON_CARD.store(false, Relaxed);
    DESTINATION.store(u32::MAX, Relaxed);
}

/// The game writes the pixels of system texture `system` (a picture loaded into it, a lock):
/// they are its picture from here, so the card's is forgotten if it was for that texture.
pub fn written(system: u32) {
    if DESTINATION.load(Relaxed) == system {
        forget();
    }
}

/// Whether the picture last captured is on the card, for the texture `system`.
pub fn kept_for(system: u32) -> bool {
    ON_CARD.load(Relaxed) && DESTINATION.load(Relaxed) == system
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One test: the picture's state is the program's, so two tests would race on it.
    #[test]
    fn writes_and_releases_forget_the_cards_picture() {
        DESTINATION.store(7, Relaxed);
        ON_CARD.store(true, Relaxed);
        written(8);
        assert!(kept_for(7));
        written(7);
        assert!(!kept_for(7));
        DESTINATION.store(7, Relaxed);
        ON_CARD.store(true, Relaxed);
        forget();
        assert!(!kept_for(7));
        assert!(!copy(7));
    }
}
