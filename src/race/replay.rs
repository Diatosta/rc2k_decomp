//! The replay file (`var\tmprpl`): opened with its header at the race's start (`race::open_replay`,
//! the header sealed by `race::seal_replay_header`), frames gathered (`race::add_replay_frame`),
//! written block by block (`race::write_replay_block` through `race::write_replay_chunk`, which
//! packs by runs), and closed with its index ("RCIB", `race::close_replay`). The steps call each
//! other (a failed block closes the file, which writes the last frames as a block); the file
//! primitives are `files::handle`'s.

use crate::errors::{BadInput, Refused};
use crate::files::handle::FileId;
use crate::memory::plain_buffer::PlainBuffer;
use crate::race::owner::Race;
use crate::race::owner_replay::Replay;
use crate::race::replay_work_store::ReplayWork;
use crate::system::owner::System;

/// The race record's seal key (the replay header's checksum, `race::seal_replay_header`;
/// `race::seal_stage_time` turns the first car's time by it). It is what makes a stage time in the
/// saved results depend on the replay it came from, so a time cannot be edited alone. Kept apart
/// from the sound dwords around it.
pub const MOST_BLOCKS: u32 = rc2k_core::race::replay_v2::MOST_BLOCKS;
pub const BLOCK_LEN: u32 = 0x2810;
pub const HEADER_LEN: u32 = 0x430;

/// A replay's name: 0x20 bytes.
pub const NAME_BYTES: usize = 0x20;
/// The replays that can be saved by hand.
pub const SLOTS: usize = 100;
/// The slots the lists name: those, and the Auto page's rows.
pub const LISTED: usize = rc2k_core::saves::auto_slots::LISTED_REPLAYS as usize;

/// The replays' buffers.
pub struct Replays {
    /// The file's header (a dword array, `HEADER_LEN` bytes).
    pub header: PlainBuffer<{ HEADER_LEN as usize }>,
    /// The saved replays' names, 100 of 0x20 bytes (twenty to a page), then the Auto page's
    /// twenty (its first ten are used).
    pub names: PlainBuffer<{ LISTED * NAME_BYTES }>,
    /// What each listed slot holds (`SLOT_NONE`, `SLOT_OLD`, `SLOT_NEW`): the replays list tags
    /// the names by it.
    pub kinds: PlainBuffer<LISTED>,
    /// Which auto replay file each row of the Auto page shows.
    pub auto_rows: std::cell::Cell<rc2k_core::saves::auto_slots::Rows>,
}

/// A replay slot's kind: no file read (empty, or one that is damaged).
pub const SLOT_NONE: u8 = 0;
/// Only the old-format file.
pub const SLOT_OLD: u8 = 1;
/// A file of the own format (an old-format file may be beside it).
pub const SLOT_NEW: u8 = 2;

impl Replays {
    /// The replays' buffers; the first values are the image's (all zero).
    pub const fn new() -> Self {
        Replays {
            header: PlainBuffer::new([0; HEADER_LEN as usize]),
            names: PlainBuffer::new([0; LISTED * NAME_BYTES]),
            kinds: PlainBuffer::new([0; LISTED]),
            auto_rows: std::cell::Cell::new(rc2k_core::saves::auto_slots::Rows::in_order(
                rc2k_core::saves::auto_slots::Kind::Replay,
            )),
        }
    }
}

/// Seals the replay's header part (`sealed_header`, 0x40 dwords): version byte 6, the player's
/// name (`strings::copy_printable`, 0x20), the settings and options copied
/// (`copy_header_settings`), a checksum (from dword 1: add, rotate left 5) into dword 0; then its
/// 32 blocks of 8 chained through `race::seal_block` with the key "halfmoon" (the cipher's key is
/// put back after).
pub(super) fn seal_replay_header(
    race: &Race,
    strings: &crate::strings::owner::Strings,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    // Logic in `rc2k_core::race::replay::{seal_checksum, chained, SEAL_KEY}`.
    use rc2k_core::race::replay::{SEAL_KEY, SEAL_VERSION, chained, seal_checksum};
    // The sealed header is the file's bytes: the version byte and the name sit inside its dwords.
    let replay = &race.replay;
    let mut work = race.replay_work_mut();
    put_header(&mut work.sealed_header, VERSION_AT, &[SEAL_VERSION])?;
    let name: [u8; 0x20] = data.slots.names.player_names.read()[..0x20]
        .try_into()
        .expect("0x20 bytes");
    let printable = crate::strings::copy_printable::printable(&name, 0x20)?;
    put_header(&mut work.sealed_header, PLAYER_NAME_AT, &printable)?;
    copy_header_settings_of(race, data, strings, &mut work)?;
    let sealed_dwords = &mut work.sealed_header;
    let sum = seal_checksum(&sealed_dwords[1..]);
    sealed_dwords[0] = sum;
    replay.set_seal_key(sum);
    let mut w = replay.seal_work_mut();
    let key = w.key;
    w.key = SEAL_KEY;
    let (mut a, mut b) = (0u32, 0u32);
    for n in 0..0x20u32 {
        let at = 2 * n as usize;
        let [x, y] = chained([sealed_dwords[at], sealed_dwords[at + 1]], [a, b]);
        w.block = [x, y];
        // `seal_block` works on the cipher's dwords.
        crate::race::save_seal::seal_block(&mut w);
        a = w.sealed[0];
        sealed_dwords[at] = a;
        b = w.sealed[1];
        sealed_dwords[at + 1] = b;
    }
    w.key = key;
    Ok(())
}

