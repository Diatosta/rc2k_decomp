//! The platform under the game, on SDL3: the system's services with no game type in them.
//!
//! Beside this file: `sound`, `input` (joysticks and wheels, behind `pad_backend`), `event` (SDL's
//! events decoded), `pacing`, `timing`, `handheld` (the Anbernic), `os` (system services), `ffi`
//! (the C libraries, with `web`, `arch` and `process` among them) and `sync` (threads and
//! events). The screen, the window's renderer and the frame's end are the game's own, joined to
//! these in `shell`.
//!
//! Where the time goes: `platform::timing`.

#[cfg(target_os = "android")]
pub(crate) mod android;
pub(crate) mod caps;
#[cfg(discord_support)]
pub(crate) mod discord;
pub(crate) mod event;
pub(crate) mod ffi;
#[cfg(handheld)]
pub(crate) mod handheld;
pub(crate) mod icon;
pub(crate) mod input;
pub(crate) mod os;
pub(crate) mod pacing;
pub(crate) mod pad_backend;
pub(crate) mod pointer;
pub(crate) mod pool;
pub(crate) mod safe_area;
pub(crate) mod sound;
pub(crate) mod sync;
pub(crate) mod timing;
#[cfg(phone)]
pub(crate) mod touch;
#[cfg(web)]
pub(crate) mod web_pads;
pub(crate) mod window_mode;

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
    #[cfg(target_os = "android")]
    {
        let Some(path) = crate::program_log::LOG_PATH.get() else {
            log("platform: share log: the log has no file");
            return;
        };
        let Some(text) = path.to_str() else {
            log("platform: share log: the log's path is not usable");
            return;
        };
        match crate::platform::ffi::android_java::call_with_path(
            c"org.rc2k.rally.Share",
            c"log",
            text,
        ) {
            Some(true) => log("platform: share log: the share sheet is open"),
            Some(false) => log("platform: share log: Android refused the share"),
            None => log("platform: share log: the Java side could not be called"),
        }
    }
    #[cfg(not(target_os = "android"))]
    log("platform: share log: only on Android");
}
