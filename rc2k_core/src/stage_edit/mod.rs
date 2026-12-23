//! Editing a stage's course file: the pure rules of the stage editor. The course file in lists
//! (`image`), the edit list a mod keeps for a stage (`edits`), the editor's state with its undo and
//! redo (`session`), several mods' lists put together (`merge`), what a face is in words (`describe`), which
//! face a ray meets (`pick`), the move handle's geometry (`handle`), the gamepad's mapping (`pad`) and
//! a mod's editor document, kept by the game (`document`). The program (`rc2k_decomp::editor`) shows the
//! stage and reads and writes the files.

pub mod apply_history;
pub mod box_place;
pub mod build;
pub mod build_status;
pub mod camera_view;
pub mod check;
pub mod closing;
pub mod commands;
pub mod corner_picks;
pub mod default_lists;
pub mod describe;
pub mod document;
pub mod drawn_edges;
pub mod dropper;
pub mod edits;
pub mod face_pictures;
pub mod favourites;
pub mod format_reasons;
pub mod free_corner;
pub mod game_road_looks;
pub mod game_walls;
pub mod gaps;
pub mod ground_bumps;
pub mod handle;
pub mod height_fix;
pub mod help_search;
pub mod image;
pub mod inset;
pub mod item_tabs;
mod junction_cut;
mod junction_middle;
pub mod junction_patch;
mod junction_piece;
pub mod junction_place;
mod junction_remesh;
mod junction_spine;
mod junction_strips;
pub mod knife;
pub mod land_ease;
pub mod land_fill;
pub mod land_grain;
pub mod light;
pub mod light_shaft;
pub mod line_grab;
pub mod line_join;
pub mod line_menu;
pub mod line_sidecar;
pub mod line_tool;
pub mod lines;
pub mod lines_cut;
pub mod lines_file;
pub mod lines_follow;
pub mod lines_limits;
pub mod lines_said;
pub mod lines_snap;
pub mod lines_textures;
pub mod lines_tie;
pub mod list;
pub mod list_heights;
pub mod look;
mod look_along;
pub mod map_art;
pub mod map_terrain;
pub mod map_window;
pub mod menu_picture;
pub mod merge;
pub mod message_log;
pub mod mod_choice;
pub mod mod_folder;
pub mod mod_presets;
pub mod mode_places;
pub mod new_stage;
pub mod next_steps;
pub mod object_groups;
pub mod object_pose;
pub mod objects;
pub mod ortho;
pub mod outline;
pub mod over;
pub mod overlaps;
pub mod overview;
pub mod pace_doc;
pub mod pace_features;
pub mod pad;
pub mod paint;
pub mod path;
pub mod pick;
pub mod picture;
pub mod place;
pub mod placement;
pub mod plan_map;
pub mod preset_list;
pub mod rally_draft;
pub mod raster;
pub mod rebuild;
pub mod reference_picture;
pub mod reference_store;
pub mod references;
pub mod refind;
pub mod right_click;
pub mod road_apply;
pub mod road_attach;
pub mod road_blend;
pub mod road_carry;
pub mod road_closed;
pub mod road_file;
pub mod road_ford;
pub mod road_gates;
pub mod road_height;
pub mod road_junction;
pub mod road_line;
pub mod road_looks;
pub mod road_network;
pub mod road_over;
pub mod road_picked;
pub mod road_preset;
mod road_rivals;
pub mod road_route;
pub mod road_scan;
pub mod road_sections;
pub mod road_surfaces;
pub mod road_work;
pub mod route_map;
pub mod sculpt;
pub mod sections;
pub mod selection;
pub mod session;
pub mod stage_save;
pub mod stream;
pub mod stream_bridge;
pub mod stream_look;
mod surface;
pub mod test_drive;
pub mod texture_catalogue;
pub mod texture_sets;
pub mod thick_wall;
pub mod thumbnail;
pub mod tie_corner;
pub mod timeline;
pub mod top_view;
pub mod tour;
pub mod trouble;
pub mod turn_scale;
pub mod ui_scale;
pub mod view;
pub mod view_room;
pub mod wall_attach;
pub mod wall_board;
pub mod wall_columns;
pub mod wall_pattern;
pub mod wall_picture;
pub mod wall_preset;
pub mod wall_words;
#[cfg(test)]
mod warning_stage;
pub mod weld;
pub mod wheel;
pub mod window_fit;
pub mod window_places;
pub mod workspaces;

/// Why an edit, a list or a file is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditError(pub String, pub Option<trouble::Where>);

impl EditError {
    pub fn new(reason: impl Into<String>) -> Self {
        Self(reason.into(), None)
    }

    /// What a build that stopped without telling why is refused with.
    pub fn ended_without_answer() -> Self {
        Self::new("the road build stopped without finishing: build again")
    }

    /// A refusal that is about a place of a road line (the reason tells it in words too).
    pub(crate) fn at(place: trouble::Where, reason: impl Into<String>) -> Self {
        Self(reason.into(), Some(place))
    }

    /// The place the refusal is about, when it has one.
    pub fn place(&self) -> Option<trouble::Where> {
        self.1
    }

    /// The refusal with its place on line `id`, unless the place already names a line.
    pub(crate) fn on_line(mut self, id: u32) -> Self {
        if let Some(place) = self.1.as_mut() {
            place.line.get_or_insert(id);
        }
        self
    }
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
