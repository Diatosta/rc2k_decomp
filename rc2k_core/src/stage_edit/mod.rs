//! A stage's course file and the changes mods make to it: the pure rules. The course file in
//! lists (`image`), the edit list a mod keeps for a stage (`edits`) and several mods' lists put
//! together (`merge`), the checks of a course (`check`), the lines an edit list may hold and their
//! limits (`lines` and the files beside it), a second build phase said as an edit list (`rebuild`)
//! and a mod's mode document, kept by the game (`document`). The game has no stage editor: the
//! lists are written by hand or by other programs, and read here.

pub mod check;
pub mod describe;
pub mod document;
pub mod drawn_edges;
pub mod edits;
#[cfg(test)]
pub mod flat_course;
pub mod format_reasons;
pub mod image;
pub mod land_ease;
pub mod land_grain;
pub mod lines;
pub mod lines_follow;
pub mod lines_limits;
pub mod lines_textures;
pub mod lines_tie;
pub mod look;
pub mod menu_picture;
pub mod merge;
pub mod mod_presets;
pub mod object_groups;
pub mod over;
pub mod placement;
pub mod plan_map;
pub mod rebuild;
pub mod reference_store;
pub mod road_attach;
pub mod road_blend;
pub mod road_closed;
pub mod road_file;
pub mod road_ford;
pub mod road_line;
pub mod road_looks;
pub mod road_network;
pub mod road_over;
pub mod road_route;
pub mod road_sections;
pub mod road_surfaces;
pub mod sections;
pub mod stream;
pub mod stream_bridge;
pub mod thick_wall;
pub mod view;
pub mod wall_attach;
pub mod wall_board;
pub mod wall_pattern;

/// Why an edit, a list or a file is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditError(pub String);

impl EditError {
    pub fn new(reason: impl Into<String>) -> Self {
        Self(reason.into())
    }
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
