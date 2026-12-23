//! The stage editor: a stage opened with its car on the start line and a free camera, its faces
//! picked and described, taken away or put back, and the edits saved into a mod as an edit
//! list (`rc2k_core::stage_edit`). `load` applies a stage's edit list as the stage loads (all
//! builds); the rest needs the debug UI's window.

#[cfg(debug_ui)]
mod boxsel;
#[cfg(debug_ui)]
mod browser;
#[cfg(debug_ui)]
mod commands;
#[cfg(debug_ui)]
mod context_menu;
#[cfg(debug_ui)]
mod details_ui;
#[cfg(debug_ui)]
mod document_file;
#[cfg(debug_ui)]
mod face_copy_ui;
#[cfg(debug_ui)]
mod file_choice;
#[cfg(debug_ui)]
mod float;
#[cfg(debug_ui)]
mod flow;
#[cfg(debug_ui)]
mod foreign_mod;
#[cfg(debug_ui)]
mod format_ui;
#[cfg(debug_ui)]
mod free_corner_ui;
#[cfg(debug_ui)]
mod ghost;
#[cfg(debug_ui)]
mod give;
#[cfg(debug_ui)]
mod greyed;
#[cfg(debug_ui)]
mod height_offer;
#[cfg(debug_ui)]
mod height_strip;
#[cfg(debug_ui)]
mod help;
#[cfg(debug_ui)]
mod hint;
#[cfg(debug_ui)]
mod host_edits;
#[cfg(debug_ui)]
mod hover;
#[cfg(debug_ui)]
mod inset;
#[cfg(debug_ui)]
mod interface;
#[cfg(debug_ui)]
mod item_panel;
#[cfg(debug_ui)]
mod kept_picks;
#[cfg(debug_ui)]
mod kind_props;
#[cfg(debug_ui)]
mod knife_ui;
#[cfg(debug_ui)]
mod layout;
#[cfg(debug_ui)]
#[cfg(debug_ui)]
mod light_shaft_ui;
#[cfg(debug_ui)]
mod line_grab;
#[cfg(debug_ui)]
mod line_menu_ui;
#[cfg(debug_ui)]
mod lines;
#[cfg(debug_ui)]
mod lines_attach_ui;
#[cfg(debug_ui)]
mod lines_join_ui;
#[cfg(debug_ui)]
mod lines_over_ui;
#[cfg(debug_ui)]
mod lines_tie_ui;
#[cfg(debug_ui)]
mod list;
pub mod load;
#[cfg(debug_ui)]
mod measure_ui;
#[cfg(debug_ui)]
mod menu_picture;
#[cfg(debug_ui)]
mod mod_overlays;
#[cfg(debug_ui)]
mod mod_panel;
#[cfg(debug_ui)]
mod mod_presets;
#[cfg(debug_ui)]
mod mod_ui;
#[cfg(debug_ui)]
mod mode;
#[cfg(debug_ui)]
mod mode_places;
#[cfg(debug_ui)]
mod network_overlay;
#[cfg(debug_ui)]
mod new_mod_ui;
#[cfg(debug_ui)]
mod number_field;
#[cfg(debug_ui)]
mod object_shapes;
#[cfg(debug_ui)]
mod objects;
#[cfg(debug_ui)]
mod objects_ui;
#[cfg(debug_ui)]
mod outliner;
#[cfg(debug_ui)]
mod over_ui;
#[cfg(debug_ui)]
mod overlaps;
#[cfg(debug_ui)]
mod overview;
#[cfg(debug_ui)]
mod overview_map;
#[cfg(debug_ui)]
mod pace_notes;
#[cfg(debug_ui)]
mod pace_notes_ui;
#[cfg(all(test, debug_ui))]
mod pace_survey;
#[cfg(debug_ui)]
mod paint;
#[cfg(debug_ui)]
mod palette;
#[cfg(debug_ui)]
mod panel;
#[cfg(debug_ui)]
mod picture_ui;
#[cfg(debug_ui)]
mod place_car;
#[cfg(debug_ui)]
mod point_box;
#[cfg(debug_ui)]
mod preset_pictures;
#[cfg(debug_ui)]
mod rallies_ui;
#[cfg(debug_ui)]
mod repair_ui;
#[cfg(debug_ui)]
mod road_job;
#[cfg(debug_ui)]
mod road_preview;
#[cfg(all(test, debug_ui))]
mod road_scan_survey;
#[cfg(debug_ui)]
mod step_time;
#[cfg(debug_ui)]
mod steps;
#[cfg(all(test, debug_ui))]
mod stream_survey;
#[cfg(debug_ui)]
mod test_drive;
// Only the remote test driver asks the editor questions.
#[cfg(debug_ui)]
mod game_road_looks;
#[cfg(debug_ui)]
mod game_walls;
#[cfg(all(test, debug_ui))]
mod game_walls_survey;
#[cfg(all(debug_ui, feature = "remote"))]
mod probe;
#[cfg(debug_ui)]
mod problem_spot;
#[cfg(debug_ui)]
mod program;
#[cfg(debug_ui)]
mod reference_images;
#[cfg(debug_ui)]
pub mod reference_move;
#[cfg(debug_ui)]
mod reference_scene;
#[cfg(debug_ui)]
mod road_presets;
#[cfg(debug_ui)]
mod row_pick;
#[cfg(debug_ui)]
mod run;
#[cfg(debug_ui)]
mod save;
#[cfg(debug_ui)]
mod save_job;
#[cfg(debug_ui)]
mod sculpt;
#[cfg(debug_ui)]
mod sculpt_bumps;
#[cfg(debug_ui)]
mod sections_ui;
#[cfg(debug_ui)]
mod stage_ui;
#[cfg(debug_ui)]
mod state;
#[cfg(debug_ui)]
mod status;
#[cfg(debug_ui)]
mod stream_looks;
#[cfg(debug_ui)]
mod texture_pick;
#[cfg(debug_ui)]
mod thumbs;
#[cfg(debug_ui)]
mod tool_ui;
#[cfg(debug_ui)]
mod tour;
#[cfg(debug_ui)]
mod turn_scale_ui;
#[cfg(debug_ui)]
mod value_field;
#[cfg(debug_ui)]
mod views;
#[cfg(debug_ui)]
mod wall_presets;
#[cfg(debug_ui)]
mod words;
#[cfg(debug_ui)]
mod work_light;
#[cfg(debug_ui)]
mod worked;
#[cfg(debug_ui)]
mod workspace_ui;

