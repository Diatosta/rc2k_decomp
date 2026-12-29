//! Auto-save of replays and of progress: two switches of the advanced page (off at first, kept
//! in `rc2k.toml`). With "auto-save replays" on, each stage that was finished leaves its replay in
//! one of twenty auto replay files; with "auto-save progress" on, a championship's saved game is
//! written to one of ten auto saved game files wherever the game offers a save: at the stage's review
//! when "saving after every stage" is on or a service comes next, and at the section's end. A
//! save replaces the oldest file once all are in use. The files are the same as a slot's
//! (same formats, same versions) under other names (`rc2k_core::saves::auto_slots`), so the
//! slots the player saves into are never touched. The lists show the files as their last page,
//! newest first: `refresh_savegames` and `refresh_replays` read the heads and set that
//! page's names and rows.

use crate::errors::{BadInput, Refused};
use crate::files::read_file::read_file_into;
use crate::owners::Owners;
use crate::saves::owner::SLOT_NAME_LEN;
use crate::strings::append_string_by_id::push_string;
use rc2k_core::race::outcome::RaceOutcome;
use rc2k_core::saves::auto_slots::{self, FIRST_LISTED, Kind};
use rc2k_core::saves::kept;
use std::sync::atomic::{AtomicBool, Ordering};

/// The record of the first player: records are numbered from 0.
const FIRST_PLAYER_RECORD: u32 = 0;

static REPLAYS_ON: AtomicBool = AtomicBool::new(false);
static PROGRESS_ON: AtomicBool = AtomicBool::new(false);

/// Whether each finished stage's replay is saved on its own.
pub fn replays_on() -> bool {
    REPLAYS_ON.load(Ordering::Relaxed)
}

pub fn set_replays_on(on: bool) {
    REPLAYS_ON.store(on, Ordering::Relaxed);
}

/// Whether a championship is saved on its own after each stage.
pub fn progress_on() -> bool {
    PROGRESS_ON.load(Ordering::Relaxed)
}

pub fn set_progress_on(on: bool) {
    PROGRESS_ON.store(on, Ordering::Relaxed);
}

/// The part of a file that says what it is: letters, version, time, name.
const HEAD_LEN: usize = 0x30;
/// Where the head holds the time stamp.
const STAMP_AT: usize = 12;

/// What an auto file's head says.
#[derive(Clone, Copy, Debug)]
struct Head {
    stamp: u32,
    name: [u8; SLOT_NAME_LEN],
}

type Heads = Vec<Option<Head>>;

/// The head of the file at `path`, when the file is there and begins as a file of its kind
/// (`name_of` finds the name in such a head).
fn read_head(
    path: &[u8],
    name_of: fn(&[u8]) -> Option<[u8; SLOT_NAME_LEN]>,
) -> Result<Option<Head>, Refused> {
    let mut bytes = [0u8; HEAD_LEN];
    let read = read_file_into(path, &mut bytes, 0)?;
    if !read.ok || read.bytes_read != Some(HEAD_LEN as u32) {
        return Ok(None);
    }
    let stamp = u32::from_le_bytes([
        bytes[STAMP_AT],
        bytes[STAMP_AT + 1],
        bytes[STAMP_AT + 2],
        bytes[STAMP_AT + 3],
    ]);
    Ok(name_of(&bytes).map(|name| Head { stamp, name }))
}

/// The heads of the auto files of a kind. A file of the own format is the one read when there is
/// one, as a slot's is.
fn heads(kind: Kind) -> Result<Heads, Refused> {
    let mut heads = vec![None; kind.count()];
    for (file, head) in heads.iter_mut().enumerate() {
        let path = kind.path(file);
        *head = match kind {
            // A game saved with mods that change play has only its own-format file.
            Kind::Savegame => {
                let original = read_head(&path, |bytes| {
                    kept::slot_name(bytes, kept::SAVEGAME, kept::SAVEGAME_VERSION)
                })?;
                let own = crate::saves::read_savegame_slot::own_head(&path)?;
                rc2k_core::saves::own_savegame::head_to_take(
                    original.map(|head| (head.stamp, head.name)),
                    own,
                )
                .map(|(stamp, name)| Head { stamp, name })
            }
            Kind::Replay => {
                let own = crate::race::replay_path::own_format(&path);
                let path = if crate::race::replay_path::exists(&own) {
                    own
                } else {
                    path
                };
                read_head(&path, kept::replay_name)?
            }
        };
    }
    Ok(heads)
}

