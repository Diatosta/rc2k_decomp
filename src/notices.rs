//! The notices service: what the game tells the player of a trouble it has recovered from, posted
//! from any layer and shown by the error dialog (`error_dialog`, in the front end), which attaches
//! itself on the game's thread (`attach`) and takes the notices that waited (`take_waiting`).
//!
//! A notice is logged when it is posted. It is shown at once where the dialog can be (the game's
//! thread, a window there); anywhere else (before the window, another thread) it waits in a queue
//! for the next menu frame. Its kinds: a text; an own text of the program with what goes in it,
//! put together in the language in use when it is shown (for a thread that has no language to
//! hand); the loss of a mod's picture, told once for each picture and at most a few times for a
//! mod (`rc2k_core::gfx::picture_loss`); and a text told once for each key in the run.
//!
//! What ends the program is not here: the error dialog's `fatal` shows it, with the program's
//! `Err(FatalError)` paths as they were.

use std::cell::Cell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// What the dialog gives the service, on the game's thread: how to show a notice now, and the
/// own texts in the language in use.
#[derive(Clone, Copy)]
pub(crate) struct Sink {
    /// Shows the text as a notice and waits for the player; false where no dialog can be shown now.
    pub show: fn(&str) -> bool,
    /// The own text `id` in the language in use.
    pub own_text: fn(u32) -> String,
}

thread_local! {
    /// The dialog, on the game's thread.
    #[cfg_attr(
        target_os = "android",
        allow(
            clippy::missing_const_for_thread_local,
            reason = "clippy reports an initializer that is already const when building for Android"
        )
    )]
    static SINK: Cell<Option<Sink>> = const { Cell::new(None) };
}

/// Called once on the game's thread: notices posted from it are shown by `sink` from here on.
pub(crate) fn attach(sink: Sink) {
    SINK.with(|s| s.set(Some(sink)));
}

/// Notices raised where there was no dialog to show them in.
static PENDING: Mutex<Vec<Queued>> = Mutex::new(Vec::new());

/// A notice waiting for a screen: its text, or (from a thread that has no language to hand)
/// an own text and what goes in it, put together when it is shown.
enum Queued {
    Text(String),
    Own { id: u32, with: String },
}

/// Whether `PENDING` holds something (read each menu frame).
static WAITING: AtomicBool = AtomicBool::new(false);

/// The notice text for the own text `id` with its "{}" replaced by `with`, in the language in use
/// (the program's English where no dialog is attached on this thread).
pub fn text_with(id: u32, with: &str) -> String {
    own_text(id).replace("{}", with)
}

/// The own text `id` as it is, in the language in use (the program's own English before the
/// game's texts are read).
pub fn own_text(id: u32) -> String {
    match SINK.with(Cell::get) {
        Some(sink) => (sink.own_text)(id),
        None => rc2k_core::strings::letters::text_of(
            rc2k_core::strings::own::text(id, None).unwrap_or_default(),
        ),
    }
}

/// A notice for the player: logged now; shown at once when a window is there, else when the
/// waiting ones are taken (`take_waiting`).
pub fn notice(text: &str) {
    crate::program_log::log(&format!("notice: {text}"));
    crate::video::note_notice(text);
    crate::race::service_picture::note_notice(text);
    #[cfg(test)]
    RAISED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(text.to_string());
    let shown = SINK.with(Cell::get).is_some_and(|sink| (sink.show)(text));
    if !shown {
        queue_item(Queued::Text(text.to_string()));
    }
}

/// `notice` of the own text `id` in the language in use, its "{}" replaced by `with`.
pub fn notice_with(id: u32, with: &str) {
    notice(&text_with(id, with));
}

/// `notice_with`, once for each `key` in the run.
pub fn notice_with_once(key: &str, id: u32, with: &str) {
    notice_once(key, &text_with(id, with));
}

/// `notice`, once for each `key` in the run: a file that fails every time it is asked for (a
/// picture of the menus) tells the player once.
pub fn notice_once(key: &str, text: &str) {
    if first_time(key) {
        notice(text);
    }
}

