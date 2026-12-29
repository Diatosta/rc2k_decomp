//! A series of rallies a program started (`CourseRef::Series`), run on the game's own championship
//! flow (`rc2k_core::menu::championship::run_series`): each section of the flow is a rally of the
//! series, made of its stages (`made_rally`) when the section begins, with its services where the
//! series puts them; the drivers are the game's own, of the series' classes; the points are the
//! series' table; the welcomes show the mod's pictures; the championship tables head each rally's
//! column with its logo. Where the game's championship would save, the program is given the
//! state to keep (`series.progress`), which it gives back to go on another day.

use crate::errors::{BadInput, Refused};
use crate::game_data::drivers_store::IN_EVENT;
use crate::menu::standings::player;
use crate::owners::Owners;
use rc2k_core::gfx::big_picture::{BigPicture, decode_png_unkeyed};
use rc2k_core::menu::player::NOT_NUMBERED;
use rc2k_core::programs::race_setup::{
    ClassMask, MadeRally, SeriesPlan, series_section, stages_before,
};
use rc2k_core::screens::championship_table::{RoundHead, round_head_box};
use rc2k_program::event::Event;
use rc2k_program::limits::{MAX_MENU_PICTURE_FILE_BYTES, MAX_SERIES_STATE_BYTES};
use rc2k_program::results::{
    ChampionshipResults, Outcome, RallyFinishedIn, SeriesPlayer, SeriesProgressIn,
};
use std::sync::{Arc, Mutex};

fn log(text: &str) {
    crate::program_log::log(&format!("mods: series: {text}"));
}

/// The series that runs.
struct Running {
    /// The mod whose program started it, and the mod's name.
    owner: String,
    mod_name: String,
    token: u64,
    plan: SeriesPlan,
    /// The section whose rally's end the program was told of last.
    told: Option<u32>,
    /// Whether the series reached the end of its last rally.
    finished: bool,
    /// The mod's pictures, read when the series began: the series' welcome, then each rally's
    /// welcome picture and logo.
    welcome: Option<Arc<BigPicture>>,
    pictures: Vec<RallyPictures>,
    /// The mod's speeches, checked when the series began, as stream keys: the series' welcome's,
    /// then each rally's.
    welcome_speech: Option<u32>,
    speeches: Vec<Option<u32>>,
}

/// A rally's welcome picture and its logo, read.
type RallyPictures = (Option<Arc<BigPicture>>, Option<Arc<BigPicture>>);

static RUNNING: Mutex<Option<Running>> = Mutex::new(None);

fn running() -> std::sync::MutexGuard<'static, Option<Running>> {
    RUNNING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The mod `mod_id`'s picture `file`, read and decoded. Refused in words: no such file, or one
/// that is no PNG of a size the menus take.
fn read_picture(mod_id: &str, file: &str) -> Result<Arc<BigPicture>, String> {
    let bytes = crate::mods::own_file(mod_id, file, MAX_MENU_PICTURE_FILE_BYTES)?
        .ok_or_else(|| format!("the picture {file} is not in the mod"))?;
    let picture = decode_png_unkeyed(&bytes).map_err(|e| format!("the picture {file}: {}", e.0))?;
    let most = rc2k_program::limits::MAX_MENU_PICTURE_SIDE;
    if picture.width == 0 || picture.height == 0 || picture.width > most || picture.height > most {
        return Err(format!(
            "the picture {file} is {} by {} pixels (at most {most} a side)",
            picture.width, picture.height
        ));
    }
    Ok(Arc::new(picture))
}

/// The pictures `plan` names, read: the welcome, and each rally's picture and logo. Refused in
/// words with the first that cannot be read.
type Pictures = (Option<Arc<BigPicture>>, Vec<RallyPictures>);

fn read_pictures(mod_id: &str, plan: &SeriesPlan) -> Result<Pictures, String> {
    let read = |file: &Option<String>| {
        file.as_deref()
            .map(|file| read_picture(mod_id, file))
            .transpose()
    };
    let welcome = read(&plan.welcome)?;
    let mut rallies = Vec::new();
    for rally in &plan.rallies {
        rallies.push((read(&rally.picture)?, read(&rally.logo)?));
    }
    Ok((welcome, rallies))
}

