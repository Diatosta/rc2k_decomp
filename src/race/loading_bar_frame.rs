//! The loading bar: the `Progress` sink the loaders report to, and the frame it draws. Outside a
//! stage's loading and the credits a frame does nothing; otherwise, unless the game is
//! quitting, it draws `race::loading_bar_quad` in an unframed view
//! window and presents the frame. A frame that cannot be drawn (the window inactive, its surfaces
//! lost, or the lock refused) is skipped: nothing is shown and the load goes on; the next frame
//! tries again.

use crate::errors::Refused;
use rc2k_core::scene::loading::BarEnds;

/// Where a load reports how far it has got.
pub trait Progress {
    /// The load is `share` percent done (0 ..= 100): shows a frame.
    fn mark(&mut self, share: u32) -> Result<(), Refused>;

    /// The share the texture marks (`textures_done`) run between.
    fn set_span(&mut self, low: u32, high: u32);

    /// `done` of `textures` system textures are loaded: the share moves on within the span (and
    /// stays where it is with no textures), and a frame is shown.
    fn textures_done(&mut self, textures: u32, done: u32) -> Result<(), Refused>;
}

/// The loading bar on the screen: a `Progress` that draws a frame at each mark, unless one was
/// shown under 33 ms before.
pub struct LoadingBar {
    o: crate::owners::Owners<'static>,
    share: u32,
    span: BarEnds,
    /// The share the other players were last told (a game with others only).
    told: Option<u32>,
}

impl LoadingBar {
    /// A bar at 0 whose texture span is the whole bar.
    pub fn new(o: crate::owners::Owners<'static>) -> Self {
        Self {
            o,
            share: 0,
            span: BarEnds { low: 0, high: 100 },
            told: None,
        }
    }

    /// The other players told the share when it has moved.
    fn tell(&mut self) {
        if self.told != Some(self.share) {
            self.told = Some(self.share);
            crate::net::loading::report(self.o.net, self.share);
        }
    }
}

impl Progress for LoadingBar {
    fn mark(&mut self, share: u32) -> Result<(), Refused> {
        self.share = share;
        self.tell();
        loading_bar_frame(self.o, share)
    }

    fn set_span(&mut self, low: u32, high: u32) {
        self.span = BarEnds { low, high };
    }

    fn textures_done(&mut self, textures: u32, done: u32) -> Result<(), Refused> {
        if let Some(share) = self.span.progress(done, textures) {
            self.share = share;
        }
        self.tell();
        loading_bar_frame(self.o, self.share)
    }
}

/// A stage is loading (`race::load_stage`). The bar is drawn for every stage, over the loading
/// picture.
pub(super) static STAGE_LOADING: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// The loading screen is left out (the stage editor loads the stage again under the window as it
/// was: the picture and the bar would only cover the scene it is showing).
pub static QUIET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The bar's frames and their microseconds since last asked (the load's log line).
static FRAMES: [std::sync::atomic::AtomicU64; 2] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 2];

/// The least time between two frames of the loading screen (the picture's and the bar's), and
/// when the last was shown.
const BAR_FRAME: std::time::Duration = std::time::Duration::from_millis(33);
static LAST_FRAME: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

/// The bar's frames and microseconds since last asked.
pub fn shown() -> (u64, u64) {
    use std::sync::atomic::Ordering::Relaxed;
    (FRAMES[0].swap(0, Relaxed), FRAMES[1].swap(0, Relaxed))
}

/// The loading picture was just shown: the bar's first frame waits its 33 ms after it.
pub(super) fn picture_shown() {
    *LAST_FRAME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(std::time::Instant::now());
}

/// Whether a frame may be shown at `now`, the last one having been shown at `last`.
fn frame_due(last: Option<std::time::Instant>, now: std::time::Instant) -> bool {
    last.is_none_or(|last| now.duration_since(last) >= BAR_FRAME)
}

