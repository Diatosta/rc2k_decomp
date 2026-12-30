//! Several replays of one stage watched together, their cars driving as in ghost mode
//! (`rc2k_core::race::replays_together`): each replay is opened and loaded as the viewer does,
//! with its own mods, settings and random numbers, and played to its end with nothing drawn and
//! nothing heard, its cars' runs noted at every step (`race::note_run`). One replay is then
//! written of all the runs, a file the viewer opens as any other.

use crate::errors::Refused;
use crate::owners::Owners;
use crate::race::note_run::Noted;
use crate::race::open_viewed_replay::{Opened, open_viewed_replay, weigh_of};
use crate::race::owner::Race;
use rc2k_core::drive::replay_frames::PLAYING;
use rc2k_core::menu::flow::RaceKind;
use rc2k_core::mods::race_uses::Uses;
use rc2k_core::mods::record::{BuiltCourse, ModRecord, REPLAY, Weigh};
use rc2k_core::race::replay_v2::{CARS_AT, CarEntry, HEAD_CARS, STEPS};
use rc2k_core::race::replays_together::{
    Run, RunCar, cars_of_old, cars_to_take, course_problem, joined_mods, looks_shared,
    mods_problem, places, together,
};
use rc2k_core::race::viewer::GIVEN_FILE;

/// A replay to be watched with others.
pub struct Named {
    /// As the messages name it.
    pub said: String,
    pub path: Vec<u8>,
}

/// The game's clock between two steps, in milliseconds.
const STEP_MS: u32 = 1000 / STEPS as u32;

/// A run with what the race of its replay used.
struct Played {
    run: Run,
    uses: Uses,
    course: BuiltCourse,
}

/// The replays `named` made into one (`race::replay_path::together_file`), which the viewer then
/// opens as its given file. `Err` within: why they cannot be watched together, naming the replay.
pub fn make_together(
    race: &'static Race,
    o: Owners<'static>,
    named: &[Named],
) -> Result<Result<(), String>, Refused> {
    let mut played: Vec<Played> = Vec::new();
    for replay in named {
        let first = played.first().map(|p| &p.run);
        match play_one(race, o, replay, first)? {
            Ok(run) => played.push(run),
            Err(why) => return Ok(Err(format!("{}: {why}", replay.said))),
        }
    }
    let mods = match mods_together(&played)? {
        Ok(mods) => mods,
        Err(why) => return Ok(Err(why)),
    };
    let runs: Vec<Run> = played.into_iter().map(|p| p.run).collect();
    Ok(write_together(race, &runs, mods))
}

/// The file made of `runs`, written and named to the viewer.
fn write_together(race: &Race, runs: &[Run], mods: Vec<ModRecord>) -> Result<(), String> {
    let log = |text: &str| crate::program_log::log(&format!("replays together: {text}"));
    let taken: Vec<Vec<usize>> = runs
        .iter()
        .map(|r| r.cars.iter().map(|c| c.number).collect())
        .collect();
    let places = places(&taken)?;
    let left_out = taken.iter().map(Vec::len).sum::<usize>() - places.len();
    if left_out != 0 {
        log(&format!(
            "{left_out} cars of split screens are left out: there is no room for them"
        ));
    }
    let looks = looks_shared(&mods, runs);
    if !looks.is_empty() {
        log(&format!(
            "every car is shown with the looks of all the replays' mods: {}",
            looks.join(", ")
        ));
    }
    let made = together(runs, &places, mods)?;
    let path = crate::race::replay_path::together_file();
    crate::files::write_file::write_whole_atomic(&crate::files::host_path(&path), &made.file)
        .map_err(|e| {
            let path = crate::files::ansi_text(&path);
            format!("the replay of them all cannot be written ({path}): {e}")
        })?;
    if made.coarser != 0 {
        log(&format!(
            "in {} s the cars' turning and speeds are kept coarser, for room; their places are whole",
            made.coarser
        ));
    }
    log(&format!(
        "{} cars; the light, the weather and the random numbers are those of {}",
        places.len(),
        runs[0].said
    ));
    race.replay.give_file(path);
    Ok(())
}