/// The game's own saved game the state `state` holds (its original's bytes), or why it is none.
fn saved_game_of(state: &[u8]) -> Result<Vec<u8>, String> {
    let own = miniz_oxide::inflate::decompress_to_vec_with_limit(state, 1 << 16)
        .map_err(|_| "the series' state does not unpack: it is not one the game made".to_owned())?;
    let save = rc2k_core::saves::own_savegame::OwnSave::parse(&own)
        .ok_or("the series' state is not a saved game of the game's")?;
    Ok(save.to_original())
}

/// The series of `plan` begins, started by the program of mod `owner` (named `mod_name`) with
/// the token `token`: its pictures are read, and its state to go on from is checked. Refused in
/// words (the program is told the race is refused): a picture that cannot be read, a state the
/// game did not make.
pub(crate) fn begin(
    owner: &str,
    mod_name: &str,
    token: u64,
    plan: &SeriesPlan,
) -> Result<(), String> {
    let (welcome, pictures) = read_pictures(owner, plan)?;
    let speech = |file: &Option<String>| {
        file.as_deref()
            .map(|file| super::speech::key_of(owner, file))
            .transpose()
    };
    let welcome_speech = speech(&plan.welcome_speech)?;
    let speeches = plan
        .rallies
        .iter()
        .map(|rally| speech(&rally.speech))
        .collect::<Result<Vec<_>, _>>()?;
    if let Some(state) = &plan.resume {
        saved_game_of(state)?;
    }
    *running() = Some(Running {
        owner: owner.to_owned(),
        mod_name: mod_name.to_owned(),
        token,
        plan: plan.clone(),
        told: None,
        finished: false,
        welcome,
        pictures,
        welcome_speech,
        speeches,
    });
    log(&format!(
        "{owner}: a series of {} rallies begins ({})",
        plan.rallies.len(),
        if plan.resume.is_some() {
            "going on from a kept state"
        } else {
            "from its start"
        }
    ));
    Ok(())
}

/// The series is over: nothing of it stays.
pub(crate) fn end() {
    *running() = None;
}

/// Whether a series runs.
pub(crate) fn runs() -> bool {
    running().is_some()
}

/// The points by place of the series that runs.
pub(crate) fn points() -> Option<Vec<u32>> {
    Some(running().as_ref()?.plan.points.clone())
}

/// The classes of drivers the series that runs ranks.
pub(crate) fn classes() -> Option<ClassMask> {
    Some(running().as_ref()?.plan.classes)
}

/// Whether the series that runs has a welcome picture; none: no series runs.
pub(crate) fn has_welcome() -> Option<bool> {
    Some(running().as_ref()?.welcome.is_some())
}

/// Whether the rally of section `section` has a welcome picture; none: no series runs.
pub(crate) fn rally_has_picture(section: u32) -> Option<bool> {
    let guard = running();
    let series = guard.as_ref()?;
    Some(
        series
            .pictures
            .get(section as usize)
            .is_some_and(|(picture, _)| picture.is_some()),
    )
}

/// The mod of the series that runs and the table of best scores it keeps; none: no series runs,
/// or it keeps none. With it, whether the series races more than one class.
pub(crate) fn best_scores() -> Option<(String, rc2k_program::action::SeriesScores, bool)> {
    let guard = running();
    let series = guard.as_ref()?;
    let scores = series.plan.best_scores.clone()?;
    let classes = (0..4).filter(|&c| series.plan.classes.has(c)).count();
    Some((series.owner.clone(), scores, classes > 1))
}

/// The stream key of the series' welcome speech; none: no series runs, or its welcome is silent.
pub(crate) fn welcome_speech() -> Option<u32> {
    running().as_ref()?.welcome_speech
}

/// The stream key of the speech of the rally of section `section`; none: no series runs, or the
/// rally's welcome is silent.
pub(crate) fn rally_speech(section: u32) -> Option<u32> {
    *running().as_ref()?.speeches.get(section as usize)?
}

/// The series' welcome picture laid over the whole screen of the picture loaded (under the
/// title bar the overlay then puts on).
pub(crate) fn lay_welcome(gfx: &crate::gfx::owner::Gfx) -> Result<(), Refused> {
    let picture = running().as_ref().and_then(|s| s.welcome.clone());
    lay_screen(gfx, picture)
}

