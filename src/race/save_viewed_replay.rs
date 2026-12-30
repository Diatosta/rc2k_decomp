//! `race::save_viewed_replay`: the viewed (and edited) replay saved as a replay slot: with blocks
//! to save, the header made ("REPL", 0, version 0x50400 (0x50401 for a replay with the extra tape), the date `clock::packed_local_time`, the
//! slot's name: 32 bytes of the slot-name table); the last race's file (`var\tmprpl`) opened to
//! read (mode 0) and a file beside the slot's (`race::replay_path`) made (mode 1), which takes
//! the slot's place once it is whole; the
//! undo emptied (`undo_blocks` 0, its places zeroed: they become the new index); the header
//! written, then each block in the viewer's order: read from its place (`files::seek`,
//! `drive::read_packed` into `block`, neither checked), its first 8 bytes the block's cameras,
//! written packed (`race::write_replay_chunk`), its offset and size (negative when packed) into the
//! new index; then "RCIB" and the count (16 bytes) and the new index (0x3840 bytes). Both closed;
//! the undo emptied again.
//!
//! Takes the slot (`race::replay_path`'s number) and the name the file carries.

use crate::errors::Refused;
use crate::files::handle;
use crate::race::owner::Race;
use crate::race::replay_path::replay_path;
use crate::race::viewer::move_cells;
use crate::race::viewer_buffers_store::ViewerBuffers;
use crate::system::owner::System;

/// Whether it was saved. `slot` the slot to save into.
pub fn save_viewed_replay(race: &Race, system: &System, slot: u32) -> Result<bool, Refused> {
    let name = listed_name(race, slot)?;
    let done = save(race, system, slot, &name)?;
    race.viewer_buffers_mut().undo_blocks = 0;
    // The replays list tags the slot by what it holds now.
    if done && (slot as usize) < crate::race::replay::SLOTS {
        let kind = if race.viewer_buffers().v2 {
            crate::race::replay::SLOT_NEW
        } else {
            crate::race::replay::SLOT_OLD
        };
        race.shared.replays().kinds.set(slot as usize, kind);
    }
    Ok(done)
}

/// The viewed replay saved as auto replay `file`, carrying `name`. The lists are not touched:
/// `saves::auto_save` reads the auto files again.
pub fn save_viewed_replay_auto(
    race: &Race,
    system: &System,
    file: usize,
    name: &[u8],
) -> Result<bool, Refused> {
    let done = save(
        race,
        system,
        rc2k_core::race::viewer::AUTO_FROM + file as u32,
        name,
    )?;
    race.viewer_buffers_mut().undo_blocks = 0;
    Ok(done)
}

/// The name the replays' list holds for `slot`.
fn listed_name(race: &Race, slot: u32) -> Result<Vec<u8>, Refused> {
    use rc2k_core::race::viewer_flow::{NAME_LEN, name_offset};
    Ok(race.shared.replays().names.read_at(
        name_offset(slot) as usize,
        NAME_LEN,
        "a replay's name",
    )?)
}

/// The viewed replay, as it is now (edits and all), written to the file at `path` in the format
/// it is viewed in, for a program that renders it; whether it was written. Nothing of the
/// viewer changes: the undo's table, which the writing uses as scratch, is put back.
pub fn save_to_file(race: &Race, system: &System, path: &[u8]) -> Result<bool, Refused> {
    let (places, undo_blocks, format) = {
        let buffers = race.viewer_buffers();
        let format = if buffers.v2 {
            Format::Own
        } else {
            Format::Old {
                extra_tape: buffers.extra_tape,
            }
        };
        (buffers.undo_places.clone(), buffers.undo_blocks, format)
    };
    let saved = listed_name(race, 0).and_then(|name| save_file(race, system, &name, path, format));
    let mut buffers = race.viewer_buffers_mut();
    buffers.undo_places = places;
    buffers.undo_blocks = undo_blocks;
    saved
}

/// The format a file is saved in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    /// The own format (`rc2k_core::race::replay_v2`): the replay as it is viewed.
    Own,
    /// The original's: the block's first bytes; `extra_tape` for the version that has the tape.
    Old { extra_tape: bool },
}