/// The front end's choice of stage and way the viewed replay's sealed header keeps (as read from
/// the file); none when it does not open to a part the game sealed.
pub(crate) fn sealed_choice(race: &Race) -> Option<rc2k_core::race::replay::SealedChoice> {
    // Logic in `rc2k_core::race::replay::{opened, sealed_choice}`.
    use rc2k_core::race::replay::{SEAL_KEY, opened, sealed_choice};
    let sealed = race.replay_work().sealed_header;
    sealed_choice(&opened(&sealed, |block| {
        crate::race::save_seal::open_block(SEAL_KEY, block)
    }))
}

/// The player's name the viewed replay's sealed header keeps; empty when it does not open to a
/// part the game sealed.
pub(crate) fn sealed_player(race: &Race) -> Vec<u8> {
    use rc2k_core::race::replay::{SEAL_KEY, opened, sealed_player};
    let sealed = race.replay_work().sealed_header;
    sealed_player(&opened(&sealed, |block| {
        crate::race::save_seal::open_block(SEAL_KEY, block)
    }))
}

/// Where the version byte and the player's name stand in the sealed header.
const VERSION_AT: usize = 4;
const PLAYER_NAME_AT: usize = 0xD;

/// `bytes` written into the sealed header from byte `at` (the file's bytes: the dwords hold them
/// little-endian, whatever the alignment).
fn put_header(sealed: &mut [u32], at: usize, bytes: &[u8]) -> Result<(), BadInput> {
    if at + bytes.len() > sealed.len() * 4 {
        return Err(BadInput("past the replay's sealed header"));
    }
    for (i, &b) in bytes.iter().enumerate() {
        let (dword, shift) = ((at + i) / 4, 8 * ((at + i) % 4));
        sealed[dword] = sealed[dword] & !(0xFF << shift) | u32::from(b) << shift;
    }
    Ok(())
}

/// The settings the sealed header copies: the low bytes of each go to its place in the header;
/// the first car's race number also goes to the first dword of `after_header`, outside the header
/// (a slip kept as is).
#[cfg(test)]
fn copy_header_settings(work: &mut ReplayWork) -> Result<(), BadInput> {
    copy_header_settings_of(
        crate::test_support::own::race(),
        crate::test_support::own::data(),
        crate::test_support::own::strings(),
        work,
    )
}