/// The welcome picture of the rally of section `section`, laid as `lay_welcome` lays the series'.
pub(crate) fn lay_rally_picture(gfx: &crate::gfx::owner::Gfx, section: u32) -> Result<(), Refused> {
    let picture = running()
        .as_ref()
        .and_then(|s| s.pictures.get(section as usize)?.0.clone());
    lay_screen(gfx, picture)
}

/// The whole screen the menus draw on, 800 by 600.
const SCREEN: (u32, u32, u32, u32) = (0, 0, 800, 600);

fn lay_screen(
    gfx: &crate::gfx::owner::Gfx,
    picture: Option<Arc<BigPicture>>,
) -> Result<(), Refused> {
    match picture {
        Some(picture) => crate::menu::page_pictures::lay_box(gfx, &picture, SCREEN),
        None => Ok(()),
    }
}

/// The game's finish scene (the place of the game's rally whose ramp it is) for the end of the
/// series' rally of section `section`: the one the rally names, or the one of its own place. None:
/// no series runs.
pub(crate) fn finish_scene(section: u32) -> Option<u32> {
    let guard = running();
    let series = guard.as_ref()?;
    let named = series
        .plan
        .rallies
        .get(section as usize)
        .and_then(|rally| rally.finish_scene);
    Some(named.map_or(section, u32::from))
}

/// The heads of the championship tables' columns while a series runs: none drawn by the game
/// (each rally's logo is laid in the background, `lay_round_heads`). None: no series runs.
pub(crate) fn round_heads() -> Option<[RoundHead; 6]> {
    runs().then_some([RoundHead::Laid; 6])
}

/// Each rally's logo laid in its column's head of the championship tables' background.
pub(crate) fn lay_round_heads(gfx: &crate::gfx::owner::Gfx) -> Result<(), Refused> {
    let logos: Vec<Option<Arc<BigPicture>>> = match running().as_ref() {
        Some(series) => series
            .pictures
            .iter()
            .map(|(_, logo)| logo.clone())
            .collect(),
        None => return Ok(()),
    };
    for (n, logo) in (0u32..).zip(logos) {
        if let Some(logo) = logo {
            crate::menu::page_pictures::lay_box(gfx, &logo, round_head_box(n))?;
        }
    }
    Ok(())
}

/// The section about to run gets its rally of the series: the rally made of its stages takes the
/// place of the one before, its run is the section's records (its welcome, its services with the
/// series' times, its stages, and its end), and the whole rally's counts begin again, or go on
/// from the stages behind the record the event stands at in a series that goes on.
pub(crate) fn section(o: Owners<'static>) -> Result<(), Refused> {
    let section = o.menus.screens.event.read().section;
    let (owner, rally, last) = {
        let guard = running();
        let series = guard
            .as_ref()
            .ok_or(BadInput("a series' section with no series"))?;
        let rally = series
            .plan
            .rallies
            .get(section as usize)
            .ok_or(BadInput("a series' section past its rallies"))?
            .clone();
        (
            series.owner.clone(),
            rally,
            section as usize + 1 == series.plan.rallies.len(),
        )
    };
    let table = super::race_setup::rally_of_mod()
        .ok_or(BadInput("a series with no made rally's place"))? as u32;
    let made = MadeRally {
        table,
        stages: rally.stages(),
        course: None,
    };
    super::made_rally::remove(o);
    if let Err(why) = super::made_rally::install(o, &owner, &rally.name, &made) {
        log(&format!(
            "{owner}: the rally {} cannot be made: {why}",
            section + 1
        ));
        return Err(BadInput("a series' rally could not be made").into());
    }
    let slots = series_section(&rally.legs);
    o.system
        .records()
        .stage_tables()
        .set_series_run(section as usize, &slots, last)?;
    let index = o.menus.screens.event.read().stage_in_section;
    super::race_setup::series_rally(made, stages_before(&slots, index));
    log(&format!(
        "{owner}: rally {} of the series, {:?}",
        section + 1,
        rally.name
    ));
    Ok(())
}