/// Whether it was saved. A replay of the own format is saved in it and, when the old format can
/// hold the race (`Extension::fits_old_format`: no mod either), also in the old format beside it, each in the
/// slot's file of its kind (`race::replay_path`); the other kind of file the slot may have is
/// taken away, so that the slot holds what was saved. A replay of the old format is saved
/// as it was.
fn save(race: &Race, system: &System, slot: u32, name: &[u8]) -> Result<bool, Refused> {
    use crate::race::replay_path::{own_format, remove};
    let path = replay_path(race, slot)?.path;
    if !race.viewer_buffers().v2 {
        let extra_tape = race.viewer_buffers().extra_tape;
        let saved = save_file(race, system, name, &path, Format::Old { extra_tape })?;
        if saved {
            remove(&own_format(&path));
        }
        return Ok(saved);
    }
    let holds = race
        .replay
        .v2()
        .lock()
        .ext
        .as_ref()
        .is_some_and(rc2k_core::race::replay_v2::Extension::fits_old_format);
    if !save_file(race, system, name, &own_format(&path), Format::Own)? {
        return Ok(false);
    }
    if holds {
        save_file(race, system, name, &path, Format::Old { extra_tape: false })?;
    } else {
        remove(&path);
    }
    Ok(true)
}

/// What the name of the file a replay is written to has after its place's name, until it is
/// whole and takes the place.
const UNFINISHED_SUFFIX: &[u8] = b".new";

/// Whether it was saved, to the file at `path` in `format`, carrying `name` (the slot's name).
/// The file is written beside its place and takes it only when it is whole, so a save that
/// fails (a block that cannot be read, a full disk) leaves the replay the place held.
fn save_file(
    race: &Race,
    system: &System,
    name: &[u8],
    path: &[u8],
    format: Format,
) -> Result<bool, Refused> {
    let mut unfinished = path.to_vec();
    unfinished.extend_from_slice(UNFINISHED_SUFFIX);
    let written = write_file(race, system, name, &unfinished, format);
    if matches!(written, Ok(true)) {
        match std::fs::rename(
            crate::files::host_path(&unfinished),
            crate::files::host_path(path),
        ) {
            Ok(()) => return Ok(true),
            Err(why) => crate::program_log::log(&format!(
                "replay: the saved file did not take its place {}: {why}",
                crate::files::ansi_text(path)
            )),
        }
    }
    crate::race::replay_path::remove(&unfinished);
    written.map(|_| false)
}