/// `copy_header_settings` from the race's and the front end's variables.
fn copy_header_settings_of(
    race: &Race,
    game: &crate::game_data::owner::GameData,
    strings: &crate::strings::owner::Strings,
    work: &mut ReplayWork,
) -> Result<(), BadInput> {
    let shared = &race.shared;
    let data = shared.state.data();
    let (settings, car) = (&data.settings, &data.settings.cars[0]);
    let [_, patches @ ..] = shared.work().patches;
    // (bytes, place in the sealed header, value)
    let cells: [(usize, usize, u32); 30] = [
        (
            1,
            0x2D,
            u32::from(crate::strings::locale::notice_kind(strings)),
        ),
        (
            4,
            0x5,
            u32::from_le_bytes(
                shared
                    .replays()
                    .header
                    .read_at(
                        rc2k_core::race::replay_v2::DATE_AT,
                        4,
                        "the replay header's source",
                    )?
                    .try_into()
                    .expect("four bytes"),
            ),
        ),
        (1, 0x32, settings.car_kind_current),
        (1, 0x33, settings.stage),
        (1, 0x34, settings.direction),
        (1, 0x35, settings.run_kind),
        (1, 0x36, car.race_number),
        (1, 0x37, car.view),
        (4, 0x9, shared.replay_file().season_code),
        (4, 0x2E, game.cheats.read().cheats),
        (1, 0x40, shared.state.controls[0].gearing()),
        (1, 0x41, car.gear_ratio),
        (1, 0x42, car.tyre),
        (1, 0x43, car.brake_balance),
        (1, 0x44, car.steering_sensitivity),
        (1, 0x45, car.ride_height),
        (1, 0x46, car.suspension_stiffness),
        (1, 0x47, shared.work().patch_switch()),
        (1, 0x48, patches[0]),
        (1, 0x49, patches[1]),
        (2, 0x4A, patches[2]),
        (4, 0x4C, patches[3]),
        (2, 0x50, patches[4]),
        (2, 0x52, patches[5]),
        (2, 0x54, patches[6]),
        (2, 0x56, patches[7]),
        (2, 0x58, patches[8]),
        (2, 0x5A, patches[9]),
        (2, 0x5C, patches[10]),
        (2, 0x5E, patches[11]),
    ];
    for (size, at, value) in cells {
        put_header(&mut work.sealed_header, at, &value.to_le_bytes()[..size])?;
    }
    // The viewer's first car number, kept outside the header.
    let door = &mut work.after_header[0];
    *door = *door & !0xFF | (car.race_number & 0xFF);
    Ok(())
}

fn write(file: FileId, bytes: &[u8]) -> (u32, bool) {
    let (n, ok) = crate::files::handle::write_slice(file, bytes);
    (n, !ok)
}

/// Writes `count` bytes at `from` to `file`; they are packed
/// (`race::pack_runs`, rounded up to a dword) and the packing is written when smaller. Both
/// callers write the whole replay block (`block`, 0x2810 bytes): here it is that block.
pub(super) fn write_replay_chunk(race: &Race, file: FileId) -> Result<(u32, bool), Refused> {
    let block = race.viewer_buffers().block_bytes();
    write_chunk_of(file, &block)
}

/// `write_replay_chunk` of the given block bytes (the old format's block is the first of the
/// own format's bytes).
pub(super) fn write_chunk_of(file: FileId, block: &[u8]) -> Result<(u32, bool), Refused> {
    // A replay with the extra tape has its block's own size (the index's plain size).
    let plain_len = block.len() as u32;
    let (packing, packed) = crate::race::save_seal::pack_runs(block);
    // Logic in `rc2k_core::race::replay::packed_size`.
    Ok(
        match rc2k_core::race::replay::packed_size(packed, plain_len) {
            Some(size) => {
                // The size rounded up to a dword: within the end mark's three zeros.
                let (n, failed) = write(file, &packing[..size as usize]);
                if failed {
                    (n, true)
                } else {
                    (n.wrapping_neg(), false)
                }
            }
            None => write(file, block),
        },
    )
}

/// The replay index's dword `k` (offset and size a block). A block past the index's room (a broken
/// file) has nothing to read and is refused.
pub fn block_place(race: &Race, k: usize) -> Result<u32, BadInput> {
    race.shared
        .replay_file()
        .index
        .block_places
        .get(k)
        .copied()
        .ok_or(BadInput("the replay index: a block past its room"))
}

/// Writes the block (`block`, 0x2810 bytes) as a chunk; its offset and size (negative when packed)
/// go into the index, and the file's length and the block count move on. A failed write or the
/// index full (0x708 blocks) closes the replay.
pub fn write_replay_block(race: &Race, system: &System, replay: &Replay) -> Result<(), Refused> {
    let shared = &race.shared;
    let n = shared.replay_file().index.block_count;
    if n >= MOST_BLOCKS {
        return Err(BadInput("the replay's index is full already").into());
    }
    // The tables have room for the block and the next one's marks.
    shared.replay_file_mut().index.ensure_blocks(n + 1);
    race.viewer_buffers_mut().ensure_blocks(n + 1);
    shared.replay_file_mut().index.block_places[2 * n as usize] =
        replay.replay_view().file_offset.get();
    let Some(file) = shared.replay_file_id() else {
        return Err(BadInput("a replay block written with no replay file open").into());
    };
    let (written, failed) = write_replay_chunk(race, file)?;
    let failed = failed || {
        shared.replay_file_mut().index.block_places[2 * n as usize + 1] = written;
        // Logic in `rc2k_core::race::replay::block_written`.
        let (size, full) = rc2k_core::race::replay::block_written(written, n, MOST_BLOCKS);
        let next = replay.replay_view().file_offset.get().wrapping_add(size);
        replay.replay_view().file_offset.set(next);
        shared.replay_file_mut().index.block_count = n + 1;
        // The blocks' places are 31 bits (the viewer seeks to them signed): a file that has
        // reached them, or could with its index, is full.
        full || !rc2k_core::race::replay_v2::room_after(next, n + 1)
    };
    if failed {
        // The block is done with (written, or lost with the file): closing must not pad it out
        // again, which would ask for a block past the index's last.
        race.viewer_buffers_mut().block_used = 0;
        replay.replay_view().frames_in_block.set(0);
        close_replay(race, system)?;
    }
    Ok(())
}

