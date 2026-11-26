//! The replay's file state and index: the recording switches, the replay file's open flag and
//! handle, the viewer's state (mode, slot, stopped, textures kept, stage and fonts flags), then the
//! replay index read and written in place ("RCIB", the seal, the block and frame counts, the
//! (offset, size) per block). Plain fields held in a `RefCell` by the race's shared group: the
//! file's bytes are made from them where the replay is written and read into them where it is
//! opened.

use rc2k_core::race::replay_v2::MOST_BLOCKS;

#[derive(Clone, rc2k_derive::PlainRecord)]
pub struct ReplayFileBlock {
    /// 1 = replays are recorded (`race::open_replay`, `race::replay`).
    pub replays_on: u32,
    /// The `noreplay` setting, 0 = replays on (`settings::read_settings`,
    /// `race::open_replay`).
    pub no_replay_switch: u32,
    /// 1 = the chunks are written unpacked (`race::replay`).
    pub chunks_plain: u32,
    /// A replay was closed / is there (`race::replay`, `race::replay_mode`,
    /// `race::open_viewed_replay`).
    pub replay_closed: u32,
    /// The replay file is open (`race::replay`, `race::viewer`, `drive::read_replay_frame`,
    /// `drive::write_replay_frames`).
    pub replay_open: bool,
    /// The replay file's handle (`race::replay`, `drive::read_replay_frame`).
    pub replay_handle: u32,
    /// The last frame was reached (`drive::read_replay_frame`, `race::viewer`).
    pub replay_at_end: bool,
    /// The cars' revs are held (`race::viewer`, `physics::off_line_warnings`,
    /// `physics::pace_notes_step`, `sound::car_engine_state`, `hud::draw_view_strips`,
    /// `race::credits_race`).
    pub hold_car_revs: u32,
    /// 1 = the viewer is not playing (`race::viewer`).
    pub viewer_stopped: bool,
    /// The viewer's mode, the mode it is started with (`race::viewer`).
    pub viewer_mode: u32,
    /// The replay slot being viewed, 222 the last race's (`race::viewer`).
    pub viewer_slot: u32,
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
    /// (Offset, size) per block, 8 bytes a block, and the rest of the index (`race::replay`,
    /// `drive::read_replay_frame`).
    pub block_places: [u32; 2 * MOST_BLOCKS as usize],
}

impl ReplayFileBlock {
    /// The piece, with its first values.
    pub const fn new() -> Self {
        Self {
            replays_on: 1,
            no_replay_switch: 0,
            chunks_plain: 0,
            replay_closed: 0,
            replay_open: false,
            replay_handle: 0,
            replay_at_end: false,
            hold_car_revs: 0,
            viewer_stopped: false,
            viewer_mode: 0,
            viewer_slot: 0xFFFFFFFF,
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
                block_places: [0; 2 * MOST_BLOCKS as usize],
            },
        }
    }
}

impl ReplayIndex {
    /// The index's dwords in the file's order.
    fn words(&self) -> impl Iterator<Item = u32> {
        [self.magic, self.seal, self.block_count, self.frame_count]
            .into_iter()
            .chain(self.block_places)
    }

    /// The index's dwords in the file's order, to write.
    fn words_mut(&mut self) -> impl Iterator<Item = &mut u32> {
        [
            &mut self.magic,
            &mut self.seal,
            &mut self.block_count,
            &mut self.frame_count,
        ]
        .into_iter()
        .chain(&mut self.block_places)
    }

    /// Every dword of the index set to 0.
    pub fn clear(&mut self) {
        for word in self.words_mut() {
            *word = 0;
        }
    }

    /// The whole index written to the replay file `file`, its dwords in order: (the bytes
    /// written, whether all of them were).
    pub fn write_to(&self, file: u32) -> (u32, bool) {
        let bytes: Vec<u8> = self.words().flat_map(u32::to_le_bytes).collect();
        crate::files::handle::write_slice(file, &bytes)
    }

    /// The index's first `len` bytes read from the replay file `file` into its first dwords,
    /// the others left as they are: (the bytes read, whether all of them were).
    pub fn read_from(&mut self, file: u32, len: usize) -> (u32, bool) {
        let mut bytes = vec![0; len];
        let got = crate::files::handle::read_slice(file, &mut bytes);
        for (word, chunk) in self.words_mut().zip(bytes.as_chunks::<4>().0) {
            *word = u32::from_le_bytes(*chunk);
        }
        got
    }
}

/// The index's dwords: "RCIB" through the places of the own format (`OWN_INDEX_LEN` bytes);
/// the old format's index is the first 0x3850 / 4 of them.
pub(super) const INDEX_DWORDS: usize = 4 + 2 * MOST_BLOCKS as usize;