/// Draws a frame showing `share` percent, unless a frame of the loading screen was shown under
/// 33 ms ago: the load does not wait for the screen, and the bar's last steps may go unseen
/// (the race's first frame follows).
fn loading_bar_frame(o: crate::owners::Owners<'static>, share: u32) -> Result<(), Refused> {
    use std::sync::atomic::Ordering::Relaxed;
    if QUIET.load(Relaxed) {
        return Ok(());
    }
    // Drawing every step's frame took 3/4 of a load (882 ms of 1231).
    let begun = std::time::Instant::now();
    {
        let mut last = LAST_FRAME
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !frame_due(*last, begun) {
            return Ok(());
        }
        *last = Some(begun);
    }
    let result = {
        let _timed =
            crate::logfile::load_times::scope(crate::logfile::load_times::Category::BarFrame);
        frame(o, share)
    };
    crate::remote::hold_loading_frame(o);
    FRAMES[0].fetch_add(1, Relaxed);
    FRAMES[1].fetch_add(begun.elapsed().as_micros() as u64, Relaxed);
    result
}

fn frame(o: crate::owners::Owners<'static>, share: u32) -> Result<(), Refused> {
    let shared = &o.race.shared;
    if shared.work().in_credits == 0 && !STAGE_LOADING.load(std::sync::atomic::Ordering::Relaxed) {
        return Ok(());
    }
    draw(o, share)
}

/// The bar showing `share` percent and the other players' loads drawn and presented, unless the
/// game is quitting.
fn draw(o: crate::owners::Owners<'static>, share: u32) -> Result<(), Refused> {
    let (race, system, scene, gfx, draw_calls) =
        (o.race, o.system, o.scene, o.gfx, &o.gfx.draw_calls);
    let session = &system.session;
    let shared = &race.shared;
    // Logic in `rc2k_core::race::loading::{frame_tried}`.
    use crate::scene::*;
    use rc2k_core::race::loading::frame_tried;
    if session.flags.quitting.is_set() {
        return Ok(());
    }
    // A frame that cannot be drawn is skipped: the load goes on and the next frame tries again.
    'frame: {
        let active = session.flags.window_active.is_set();
        if !frame_tried(active, system.window_loop().lost.get()) {
            break 'frame;
        }
        begin_scene::begin_scene(race, draw_calls, o.scene.scratch.game_scratch());
        let framed = shared.switches.borrow().editor_mode;
        shared.switches.borrow_mut().editor_mode = false;
        choose_view_window::choose_view_window(race, scene, system);
        shared.switches.borrow_mut().editor_mode = framed;
        crate::race::loading_bar_quad::loading_bar_quad(race, system, scene, o.net, share)?;
        end_scene::end_scene(draw_calls);
        if !lock_frame::lock_frame(gfx, system) {
            break 'frame;
        }
        // The other players' loads, as 2D text over the frame.
        crate::net::loading::draw(o)?;
        unlock_frame::unlock_frame(gfx);
        // A refused present is skipped as well.
        let _timed =
            crate::logfile::load_times::scope(crate::logfile::load_times::Category::Present);
        present_frame::present_frame(o);
    }
    Ok(())
}

/// The bar when this machine's load is done.
const LOADED: u32 = 100;

/// This machine's stage is loaded and it waits for the other players' (`net::lets_rally`): the
/// loading screen stays, drawn again with the bar full whenever another player's share has moved
/// (at most a frame every 33 ms), so a machine that takes longer, building its course, is seen
/// going on.
pub fn waiting_frame(o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    use std::sync::atomic::Ordering::Relaxed;
    if QUIET.load(Relaxed) {
        return Ok(());
    }
    let now = std::time::Instant::now();
    {
        let mut last = LAST_FRAME
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !frame_due(*last, now) || !crate::net::loading::take_moved() {
            return Ok(());
        }
        *last = Some(now);
    }
    draw(o, LOADED)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_due_33_ms_after_the_last() {
        let last = std::time::Instant::now();
        let after = |millis| last + std::time::Duration::from_millis(millis);
        assert!(frame_due(None, last));
        assert!(!frame_due(Some(last), last));
        assert!(!frame_due(Some(last), after(32)));
        assert!(frame_due(Some(last), after(33)));
        // A time before the last frame's (two threads' clocks read out of order) is no frame.
        assert!(!frame_due(Some(after(5)), last));
    }
}