/// With the replay open, puts `bytes` bytes at `from` (a frame when 0x10: the frame count moves
/// on) at the cursor (`bytes` / 4 dwords); at 100 frames the block is written
/// (`race::write_replay_block`) and the cursor and count go back. Refuses frames past the block's
/// room (before anything). Its one caller adds the padding frame (the replay view's
/// `pad_frame`): here the frame's cells, `bytes` their size.
pub(super) fn add_replay_frame(race: &Race, system: &System, frame: &[u32]) -> Result<(), Refused> {
    let replay = &race.replay;
    let shared = &race.shared;
    if !shared.replay_open() {
        return Ok(());
    }
    // Logic in `rc2k_core::race::replay::{fits, frame_added}`.
    use rc2k_core::race::replay::{FRAME_BYTES, fits, frame_added};
    let bytes = 4 * frame.len() as u32;
    let used = race.viewer_buffers().block_used;
    let dwords = bytes >> 2;
    if !fits(used, dwords, BLOCK_LEN) {
        return Err(BadInput("a frame past the replay block's room").into());
    }
    let (in_block, full) = frame_added(bytes, replay.replay_view().frames_in_block.get());
    if bytes == FRAME_BYTES {
        let mut file = shared.replay_file_mut();
        file.index.frame_count = file.index.frame_count.wrapping_add(1);
        replay.replay_view().frames_in_block.set(in_block);
    }
    let first = used as usize / 4;
    for (k, word) in frame.iter().enumerate() {
        race.viewer_buffers_mut().block[first + k] = *word;
    }
    race.viewer_buffers_mut().block_used = used + bytes;
    if full {
        write_replay_block(race, system, replay)?;
        race.viewer_buffers_mut().block_used = 0;
        replay.replay_view().frames_in_block.set(0);
    }
    Ok(())
}

/// With the replay open, fills the block up with the padding frame (`race::add_replay_frame`,
/// which writes it at 100), sets the last block's frame count (`frames_in_block`: 100, or for the
/// last block the frames modulo 100 plus one), seals the time, writes the index ("RCIB", 0x3850
/// bytes), closes the file and sets `replay_closed` 1.
pub fn close_replay(race: &Race, system: &System) -> Result<(), Refused> {
    let shared = &race.shared;
    let replay = &race.replay;
    if !shared.replay_open() {
        return Ok(());
    }
    while replay.replay_view().frames_in_block.get() != 0 {
        add_replay_frame(race, system, &replay.replay_view().pad_frame)?;
    }
    // Logic in `rc2k_core::race::replay::closing_frames`.
    let (frames, _, _) = rc2k_core::race::replay::closing_frames(
        replay.replay_view().replay_block.get(),
        shared.replay_file().index.block_count,
        shared.replay_file().index.frame_count,
    );
    replay.replay_view().frames_in_block.set(frames);
    crate::race::race_shell::seal_stage_time(race)?;
    {
        let mut block = shared.replay_file_mut();
        // A failed block write inside the loop above has closed the file already.
        if let Some(file) = shared.take_replay_file_id() {
            block.index.write_to(file);
            crate::files::handle::close(file);
        }
        block.replay_closed = 1;
    }
    keep_teleports(race)?;
    Ok(())
}