/// One replay opened, loaded and played through unseen, when its race is on the course of the
/// `first` one's. `Err` within: why it cannot be.
fn play_one(
    race: &'static Race,
    o: Owners<'static>,
    replay: &Named,
    first: Option<&Run>,
) -> Result<Result<Played, String>, Refused> {
    let guarded = crate::race::dialogs::guarded(|| {
        play_opened(race, o, replay, first).map_err(|why| match why {
            // Any refusal while a replay plays is its file's, as in the viewer.
            Refused::BadInput(crate::errors::BadInput(reason)) => {
                crate::errors::Recover(reason).into()
            }
            other => other,
        })
    });
    // However the play ended, nothing of it is left on.
    *race.replay.noted_mut() = None;
    o.system.session.picture_clock.stop();
    crate::platform::sound::set_silent_for_video(false);
    super::end(race, o)?;
    match guarded {
        Ok(played) => played,
        Err(reason) => Ok(Err(reason.to_string())),
    }
}

fn play_opened(
    race: &'static Race,
    o: Owners<'static>,
    replay: &Named,
    first: Option<&Run>,
) -> Result<Result<Played, String>, Refused> {
    race.replay.give_file(replay.path.clone());
    {
        let mut file = race.shared.replay_file_mut();
        file.viewer_mode = super::Mode::Saved as u32;
        file.viewer_slot = Some(GIVEN_FILE);
        file.viewer_stopped = true;
    }
    match open_viewed_replay(race, o.system, GIVEN_FILE)? {
        Opened::Yes => {}
        Opened::Missing => return Ok(Err("it was not opened".into())),
        Opened::Damaged => return Ok(Err("it is damaged".into())),
        Opened::Refused(why) => return Ok(Err(why)),
    }
    race.viewer_buffers_mut().camera_edit = 0;
    race.replay.replay_view().last_race_viewed.set(false);
    super::load_stage::viewer_load_stage(race, o)?;
    let header = race.shared.replays().header.read().to_vec();
    let stage_word = race.shared.replays().header.get_u32(CARS_AT);
    let weighing = weigh_of(race, stage_word);
    let mut run = Run {
        said: replay.said.clone(),
        header,
        ext: race.replay.v2().lock().ext.clone(),
        mods: crate::mods::in_force_for(&weighing.made_with, weighing.weigh()),
        direction: race.shared.vars().direction,
        parts: Vec::new(),
        cars: Vec::new(),
    };
    if let Some(why) = first.and_then(|first| course_problem(first, &run)) {
        return Ok(Err(why));
    }
    let entries = entries(race);
    let taken = cars_to_take(&entries);
    if taken.is_empty() {
        return Ok(Err("it has no player's car".into()));
    }
    let started = std::time::Instant::now();
    let noted = match play_unseen(race, o, &taken)? {
        Ok(noted) => noted,
        Err(why) => return Ok(Err(why)),
    };
    crate::program_log::log(&format!(
        "replays together: {}: {} s of its race played in {} ms",
        replay.said,
        noted.parts.len(),
        started.elapsed().as_millis()
    ));
    run.parts = noted.parts;
    run.cars = noted
        .cars
        .into_iter()
        .map(|car| RunCar {
            entry: entries[car.number].clone(),
            number: car.number,
            race_number: car.race_number,
            seconds: car.seconds,
            last: car.last,
        })
        .collect();
    Ok(Ok(Played {
        run,
        uses: weighing.uses,
        course: weighing.course,
    }))
}

/// The open replay's cars: its own list, or for one of the first format what its header and its
/// first block say.
fn entries(race: &Race) -> Vec<CarEntry> {
    if let Some(ext) = race.replay.v2().lock().ext.as_ref() {
        return ext.cars.clone();
    }
    let work = race.replay_work();
    let kinds = [
        work.header_kind_0,
        work.header_kind_1,
        work.header_kind_2,
        work.header_kind_3,
    ];
    let cars = (work.header_cars as usize).clamp(1, HEAD_CARS);
    let network = work.header_mode == RaceKind::SingleRally.word()
        && work.header_players == 1
        && work.header_cars > 1;
    // The layout byte of the first block: 1 shows the second car alone.
    let [_, layout, ..] = race.viewer_buffers().block[1].to_le_bytes();
    let players = work.header_players as usize;
    drop(work);
    let driver = crate::race::replay::sealed_player(race);
    cars_of_old(&kinds[..cars], players, network, layout == 1, &driver)
}

