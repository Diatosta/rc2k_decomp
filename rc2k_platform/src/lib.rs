//! The platform under the game, on SDL3: the system's services with no game type in them.
//!
//! Beside this file: `sound`, `input` (joysticks and wheels, behind `pad_backend`), `event` (SDL's
//! events decoded), `pacing`, `timing`, `handheld` (the Anbernic), `os` (system services), `ffi`
//! (the C libraries, with `web`, `arch` and `process` among them) and `sync` (threads and
//! events). The screen, the window's renderer and the frame's end are the game's own, joined to
//! these in `shell`.
//!
//! Where the time goes: `timing`. What it asks of the program is in `ffi::process`.

// `unsafe` only where a file says it may, each at the top of the file: the system's edge.
// `tools/count_unsafe.py` counts them.
#![cfg_attr(not(test), deny(unsafe_code))]
// Every `unsafe` block and impl says why it is sound (`// SAFETY:`), every `unsafe fn` and
// trait what its callers promise (`# Safety`), the tests' own too.
#![deny(clippy::undocumented_unsafe_blocks, clippy::missing_safety_doc)]

#[cfg(target_os = "android")]
pub mod android;
pub mod caps;
#[cfg(discord_support)]
pub mod discord;
pub mod event;
pub mod ffi;
#[cfg(handheld)]
pub mod handheld;
pub mod icon;
pub mod input;
pub mod os;
pub mod pacing;
pub mod pad_backend;
pub mod pointer;
pub mod pool;
pub mod safe_area;
pub mod sound;
pub mod sync;
pub mod thread_clock;
pub mod timing;
#[cfg(phone)]
pub mod touch;
#[cfg(web)]
pub mod web_pads;
pub mod window_mode;

use rc2k_base::{errors, memory, program_log};

use crate::program_log::log;

/// A file of ours next to the log (the current folder can change: the installer).
#[cfg_attr(
    not(debug_ui),
    allow(dead_code, reason = "the debug UI is the only user")
)]
pub fn beside_log(name: &str) -> std::path::PathBuf {
    match crate::program_log::LOG_PATH.get().and_then(|p| p.parent()) {
        Some(folder) => folder.join(name),
        None => name.into(),
    }
}

/// Opens Android's share sheet with the program's log (the advanced page's share row). Other
/// systems have no such row; the call only logs there.
pub fn share_log() {
    let shared = match crate::program_log::LOG_PATH.get() {
        Some(path) => share_file(path),
        None => Err("the log has no file".to_string()),
    };
    match shared {
        Ok(()) => log("platform: share log: the share sheet is open"),
        Err(why) => log(&format!("platform: share log: {why}")),
    }
}

/// Opens Android's share sheet with the text file at `path` (the log, or the first-run page's
/// record); the reason when it is not opened. Other systems have no share sheet.
pub fn share_file(path: &std::path::Path) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        let text = path
            .to_str()
            .ok_or_else(|| format!("{}: the path is not usable", path.display()))?;
        match crate::ffi::android_java::call_with_path(c"org.rc2k.rally.Share", c"log", text) {
            Some(true) => Ok(()),
            Some(false) => Err("Android refused the share".to_string()),
            None => Err("the Java side could not be called".to_string()),
        }
    }
    #[cfg(not(target_os = "android"))]
    Err(format!(
        "{}: only Android has a share sheet",
        path.display()
    ))
}
