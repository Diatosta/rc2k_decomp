//! The program's own log (`rc2k.log`), apart from the game's (`var\logfile.txt`).

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The program's log (`rc2k.log`), set by `start`. Nothing is written before that.
pub static LOG_PATH: OnceLock<PathBuf> = OnceLock::new();

/// The log, kept open for the run: opening it for every line cost a file open each (and a
/// virus scanner's look at it on Windows).
static LOG_FILE: OnceLock<File> = OnceLock::new();

/// The log begun, empty, at `path`; the first call counts.
pub fn start(path: &Path) {
    let _ = File::create(path);
    let _ = LOG_PATH.set(path.to_path_buf());
    if let Ok(file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = LOG_FILE.set(file);
    }
}

/// How many of the last lines are kept for the debug window's console.
#[cfg(debug_ui)]
const KEPT_LINES: usize = 400;

/// The last lines written, for the debug window's console tab.
#[cfg(debug_ui)]
static RECENT: std::sync::Mutex<std::collections::VecDeque<String>> =
    std::sync::Mutex::new(std::collections::VecDeque::new());

/// The last lines written, oldest first.
#[cfg(debug_ui)]
pub fn recent() -> Vec<String> {
    RECENT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .cloned()
        .collect()
}

/// `msg` kept as the newest line; the oldest goes when there are too many.
#[cfg(debug_ui)]
fn remember(msg: &str) {
    let mut lines = RECENT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if lines.len() == KEPT_LINES {
        lines.pop_front();
    }
    lines.push_back(msg.to_owned());
}

/// What is given every line as it is logged, when something watches the log.
static WATCHER: OnceLock<fn(&str)> = OnceLock::new();

/// Every line logged from now on is given to `watcher` too (the first call counts): for a run
/// that prints what the log says of one thing.
pub fn watch(watcher: fn(&str)) {
    let _ = WATCHER.set(watcher);
}

pub fn log(msg: &str) {
    #[cfg(debug_ui)]
    remember(msg);
    if let Some(watcher) = WATCHER.get() {
        watcher(msg);
    }
    if let Some(mut file) = LOG_FILE.get() {
        // One write per line, and the file opened to append: a line another thread (or the
        // fault report's own handle) logs at the same moment cannot land inside this one, and
        // a log emptied from outside goes on from its new end.
        let _ = file.write_all(format!("{msg}\n").as_bytes());
    }
    // The web build: the browser's console shows the log as it goes (the file is in the
    // origin's storage, out of sight).
    #[cfg(web)]
    eprintln!("{msg}");
}