/// The open replay, its stage loaded, played from its start to its end with nothing drawn or
/// heard, one step after another as fast as they go, on a clock of its own; the runs of the cars
/// `taken` noted. `Err` within: why they cannot be laid beside another's.
fn play_unseen(
    race: &'static Race,
    o: Owners<'static>,
    taken: &[usize],
) -> Result<Result<Noted, String>, Refused> {
    let clock = &o.system.session.picture_clock;
    let view = race.replay.replay_view();
    let blocks = race.shared.replay_file().index.block_count;
    crate::platform::sound::set_silent_for_video(true);
    clock.start(crate::clock::tick_count::tick_count(clock));
    view.play_end.set(Some(blocks));
    race.shared.replay_file_mut().viewer_stopped = false;
    if crate::drive::read_replay_frame::read_replay_frame(race, o.system, 0, 0)? {
        return Ok(Err("its first block does not read".into()));
    }
    crate::race::race_init::set_replay_play_messages(race, 0)?;
    crate::race::stage_prefs::init_skidmarks(race)?;
    race.course.set_replay_mode(PLAYING);
    crate::drive::race_parts::restart_clock(race, clock);
    let scene_clock = race.shared.run().scene_clock;
    race.shared.run_mut().race_clock_base = scene_clock;
    *race.replay.noted_mut() = Some(Noted::of(taken));
    while view.replay_block.get() < blocks {
        // The window is answered once a second of the race: it may be closed meanwhile.
        if view.replay_frame.get() == 0 {
            crate::drive::race_parts::input_update(o);
            if o.system.session.flags.quitting.is_set() {
                crate::standalone::leave_on_close(o);
            }
        }
        clock.advance(STEP_MS);
        crate::drive::race_clock_tick::race_clock_tick(&race.shared, clock);
        crate::drive::race_tick::race_tick(o, race)?;
        let problem = race
            .replay
            .noted_mut()
            .as_mut()
            .and_then(|n| n.problem.take());
        if let Some(why) = problem {
            return Ok(Err(why));
        }
    }
    let sounds = crate::race::race_end::SoundVars::game(o.sound);
    crate::race::race_end::reset_race_sounds(&sounds, o)?;
    race.replay
        .noted_mut()
        .take()
        .map(Ok)
        .ok_or_else(|| crate::errors::BadInput("a replay's runs that were not noted").into())
}

/// The mods all the replays are watched with. `Err` within: why they cannot be in force together,
/// or would make one of the races another one.
fn mods_together(played: &[Played]) -> Result<Result<Vec<ModRecord>, String>, Refused> {
    let made_with: Vec<(&str, &[ModRecord])> = played
        .iter()
        .map(|p| (p.run.said.as_str(), &p.run.mods[..]))
        .collect();
    let mods = match joined_mods(&made_with) {
        Ok(mods) => mods,
        Err(why) => return Ok(Err(why)),
    };
    let Some(first) = played.first().filter(|_| !mods.is_empty()) else {
        return Ok(Ok(mods));
    };
    let weigh = Weigh::Race {
        uses: &first.uses,
        needed_only: true,
        course: first.course,
    };
    if let Some(why) = crate::mods::refusal(&mods, weigh, REPLAY) {
        return Ok(Err(why));
    }
    crate::mods::enter_race(&mods, weigh)?;
    let problem = played.iter().find_map(|p| {
        let reached_by = crate::mods::reaching_records(&p.uses);
        mods_problem(&p.run.said, &p.run.mods, &reached_by)
    });
    crate::mods::leave_race()?;
    Ok(problem.map_or(Ok(mods), Err))
}