#[cfg(debug_ui)]
pub use layout::build as build_panel;
#[cfg(debug_ui)]
pub use run::{ProgramRequest, ask, ask_repair, serve};
/// The ImGui font scale for a window of height `height` while the editor is open: the editor's own
/// interface settings decide it. `None`: the editor is not open, the debug UI's own size stands.
#[cfg_attr(
    not(debug_ui),
    allow(
        dead_code,
        reason = "only the debug UI's own frame asks, and a build without it has none"
    )
)]
pub fn font_scale(height: f32) -> Option<f32> {
    #[cfg(debug_ui)]
    {
        state::active().then(|| interface::font_scale(height))
    }
    #[cfg(not(debug_ui))]
    {
        let _ = height;
        None
    }
}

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
/// The second view the scene draws this frame beside the main one, if the editor shows it.
pub fn inset_pass() -> Option<rc2k_core::stage_edit::inset::Pass> {
    #[cfg(debug_ui)]
    {
        inset::pass()
    }
    #[cfg(not(debug_ui))]
    {
        None
    }
}

/// The camera of the second view's pass put on the view's car.
pub fn aim_inset(
    car: &mut crate::physics::car_store::ViewCar,
    pass: &rc2k_core::stage_edit::inset::Pass,
) {
    #[cfg(debug_ui)]
    inset::aim(car, pass);
    #[cfg(not(debug_ui))]
    let _ = (car, pass);
}

/// The reference pictures set behind the faces laid in the scene being drawn, right after its sky
/// (the faces are drawn over them).
pub fn draw_pictures_behind(ctx: &crate::race::view_scratch::DrawCtx<'_>) {
    #[cfg(debug_ui)]
    if state::active() && main_view(ctx.view) {
        let matrix = ctx.view.matrices.borrow().view_matrix;
        reference_scene::draw(ctx.part, ctx.view, matrix, reference_scene::After::Sky);
    }
    #[cfg(not(debug_ui))]
    let _ = ctx;
}

/// The reference pictures that go among the faces (on a plane in a perspective view, or over them
/// with the wireframe on) laid in the scene just drawn, as part `part` notes it.
pub fn draw_pictures_among(
    part: &crate::scene::scratch_store::PartScratch,
    scene: &crate::scene::owner::Scene,
    race: &crate::race::owner::Race,
) {
    #[cfg(debug_ui)]
    if state::active() {
        let matrix = race.frame.view_kept.borrow().view_matrix;
        reference_scene::draw(
            part,
            scene.scratch.main_view(0),
            matrix,
            reference_scene::After::Faces,
        );
    }
    #[cfg(not(debug_ui))]
    let _ = (part, scene, race);
}

/// Whether `view` is the first player's own view (not a mirror, the second view's pass among them,
/// and not another player's).
#[cfg(debug_ui)]
fn main_view(view: &crate::race::view_scratch::ViewScratch) -> bool {
    view.number() == 0
}
/// Thumbnails of the texture browser made for the frame about to be begun.
#[cfg(debug_ui)]
pub fn feed_thumbnails(context: &mut crate::platform::ffi::imgui::ui::Context) {
    thumbs::feed(context);
    reference_images::feed(context);
    overview_map::feed(context);
    menu_picture::feed(context);
}
/// The thumbnails and reference pictures forgotten when the debug UI's context is made again.
#[cfg(debug_ui)]
pub fn forget_thumbnail_pages() {
    thumbs::forget_pages();
    reference_images::forget_pages();
    overview_map::forget();
    menu_picture::forget();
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