/// The drivers the series ranks: the game's drivers of its classes that are still in the event.
fn ranked_totals(o: Owners<'static>, classes: ClassMask) -> Vec<u32> {
    o.data
        .cars
        .drivers
        .read()
        .drivers
        .iter()
        .take_while(|d| d.name_entry != crate::game_data::drivers_store::END)
        .filter(|d| classes.has(d.class) && d.in_event == IN_EVENT)
        .map(|d| d.total)
        .collect()
}

/// A rally of the series is over (its last stage run, or left): the program is told how it went
/// for the player (`rally.finished`, its place by the rally's total among the drivers the series
/// ranks), once for each rally.
pub(crate) fn rally_over(o: Owners<'static>) {
    let section = o.menus.screens.event.read().section;
    let (classes, last) = {
        let mut guard = running();
        let Some(series) = guard.as_mut() else {
            return;
        };
        if series.told == Some(section) {
            return;
        }
        series.told = Some(section);
        (
            series.plan.classes,
            section as usize + 1 == series.plan.rallies.len(),
        )
    };
    let total = player(&o.data.slots, 0).get().total;
    let totals = ranked_totals(o, classes);
    super::race_events::program_rally_ended(o, total, &totals);
    if last && let Some(series) = running().as_mut() {
        series.finished = true;
    }
}

/// The series is over, finished or left: a rally that ran and was not told is told first, then
/// the program is told the series' end (`rally.finished` with the players' rows of its final
/// standings); then nothing of the series stays.
pub(crate) fn over(o: Owners<'static>) {
    let left_in_a_rally = {
        let guard = running();
        let Some(series) = guard.as_ref() else {
            return;
        };
        let section = o.menus.screens.event.read().section;
        series.told != Some(section) && super::race_setup::rally_was_driven()
    };
    if left_in_a_rally {
        rally_over(o);
    }
    let Some((owner, token, finished)) = running()
        .as_ref()
        .map(|s| (s.owner.clone(), s.token, s.finished))
    else {
        return;
    };
    let players = super::game_tables::player_standings(o).unwrap_or_default();
    let outcome = if finished {
        Outcome::Finished
    } else {
        Outcome::Quit
    };
    match RallyFinishedIn::Championship(ChampionshipResults::new(token, outcome, players)).block() {
        Ok(input) => {
            let answer = super::race_events::ask_owner(o, Event::RallyFinished, &owner, &input);
            notice_of(&owner, Event::RallyFinished, answer);
            super::race_events::tell_the_others(o, Event::RallyFinished, &owner, &input);
        }
        Err(e) => log(&format!("the series' end cannot be told: {e}")),
    }
    log(&format!("{owner}: the series is over ({outcome:?})"));
    end();
}

/// The owner's answer to an event shown as a notice (a message, a page to show later).
fn notice_of(owner: &str, event: Event, answer: super::interface::CallResult) {
    use rc2k_core::programs::interface::reply::Decoded;
    if let super::interface::CallResult::Reply(Decoded::Action(action)) = answer {
        let name = running()
            .as_ref()
            .map_or_else(|| owner.to_owned(), |s| s.mod_name.clone());
        super::race_events::show_notice(owner, &name, event, action);
    }
}

/// A player's place in the overall table of the series by its overall points `points`: one
/// more than the drivers the series ranks and the other players (`others`, their overall points)
/// with more points.
fn overall_place(o: Owners<'static>, classes: ClassMask, points: u32, others: &[u32]) -> u32 {
    let drivers = o.data.cars.drivers.read();
    let ahead = drivers
        .drivers
        .iter()
        .take_while(|d| d.name_entry != crate::game_data::drivers_store::END)
        .filter(|d| classes.has(d.class) && d.results[6] > points && d.results[6] != u32::MAX)
        .count()
        + others.iter().filter(|&&other| other > points).count();
    1 + ahead as u32
}

/// The game's own name of player `n` (its letters, ended by a nought), and the length before the
/// nought.
pub(crate) fn name_bytes_of(
    o: Owners<'static>,
    n: u32,
) -> ([u8; crate::game_data::player_names::NAME_LEN], usize) {
    let bytes = crate::game_data::player_names::name_of(&player(&o.data.slots, n).get())
        .ok()
        .map(|name| crate::game_data::player_names::name_bytes(&o.data.slots, name))
        .unwrap_or([0; crate::game_data::player_names::NAME_LEN]);
    let length = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    (bytes, length)
}