/// The last race's file given the extension its race ended with, when a car was teleported in it
/// (`drive::teleport` adds to the extension, which the file got at the race's start): its blocks
/// move after the longer extension, and the index in memory with them. A file that cannot be
/// read or written is told in the log (one not read keeps its blocks: its viewer plays without the
/// teleports, the frames putting the car; one not written whole does not open). Refuses an index
/// in memory that does not follow the file's.
fn keep_teleports(race: &Race) -> Result<(), BadInput> {
    let Some(extension) = race
        .replay
        .v2()
        .lock()
        .ext
        .as_ref()
        .filter(|ext| !ext.teleports.is_empty())
        .map(rc2k_core::race::replay_v2::Extension::to_bytes)
    else {
        return Ok(());
    };
    let path = crate::race::replay_path::last_race(&race.replay);
    let Some(old_len) = rewrite_extension(&path, &extension) else {
        crate::program_log::log(
            "replay: the last race's file could not be read or written again with its teleports",
        );
        return Ok(());
    };
    let mut file = race.shared.replay_file_mut();
    let blocks = file.index.block_count as usize;
    let by = extension.len() as i64 - old_len as i64;
    // The file's index (the same places) moved so: the table in memory, which saving reads the
    // blocks by, moves alike.
    rc2k_core::race::replay_v2::move_places(&mut file.index.block_places, blocks, by).ok_or(
        BadInput("the replay's index in memory is not the last race's file's"),
    )
}

/// The own format's file at `path` rewritten with `extension` (`replay_v2::with_extension`): the
/// length of the extension it had, or none when it could not be read or written.
fn rewrite_extension(path: &[u8], extension: &[u8]) -> Option<usize> {
    use crate::files::handle;
    use rc2k_core::race::replay_v2::{EXT_LEN_AT, with_extension};
    let from = handle::open_by_mode(path, 0).ok()??;
    let size = handle::open_file_size(from);
    let mut data = vec![0u8; size.unwrap_or(0) as usize];
    let (n, ok) = handle::read_slice(from, &mut data);
    handle::close(from);
    if size.is_none() || !ok || n as usize != data.len() {
        return None;
    }
    let old_len =
        u32::from_le_bytes(data.get(EXT_LEN_AT..EXT_LEN_AT + 4)?.try_into().ok()?) as usize;
    let spliced = with_extension(&data, extension)?;
    // Written whole or not at all: a rewrite that is cut leaves the race's replay as it was.
    crate::files::write_file::write_file_or_why(path, &spliced)
        .ok()?
        .ok()
        .map(|()| old_len)
}

