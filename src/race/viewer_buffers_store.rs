//! The replay viewer's buffers: the panel fonts' colours, the block read from the replay file and
//! the write cursor in it, the blocks' cameras, the one undo, the two marks and the clipboard.

use crate::errors::BadInput;
use rc2k_core::drive::replay_frames::{EXTENDED_FRAME_BYTES, EXTRA_TAPE_DWORDS, block_bytes};
use rc2k_core::race::replay::MOST_BLOCKS as ORIGINAL_MOST_BLOCKS;
use rc2k_core::race::replay_v2::{BLOCK_BYTES as V2_BLOCK_BYTES, TAIL_DWORDS};

#[derive(Clone, rc2k_derive::PlainRecord)]
pub struct ViewerBuffers {
    /// 256 colours the panel fonts' palettes point at (`menu::replay_viewer::palettes`).
    pub colours: [u32; 256],
    /// The bytes of the block filled, where the next frame goes (`race::replay`,
    /// `drive::write_replay_frames`, `race::open_viewed_replay`). An offset into the block.
    pub block_used: u32,
    /// The block read, 0x2810 bytes (the frame at its head: `drive::read_replay_frame`,
    /// `drive::flush_replay`, `drive::replay_frame_marks`, `race::replay`).
    pub block: [u32; 0xA04],
    /// 8 bytes a block, room for as many blocks as the replay index has, at least `BASE_BLOCKS`
    /// once a replay is open (`ensure_blocks`; `drive::replay_frame_marks`, `race::edit_camera`,
    /// `race::viewer`). The undo's and the clipboard's tables have the same room.
    pub block_cameras: Vec<u32>,
    /// Blocks to undo, 0 = nothing (`race::viewer`).
    pub undo_blocks: u32,
    /// The block places of the undo, 0x3840 bytes (`race::keep_undo`, `race::undo_edit`).
    pub undo_places: Vec<u32>,
    /// The undo's cameras, 0x3840 bytes.
    pub undo_cameras: Vec<u32>,
    /// The first block marked.
    pub mark_in: u32,
    /// The last block marked.
    pub mark_out: u32,
    /// 0, or the camera (1, 2) being edited.
    pub camera_edit: u32,
    /// Blocks on the clipboard.
    pub clip_blocks: u32,
    /// The clipboard's block places, 0x3840 bytes.
    pub clip_places: Vec<u32>,
    /// The clipboard's cameras, 0x3840 bytes.
    pub clip_cameras: Vec<u32>,
    /// What follows the block's plain frame in a replay with the extra tape: the inputs of cars
    /// 2 and 3 (`EXTRA_TAPE_BYTES`). Past the old format's record, so it is not a place the
    /// camera marks' reads past their table reach.
    pub block_extra: [u32; EXTRA_TAPE_DWORDS],
    /// The replay in the block has the extra tape: its header's version
    /// (`rc2k_core::race::replay::HEADER_VERSION_EXTRA_TAPE`).
    pub extra_tape: bool,
    /// What follows the extra tape in a replay of this project's own format
    /// (`rc2k_core::race::replay_v2`): the tail, `TAIL_DWORDS` dwords.
    pub block_tail: [u32; TAIL_DWORDS],
    /// The replay in the block is of this project's own format (version 2): its block is the
    /// plain frame, the extra tape and the tail.
    pub v2: bool,
    /// The camera byte of each of the fifth to the eighth car (`rc2k_core::race::layouts::
    /// camera_source`: the blocks hold no byte for the cars): `UNEDITED_CAMERA`, as every block's
    /// byte of the first four cars, until chosen in the viewer. Kept while a replay is open, not
    /// in the file.
    pub live_cameras: [u32; 4],
    /// The tyres each car of the open replay started its race on (`race::open_viewed_replay`): its
    /// wheels' pictures go by them (`menu::replay_viewer::load_stage`).
    pub start_tyres: [Option<u32>; rc2k_core::race::replay_v2::MAX_CARS],
}

/// A `live_cameras` entry before any choice: the camera of a block not edited.
pub const LIVE_CAMERA_START: u32 = rc2k_core::race::layouts::UNEDITED_CAMERA as u32;