fn stamps(heads: &Heads) -> Vec<Option<u32>> {
    heads
        .iter()
        .map(|head| head.map(|head| head.stamp))
        .collect()
}

/// The page's names written into `names` (the list the page is part of): the files' names,
/// newest first, and the empty places' default names.
fn list_names(
    o: Owners<'static>,
    names: &impl crate::memory::session::ByteBuffer,
    heads: &Heads,
    rows: auto_slots::Rows,
    empty_name: u32,
) -> Result<(), Refused> {
    let count = heads.len();
    for row in 0..count {
        let file = rows
            .file(row)
            .ok_or(BadInput("a row past the auto files"))?;
        let name = heads[file].map_or([0; SLOT_NAME_LEN], |head| head.name);
        names.write_bytes_at(
            (FIRST_LISTED as usize + row) * SLOT_NAME_LEN,
            &name,
            "an auto slot's name",
        )?;
    }
    crate::saves::empty_names::number_empty_names(
        o,
        names,
        empty_name,
        FIRST_LISTED..FIRST_LISTED + count as u32,
    )?;
    Ok(())
}

/// The Auto page of the saved games read again from the auto files.
pub fn refresh_savegames(o: Owners<'static>) -> Result<(), Refused> {
    let heads = heads(Kind::Savegame)?;
    let rows = auto_slots::rows(&stamps(&heads));
    let games = &o.saves.save_games;
    games.auto_rows.set(rows);
    list_names(
        o,
        &games.names,
        &heads,
        rows,
        rc2k_core::system::game_data::SAVEGAME_NAME_ID,
    )
}

/// The Auto page of the replays read again from the auto files.
pub fn refresh_replays(o: Owners<'static>) -> Result<(), Refused> {
    let heads = heads(Kind::Replay)?;
    let rows = auto_slots::rows(&stamps(&heads));
    let replays = o.race.shared.replays();
    replays.auto_rows.set(rows);
    list_names(
        o,
        &replays.names,
        &heads,
        rows,
        rc2k_core::system::game_data::REPLAY_NAME_ID,
    )?;
    for row in 0..heads.len() {
        let file = rows
            .file(row)
            .ok_or(BadInput("a row past the auto files"))?;
        let kind = match heads[file] {
            None => crate::race::replay::SLOT_NONE,
            Some(_) => {
                let own = crate::race::replay_path::own_format(&Kind::Replay.path(file));
                if crate::race::replay_path::exists(&own) {
                    crate::race::replay::SLOT_NEW
                } else {
                    crate::race::replay::SLOT_OLD
                }
            }
        };
        replays.kinds.set(FIRST_LISTED as usize + row, kind);
    }
    Ok(())
}

/// A text of the game's language.
fn game_text(o: Owners<'static>, id: u32) -> Result<Vec<u8>, Refused> {
    let mut text = Vec::new();
    push_string(o.string_owners(), &mut text, id)?;
    Ok(text)
}

