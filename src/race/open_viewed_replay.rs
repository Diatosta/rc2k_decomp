//! `race::open_viewed_replay`: opens a replay for the viewer. Its file (`race::replay_path`; the
//! last race's only when one was recorded, `replay_closed`; a saved one, below 100 after the
//! path's, is copied over `var\tmprpl` first, `files::copy_file`) is opened (mode 0) and kept as
//! the replay file, block and frame 0. Its header (0x430 bytes into `Replays.header`:
//! "REPL", version) and its index (the last 0x3850 bytes into "RCIB": its name, the block count
//! held to 0x708, more than 0) are read; each block is read (`drive::read_replay_frame_0`) for its
//! first 8 bytes and the block's cameras (`block_cameras`); the marks are set round the whole; the
//! first block is read again, the cars' header (0x400 bytes from `Replays.header`) goes into
//! `header_stage`, and the replay's physics patches are put in force
//! (`race::apply_replay_patches`). When anything fails the replay is closed
//! (`race::close_viewed_replay`) and carry is set.
//!
//! Takes the replay (`race::replay_path`'s number).

use crate::errors::Refused;
use crate::files::handle;
use crate::race::owner::Race;
use crate::race::replay_path::replay_path;

use rc2k_core::race::replay_v2::{
    BASE_BLOCKS, CARS_AT, MAGIC_AT, OWN_INDEX_LEN, TRAILER_LEN, VERSION_AT, own_index_len,
    trailer_blocks,
};
use rc2k_core::race::viewer_flow::{HEADER_LEN, INDEX_LEN};

/// How opening a replay went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opened {
    /// The replay is open.
    Yes,
    /// There is no such replay (an empty slot, or no race recorded yet): nothing to say.
    Missing,
    /// The file exists but cannot be used.
    Damaged,
    /// The replay was made with mods that play differently from those in force (the reason, in
    /// words).
    Refused(String),
}

impl Opened {
    /// Whether the replay did not open.
    pub fn failed(&self) -> bool {
        *self != Opened::Yes
    }
}