/// The replay block's bytes (0x2810), `EXTENDED_FRAME_BYTES` with the extra tape.
pub const BLOCK_BYTES: usize = 4 * 0xA04;

impl ViewerBuffers {
    /// All bytes zero.
    pub const fn new() -> Self {
        Self {
            colours: [0; 256],
            block_used: 0,
            block: [0; 0xA04],
            block_cameras: Vec::new(),
            undo_blocks: 0,
            undo_places: Vec::new(),
            undo_cameras: Vec::new(),
            mark_in: 0,
            mark_out: 0,
            camera_edit: 0,
            clip_blocks: 0,
            clip_places: Vec::new(),
            clip_cameras: Vec::new(),
            block_extra: [0; EXTRA_TAPE_DWORDS],
            extra_tape: false,
            block_tail: [0; TAIL_DWORDS],
            v2: false,
            live_cameras: [LIVE_CAMERA_START; 4],
            start_tyres: [None; rc2k_core::race::replay_v2::MAX_CARS],
        }
    }

    /// Whether byte `n` of the blocks' cameras is inside the table the replay's format has: the
    /// original format's has `ORIGINAL_MOST_BLOCKS` blocks (the tables are made larger than that,
    /// but a read past it stays refused), the own format's has the room the tables have.
    fn camera_in_table(&self, n: usize) -> bool {
        self.v2 || n / 8 < ORIGINAL_MOST_BLOCKS as usize
    }

    /// Byte `n` of the blocks' cameras (8 bytes a block); none past the table.
    pub fn camera_byte(&self, n: usize) -> Option<u8> {
        if !self.camera_in_table(n) {
            return None;
        }
        Some(self.block_cameras.get(n / 4)?.to_le_bytes()[n % 4])
    }

    /// Byte `n` of the blocks' cameras set to `value`; whether it is in the table.
    pub fn set_camera_byte(&mut self, n: usize, value: u8) -> bool {
        if !self.camera_in_table(n) {
            return false;
        }
        let Some(word) = self.block_cameras.get_mut(n / 4) else {
            return false;
        };
        let mut bytes = word.to_le_bytes();
        bytes[n % 4] = value;
        *word = u32::from_le_bytes(bytes);
        true
    }

    /// Room in the five tables (the cameras, the undo's and the clipboard's) for `blocks` blocks
    /// (`rc2k_core::race::replay_v2::table_room`, as the replay index's): what is there is kept,
    /// the rest zero.
    pub fn ensure_blocks(&mut self, blocks: u32) {
        let room = 2 * rc2k_core::race::replay_v2::table_room(blocks);
        for table in [
            &mut self.block_cameras,
            &mut self.undo_places,
            &mut self.undo_cameras,
            &mut self.clip_places,
            &mut self.clip_cameras,
        ] {
            if table.len() < room {
                table.resize(room, 0);
            }
        }
    }

    /// The bytes the block holds: with the extra tape, the plain frame and the tape.
    pub fn block_len(&self) -> usize {
        if self.v2 {
            V2_BLOCK_BYTES
        } else {
            block_bytes(self.extra_tape)
        }
    }

    /// The replay block's bytes (`block_len`).
    pub fn block_bytes(&self) -> Vec<u8> {
        let tail = self.v2.then_some(&self.block_tail);
        self.block
            .iter()
            .chain(
                (self.extra_tape || self.v2)
                    .then_some(&self.block_extra)
                    .into_iter()
                    .flatten(),
            )
            .chain(tail.into_iter().flatten())
            .flat_map(|c| c.to_le_bytes())
            .collect()
    }

    /// `data` put in the replay block from byte `offset`; bytes past its end (`block_len`) are
    /// refused before anything is written.
    pub fn put_in_block(&mut self, offset: usize, data: &[u8], what: &str) -> Result<(), BadInput> {
        let len = self.block_len();
        match offset.checked_add(data.len()) {
            Some(end) if end <= len => {}
            _ => {
                crate::memory::host_hooks::log(&format!(
                    "replay block: {what}: {:#x} bytes at {offset:#x} of {len:#x}",
                    data.len()
                ));
                return Err(BadInput("bytes past the end of the replay block"));
            }
        }
        for (i, &b) in data.iter().enumerate() {
            let at = offset + i;
            let word = at / 4;
            let (blocks, extras) = (self.block.len(), self.block_extra.len());
            let cell = if word < blocks {
                &mut self.block[word]
            } else if word < blocks + extras {
                &mut self.block_extra[word - blocks]
            } else {
                &mut self.block_tail[word - blocks - extras]
            };
            let shift = 8 * (at % 4);
            *cell = *cell & !(0xFF << shift) | u32::from(b) << shift;
        }
        Ok(())
    }
}

