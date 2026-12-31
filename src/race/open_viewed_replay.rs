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
use crate::files::handle::{self, FileId};
use crate::race::owner::Race;
use crate::race::replay_path::replay_path;
use rc2k_core::mods::race_uses::Uses;
use rc2k_core::mods::record::{BuiltCourse, Weigh};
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
    /// The replay is not one this game plays as it was driven (the reason, in words): it was
    /// made with mods that play differently from those in force, or it keeps changes to its race
    /// that this game does not read or does not apply.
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
    let failed = |why: &str| -> Result<Opened, Refused> {
        crate::program_log::log(&format!("replay damaged: {why}"));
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
            return failed("the replay could not be copied to the last race's place");
        }
        // The last race's replay is gone: it is no longer the replay of a program's race.
        crate::programs::race_setup::last_race_replaced();
        path = last_race;
    }
    let Some(file) = handle::open_by_mode(&path, 0)? else {
        return if copied_first(found.number) {
            failed("the file would not open")
        } else {
            missing()
        };
    };
    shared.set_replay_file_id(Some(file));
    replay.replay_view().viewed_file.replace(path);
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
        return failed("its header is short, or its magic or version is unknown");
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
        v2.course_kept = false;
        v2.course_may_differ = false;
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
            // A record of a race's changed cars that this game does not read (a newer game's) is
            // told to the player in words; any other extension that does not read is damaged.
            if let Some(why) = rc2k_core::race::replay_v2::Extension::play_problem(&bytes) {
                crate::program_log::log(&format!("replay refused: {why}"));
                crate::race::close_viewed_replay::close_viewed_replay(race)?;
                return Ok(Opened::Refused(why));
            }
            let why = rc2k_core::race::replay_v2::Extension::teleport_problem(&bytes);
            return failed(why.as_deref().unwrap_or("its extension does not read"));
        };
        // A race on a course a program built plays on a kept build of that very course when
        // one is here, whatever changed in the program's mod since.
        let course_kept = extension
            .program
            .as_ref()
            .is_some_and(|p| crate::programs::cache::kept_course(&p.course).is_some());
        let mut v2 = replay.v2().lock();
        v2.ext = Some(extension);
        v2.course_kept = course_kept;
    }
    // The mods the replay's race needed are played with, and only those. One that is not here
    // as it was (an older replay's missing mod, which may be one its race never used, or a mod
    // the race used whose files changed) is asked about, and the replay's own checks tell a
    // difference; one of which the race used only the course its program built is not: the course
    // is built (or its kept build read) and its hash decides; one whose stage or car the race had
    // is gone refuses.
    let stage_word = shared.replays().header.get_u32(CARS_AT);
    let weighing = weigh_of(race, stage_word);
    let weigh = weighing.weigh();
    let made_with = &weighing.made_with;
    if let Some(why) = crate::mods::refusal(made_with, weigh, rc2k_core::mods::record::REPLAY) {
        crate::program_log::log(&format!("replay refused: {why}"));
        crate::race::close_viewed_replay::close_viewed_replay(race)?;
        return Ok(Opened::Refused(why));
    }
    let questions = crate::mods::unchecked(made_with, weigh);
    // What is not here as the race had it: in the log's words, and in the player's language.
    let unchecked: Vec<String> = questions
        .iter()
        .map(rc2k_core::mods::record::Question::log_text)
        .collect();
    let asked: Vec<String> = questions.iter().map(crate::mods::question_text).collect();
    if !unchecked.is_empty() {
        if !watch_unchecked(&asked) {
            crate::program_log::log(&format!(
                "replay not watched: not here as its race had them: {}",
                unchecked.join(", ")
            ));
            crate::race::close_viewed_replay::close_viewed_replay(race)?;
            return Ok(Opened::Missing);
        }
        crate::program_log::log(&format!(
            "replay watched though not here as its race had them: {}",
            unchecked.join(", ")
        ));
        race.replay.v2().lock().course_may_differ = true;
    }
    // The index is the file's last bytes: 0x3850 bytes in the old format; in the own one the usual
    // index (`BASE_BLOCKS` blocks), or the long one a replay of more blocks has, whose trailer
    // (the file's last eight bytes) says how long it is. `index_len` is what is read into the
    // index, `back` how far from the end it begins.
    let (back, index_len, most) = if own {
        own_index_size(file)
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
        return failed("its index could not be read");
    };
    if !good(
        read,
        index_len,
        &|| race.shared.replay_file().index.magic,
        false,
    ) {
        return failed("its index does not begin with RCIB");
    }
    let held = index_blocks(shared.replay_file().index.block_count, most);
    match held {
        Blocks::Bad => return failed("its block count is none"),
        Blocks::Held(n) => shared.replay_file_mut().index.block_count = n,
        Blocks::Kept => {}
    }
    // The block count is positive here (`index_blocks` refused the others).
    let block_count = shared.replay_file().index.block_count;
    race.viewer_buffers_mut().ensure_blocks(block_count);
    for block in 0..block_count {
        if { crate::drive::read_replay_frame_0::read_replay_frame_0(race, system, block) }? {
            return failed("a block does not read");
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
        return failed("its first block does not read");
    }
    {
        let mut buffers = race.viewer_buffers_mut();
        let tail = buffers.v2.then_some(&buffers.block_tail[..]);
        buffers.start_tyres = rc2k_core::race::replay_v2::tyres_at_start(&buffers.block, tail);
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
    crate::mods::enter_race(made_with, weigh)?;
    // A car a mod adds is there, in the mods the replay brought.
    if let Some(ext) = replay.v2().lock().ext.as_ref() {
        for car in &ext.cars {
            crate::race::replay_v2_cars::number_of_entry(car)?;
        }
    }
    // A race a program changed (its cars, its look, its rain or snow) plays with the same changes
    // (none for any other). Its look is read with the replay's mods in force; one that cannot be
    // read as the race read it refuses the replay.
    let play = replay.v2().lock().ext.as_ref().and_then(|e| e.play.clone());
    if let Err(why) = crate::programs::race_setup::replay_opened(play.as_ref()) {
        crate::program_log::log(&format!("replay refused: {why}"));
        crate::mods::leave_race()?;
        crate::race::close_viewed_replay::close_viewed_replay(race)?;
        return Ok(Opened::Refused(why));
    }
    Ok(Opened::Yes)
}

/// How the own format's index lies at the end of the replay file `file`: how far from the end it
/// begins, the bytes read into the index (the trailer of a long one is not) and the most blocks
/// it holds. The usual index is the file's last `OWN_INDEX_LEN` bytes; a file ending with the
/// trailer has the long one, which the trailer sizes.
fn own_index_size(file: FileId) -> (u32, u32, u32) {
    let long = handle::seek(file, -(TRAILER_LEN as i32), 2).and_then(|_| {
        let mut last = [0u8; TRAILER_LEN];
        let (_, ok) = handle::read_slice(file, &mut last);
        ok.then(|| trailer_blocks(last)).flatten()
    });
    match long {
        Some(blocks) => (
            own_index_len(blocks) as u32,
            (own_index_len(blocks) - TRAILER_LEN) as u32,
            blocks,
        ),
        None => (OWN_INDEX_LEN as u32, OWN_INDEX_LEN as u32, BASE_BLOCKS),
    }
}

/// How the open replay's mods are weighed (`weigh_of`).
#[derive(Default)]
pub(crate) struct Weighing {
    /// The mods the replay keeps.
    pub made_with: Vec<rc2k_core::mods::record::ModRecord>,
    /// What its race used.
    pub uses: Uses,
    /// Whether it keeps only the mods its race needed.
    pub needed_only: bool,
    /// What it keeps of its race's course, when a program built it.
    pub course: BuiltCourse,
}

impl Weighing {
    pub fn weigh(&self) -> Weigh<'_> {
        Weigh::Race {
            uses: &self.uses,
            needed_only: self.needed_only,
            course: self.course,
        }
    }
}

