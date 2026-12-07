//! The stage editor: a stage opened with its car on the start line and a free camera, its faces
//! picked and described, taken away or put back, and the edits saved into a mod as an edit
//! list (`rc2k_core::stage_edit`). `load` applies a stage's edit list as the stage loads (all
//! builds); the rest needs the debug UI's window.

#[cfg(debug_ui)]
mod boxsel;
#[cfg(debug_ui)]
mod browser;
#[cfg(debug_ui)]
mod details_ui;
#[cfg(debug_ui)]
mod document_file;
#[cfg(debug_ui)]
mod file_choice;
#[cfg(debug_ui)]
mod float;
#[cfg(debug_ui)]
mod ghost;
#[cfg(debug_ui)]
mod greyed;
#[cfg(debug_ui)]
mod help;
#[cfg(debug_ui)]
mod host_edits;
#[cfg(debug_ui)]
mod item_panel;
#[cfg(debug_ui)]
mod kind_props;
#[cfg(debug_ui)]
mod layout;
#[cfg(debug_ui)]
mod legacy_import;
#[cfg(debug_ui)]
mod lines;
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
mod objects;
#[cfg(debug_ui)]
mod over_ui;
#[cfg(debug_ui)]
mod overview;
#[cfg(debug_ui)]
mod panel;
#[cfg(debug_ui)]
mod place_car;
// Only the remote test driver asks the editor questions.
#[cfg(all(debug_ui, feature = "remote"))]
mod probe;
#[cfg(debug_ui)]
mod program;
#[cfg(debug_ui)]
mod reference_images;
#[cfg(debug_ui)]
mod run;
#[cfg(debug_ui)]
mod save;
#[cfg(debug_ui)]
mod sculpt;
#[cfg(debug_ui)]
mod sections_ui;
#[cfg(debug_ui)]
mod stage_ui;
#[cfg(debug_ui)]
mod state;
#[cfg(debug_ui)]
mod thumbs;
#[cfg(debug_ui)]
mod tool_ui;
#[cfg(debug_ui)]
mod views;

#[cfg(debug_ui)]
pub use layout::build as build_panel;
#[cfg(debug_ui)]
pub use run::{ProgramRequest, ask, serve};
/// Whether the editor is open (never, in a build without it).
pub fn active() -> bool {
    #[cfg(debug_ui)]
    {
        state::active()
    }
    #[cfg(not(debug_ui))]
    {
        false
    }
}
/// Thumbnails of the texture browser made for the frame about to be begun.
#[cfg(debug_ui)]
pub fn feed_thumbnails(context: &mut crate::platform::ffi::imgui::ui::Context) {
    thumbs::feed(context);
    reference_images::feed(context);
}
/// The thumbnails and reference pictures forgotten when the debug UI's context is made again.
#[cfg(debug_ui)]
pub fn forget_thumbnail_pages() {
    thumbs::forget_pages();
    reference_images::forget_pages();
}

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

/// Opens the editor's list of stages at the menu's next frame, as the advanced page's row does.
/// Refused: this build has no editor.
#[cfg(feature = "remote")]
pub fn open_stage_list() -> Result<(), String> {
    #[cfg(debug_ui)]
    {
        run::ask();
        Ok(())
    }
    #[cfg(not(debug_ui))]
    {
        Err("this build has no stage editor".to_owned())
    }
}

/// A question of a test driver put to the open editor (`tools/remote.py editorcam` and the
/// others): the camera put somewhere, where a place or a point is on the window, what is picked.
/// The editor answers at its next frame (`probe_answer`).
#[cfg(feature = "remote")]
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
#[cfg(feature = "remote")]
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