/// Each player of the series that runs, the first player first, with how the player stands:
/// the car, the flag and the places over the rally of the player's own record, and the points of
/// the player's row of the standings and the places by them. A place is 0 while no points
/// are given yet (before the end of the first rally, `scored` false).
fn series_players(o: Owners<'static>, classes: ClassMask, scored: bool) -> Vec<SeriesPlayer> {
    let count = o.menus.screens.event.read().player_count;
    let mut rows = super::game_tables::numbered_player_standings(o).unwrap_or_default();
    rows.sort_by_key(|(n, _)| *n);
    let points = |value: u32| if value == u32::MAX { 0 } else { value };
    let overall: Vec<(u32, u32)> = rows
        .iter()
        .map(|(n, r)| (*n, points(r.overall[6])))
        .collect();
    (0..count.min(rc2k_program::limits::MAX_PLAYERS as u32))
        .map(|k| {
            let (bytes, length) = name_bytes_of(o, k);
            let record = player(&o.data.slots, k).get();
            // The car of the player's own record: the standings have no row for the player
            // before the first rally's end.
            let mut player = SeriesPlayer::new(
                rc2k_core::strings::letters::text_of(&bytes[..length]),
                super::game_tables::car_id_of(o, record.car_number),
            );
            // The player's own record: the flag, and the places over the rally (none before its
            // first results).
            player.nation = u8::try_from(record.nationality).unwrap_or(0);
            let place = |n: u32| if n == NOT_NUMBERED { 0 } else { n };
            player.rally_class_place = place(record.number_standings_a);
            player.rally_overall_place = place(record.number_all_a);
            if let Some((_, row)) = rows.iter().find(|(n, _)| *n == k + 1) {
                player.class_points = points(row.stages[6]);
                player.overall_points = points(row.overall[6]);
                if scored {
                    player.class_place = row.position;
                    let others: Vec<u32> = overall
                        .iter()
                        .filter(|(n, _)| *n != k + 1)
                        .map(|(_, p)| *p)
                        .collect();
                    player.overall_place =
                        overall_place(o, classes, player.overall_points, &others);
                }
            }
            player
        })
        .collect()
}

/// Where the game's championship would save: the state of the series now is made as the game
/// makes a saved game, packed, and given to the program that started the series
/// (`series.progress`), with where the series stands, its players and whether the player
/// `asked` for it (the review's save item). Nothing happens when no series runs.
pub(crate) fn save_progress(o: Owners<'static>, asked: bool) -> Result<(), Refused> {
    let Some((owner, token, rallies, classes, split_screen)) = running().as_ref().map(|s| {
        (
            s.owner.clone(),
            s.token,
            s.plan.rallies.len(),
            s.plan.classes,
            s.plan.split_screen,
        )
    }) else {
        return Ok(());
    };
    let saves = o.saves;
    // The saved game's slot name is the first player's name.
    let (name_bytes, length) = name_bytes_of(o, 0);
    let mut slot_name = [0u8; crate::saves::owner::SLOT_NAME_LEN];
    for (to, from) in slot_name.iter_mut().zip(&name_bytes[..length]) {
        *to = *from;
    }
    let stamp = crate::clock::packed_local_time::packed_local_time();
    crate::saves::write_savegame_slot::build_file(o.menus, saves, &slot_name, stamp, o.data)?;
    // The load page's preview holds a slot's file in the buffer this has just used.
    saves.savegame_preview.shown_slot.set(None);
    let original =
        saves.save_games.file.read()[..crate::saves::write_savegame_slot::FILE_LEN].to_vec();
    let mut own = rc2k_core::saves::own_savegame::OwnSave::from_original(&original)
        .ok_or(BadInput("a saved game without its head"))?;
    own.mods = crate::mods::records();
    let state = miniz_oxide::deflate::compress_to_vec(&own.to_bytes(), 9);
    if state.len() > MAX_SERIES_STATE_BYTES {
        log(&format!(
            "{owner}: the state is {} bytes, more than a program keeps: not given",
            state.len()
        ));
        return Ok(());
    }
    let section = o.menus.screens.event.read().section;
    // At a rally's end (the next record is the next rally's welcome, or the series' end) the
    // series goes on with the next one.
    let at_end = matches!(
        crate::menu::next_record_kind::next_record_kind(o.menus, o.system)?,
        rc2k_core::menu::championship::SECTION_END
            | rc2k_core::menu::championship::WELCOME
            | rc2k_core::menu::championship::THE_END
    );
    let (rally, stages_done) = if at_end {
        (section + 2, 0)
    } else {
        (section + 1, super::race_setup::rally_stages_started())
    };
    let mut progress = SeriesProgressIn::new(
        token,
        u8::try_from(rally.min(rallies as u32)).unwrap_or(u8::MAX),
        u8::try_from(rallies).unwrap_or(u8::MAX),
    );
    progress.stages_done = u8::try_from(stages_done).unwrap_or(u8::MAX);
    progress.asked = asked;
    // No points are given before the end of the first rally.
    progress.players = series_players(o, classes, section > 0 || at_end);
    progress.split_screen = split_screen;
    progress.state = state;
    let (year, month, day, hour, minute) = rc2k_core::system::time::unpack(stamp);
    progress.kept = rc2k_program::results::Stamp::new(
        year,
        u8::try_from(month).unwrap_or(0),
        u8::try_from(day).unwrap_or(0),
        u8::try_from(hour).unwrap_or(0),
        u8::try_from(minute).unwrap_or(0),
    );
    match progress.block() {
        Ok(input) => {
            let answer = super::race_events::ask_owner(o, Event::SeriesProgress, &owner, &input);
            notice_of(&owner, Event::SeriesProgress, answer);
            log(&format!(
                "{owner}: the state at rally {rally}, {stages_done} stages done, {} players, given ({} bytes)",
                progress.players.len(),
                progress.state.len()
            ));
        }
        Err(e) => log(&format!("the series' progress cannot be told: {e}")),
    }
    Ok(())
}

