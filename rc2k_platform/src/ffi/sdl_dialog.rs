//! SDL3's open-file dialog (`sdl3-sys`), for the editor's picture paths. The system's own picker
//! opens beside the program; its answer arrives later (from whichever thread the system
//! uses), and the caller asks for it by the number it opened the dialog with. Where there is no
//! dialog (the handheld, the web, the phones) these say so and do nothing.

#![allow(unsafe_code)]

/// Whether this build has a file dialog to use.
pub const AVAILABLE: bool = cfg!(not(any(handheld, web, phone)));

/// The state of the one dialog that can be open.
#[cfg(not(any(handheld, web, phone)))]
#[derive(Default)]
struct Dialog {
    /// The number the open dialog was asked for with (`None`: none is open).
    open_for: Option<u32>,
    /// The answers not taken yet: the asker's number and the chosen file (`None`: cancelled).
    answers: Vec<(u32, Option<String>)>,
}

#[cfg(not(any(handheld, web, phone)))]
static DIALOG: std::sync::Mutex<Option<Dialog>> = std::sync::Mutex::new(None);

#[cfg(not(any(handheld, web, phone)))]
fn with_dialog<R>(f: impl FnOnce(&mut Dialog) -> R) -> R {
    let mut guard = DIALOG
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    f(guard.get_or_insert_with(Dialog::default))
}

/// The system's picker opened for a picture file (PNG, JPEG or PCX) for `asker`: its answer is
/// taken later with `take_answer`. Nothing happens when a dialog is open already or the build has
/// none.
#[cfg(not(any(handheld, web, phone)))]
pub fn ask_for_picture(asker: u32) {
    use sdl3_sys::everything::{
        SDL_DialogFileFilter, SDL_GetKeyboardFocus, SDL_ShowOpenFileDialog,
    };
    /// The filters: SDL keeps their text until the answer comes, so they are static.
    struct Filters([SDL_DialogFileFilter; 2]);
    // SAFETY: the pointers are to static, NUL-ended text that is never written.
    unsafe impl Sync for Filters {}
    static FILTERS: Filters = Filters([
        SDL_DialogFileFilter {
            name: c"Pictures (PNG, JPEG, PCX)".as_ptr(),
            pattern: c"png;jpg;jpeg;pcx".as_ptr(),
        },
        SDL_DialogFileFilter {
            name: c"All files".as_ptr(),
            pattern: c"*".as_ptr(),
        },
    ]);
    if !with_dialog(|d| {
        if d.open_for.is_some() {
            return false;
        }
        d.open_for = Some(asker);
        true
    }) {
        return;
    }
    // SAFETY: the callback is ours and only reads the list SDL gives it during the call; the
    // filters are static; the window is SDL's (null when none has the focus, which SDL accepts).
    unsafe {
        SDL_ShowOpenFileDialog(
            Some(answer),
            std::ptr::null_mut(),
            SDL_GetKeyboardFocus(),
            FILTERS.0.as_ptr(),
            FILTERS.0.len() as i32,
            std::ptr::null(),
            false,
        );
    }
}

/// The dialog's callback: the first chosen file (an empty list: cancelled; null: SDL failed).
#[cfg(not(any(handheld, web, phone)))]
unsafe extern "C" fn answer(
    _: *mut core::ffi::c_void,
    files: *const *const core::ffi::c_char,
    _: core::ffi::c_int,
) {
    let chosen = if files.is_null() {
        None
    } else {
        // SAFETY: SDL's list ends with a null; the first entry, if not null, is NUL-ended text.
        unsafe {
            let first = *files;
            (!first.is_null()).then(|| {
                std::ffi::CStr::from_ptr(first)
                    .to_string_lossy()
                    .into_owned()
            })
        }
    };
    with_dialog(|d| {
        if let Some(asker) = d.open_for.take() {
            d.answers.push((asker, chosen));
        }
    });
}

/// The answer to `asker`'s dialog, once it has come: the chosen file, or `None` inside when it
/// was cancelled. `None` while the dialog is still open or none was asked for.
#[cfg(not(any(handheld, web, phone)))]
pub fn take_answer(asker: u32) -> Option<Option<String>> {
    with_dialog(|d| {
        let at = d.answers.iter().position(|(who, _)| *who == asker)?;
        Some(d.answers.remove(at).1)
    })
}

#[cfg(any(handheld, web, phone))]
pub fn ask_for_picture(_: u32) {}

#[cfg(any(handheld, web, phone))]
pub fn take_answer(_: u32) -> Option<Option<String>> {
    None
}
