//! Picking the mod the player adds from the mods page: the system's file dialog for a `.zip`
//! (or, where there is a folder dialog, for a folder), the browser's file dialog on the web (or
//! a zip dropped on its page), and Android's picker, whose `content://` stream is copied to a file
//! of the `mods` folder. The iOS and handheld builds have no dialog (`CAN_PICK_FILE`): the page
//! says where to put the mod by hand.

use crate::owners::Owners;
use std::path::PathBuf;

/// What the player picked.
pub enum Pick {
    /// A file or folder at `path`; `moved`: it is a copy made for this (the web's or Android's
    /// pick), which the program may move into place and has to delete if it is not used.
    Chosen { path: PathBuf, moved: bool },
    /// The dialog was closed with nothing.
    Nothing,
    /// The pick could not be made (why).
    Failed(String),
}

/// Whether the system has a dialog to pick a zip file with.
pub const CAN_PICK_FILE: bool = !cfg!(any(target_os = "ios", handheld));

/// Whether the system has a dialog to pick a folder with (not Android's picker, nor the browser's).
pub const CAN_PICK_FOLDER: bool =
    !cfg!(any(target_os = "ios", handheld, web, target_os = "android"));

/// What the system can pick with a dialog.
pub const PICKERS: rc2k_core::options::advanced::Pickers = rc2k_core::options::advanced::Pickers {
    file: CAN_PICK_FILE,
    folder: CAN_PICK_FOLDER,
};

/// The name the copy of a picked file has in the `mods` folder (a dot first: no mod to the scan).
#[cfg(any(web, target_os = "android"))]
const PICKED_COPY: &str = ".adding-picked.zip";

/// How long the loop that waits for the dialog sleeps between looks at the window's events.
const WAIT_STEP: std::time::Duration = std::time::Duration::from_millis(16);

/// The dialog shown and waited for; the game's window keeps its events handled meanwhile.
/// Only called where `CAN_PICK_FILE` (`folder`: only where `CAN_PICK_FOLDER`).
pub fn pick(o: Owners<'static>, folder: bool) -> Pick {
    // The unattended checks name a text file in the environment that holds the path to pick, read
    // each time (a dialog cannot be driven).
    if crate::remote::BUILT
        && let Some(list) = std::env::var_os("RC2K_PICK_MOD")
    {
        return match std::fs::read_to_string(&list) {
            Ok(text) if !text.trim().is_empty() => Pick::Chosen {
                path: PathBuf::from(text.trim()),
                moved: false,
            },
            Ok(_) => Pick::Nothing,
            Err(e) => Pick::Failed(format!("{}: {e}", PathBuf::from(list).display())),
        };
    }
    #[cfg(web)]
    {
        let _ = folder;
        return pick_web(o);
    }
    #[cfg(not(web))]
    pick_desktop(o, folder)
}

#[cfg(web)]
fn pick_web(o: Owners<'static>) -> Pick {
    use crate::platform::ffi::web::{PickState, pick_start, pick_state, pick_take};
    pick_start();
    loop {
        crate::shell::frame::pump_messages_now(o);
        if o.system.session.flags.quitting.is_set() {
            return Pick::Nothing;
        }
        match pick_state() {
            PickState::Waiting => std::thread::sleep(WAIT_STEP),
            PickState::Nothing => return Pick::Nothing,
            PickState::Ready => break,
        }
    }
    let Some((name, bytes)) = pick_take() else {
        return Pick::Nothing;
    };
    let copy = || -> Result<PathBuf, String> {
        let root = super::install::root()?;
        std::fs::create_dir_all(&root).map_err(|e| format!("{}: {e}", root.display()))?;
        let to = root.join(PICKED_COPY);
        std::fs::write(&to, &bytes).map_err(|e| format!("{}: {e}", to.display()))?;
        Ok(to)
    };
    match copy() {
        Ok(path) => Pick::Chosen { path, moved: true },
        Err(why) => Pick::Failed(format!("{name} could not be kept: {why}")),
    }
}

#[cfg(not(web))]
fn pick_desktop(o: Owners<'static>, folder: bool) -> Pick {
    use crate::platform::ffi::sdl;
    let window = crate::shell::screen::SCREEN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .map(|screen| screen.window);
    let Some(window) = window else {
        return Pick::Failed("there is no window to show the dialog over".to_owned());
    };
    sdl::show_open_dialog(window, folder);
    let answer = loop {
        crate::shell::frame::pump_messages_now(o);
        if o.system.session.flags.quitting.is_set() {
            return Pick::Nothing;
        }
        if let Some(answer) = sdl::dialog_answer() {
            break answer;
        }
        std::thread::sleep(WAIT_STEP);
    };
    let Some(picked) = answer else {
        return Pick::Nothing;
    };
    #[cfg(target_os = "android")]
    if picked.starts_with("content://") {
        let copy = || -> Result<PathBuf, String> {
            let root = super::install::root()?;
            std::fs::create_dir_all(&root).map_err(|e| format!("{}: {e}", root.display()))?;
            let to = root.join(PICKED_COPY);
            // (A mod is small: no progress is shown.)
            sdl::copy_content(&picked, &to, &mut |_, _| {})?;
            Ok(to)
        };
        return match copy() {
            Ok(path) => Pick::Chosen { path, moved: true },
            Err(why) => Pick::Failed(why),
        };
    }
    Pick::Chosen {
        path: PathBuf::from(picked),
        moved: false,
    }
}
