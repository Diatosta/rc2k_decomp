//! The stage editor: a stage opened with its car on the start line and a free camera, its faces
//! picked and described, taken away or put back, and the edits saved into a mod as an edit
//! list (`rc2k_core::stage_edit`). `load` applies a stage's edit list as the stage loads (all
//! builds); the rest needs the debug UI's window.

#[cfg(debug_ui)]
mod boxsel;
#[cfg(debug_ui)]
mod browser;
#[cfg(debug_ui)]
mod document_file;
#[cfg(debug_ui)]
mod help;
#[cfg(debug_ui)]
mod item_panel;
#[cfg(debug_ui)]
mod layout;
#[cfg(debug_ui)]
mod legacy_import;
#[cfg(debug_ui)]
mod list;
pub mod load;
#[cfg(debug_ui)]
mod mod_overlays;
#[cfg(debug_ui)]
mod mod_panel;
#[cfg(debug_ui)]
mod mod_ui;
#[cfg(debug_ui)]
mod mode;
#[cfg(debug_ui)]
mod overview;
#[cfg(debug_ui)]
mod panel;
#[cfg(debug_ui)]
mod place_car;
#[cfg(debug_ui)]
mod probe;
#[cfg(debug_ui)]
mod program;
#[cfg(debug_ui)]
mod run;
#[cfg(debug_ui)]
mod save;
#[cfg(debug_ui)]
mod stage_ui;
#[cfg(debug_ui)]
mod state;
#[cfg(debug_ui)]
mod thumbs;
#[cfg(debug_ui)]
mod tool_ui;

#[cfg(debug_ui)]
pub use layout::build as build_panel;
#[cfg(debug_ui)]
pub use run::{ProgramRequest, ask, serve};
#[cfg(debug_ui)]
pub use state::active;
/// Thumbnails of the texture browser made for the frame about to be begun.
#[cfg(debug_ui)]
pub use thumbs::feed as feed_thumbnails;
/// The thumbnails forgotten when the debug UI's context is made again.
#[cfg(debug_ui)]
pub use thumbs::forget_pages as forget_thumbnail_pages;

/// The program's window was closed: while the editor is open it asks to close (about unsaved edits
/// first) and the program leaves when it has. `false`: the editor is not open, the window's close
/// goes on as it does anywhere.
pub fn window_closed() -> bool {
    #[cfg(debug_ui)]
    {
        state::window_closed()
    }
    #[cfg(not(debug_ui))]
    {
        false
    }
}

/// Puts the editor's camera at a place (metres) looking along a yaw and a pitch (degrees), at
/// once. Refused: this build has no editor, or it is not open. Only the remote driver asks.
#[cfg(feature = "remote")]
pub fn set_camera(place: [f64; 3], yaw_degrees: f64, pitch_degrees: f64) -> Result<(), String> {
    #[cfg(debug_ui)]
    {
        let mut guard = state::lock();
        let editor = guard
            .as_mut()
            .ok_or_else(|| "the stage editor is not open".to_owned())?;
        editor.camera = state::Camera {
            place,
            yaw: yaw_degrees.to_radians(),
            pitch: pitch_degrees.to_radians(),
        };
        Ok(())
    }
    #[cfg(not(debug_ui))]
    {
        let _ = (place, yaw_degrees, pitch_degrees);
        Err("this build has no stage editor".to_owned())
    }
}

/// Opens the editor on a mode of a mod and a target its program builds the course of, at the
/// menu's next frame. Refused: this build has no editor.
pub fn open_program_mode(mod_id: &str, mode: &str, target: &str) -> Result<(), String> {
    #[cfg(debug_ui)]
    {
        run::ask_program(ProgramRequest {
            mod_id: mod_id.to_owned(),
            mode: mode.to_owned(),
            target: target.to_owned(),
        });
        Ok(())
    }
    #[cfg(not(debug_ui))]
    {
        let _ = (mod_id, mode, target);
        Err("this build has no stage editor".to_owned())
    }
}

/// A question of a test driver put to the open editor (`tools/remote.py editorcam` and the
/// others): the camera put somewhere, where a place or a point is on the window, what is picked.
/// The editor answers at its next frame (`probe_answer`).
pub fn probe(id: &str, words: &[&str]) -> Result<(), String> {
    #[cfg(debug_ui)]
    {
        probe::ask(id, probe::parse(words)?)
    }
    #[cfg(not(debug_ui))]
    {
        let _ = (id, words);
        Err("this build has no stage editor".to_owned())
    }
}

/// The answer to the last `probe`, with the id it was asked under.
pub fn probe_answer() -> Option<(String, String)> {
    #[cfg(debug_ui)]
    {
        probe::answered()
    }
    #[cfg(not(debug_ui))]
    {
        None
    }
}