const _: () = assert!(BLOCK_BYTES + 4 * EXTRA_TAPE_DWORDS == EXTENDED_FRAME_BYTES);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::own::race;

    /// A replay of the original format keeps the camera table the original had: a byte past its
    /// last block is refused, though the tables have more room.
    #[test]
    fn the_original_formats_camera_table_ends_where_it_did() {
        let mut buffers = ViewerBuffers::new();
        buffers.ensure_blocks(10);
        let end = 8 * ORIGINAL_MOST_BLOCKS as usize;
        assert!(buffers.camera_byte(end - 1).is_some());
        assert_eq!(buffers.camera_byte(end), None);
        assert!(!buffers.set_camera_byte(end, 1));
        buffers.v2 = true;
        assert_eq!(buffers.camera_byte(end), Some(0));
        assert!(buffers.set_camera_byte(end, 1));
    }

    #[test]
    fn bytes_go_in_the_block_in_place() {
        let _lock = crate::test_support::test_lock();
        let mut buffers = race().shared.viewer_buffers_mut();
        let kept = buffers.block_bytes();
        let after = buffers.camera_byte(0);
        buffers.block[1] = 0xAAAA_AAAA;
        buffers.block[2] = 0xAAAA_AAAA;
        buffers.put_in_block(5, &[1, 2, 3, 4], "test").unwrap();
        assert_eq!(buffers.block[1], 0x0302_01AA);
        assert_eq!(buffers.block[2], 0xAAAA_AA04);
        assert_eq!(
            &buffers.block_bytes()[4..12],
            &[0xAA, 1, 2, 3, 4, 0xAA, 0xAA, 0xAA]
        );
        // the last byte fits; one more is refused with nothing written
        buffers.put_in_block(BLOCK_BYTES - 1, &[7], "test").unwrap();
        let before = buffers.block_bytes();
        assert!(
            buffers
                .put_in_block(BLOCK_BYTES - 1, &[8, 9], "test")
                .is_err()
        );
        assert!(buffers.put_in_block(usize::MAX, &[8], "test").is_err());
        assert_eq!(buffers.block_bytes(), before);
        assert_eq!(buffers.camera_byte(0), after);
        buffers.put_in_block(0, &kept, "test").unwrap();
    }

    #[test]
    fn the_extra_tape_follows_the_plain_frame() {
        let _lock = crate::test_support::test_lock();
        let mut buffers = race().shared.viewer_buffers_mut();
        let kept = buffers.block_bytes();
        assert_eq!(kept.len(), BLOCK_BYTES);
        buffers.extra_tape = true;
        let extra_kept = buffers.block_bytes();
        assert_eq!(extra_kept.len(), EXTENDED_FRAME_BYTES);
        buffers
            .put_in_block(BLOCK_BYTES - 2, &[1, 2, 3, 4], "test")
            .unwrap();
        assert_eq!(buffers.block[0xA03] >> 16, 0x0201);
        assert_eq!(buffers.block_extra[0] & 0xFFFF, 0x0403);
        let bytes = buffers.block_bytes();
        assert_eq!(&bytes[BLOCK_BYTES - 2..BLOCK_BYTES + 2], &[1, 2, 3, 4]);
        assert!(
            buffers
                .put_in_block(EXTENDED_FRAME_BYTES - 1, &[1, 2], "test")
                .is_err()
        );
        buffers.put_in_block(0, &extra_kept, "test").unwrap();
        buffers.extra_tape = false;
        buffers.put_in_block(0, &kept, "test").unwrap();
        // Without the extra tape a block of the longer size is refused.
        assert!(buffers.put_in_block(0, &extra_kept, "test").is_err());
    }
}