/// A notice that waits for the next menu frame, where a panel over a running race would stall
/// it (a network race's), from a thread that is not the game's: the text is made in the language in
/// use when the notice is shown, not here.
pub fn notice_own_later(key: &str, id: u32, with: &str) {
    if first_time(key) {
        let text = text_with(id, with);
        crate::program_log::log(&format!("notice: {text}"));
        crate::video::note_notice(&text);
        queue_item(Queued::Own {
            id,
            with: with.to_string(),
        });
    }
}

/// `notice_own_later` for a notice that is wanted every time it happens (not once for the run).
pub fn notice_own_each_time(id: u32, with: &str) {
    let text = text_with(id, with);
    crate::program_log::log(&format!("notice: {text}"));
    crate::video::note_notice(&text);
    queue_item(Queued::Own {
        id,
        with: with.to_string(),
    });
}

/// `notice_once` for a thread that is not the game's (the audio thread's): the notice waits for
/// the game's thread to show it, in the language in use.
pub fn notice_own_once(key: &str, id: u32, with: &str) {
    if SINK.with(Cell::get).is_some() {
        notice_once(key, &text_with(id, with));
    } else {
        notice_own_later(key, id, with);
    }
}

/// The player told that the picture `label` names (a mod's) cannot be held, and why: once for a
/// picture, and for one mod only as many notices as `picture_loss` allows, then one that says
/// the rest are in the log. From any thread.
pub fn notice_picture_lost(label: &str, reason: &str) {
    use rc2k_core::gfx::picture_loss::{self, Telling, Told};
    static TOLD: Mutex<Told> = Mutex::new(Told::new());
    if !first_time(label) {
        return;
    }
    let mod_id = picture_loss::mod_of(label);
    let telling = TOLD
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .next(mod_id);
    let with = match telling {
        Telling::Picture => picture_loss::detail(label, reason),
        Telling::Rest => picture_loss::detail(mod_id, picture_loss::REST_IN_LOG),
        Telling::LogOnly => {
            crate::program_log::log(&format!(
                "notice (not shown, the mod has had its notices): {}",
                picture_loss::detail(label, reason)
            ));
            return;
        }
    };
    let id = rc2k_core::strings::own::id::MOD_PICTURE_LOST;
    if SINK.with(Cell::get).is_some() {
        notice(&text_with(id, &with));
    } else {
        notice_own_each_time(id, &with);
    }
}

/// Logs `why` and tells the player that `file` (its name) was not saved, once in a run for the
/// same file. Here, below the saves, for the engine's own files (a screenshot).
pub fn not_saved(file: &str, why: &str) {
    crate::program_log::log(&format!("saves: {file} was not saved: {why}"));
    notice_with_once(
        &format!("not saved {file}"),
        rc2k_core::strings::own::id::NOT_SAVED,
        file,
    );
}

/// The notices raised in a test run (they are not queued for a screen there).
#[cfg(test)]
static RAISED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The notices raised so far in this test run that contain `part`.
#[cfg(test)]
pub(crate) fn raised_with(part: &str) -> Vec<String> {
    RAISED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .filter(|text| text.contains(part))
        .cloned()
        .collect()
}

/// Whether notices wait for a screen.
pub(crate) fn waiting() -> bool {
    WAITING.load(Ordering::SeqCst)
}

/// The notices that waited, as texts in the language in use (taken on the game's thread, where
/// the dialog is attached); none are left waiting.
pub(crate) fn take_waiting() -> Vec<String> {
    WAITING.store(false, Ordering::SeqCst);
    std::mem::take(
        &mut *PENDING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    )
    .into_iter()
    .map(|item| match item {
        Queued::Text(text) => text,
        Queued::Own { id, with } => text_with(id, &with),
    })
    .collect()
}

fn queue_item(item: Queued) {
    if !cfg!(test) {
        PENDING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(item);
        WAITING.store(true, Ordering::SeqCst);
    }
}

/// Whether `key` is new in this run.
fn first_time(key: &str) -> bool {
    static TOLD: Mutex<std::collections::BTreeSet<String>> =
        Mutex::new(std::collections::BTreeSet::new());
    TOLD.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(key.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_new_once() {
        assert!(first_time("notices test key"));
        assert!(!first_time("notices test key"));
    }

    #[test]
    fn text_without_a_dialog_is_the_programs_own() {
        let id = rc2k_core::strings::own::id::BAD_PICTURE;
        let text = text_with(id, "x.png");
        assert!(text.contains("x.png"));
        assert!(!text.contains("{}"));
    }
}