/// Opens the replay: `replay_closed` 0; with replays on (`no_replay_switch` off,
/// `RaceState.settings.no_replay` not 1) and 30 MB free it makes the header
/// ("REPL", version 0x50400, or 0x50401 with the extra tape, the date, "tmpreplay", the race's settings), copies the car's header
/// (`seal_replay_header`) into it, clears the index "RCIB", sets the cursor, counts and length to
/// 0, creates `var\tmprpl` and writes the header. A failed open or write closes it
/// (`race::close_replay`).
pub fn open_replay(race: &Race, o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    let data = o.data;
    let shared = &race.shared;
    let replay = &race.replay;
    // Logic in `rc2k_core::race::replay::{replays_on, room_for_replay}` and the header's and the
    // index's words.
    use rc2k_core::race::replay::{HEADER_NAME, INDEX_MAGIC, replays_on, room_for_replay};
    use rc2k_core::race::replay_v2::{
        CARS_AT, DATE_AT, EXT_LEN_AT, MAGIC, MAGIC_AT, NAME_AT, VERSION_AT,
    };
    shared.replay_file_mut().replay_closed = 0;
    // Every race is recorded in the own format (`rc2k_core::race::replay_v2`): the old format's
    // block with the extra tape for cars 2 and 3, and the tail for the other cars.
    race.viewer_buffers_mut().extra_tape = true;
    race.viewer_buffers_mut().v2 = true;
    replay.staging_mut().clear_extra_tape();
    let extension = crate::race::replay_v2_cars::cars_of_race(
        race,
        o.net,
        o.saves,
        data,
        o.menus,
        &o.system.records().stage_tables(),
    );
    {
        let mut v2 = replay.v2().lock();
        v2.tail = rc2k_core::race::replay_v2::Tail::new();
        v2.ext = Some(extension.clone());
    }
    if !replays_on(
        shared.replay_file().no_replay_switch,
        shared.state.data().settings.no_replay_set(),
    ) {
        return Ok(());
    }
    if !room_for_replay(crate::logfile::start_log::free_space_kb()) {
        return Ok(());
    }
    let header = &shared.replays().header;
    for k in 0..HEADER_LEN as usize / 4 {
        header.set_u32(4 * k, 0);
    }
    header.set_u32(MAGIC_AT, MAGIC);
    header.set_u32(VERSION_AT, extension.version());
    header.set_u32(
        DATE_AT,
        crate::clock::packed_local_time::packed_local_time(),
    );
    for (k, &w) in HEADER_NAME.iter().enumerate() {
        header.set_u32(NAME_AT + 4 * k, w);
    }
    {
        let mut w = race.replay_work_mut();
        w.header_one_player = o.sound.threads.shared.players();
        w.header_codriver_sex_0 = shared.state.data().settings.cars[0].codriver_sex;
        w.header_codriver_sex_1 = shared.state.data().settings.cars[1].codriver_sex;
        w.patches_in_header = 6;
        for (to, from) in w.header_patches.iter_mut().zip(shared.work().patches) {
            *to = from;
        }
    }
    seal_replay_header(race, o.strings, data)?;
    // The car header (0x400 bytes from the stage setting on through the sealed part, the patch
    // switches and the door: all the dwords of the stretch) copied into the file's header after its first 0x30 bytes.
    let stage: Vec<u8> = race
        .replay_work()
        .header_words()
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    debug_assert_eq!(stage.len(), 0x400);
    shared
        .replays()
        .header
        .write_at(CARS_AT, &stage, "the replay header's stage")?;
    let extension_bytes = extension.to_bytes();
    header.set_u32(EXT_LEN_AT, extension_bytes.len() as u32);
    shared.replay_file_mut().index.clear();
    race.viewer_buffers_mut().ensure_blocks(0);
    shared.replay_file_mut().index.magic = INDEX_MAGIC;
    race.viewer_buffers_mut().block_used = 0;
    replay.replay_view().frames_in_block.set(0);
    replay.replay_view().file_offset.set(0);
    let opened =
        crate::files::handle::open_by_mode(&crate::race::replay_path::last_race(replay), 1)?;
    let failed = match opened {
        None => true,
        Some(file) => {
            shared.set_replay_file_id(Some(file));
            replay.replay_view().file_offset.set(
                replay
                    .replay_view()
                    .file_offset
                    .get()
                    .wrapping_add(HEADER_LEN + extension_bytes.len() as u32),
            );
            let mut head = shared.replays().header.read().to_vec();
            head.extend_from_slice(&extension_bytes);
            !crate::files::handle::write_slice(file, &head).1
        }
    };
    if failed {
        close_replay(race, o.system)?;
    }
    Ok(())
}

#[cfg(test)]
mod seal_key_tests {
    use super::{PLAYER_NAME_AT, VERSION_AT, put_header, sealed_choice};
    use crate::test_support::own::race;

    #[test]
    fn seal_key_starts_at_zero() {
        assert_eq!(race().replay.seal_key(), 0);
    }

    /// A sealed part as the game seals it (the chained blocks through the game's cipher), the
    /// version, the stage and the way set and the checksum made.
    fn sealed_part(stage: u8, direction: u8) -> [u32; 64] {
        use rc2k_core::race::replay::{
            SEAL_KEY, SEAL_VERSION, SEALED_DIRECTION_AT, SEALED_STAGE_AT, chained, seal_checksum,
        };
        let mut plain = [0u32; 64];
        put_header(&mut plain, VERSION_AT, &[SEAL_VERSION]).unwrap();
        put_header(&mut plain, PLAYER_NAME_AT, b"Ann").unwrap();
        put_header(&mut plain, SEALED_STAGE_AT, &[stage]).unwrap();
        put_header(&mut plain, SEALED_DIRECTION_AT, &[direction]).unwrap();
        plain[0] = seal_checksum(&plain[1..]);
        let mut w = crate::race::seal_store::SealWork::new();
        w.key = SEAL_KEY;
        let mut before = [0u32; 2];
        for n in 0..32 {
            w.block = chained([plain[2 * n], plain[2 * n + 1]], before);
            crate::race::save_seal::seal_block(&mut w);
            before = w.sealed;
            plain[2 * n..2 * n + 2].copy_from_slice(&w.sealed);
        }
        plain
    }