/// `save_file`'s writing: whether the file at `path` was written whole.
fn write_file(
    race: &Race,
    system: &System,
    name: &[u8],
    path: &[u8],
    format: Format,
) -> Result<bool, Refused> {
    let replay = &race.replay;
    let shared = &race.shared;
    // Logic in `rc2k_core::race::viewer_flow::{has_blocks, next_offset}`.
    use rc2k_core::race::replay_v2::{DATE_AT, EXT_LEN_AT, MAGIC, NAME_AT, VERSION};
    use rc2k_core::race::viewer_flow::{
        CAMERA_DWORDS, HEADER_LEN, INDEX_HEAD_LEN, has_blocks, next_offset,
    };
    if !has_blocks(shared.replay_file().index.block_count) {
        return Ok(false);
    }
    let header = &shared.replays().header;
    // The saved file has the version of the blocks it is made of.
    let words = match format {
        Format::Own => [
            MAGIC,
            0,
            replay
                .v2()
                .lock()
                .ext
                .as_ref()
                .map_or(VERSION, rc2k_core::race::replay_v2::Extension::version),
        ],
        Format::Old { extra_tape } => rc2k_core::race::viewer_flow::saved_header(extra_tape),
    };
    for (k, word) in words.into_iter().enumerate() {
        header.set_u32(4 * k, word);
    }
    let extension = match format {
        Format::Own => replay
            .v2()
            .lock()
            .ext
            .as_ref()
            .map(rc2k_core::race::replay_v2::Extension::to_bytes)
            .unwrap_or_default(),
        Format::Old { .. } => Vec::new(),
    };
    header.set_u32(EXT_LEN_AT, extension.len() as u32);
    header.set_u32(
        DATE_AT,
        crate::clock::packed_local_time::packed_local_time(),
    );
    header.write_at(NAME_AT, name, "a replay's name")?;
    // The viewed file opened to read from, the file to write to.
    let viewed = replay.replay_view().viewed_file.borrow().clone();
    let Some(from) = handle::open_by_mode(&viewed, 0)? else {
        return Ok(false);
    };
    let Some(to) = handle::open_by_mode(path, 1)? else {
        handle::close(from);
        return Ok(false);
    };
    {
        let mut buffers = race.viewer_buffers_mut();
        buffers.undo_blocks = 0;
        // The table the new places are made in has room for every block, and starts empty.
        let blocks = shared.replay_file().index.block_count;
        buffers.ensure_blocks(blocks);
        buffers.undo_places.fill(0);
    }
    // Both files closed on the way out (the new one only when it was made).
    let close = || {
        handle::close(to);
        handle::close(from);
    };
    // the new file's length so far
    replay
        .replay_view()
        .file_offset
        .set(HEADER_LEN + extension.len() as u32);
    let mut head = header.read().to_vec();
    head.extend_from_slice(&extension);
    if !handle::write_slice(to, &head).1 {
        close();
        return Ok(false);
    }
    // The original's index holds 1800 blocks: a longer replay is written cut there, as the
    // original's recording would have ended; the own format's holds `MOST_BLOCKS`.
    let (most, table_dwords) = match format {
        Format::Own => (rc2k_core::race::replay_v2::MOST_BLOCKS, None),
        Format::Old { .. } => (rc2k_core::race::replay::MOST_BLOCKS, Some(0x3840 / 4)),
    };
    let blocks = shared.replay_file().index.block_count.min(most);
    for block in 0..blocks {
        handle::seek(
            from,
            crate::race::replay::block_place(race, 2 * block as usize)? as i32,
            0,
        );
        // A block that cannot be read or unpacked (a recording cut short, or written over by
        // another copy of the game on the same folder) stops the saving: nothing here ends the game.
        let read = crate::drive::read_packed::read_packed(
            race,
            system,
            from,
            crate::race::replay::block_place(race, 2 * block as usize + 1)?,
        );
        if !matches!(read, Ok((_, false, _))) {
            close();
            return Ok(false);
        }
        let file_offset = replay.replay_view().file_offset.get();
        let bytes = {
            let mut buffers = race.viewer_buffers_mut();
            let buffers = &mut *buffers;
            move_cells(
                &mut buffers.block,
                0,
                &buffers.block_cameras,
                2 * block as usize,
                CAMERA_DWORDS,
            )?;
            *undo_place(buffers, 2 * block as usize)? = file_offset;
            buffers.block_bytes()
        };
        let kept = match format {
            Format::Own => &bytes[..],
            // The original's block: its frame, and the extra tape when its version has it.
            Format::Old { extra_tape } => {
                let len = rc2k_core::drive::replay_frames::block_bytes(extra_tape);
                &bytes[..len.min(bytes.len())]
            }
        };
        let (written, failed) = crate::race::replay::write_chunk_of(to, kept)?;
        if failed {
            close();
            return Ok(false);
        }
        *undo_place(&mut race.viewer_buffers_mut(), 2 * block as usize + 1)? = written;
        replay
            .replay_view()
            .file_offset
            .set(next_offset(replay.replay_view().file_offset.get(), written));
    }
    let file = shared.replay_file();
    let index = &file.index;
    let steps = if blocks < index.block_count {
        100 * blocks
    } else {
        index.frame_count
    };
    let buffers = race.viewer_buffers();
    let head = [index.magic, index.seal, blocks, steps];
    let bytes = match table_dwords {
        // The own format's index: the usual one, or the long one of a replay of more blocks.
        None => rc2k_core::race::replay_v2::own_index_bytes(head, blocks, &buffers.undo_places),
        Some(dwords) => {
            let mut bytes: Vec<u8> = head.iter().flat_map(|w| w.to_le_bytes()).collect();
            debug_assert_eq!(bytes.len(), INDEX_HEAD_LEN as usize);
            bytes.extend(
                buffers.undo_places[..dwords]
                    .iter()
                    .flat_map(|place| place.to_le_bytes()),
            );
            bytes
        }
    };
    let done = handle::write_slice(to, &bytes).1;
    close();
    Ok(done)
}

/// The undo's block place `n` (`undo_places`). The viewer's block count stays within the tables'
/// room (a recording and a paste make room first, `open_viewed_replay` makes room for the file's
/// count, a cut only lowers it), so `n`, 2 a block and one more, is inside them.
fn undo_place(buffers: &mut ViewerBuffers, n: usize) -> Result<&mut u32, crate::errors::BadInput> {
    buffers
        .undo_places
        .get_mut(n)
        .ok_or(crate::errors::BadInput("an undo place past the table"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every place the viewer's block counts ask for (two a block, up to the room the tables
    /// have) is a cell of the table, and the first past the places is refused.
    #[test]
    fn places_cover_the_blocks() {
        let _lock = crate::test_support::test_lock();
        let mut buffers = crate::test_support::own::race().viewer_buffers_mut();
        buffers.ensure_blocks(rc2k_core::race::replay_v2::BASE_BLOCKS);
        let len = buffers.undo_places.len();
        assert!(len >= 2 * rc2k_core::race::replay_v2::BASE_BLOCKS as usize);
        for n in 0..len {
            let new = undo_place(&mut buffers, n)
                .ok()
                .map(|place| std::ptr::from_ref(&*place));
            assert_eq!(
                new,
                buffers.undo_places.get(n).map(std::ptr::from_ref),
                "{n}"
            );
        }
        assert!(undo_place(&mut buffers, len).is_err());
    }
}