/// How `slot`'s replay opened.
pub fn open_viewed_replay(
    race: &Race,
    system: &crate::system::owner::System,
    slot: u32,
) -> Result<Opened, Refused> {
    let replay = &race.replay;
    let shared = &race.shared;
    // Logic in `rc2k_core::race::viewer_flow::{last_race_missing, copied_first, read_good,
    // version_good, index_blocks, opened_marks}`.
    use rc2k_core::race::viewer_flow::{
        Blocks, CAMERA_DWORDS, CAR_HEADER_LEN, copied_first, index_blocks, last_race_missing,
        opened_marks, read_good, version_good,
    };
    let failed = || -> Result<Opened, Refused> {
        crate::race::close_viewed_replay::close_viewed_replay(race)?;
        Ok(Opened::Damaged)
    };
    let missing = || -> Result<Opened, Refused> {
        crate::race::close_viewed_replay::close_viewed_replay(race)?;
        Ok(Opened::Missing)
    };
    let found = replay_path(race, slot)?;
    let mut path = crate::race::replay_path::file_to_load(slot, found.path);
    if last_race_missing(
        found.last_race,
        || shared.replay_file().replay_closed, /* a replay was recorded */
    ) {
        return missing();
    }
    if copied_first(found.number) {
        // No file in the slot: nothing was saved there.
        match handle::open_by_mode(&path, 0)? {
            Some(file) => {
                handle::close(file);
            }
            None => return missing(),
        }
        // A saved replay is copied over the last race's first.
        let last_race = crate::race::replay_path::last_race(replay);
        if let Err(failure) = crate::files::copy_file::copy_file(&path, &last_race)? {
            crate::files::log_failure("copying the replay", &path, &failure);
            return failed();
        }
        path = last_race;
    }
    let Some(file) = handle::open_by_mode(&path, 0)? else {
        return if copied_first(found.number) {
            failed()
        } else {
            missing()
        };
    };
    shared.set_replay_file_id(Some(file));
    replay.replay_view().replay_block.set(0);
    replay.replay_view().replay_frame.set(0);
    // Whether a buffer's read is good (`read_good`), given its first word after.
    let good = |(n, ok): (u32, bool), len: u32, first: &dyn Fn() -> u32, header: bool| {
        read_good(!ok, n, len, first(), header)
    };
    let mut header = shared.replays().header.read();
    let got = handle::read_slice(file, &mut header);
    shared.replays().header.write(&header);
    if !good(
        got,
        HEADER_LEN,
        &|| race.shared.replays().header.get_u32(MAGIC_AT),
        true,
    ) || !version_good(shared.replays().header.get_u32(VERSION_AT))
    {
        return failed();
    }
    // The blocks of a replay with the extra tape hold it after their frame.
    race.viewer_buffers_mut().extra_tape =
        rc2k_core::race::replay::read_version(shared.replays().header.get_u32(VERSION_AT))
            == Some(true);
    // A camera chosen in the viewer for another replay's car is not this one's: the cars start on
    // the camera of a block not edited, as the first four do.
    race.viewer_buffers_mut().live_cameras =
        [crate::race::viewer_buffers_store::LIVE_CAMERA_START; 4];
    // A replay of the own format has its cars after the header and a tail to each block.
    let own =
        rc2k_core::race::replay_v2::is_own_version(shared.replays().header.get_u32(VERSION_AT));
    race.viewer_buffers_mut().v2 = own;
    {
        let mut v2 = replay.v2().lock();
        v2.ext = None;
        v2.tail = rc2k_core::race::replay_v2::Tail::new();
    }
    if own {
        let len = shared
            .replays()
            .header
            .get_u32(rc2k_core::race::replay_v2::EXT_LEN_AT) as usize;
        let mut bytes = vec![0u8; len.min(0x1_0000)];
        let (n, ok) = handle::read_slice(file, &mut bytes);
        let extension = (ok && len <= 0x1_0000 && n as usize == len)
            .then(|| rc2k_core::race::replay_v2::Extension::parse(&bytes))
            .flatten();
        let Some(extension) = extension else {
            return failed();
        };
        replay.v2().lock().ext = Some(extension);
    }
    // The mods the replay was made with must be installed as they were: it plays with exactly those.
    let made_with = replay
        .v2()
        .lock()
        .ext
        .as_ref()
        .map(|e| e.mods.clone())
        .unwrap_or_default();
    if let Some(why) = crate::mods::refusal(&made_with) {
        crate::program_log::log(&format!("replay refused: {why}"));
        crate::race::close_viewed_replay::close_viewed_replay(race)?;
        return Ok(Opened::Refused(why));
    }
    // The index is the file's last bytes: 0x3850 bytes in the old format; in the own one the usual
    // index (`BASE_BLOCKS` blocks), or the long one a replay of more blocks has, whose trailer
    // (the file's last eight bytes) says how long it is. `index_len` is what is read into the
    // index, `back` how far from the end it begins.
    let (back, index_len, most) = if own {
        let blocks = handle::seek(file, -(TRAILER_LEN as i32), 2).and_then(|_| {
            let mut last = [0u8; TRAILER_LEN];
            let (_, failed) = handle::read_slice(file, &mut last);
            (!failed).then(|| trailer_blocks(last)).flatten()
        });
        match blocks {
            Some(blocks) => (
                own_index_len(blocks) as u32,
                (own_index_len(blocks) - TRAILER_LEN) as u32,
                blocks,
            ),
            None => (OWN_INDEX_LEN as u32, OWN_INDEX_LEN as u32, BASE_BLOCKS),
        }
    } else {
        (INDEX_LEN, INDEX_LEN, rc2k_core::race::replay::MOST_BLOCKS)
    };
    let at = handle::seek(file, back.wrapping_neg() as i32, 2);
    shared.replay_file_mut().index.clear();
    // The index is read only where the seek to it worked.
    let read = at.map(|_| {
        shared
            .replay_file_mut()
            .index
            .read_from(file, index_len as usize)
    });
    let Some(read) = read else {
        return failed();
    };
    if !good(
        read,
        index_len,
        &|| race.shared.replay_file().index.magic,
        false,
    ) {
        return failed();
    }
    let held = index_blocks(shared.replay_file().index.block_count, most);
    match held {
        Blocks::Bad => return failed(),
        Blocks::Held(n) => shared.replay_file_mut().index.block_count = n,
        Blocks::Kept => {}
    }
    // The block count is positive here (`index_blocks` refused the others).
    let block_count = shared.replay_file().index.block_count;
    race.viewer_buffers_mut().ensure_blocks(block_count);
    for block in 0..block_count {
        if { crate::drive::read_replay_frame_0::read_replay_frame_0(race, system, block) }? {
            return failed();
        }
        {
            let mut buffers = race.viewer_buffers_mut();
            let buffers = &mut *buffers;
            crate::race::viewer::move_cells(
                &mut buffers.block_cameras,
                2 * block as usize,
                &buffers.block,
                0,
                CAMERA_DWORDS,
            )?;
        }
    }
    let (mark_in, mark_out) = opened_marks(shared.replay_file().index.block_count);
    race.viewer_buffers_mut().mark_in = mark_in;
    race.viewer_buffers_mut().mark_out = mark_out;
    race.viewer_buffers_mut().block_used = 0;
    if { crate::drive::read_replay_frame_0::read_replay_frame_0(race, system, 0) }? {
        return failed();
    }
    // The file's header is bytes (a byte-level copy of its stage part), kept in `Replays.header`.
    let stage =
        shared
            .replays()
            .header
            .read_at(CARS_AT, CAR_HEADER_LEN, "the replay header's stage")?;
    put_header_stage(race, &stage);
    crate::race::replay_patches::apply_replay_patches(race)?;
    // From here the race's files are read: the replay's own mods are in force until the viewer
    // is tidied away (`viewer_tidy_stage`).
    crate::mods::enter_race(&made_with)?;
    // A car a mod adds is there, in the mods the replay brought.
    if let Some(ext) = replay.v2().lock().ext.as_ref() {
        for car in &ext.cars {
            crate::race::replay_v2_cars::number_of_entry(car)?;
        }
    }
    Ok(Opened::Yes)
}

/// The cars' header (`CAR_HEADER_LEN` bytes) into the replay work's fields from `header_stage` on:
/// the header's settings, the sealed part, the patch switches and the unread rest, a dword each
/// with no gap, up to the camera wishes.
fn put_header_stage(race: &Race, header: &[u8]) {
    race.replay_work_mut().set_header_words(
        header
            .as_chunks::<4>()
            .0
            .iter()
            .map(|bytes| u32::from_le_bytes(*bytes)),
    );
}