    /// The viewer reads the stage and the way back out of a replay's sealed part; a part that is
    /// damaged gives none.
    #[test]
    fn the_viewer_opens_the_sealed_choice() {
        use rc2k_core::race::replay::SealedChoice;
        let _g = crate::test_support::test_lock();
        let kept = race().replay_work().sealed_header;
        for (stage, direction) in [(22u8, 1u8), (41, 0)] {
            race().replay_work_mut().sealed_header = sealed_part(stage, direction);
            assert_eq!(
                sealed_choice(race()),
                Some(SealedChoice { stage, direction })
            );
        }
        race().replay_work_mut().sealed_header[9] ^= 0x100;
        assert_eq!(sealed_choice(race()), None);
        race().replay_work_mut().sealed_header = kept;
    }
}

#[cfg(test)]
mod header_tests {
    use super::*;
    use crate::test_support::own::race;

    const LOCALE: &str = "owners.strings.language.locale";
    const SEASON_CODE: &str = "owners.race.shared.replay_file";
    const STATE: &str = "owners.race.shared.state";
    const CONTROLS: &str = "owners.race.shared.controls";
    #[derive(Clone, Copy)]
    enum Dest {
        /// At a byte of the sealed header part.
        Sealed(usize),
        /// The first byte of the co-driver's door.
        Door,
    }
    use Dest::{Door, Sealed};

