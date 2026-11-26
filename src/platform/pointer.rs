//! How the player points: with a mouse (and a keyboard) or with a finger on a touch screen.
//!
//! Pages ask here for the sizes and texts that differ (taller buttons with more room between
//! them, a hint that names the slides instead of the keys) instead of testing the build's
//! target themselves. The answer is worked out when it is asked, from the strongest source:
//! `--pointer` on the command line, the options file's `pointer` key, then the build's own (the
//! phones and tablets are touch builds, as is any build made with `RC2K_TOUCH_BUILD=1`; the
//! other systems point with the mouse). So a desktop run can show the touch layout.
//!
//! The code that handles the taps themselves (`shell::touch_menu`) exists only in a touch
//! build, so it stays behind its own condition: on the desktop the touch layout is drawn, and
//! the mouse and the keys still work in it.

pub use rc2k_core::system::pointer_style::PointerStyle as Style;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

/// The style this build points with when nothing asks for another.
const BUILD_STYLE: Style = if cfg!(touch_screen) {
    Style::Touch
} else {
    Style::Mouse
};

/// A size, or any other number, that differs by style.
#[derive(Clone, Copy, Debug)]
pub struct ByStyle {
    pub mouse: i32,
    pub touch: i32,
}

impl ByStyle {
    pub const fn new(mouse: i32, touch: i32) -> Self {
        Self { mouse, touch }
    }

    /// The number for `style`.
    pub const fn of(self, style: Style) -> i32 {
        match style {
            Style::Mouse => self.mouse,
            Style::Touch => self.touch,
        }
    }

    /// The number for the style in use.
    pub fn get(self) -> i32 {
        self.of(style())
    }
}

/// The style the options file names, as an index into `Style::ALL` plus one (0: none).
static FILE_STYLE: AtomicU8 = AtomicU8::new(0);

/// The style the options file names, if any.
pub fn chosen() -> Option<Style> {
    let at = usize::from(FILE_STYLE.load(Relaxed)).checked_sub(1)?;
    Style::ALL.get(at).copied()
}

/// Keeps the style the options file names (`None`: the build's own).
pub fn set_chosen(style: Option<Style>) {
    let code = style.and_then(|s| Style::ALL.iter().position(|&a| a == s));
    FILE_STYLE.store(code.map_or(0, |at| at as u8 + 1), Relaxed);
}

/// How the player points in this run.
pub fn style() -> Style {
    crate::platform::os::program_switches()
        .pointer
        .or_else(chosen)
        .unwrap_or(BUILD_STYLE)
}

/// Whether the player points with a finger.
pub fn is_touch() -> bool {
    style() == Style::Touch
}

/// `touch` on a touch screen, `mouse` otherwise (for the sizes of a page's parts).
pub fn by_style(mouse: i32, touch: i32) -> i32 {
    ByStyle::new(mouse, touch).get()
}