/// A series that goes on from a kept state: the state is put back as the load screen puts a saved
/// game back (the section it was saved in made first, which the game reads as it is put back), and
/// the flow then goes on from it. Nothing happens for a series from its start. Refused in words: a
/// state the game cannot put back.
pub(crate) fn resume(o: Owners<'static>) -> Result<Result<(), String>, Refused> {
    let Some((state, rallies)) = running()
        .as_ref()
        .and_then(|s| Some((s.plan.resume.clone()?, s.plan.rallies.len())))
    else {
        return Ok(Ok(()));
    };
    let original = match saved_game_of(&state) {
        Ok(original) => original,
        Err(why) => return Ok(Err(why)),
    };
    let file = &o.saves.save_games.file;
    file.write_at(0, &original, "a series' saved game")?;
    // The players were set up by the start's car choices; the state's must be as many, racing
    // the same way (taking turns or on one split screen).
    let (kept, kept_kind) = (
        crate::menu::load_savegame::saved_player_count(o)?,
        crate::menu::load_savegame::saved_event_kind(o)?,
    );
    let (given, given_kind) = {
        let event = o.menus.screens.event.read();
        (event.player_count, event.event_kind)
    };
    let split = given_kind.split_players(given).is_some();
    if let Some(why) =
        rc2k_core::programs::race_setup::resume_problem(kept, kept_kind, given, split)
    {
        return Ok(Err(why));
    }
    let saved = crate::menu::load_savegame::saved_section(o)?;
    if saved as usize >= rallies {
        return Ok(Err(format!(
            "the state was saved in rally {}, past the series' {rallies}",
            saved + 1
        )));
    }
    o.menus.screens.event.write().section = saved;
    section(o)?;
    use crate::menu::load_savegame::{PutBack, put_back};
    Ok(match put_back(o)? {
        PutBack::Runs => Ok(()),
        PutBack::Over => Err("the state is of a series that is over".to_owned()),
        PutBack::Damaged(why) => Err(format!("the state cannot be put back: {why}")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_state_the_game_did_not_make_is_refused_in_words() {
        assert!(saved_game_of(b"not a state").is_err());
        let packed = miniz_oxide::deflate::compress_to_vec(b"RC2S but not a save", 9);
        assert!(saved_game_of(&packed).is_err());
    }
}
