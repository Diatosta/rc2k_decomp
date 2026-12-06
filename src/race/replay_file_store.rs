//! The replay's file state and index: the recording switches, the viewer's state (mode, slot, stopped, textures kept, stage and fonts flags), then the
//! replay index read and written in place ("RCIB", the seal, the block and frame counts, the
//! (offset, size) per block). Plain fields held in a `RefCell` by the race's shared group: the
//! file's bytes are made from them where the replay is written and read into them where it is
//! opened.

use crate::files::handle::FileId;
use rc2k_core::race::replay_v2::INDEX_HEAD_LEN;

#[derive(Clone, rc2k_derive::PlainRecord)]
pub struct ReplayFileBlock {
    /// The `noreplay` setting: replays are not recorded (`settings::read_settings`,
    /// `race::open_replay`).
    pub no_replay_switch: bool,
    /// A replay was closed / is there (`race::replay`, `race::replay_mode`,
    /// `race::open_viewed_replay`).
    pub replay_closed: u32,
    /// The last frame was reached (`drive::read_replay_frame`, `race::viewer`).
    pub replay_at_end: bool,
    /// The cars' revs are held (`race::viewer`, `physics::off_line_warnings`,
    /// `physics::pace_notes_step`, `sound::car_engine_state`, `hud::draw_view_strips`,
    /// `race::credits_race`).
    pub hold_car_revs: bool,
    /// 1 = the viewer is not playing (`race::viewer`).
    pub viewer_stopped: bool,
    /// The viewer's mode, the mode it is started with (`race::viewer`).
    pub viewer_mode: u32,
    /// The replay slot being viewed, 222 the last race's; none before any is chosen
    /// (`race::viewer`).
    pub viewer_slot: Option<u32>,
    /// The menu sound to play (`race::viewer`).
    pub viewer_sound: u32,
    /// The `replaykeys` setting, the editing keys work (`race::viewer`,
    /// `settings::read_settings`).
    pub viewer_editing: u32,
    /// The `seasoncode` setting (`settings::read_settings`, `race::replay`: the header's
    /// season code).
    pub season_code: u32,
    /// Kind 0x35's first texture kept (`menu::replay_viewer::palettes`).
    pub viewer_first_texture_a: u32,
    /// Kind 0x35's first slot kept; the list's texture (`menu::replay_viewer::palettes`,
    /// `menu::replay_viewer::frame`).
    pub viewer_list_texture: u32,
    /// Kind 0x2A's first texture kept; the panel's texture (`menu::replay_viewer::palettes`,
    /// `menu::replay_viewer::panel`).
    pub viewer_panel_texture: u32,
    /// Kind 0x2A's first slot kept (`menu::replay_viewer::palettes`, `menu::replay_viewer::panel`).
    pub viewer_device_texture: u32,
    /// The viewer's stage is loaded (`menu::replay_viewer::load_stage`, `menu::replay_viewer::tidy_stage`).
    pub viewer_stage_loaded: u32,
    /// The viewer built the fonts (`menu::replay_viewer::load_stage`).
    pub viewer_fonts_built: u32,
    /// The replay index, "RCIB" through the places, 0x3850 bytes, read and written in place
    /// (`race::replay`, `race::open_viewed_replay`).
    pub index: ReplayIndex,
}

/// The replay index: "RCIB", the seal, the counts, the places.
#[derive(Clone, rc2k_derive::PlainRecord)]
pub struct ReplayIndex {
    /// "RCIB", the index's first dword.
    pub magic: u32,
    /// The dword after "RCIB": the race record's seal
    /// (`race::seal_stage_time`).
    pub seal: u32,
    /// Blocks in the replay (`race::replay`, `drive::read_replay_frame`, `race::viewer`).
    pub block_count: u32,
    /// Frames in the replay (`race::replay`, `drive::write_replay_frames`).
    pub frame_count: u32,
    /// (Offset, size) per block, 8 bytes a block, and the room the index has past them: at least
    /// `BASE_BLOCKS` blocks' once a replay is open (`race::replay`, `drive::read_replay_frame`);
    /// it grows with a recording or a paste (`ensure_blocks`).
    pub block_places: Vec<u32>,
}

impl ReplayFileBlock {
    /// The piece, with its first values.
    pub const fn new() -> Self {
        Self {
            no_replay_switch: false,
            replay_closed: 0,
            replay_at_end: false,
            hold_car_revs: false,
            viewer_stopped: false,
            viewer_mode: 0,
            viewer_slot: None,
            viewer_sound: 0,
            viewer_editing: 0,
            season_code: 0,
            viewer_first_texture_a: 0,
            viewer_list_texture: 0,
            viewer_panel_texture: 1,
            viewer_device_texture: 1,
            viewer_stage_loaded: 0,
            viewer_fonts_built: 0,
            index: ReplayIndex {
                magic: 0x42494352,
                seal: 0,
                block_count: 0,
                frame_count: 0,
                block_places: Vec::new(),
            },
        }
    }
}

impl ReplayIndex {
    /// The blocks the table has room for.
    pub fn room(&self) -> usize {
        self.block_places.len() / 2
    }

    /// Room for `blocks` blocks (`rc2k_core::race::replay_v2::table_room`); what is there is kept,
    /// the rest zero.
    pub fn ensure_blocks(&mut self, blocks: u32) {
        let room = rc2k_core::race::replay_v2::table_room(blocks);
        if self.room() < room {
            self.block_places.resize(2 * room, 0);
        }
    }

    /// Every dword of the index set to 0, the table at its usual room.
    pub fn clear(&mut self) {
        self.magic = 0;
        self.seal = 0;
        self.block_count = 0;
        self.frame_count = 0;
        self.block_places.clear();
        self.ensure_blocks(0);
    }

    /// The whole index written to the replay file `file` as the own format's index at a file's end
    /// (`rc2k_core::race::replay_v2::own_index_bytes`): the usual index, or the long one for a
    /// replay of more blocks than it has room for: (the bytes written, whether all of them were).
    pub fn write_to(&self, file: FileId) -> (u32, bool) {
        let bytes = rc2k_core::race::replay_v2::own_index_bytes(
            [self.magic, self.seal, self.block_count, self.frame_count],
            self.block_count,
            &self.block_places,
        );
        crate::files::handle::write_slice(file, &bytes)
    }

    /// The index's first `len` bytes read from the replay file `file` into its first dwords, the
    /// others left as they are (the table is given room for what is read): (the bytes read,
    /// whether all of them were).
    pub fn read_from(&mut self, file: FileId, len: usize) -> (u32, bool) {
        self.ensure_blocks(((len.saturating_sub(INDEX_HEAD_LEN)) / 8) as u32);
        let mut bytes = vec![0; len];
        let got = crate::files::handle::read_slice(file, &mut bytes);
        let mut words = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|chunk| u32::from_le_bytes(*chunk));
        for head in [
            &mut self.magic,
            &mut self.seal,
            &mut self.block_count,
            &mut self.frame_count,
        ] {
            if let Some(word) = words.next() {
                *head = word;
            }
        }
        for (place, word) in self.block_places.iter_mut().zip(words) {
            *place = word;
        }
        got
    }
}
