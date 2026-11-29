//! The graphics page's picture-quality choices. Two only a GPU renderer carries out (anisotropic
//! filtering of the textures and multisample anti-aliasing of the 3D), what the running renderer
//! can do, and what the choices come to on it. The software rasteriser and the handheld's GL ES
//! take neither: the page greys the rows there, and the choices stay in the options file for
//! another renderer. The third, sharp scaling of a 3D drawn smaller than the screen, every
//! renderer carries out.

use rc2k_core::gfx::sampling_levels::{ANISOTROPY, MULTISAMPLING, OFF};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

/// The player's choices, as numbers of samples (1: off).
static CHOSEN_ANISOTROPY: AtomicU32 = AtomicU32::new(OFF);
static CHOSEN_SAMPLES: AtomicU32 = AtomicU32::new(OFF);

/// Whether the player chose sharp scaling.
static CHOSEN_SHARP: AtomicBool = AtomicBool::new(false);

/// What the running renderer takes at most (1: nothing): set by a GPU backend when it starts
/// and put back to 1 when it stops.
static LIMIT_ANISOTROPY: AtomicU32 = AtomicU32::new(OFF);
static LIMIT_SAMPLES: AtomicU32 = AtomicU32::new(OFF);

/// What a renderer can do beyond the plain picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub anisotropy: u32,
    pub samples: u32,
}

impl Limits {
    /// A renderer with neither.
    pub const NONE: Limits = Limits {
        anisotropy: OFF,
        samples: OFF,
    };
}

/// A renderer that takes `limits` has started (or, with `Limits::NONE`, has stopped).
pub fn set_limits(limits: Limits) {
    LIMIT_ANISOTROPY.store(limits.anisotropy, Relaxed);
    LIMIT_SAMPLES.store(limits.samples, Relaxed);
}

/// Whether the running renderer takes anisotropic filtering.
pub fn anisotropy_available() -> bool {
    LIMIT_ANISOTROPY.load(Relaxed) > OFF
}

/// Whether the running renderer takes multisampling.
pub fn multisampling_available() -> bool {
    LIMIT_SAMPLES.load(Relaxed) > OFF
}

/// The anisotropic filtering the player chose (the options file's and the page's number).
pub fn chosen_anisotropy() -> u32 {
    CHOSEN_ANISOTROPY.load(Relaxed)
}

/// The multisampling the player chose.
pub fn chosen_samples() -> u32 {
    CHOSEN_SAMPLES.load(Relaxed)
}

/// Sets the choices (the options' load).
pub fn set_chosen(anisotropy: u32, samples: u32) {
    CHOSEN_ANISOTROPY.store(ANISOTROPY.nearest(anisotropy), Relaxed);
    CHOSEN_SAMPLES.store(MULTISAMPLING.nearest(samples), Relaxed);
}

/// The anisotropy the renderer filters with: the choice, capped by what the renderer takes.
pub fn anisotropy() -> u32 {
    ANISOTROPY.capped(chosen_anisotropy(), LIMIT_ANISOTROPY.load(Relaxed))
}

/// The samples a pixel of the 3D has: the choice, capped by what the renderer takes.
pub fn samples() -> u32 {
    MULTISAMPLING.capped(chosen_samples(), LIMIT_SAMPLES.load(Relaxed))
}

/// The anisotropy one choice on (`up`) or back, within what the renderer takes (a renderer that
/// takes none leaves the choice as it is).
pub fn step_anisotropy(up: bool) {
    if anisotropy_available() {
        let next = ANISOTROPY.step(chosen_anisotropy(), up, LIMIT_ANISOTROPY.load(Relaxed));
        CHOSEN_ANISOTROPY.store(next, Relaxed);
    }
}

/// The multisampling one choice on (`up`) or back, within what the renderer takes.
pub fn step_samples(up: bool) {
    if multisampling_available() {
        let next = MULTISAMPLING.step(chosen_samples(), up, LIMIT_SAMPLES.load(Relaxed));
        CHOSEN_SAMPLES.store(next, Relaxed);
    }
}

/// Whether a 3D drawn smaller than the screen is enlarged with sharp scaling.
pub fn sharp_scaling() -> bool {
    CHOSEN_SHARP.load(Relaxed)
}

/// Sets the sharp scaling choice (the options' load).
pub fn set_sharp_scaling(on: bool) {
    CHOSEN_SHARP.store(on, Relaxed);
}

/// Sharp scaling switched the other way.
pub fn toggle_sharp_scaling() {
    CHOSEN_SHARP.fetch_xor(true, Relaxed);
}
