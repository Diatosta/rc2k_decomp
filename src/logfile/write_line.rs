//! The tail shared by the game's seven log functions. Formats
//! one message into the line buffer and appends it to `var\logfile.txt` (nothing when its level
//! is too high). The lock is released on every path.

/// The log's state: enabled, level, indent, at-line-start. Atomics: any thread logs.
/// `LEVEL` is set from `var\ral.cfg` (`logfile=`); the race's steps change `INDENT` and
/// `ENABLED` directly.
pub mod state {
    use std::sync::atomic::{AtomicBool, AtomicU32};
    /// Whether logging is on.
    pub static ENABLED: AtomicBool = AtomicBool::new(true);
    /// The highest level logged; 0 logs nothing.
    pub static LEVEL: AtomicU32 = AtomicU32::new(1);
    /// Spaces before a line.
    pub static INDENT: AtomicU32 = AtomicU32::new(0);
    /// Whether the next text starts a line.
    pub static LINE_START: AtomicBool = AtomicBool::new(false);
}

pub fn level() -> u32 {
    use std::sync::atomic::Ordering::Relaxed;
    state::LEVEL.load(Relaxed)
}

pub fn set_enabled(on: bool) {
    state::ENABLED.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// "var\logfile.txt"; starts with "var\": `resolve_path` returns it unchanged.
pub static LOG_PATH: &[u8] = b"var\\logfile.txt\0";

/// Held from a line's level check to its write: one thread's line at a time.
static LINE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The log file kept open for appending between writes, where the system lets another process
/// read a file that is open for writing (`os::OPEN_FILE_READABLE`). Opening and closing it for
/// every fragment of every line is most of what a logged stage load costs on a slow card.
static OPEN_LOG: std::sync::Mutex<Option<std::fs::File>> = std::sync::Mutex::new(None);

/// Lets go of the kept log file: the next write opens the path again (the log was deleted).
pub(super) fn close_log() {
    *OPEN_LOG
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
}

/// Appends `data` to the log file; None if it cannot be opened, else the bytes written.
fn append_to_file(path: &'static [u8], data: &[u8]) -> Option<u32> {
    use std::io::Write;
    crate::files::state::set_last_file_path(Some(&path[..path.len() - 1]));
    let name = || crate::files::host_path(&path[..path.len() - 1]);
    let result = if crate::platform::os::OPEN_FILE_READABLE {
        let mut kept = OPEN_LOG
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if kept.is_none() {
            *kept = crate::platform::os::open_append(&name()).ok();
        }
        // The bytes written; a failed write counts what it wrote, nothing.
        kept.as_mut()
            .map(|file| file.write(data).unwrap_or(0) as u32)
    } else {
        // Not closed here: the path stays set when the open fails.
        let mut file = crate::platform::os::open_append(&name()).ok()?;
        Some(file.write(data).unwrap_or(0) as u32)
    };
    crate::files::state::set_last_file_path(None);
    result
}

fn load_state() -> rc2k_core::files::log::LogState {
    use std::sync::atomic::Ordering::Relaxed;
    rc2k_core::files::log::LogState {
        enabled: state::ENABLED.load(Relaxed),
        level: state::LEVEL.load(Relaxed),
        indent: (state::INDENT.load(Relaxed) as i32),
        line_start: state::LINE_START.load(Relaxed),
    }
}

/// Logs `text` at `level` (1 or 2), with a line break after it if `newline` (converted:
/// `rc2k_core::files::log::log_line`). The lock is held from the level check to the file's
/// write.
pub fn log_text(text: &[u8], newline: bool, level: u8) {
    use rc2k_core::files::log::{Entry, Logged, entry, log_line};
    use std::sync::atomic::Ordering::Relaxed;
    let first = load_state();
    if entry(first.enabled, || first.level) != Entry::Written {
        return;
    }
    let _one_line = LINE_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut now = load_state();
    if let Logged::Line(line) = log_line(&mut now, text, newline, level) {
        state::LINE_START.store(now.line_start, Relaxed);
        append_to_file(LOG_PATH, &line);
    }
}