    /// Where a copy reads: a cell (its low bytes), or bytes of a byte array from an offset.
    #[derive(Clone, Copy)]
    enum Source {
        /// The byte array at the field `path` (empty: the store itself), from byte `offset`.
        Bytes(&'static str, usize),
        /// The cell at the field `path`.
        Cell(&'static str),
        /// The cheats switched on (plain fields, not walked).
        Cheats,
        /// The replay buffers' header (a plain buffer, not walked), from byte `offset`.
        Header(usize),
        /// The race work's patch dword `n` (a plain record, not walked).
        Patch(usize),
    }
    use Source::{Bytes, Cell, Cheats, Header, Patch};

    /// The header's copies: (bytes, where they are written, the store read and the field in it).
    /// The header's own layout is the file's, so the destinations stay byte positions.
    const HEADER_MOVES: [(usize, Dest, &str, Source); 31] = [
        (1, Sealed(0x2D), LOCALE, Bytes("", 8)),
        (4, Sealed(0x5), "", Header(0xC)),
        (1, Sealed(0x32), STATE, Cell(".settings.car_kind_current")),
        (1, Sealed(0x33), STATE, Cell(".settings.stage")),
        (1, Sealed(0x34), STATE, Cell(".settings.direction")),
        (1, Sealed(0x35), STATE, Cell(".settings.run_kind")),
        (
            1,
            Sealed(0x36),
            STATE,
            Cell(".settings.cars[0].race_number"),
        ),
        (1, Door, STATE, Cell(".settings.cars[0].race_number")),
        (1, Sealed(0x37), STATE, Cell(".settings.cars[0].view")),
        (4, Sealed(0x9), SEASON_CODE, Cell(".season_code")),
        (4, Sealed(0x2E), "", Cheats),
        (1, Sealed(0x40), CONTROLS, Cell("[0].gearing")),
        (1, Sealed(0x41), STATE, Cell(".settings.cars[0].gear_ratio")),
        (1, Sealed(0x42), STATE, Cell(".settings.cars[0].tyre")),
        (
            1,
            Sealed(0x43),
            STATE,
            Cell(".settings.cars[0].brake_balance"),
        ),
        (
            1,
            Sealed(0x44),
            STATE,
            Cell(".settings.cars[0].steering_sensitivity"),
        ),
        (
            1,
            Sealed(0x45),
            STATE,
            Cell(".settings.cars[0].ride_height"),
        ),
        (
            1,
            Sealed(0x46),
            STATE,
            Cell(".settings.cars[0].suspension_stiffness"),
        ),
        (1, Sealed(0x47), "", Patch(0)),
        (1, Sealed(0x48), "", Patch(1)),
        (1, Sealed(0x49), "", Patch(2)),
        (2, Sealed(0x4A), "", Patch(3)),
        (4, Sealed(0x4C), "", Patch(4)),
        (2, Sealed(0x50), "", Patch(5)),
        (2, Sealed(0x52), "", Patch(6)),
        (2, Sealed(0x54), "", Patch(7)),
        (2, Sealed(0x56), "", Patch(8)),
        (2, Sealed(0x58), "", Patch(9)),
        (2, Sealed(0x5A), "", Patch(10)),
        (2, Sealed(0x5C), "", Patch(11)),
        (2, Sealed(0x5E), "", Patch(12)),
    ];

    fn old_copy() -> Result<(), BadInput> {
        for &(size, to, from, source) in &HEADER_MOVES {
            let bytes = match source {
                Cheats => crate::test_support::own::data()
                    .cheats
                    .read()
                    .cheats
                    .to_le_bytes()[..size]
                    .to_vec(),
                Header(skip) => race().shared.replays().header.read()[skip..skip + size].to_vec(),
                Patch(n) => race().shared.work().patches[n].to_le_bytes()[..size].to_vec(),
                Bytes(path, skip) => {
                    let walk = crate::test_support::state::walk(from);
                    walk.path_bytes(path).expect("a field of the store")[skip..skip + size].to_vec()
                }
                Cell(path) => {
                    let walk = crate::test_support::state::walk(from);
                    walk.path_bytes(path).expect("a field of the store")[..size].to_vec()
                }
            };
            let mut work = race().replay_work_mut();
            match to {
                Sealed(at) => put_header(&mut work.sealed_header, at, &bytes)?,
                Door => put_header(&mut work.after_header[..1], 0, &bytes)?,
            }
        }
        Ok(())
    }

    /// Splitmix64.
    fn next(state: &mut u64) -> u64 {
        *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    #[test]
    fn the_typed_copy_makes_the_header_the_old_loop_made() {
        let _g = crate::test_support::test_lock();
        let shared = &race().shared;
        use crate::race::state_store::state_word;
        let words = [
            state_word!(settings.stage),
            state_word!(settings.run_kind),
            state_word!(settings.car_kind_current),
            state_word!(settings.direction),
            state_word!(settings.cars[0].race_number),
            state_word!(settings.cars[0].view),
            state_word!(settings.cars[0].gear_ratio),
            state_word!(settings.cars[0].tyre),
            state_word!(settings.cars[0].brake_balance),
            state_word!(settings.cars[0].steering_sensitivity),
            state_word!(settings.cars[0].ride_height),
            state_word!(settings.cars[0].suspension_stiffness),
        ];
        let controls = &shared.state.controls[0];
        let kept_season = shared.replay_file().season_code;
        let kept_patches = shared.work().patches;
        let locale = &crate::test_support::own::strings().language.locale;
        let header = &shared.replays().header;
        let kept_words = words.map(|w| shared.state.word(w));
        let kept_gearing = controls.gearing();
        let kept_cheats = crate::test_support::own::data().cheats.read().cheats;
        let kept_locale = locale.get(8);
        let kept_header: Vec<u8> = (0..16).map(|i| header.get(i)).collect();
        let (kept_sealed, kept_door) = {
            let work = race().replay_work();
            (work.sealed_header, work.after_header[0])
        };
        for seed in 1..=8u64 {
            let mut state = seed;
            for w in words {
                shared.state.set_word(w, next(&mut state) as u32);
            }
            controls.set_gearing(next(&mut state) as u32);
            shared.replay_file_mut().season_code = next(&mut state) as u32;
            for patch in &mut shared.work_mut().patches {
                *patch = next(&mut state) as u32;
            }
            crate::test_support::own::data().cheats.write().cheats = next(&mut state) as u32;
            locale.set(8, next(&mut state) as u8);
            for i in 0..16 {
                header.set(i, next(&mut state) as u8);
            }
            let run = |typed: bool| {
                {
                    let mut work = race().replay_work_mut();
                    work.sealed_header = [0xAAAA_AAAA; 64];
                    work.after_header[0] = 0x5555_5555;
                }
                if typed {
                    copy_header_settings(&mut race().replay_work_mut()).unwrap();
                } else {
                    old_copy().unwrap();
                }
                let work = race().replay_work();
                let mut out: Vec<u32> = work.sealed_header.to_vec();
                out.push(work.after_header[0]);
                out
            };
            let old = run(false);
            let new = run(true);
            assert_eq!(old, new, "seed {seed}");
            assert_ne!(old[..64], [0xAAAA_AAAA; 64], "seed {seed}: nothing copied");
        }
        for (w, v) in words.into_iter().zip(kept_words) {
            shared.state.set_word(w, v);
        }
        controls.set_gearing(kept_gearing);
        shared.replay_file_mut().season_code = kept_season;
        shared.work_mut().patches = kept_patches;
        crate::test_support::own::data().cheats.write().cheats = kept_cheats;
        locale.set(8, kept_locale);
        for (i, b) in kept_header.into_iter().enumerate() {
            header.set(i, b);
        }
        let mut work = race().replay_work_mut();
        work.sealed_header = kept_sealed;
        work.after_header[0] = kept_door;
    }
}