/// How the open replay's mods are weighed, its race on the header's stage `stage_word`.
pub(crate) fn weigh_of(race: &Race, stage_word: u32) -> Weighing {
    let v2 = race.replay.v2().lock();
    v2.ext
        .as_ref()
        .map(|e| Weighing {
            made_with: e.mods.clone(),
            uses: Uses::of(e, stage_word),
            needed_only: e.needed_only,
            course: match (e.program.is_some(), v2.course_kept) {
                (false, _) => BuiltCourse::Unrecorded,
                (true, false) => BuiltCourse::Recorded,
                (true, true) => BuiltCourse::Kept,
            },
        })
        .unwrap_or_default()
}

/// Whether the player watches a replay of which `unchecked` (its mods, each with what is not known
/// of it, and what else of its race is not here as it was) cannot be checked:
/// asked, No to begin with.
fn watch_unchecked(unchecked: &[String]) -> bool {
    crate::error_dialog::ask_yes_text(
        rc2k_core::strings::own::id::DIALOG_NOTICE,
        &crate::notices::text_with(
            rc2k_core::strings::own::id::REPLAY_MODS_UNCHECKED,
            &unchecked.join(", "),
        ),
        0,
    )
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

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_core::race::replay_v2::own_index_bytes;

    /// A file of `junk` bytes and then the own format's index of `blocks` blocks, opened to read.
    fn with_index(name: &str, blocks: u32) -> (std::path::PathBuf, FileId) {
        let path = std::env::temp_dir().join(format!("rc2k_{name}_{}", std::process::id()));
        let mut bytes = vec![7u8; 1000];
        bytes.extend(own_index_bytes(
            [
                rc2k_core::race::replay::INDEX_MAGIC,
                0,
                blocks,
                100 * blocks,
            ],
            blocks,
            &vec![0; 2 * blocks as usize],
        ));
        std::fs::write(&path, bytes).unwrap();
        let file = handle::open_by_mode(path.to_str().unwrap().as_bytes(), 0)
            .unwrap()
            .expect("the file opens");
        (path, file)
    }

    /// The index of a replay of more blocks than the usual one holds is found by its trailer; the
    /// usual one by its place.
    #[test]
    fn the_index_is_found_by_its_trailer_or_its_place() {
        let _lock = crate::test_support::test_lock();
        for (name, blocks, expected) in [
            (
                "usual_index",
                12,
                (OWN_INDEX_LEN, OWN_INDEX_LEN, BASE_BLOCKS),
            ),
            (
                "full_index",
                BASE_BLOCKS,
                (OWN_INDEX_LEN, OWN_INDEX_LEN, BASE_BLOCKS),
            ),
            (
                "long_index",
                BASE_BLOCKS + 7,
                (
                    16 + 8 * (BASE_BLOCKS as usize + 7) + 8,
                    16 + 8 * (BASE_BLOCKS as usize + 7),
                    BASE_BLOCKS + 7,
                ),
            ),
        ] {
            let (path, file) = with_index(name, blocks);
            let (back, read, most) = own_index_size(file);
            assert_eq!(
                (back as usize, read as usize, most),
                (expected.0, expected.1, expected.2),
                "{name}"
            );
            // The index read from there begins with its magic and counts the blocks.
            handle::seek(file, back.wrapping_neg() as i32, 2).unwrap();
            let mut index = crate::race::replay_file_store::ReplayIndex::clone(
                &crate::race::replay_file_store::ReplayFileBlock::new().index,
            );
            let (n, ok) = index.read_from(file, read as usize);
            assert!(ok && n == read, "{name}");
            assert_eq!(index.magic, rc2k_core::race::replay::INDEX_MAGIC, "{name}");
            assert_eq!(index.block_count, blocks, "{name}");
            assert!(index.room() > blocks as usize, "{name}");
            handle::close(file);
            std::fs::remove_file(path).unwrap();
        }
    }
}
