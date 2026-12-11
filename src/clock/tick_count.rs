//! The game's millisecond clock: the machine's, unless a replay is rendered to a video (the
//! video's own clock), a remote run holds the clock, or the replay viewer is saving its frames
//! as pictures (the `PictureClock` override).

use rc2k_core::system::time::Millis;
use std::sync::{Mutex, PoisonError};

/// The picture clock: while the replay viewer saves its frames as pictures
/// (`race::replay_screenshot`) the game's clock is this override's time instead of the host's.
/// One value behind a lock: the audio, input and network threads read the game's clock too.
pub struct PictureClock {
    /// The override's time while it is on.
    time: Mutex<Option<Millis>>,
}

impl PictureClock {
    pub const fn new() -> Self {
        PictureClock {
            time: Mutex::new(None),
        }
    }

    /// The override's time, none while the override is off.
    pub fn time(&self) -> Option<Millis> {
        *self.time.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Turns the override on, at `time`.
    pub fn start(&self, time: Millis) {
        *self.time.lock().unwrap_or_else(PoisonError::into_inner) = Some(time);
    }

    /// Turns the override off: the game's clock is the host's again.
    pub fn stop(&self) {
        *self.time.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// Moves the override's time on by `ms` while it is on.
    pub fn advance(&self, ms: u32) {
        if let Some(time) = self
            .time
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_mut()
        {
            *time = time.after(ms);
        }
    }
}

/// Where a replay rendered to a video gets its time from; none while no video is rendered.
static VIDEO_CLOCK: std::sync::OnceLock<fn() -> Option<u32>> = std::sync::OnceLock::new();

/// Names the video's clock: while it gives a time, that is the game's time. Set once, by the
/// module that renders the video.
pub fn use_video_clock(source: fn() -> Option<u32>) {
    // A second call names the same function: the first stays.
    let _ = VIDEO_CLOCK.set(source);
}

pub fn tick_count(picture_clock: &PictureClock) -> Millis {
    // A replay rendered to a video runs on the video's own clock.
    if let Some(video) = VIDEO_CLOCK.get().and_then(|source| source()) {
        return Millis::new(video);
    }
    if let Some(measured) = crate::measure::clock() {
        return Millis::new(measured);
    }
    if let Some(held) = crate::remote::held_clock() {
        return Millis::new(held);
    }
    // The original asks Windows first in both cases.
    let now = crate::platform::os::ticks();
    rc2k_core::system::time::clock(Millis::new(now), picture_clock.time())
}

/// Whether `tick_count` is the machine's own clock right now, so that it moves with real
/// time (not a video's clock, a held race's or the picture clock's override).
pub fn follows_machine_clock(picture_clock: &PictureClock) -> bool {
    VIDEO_CLOCK.get().and_then(|source| source()).is_none()
        && crate::measure::clock().is_none()
        && crate::remote::held_clock().is_none()
        && picture_clock.time().is_none()
}
