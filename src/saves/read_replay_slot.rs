//! Reads a replay's head, `savedata\replay\replayNN`, and copies its name into the replay list.
//!
//! `slot` is 0 .. 99, or 100 .. 109 for a row of the Auto page (the file that row shows). Up to
//! 0x430 bytes go to the replay header (`header`). Accepted if the read did not fail, the file has
//! all of them, the first dword is "REPL" and the dword at +8 is 0x50400 (or 0x50401, a replay with
//! the extra tape); the 0x20 bytes at +0x10 then go to the replay names (`names[slot * 0x20]`). A
//! file that is there and fails any of these is damaged: the player is told and the slot stays
//! empty (as in `saves::read_savegame_slot`). Refuses a slot past the list.

use crate::errors::{BadInput, Refused};
use crate::files::numbered_path::numbered_path_bytes;
use crate::files::read_file::{ReadResult, read_file_into};
use crate::race::owner::Race;
use crate::saves::damaged_file;
use crate::saves::owner::SLOT_NAME_LEN;
use rc2k_core::saves::auto_slots;
use rc2k_core::saves::kept::{self, KeptRead};
use rc2k_core::strings::own::id::DAMAGED_REPLAY;

const HEAD_LEN: usize = 0x430;
const LISTED: u32 = crate::race::replay::LISTED as u32;

fn slot_name(race: &'static Race, slot: u32) -> crate::memory::place::BytePlace {
    crate::memory::place::BytePlace::In(&race.shared.replays().names, slot as usize * SLOT_NAME_LEN)
}

/// The path of the file a listed slot stands for (without the own format's extension): the
/// slot's own, or the one the Auto page's row shows.
pub fn path_of(race: &'static Race, slot: u32) -> Result<Vec<u8>, Refused> {
    if slot >= LISTED {
        return Err(BadInput("slot past the name list").into());
    }
    if let Some(row) = auto_slots::Kind::Replay.row_of(slot) {
        let file = race
            .shared
            .replays()
            .auto_rows
            .get()
            .file(row)
            .ok_or(BadInput("a row past the auto files"))?;
        return Ok(auto_slots::Kind::Replay.path(file));
    }
    let template = race.shared.replay_templates.saved;
    numbered_path_bytes(&template[..template.len() - 1], slot)
}

/// What the slot's file came to: its name is in the list when it was taken.
pub fn read_replay_slot(slot: u32, race: &'static Race) -> Result<KeptRead, Refused> {
    let path = path_of(race, slot)?;
    // A slot with a file of the own format is read from it, else from the 1999 format's.
    let own = crate::race::replay_path::own_format(&path);
    let (path, kind) = if crate::race::replay_path::exists(&own) {
        (own, crate::race::replay::SLOT_NEW)
    } else {
        (path, crate::race::replay::SLOT_OLD)
    };
    race.shared
        .replays()
        .kinds
        .set(slot as usize, crate::race::replay::SLOT_NONE);
    let mut bytes = race.shared.replays().header.read();
    let read = read_file_into(&path[..], &mut bytes[..HEAD_LEN], 0)?;
    race.shared.replays().header.write(&bytes);
    take_slot(race, slot, kind, read)
}

/// The header buffer's file, just read (`read` says how), judged: its name goes to the list, and
/// the slot's kind is set, when it is a whole replay.
fn take_slot(
    race: &'static Race,
    slot: u32,
    kind: u8,
    read: ReadResult,
) -> Result<KeptRead, Refused> {
    let bytes = race.shared.replays().header.read();
    let name = kept::replay_name(&bytes[..0x30]);
    match kept::judge_slot(read.bytes_read, read.ok, HEAD_LEN, name) {
        kept::SlotFile::Named(name) => {
            slot_name(race, slot).write(&name[..SLOT_NAME_LEN], "a replay slot's name")?;
            race.shared.replays().kinds.set(slot as usize, kind);
            Ok(KeptRead::Taken)
        }
        kept::SlotFile::Absent => Ok(KeptRead::Absent),
        kept::SlotFile::Damaged(why) => {
            damaged_file::tell(
                DAMAGED_REPLAY,
                &auto_slots::label(auto_slots::Kind::Replay, slot),
                why,
            );
            Ok(KeptRead::Damaged)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::replay::{SLOT_NEW, SLOT_NONE};

    fn read(bytes_read: Option<u32>, ok: bool) -> ReadResult {
        ReadResult { ok, bytes_read }
    }

    /// Only a whole file with a replay's head is taken, and then the slot's kind is set; a cut
    /// file (the head of the one read before it left in the buffer), a failed read, garbage and
    /// no file are not, and the kind stays none.
    #[test]
    fn a_cut_or_garbled_file_is_not_a_replay() {
        let _lock = crate::test_support::test_lock();
        let race = crate::test_support::own::owners().race;
        let replays = race.shared.replays();
        let head = kept::slot_head(kept::REPLAY, 0x5_0400, 0, &[b'Z'; SLOT_NAME_LEN]);
        replays.header.write_at(0, &head, "head").unwrap();
        let whole = HEAD_LEN as u32;
        let kind_of = |slot: u32| replays.kinds.get(slot as usize);
        replays.kinds.set(90, SLOT_NONE);
        assert_eq!(
            take_slot(race, 90, SLOT_NEW, read(Some(whole), true)).unwrap(),
            KeptRead::Taken
        );
        assert_eq!(kind_of(90), SLOT_NEW);
        for (slot, result, expected) in [
            (91, read(Some(0x30), true), KeptRead::Damaged),
            (92, read(Some(whole - 1), true), KeptRead::Damaged),
            (93, read(Some(whole), false), KeptRead::Damaged),
            (94, read(None, false), KeptRead::Absent),
        ] {
            replays.kinds.set(slot as usize, SLOT_NONE);
            assert_eq!(take_slot(race, slot, SLOT_NEW, result).unwrap(), expected);
            assert_eq!(kind_of(slot), SLOT_NONE);
        }
        replays
            .header
            .write_at(0, &[0x55; 0x30], "garbage")
            .unwrap();
        replays.kinds.set(95, SLOT_NONE);
        assert_eq!(
            take_slot(race, 95, SLOT_NEW, read(Some(whole), true)).unwrap(),
            KeptRead::Damaged
        );
        assert_eq!(kind_of(95), SLOT_NONE);
        replays.header.write_at(0, &head, "head").unwrap();
    }
}