/// The name an auto save of the stage just raced gets: the first player's car, the stage, the
/// stage's number in the rally in a championship, the time of day.
fn save_name(o: Owners<'static>, stamp: u32) -> Result<[u8; SLOT_NAME_LEN], Refused> {
    let car = crate::game_data::player::player(&o.data.slots, FIRST_PLAYER_RECORD)
        .map(|player| player.get().car_number);
    let car_text = car.and_then(|car| {
        o.data
            .cars
            .table
            .read()
            .descriptions
            .iter()
            .find(|description| description.car == car)
            .map(|description| description.name)
    });
    let car = match car_text {
        Some(id) => auto_slots::short_car_name(&game_text(o, id)?).to_vec(),
        None => Vec::new(),
    };
    let stage = o.race.shared.vars().stage_number;
    let stage_text = o
        .system
        .records()
        .stage_tables()
        .trak_pak
        .tracks
        .iter()
        .find(|track| track.stage == stage)
        .map(|track| track.name);
    let place = match stage_text {
        Some(id) => game_text(o, id)?,
        None => Vec::new(),
    };
    let (event_kind, stages_done) = {
        let event = o.menus.screens.event.read();
        (event.event_kind, event.stages_done)
    };
    let parts = auto_slots::Name {
        car: &car,
        place: &place,
        stage_in_rally: auto_slots::stage_in_rally(event_kind, stages_done),
        stamp,
    };
    // The text is as wide as a typed name may be, as the list shows names of that width.
    let mut canvas = crate::text::draw_text::GameCanvas::new(o.gfx);
    let text = auto_slots::name(&parts, |text| {
        let mut measured = text.to_vec();
        measured.push(0);
        let width = crate::text::measure_text::measure_text_at(
            crate::gfx::typefaces::fonts::MEASURE,
            &measured[..],
            0,
            &mut canvas,
        )?
        .width;
        Ok::<_, Refused>(!rc2k_core::menu::text_entry::too_wide(width as i32))
    })?;
    let mut name = [0; SLOT_NAME_LEN];
    name[..text.len()].copy_from_slice(&text);
    Ok(name)
}

/// The championship saved as the next auto saved game, when the switch is on; called where
/// the game offers saving. A file that cannot be written is told to the player
/// and the game goes on. Refuses what the manual save refuses.
pub fn save_progress(o: Owners<'static>) -> Result<(), Refused> {
    // A program's series is not saved into the game's files: its state goes to the program.
    if crate::programs::series::runs() {
        return crate::programs::series::save_progress(o, false);
    }
    if !progress_on() {
        return Ok(());
    }
    let saves = o.saves;
    let file = auto_slots::next_file(&stamps(&heads(Kind::Savegame)?));
    let stamp = crate::clock::packed_local_time::packed_local_time();
    let name = save_name(o, stamp)?;
    crate::saves::write_savegame_slot::build_file(o.menus, saves, &name, stamp, o.data)?;
    let path = Kind::Savegame.path(file);
    // A file that was not written is told by the writer.
    crate::saves::write_savegame_slot::write_built(saves, &path)?;
    // The load page's preview holds a slot's file in the buffer this has just used.
    saves.savegame_preview.shown_slot.set(None);
    refresh_savegames(o)
}

/// The last race's replay saved as the next auto replay, when the switch is on, the race
/// recorded a replay and its car finished; called when a race is over. A replay that cannot be
/// written is told to the player and the game goes on.
pub fn save_replay(o: Owners<'static>) -> Result<(), Refused> {
    if !replays_on() || !recorded(o) {
        return Ok(());
    }
    if o.race.shared.state.data().results.results[0].result != RaceOutcome::CROSSED_THE_LINE {
        return Ok(());
    }
    save_recorded(o)
}

/// The same for a network race, whose car's finish the caller has seen (the race's results are
/// the single races').
pub fn save_network_replay(o: Owners<'static>) -> Result<(), Refused> {
    if !replays_on() || !recorded(o) {
        return Ok(());
    }
    save_recorded(o)
}

/// Whether the last race recorded a replay that may be kept (a car teleported in it too: the
/// replay keeps where it was put).
fn recorded(o: Owners<'static>) -> bool {
    let race = o.race;
    !race.shared.state.data().settings.no_replay_set()
        && race.shared.replay_file().replay_closed == 1
}

/// The last race's replay written as the next auto replay.
fn save_recorded(o: Owners<'static>) -> Result<(), Refused> {
    let file = auto_slots::next_file(&stamps(&heads(Kind::Replay)?));
    let name = save_name(o, crate::clock::packed_local_time::packed_local_time())?;
    if !crate::race::save_last_replay::save_last_replay_auto(o.race, o.system, file, &name)? {
        crate::saves::not_saved::tell(
            &crate::files::ansi_text(&Kind::Replay.path(file)),
            "the auto replay was not written",
        );
    }
    refresh_replays(o)
}
