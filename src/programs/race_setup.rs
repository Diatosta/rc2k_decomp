//! The race a program started and what it asks of its cars (`rc2k_core::programs::race_setup`):
//! the description waits here from the pick until the race that is made of it starts, then it
//! is the race's own: the boosts the physics reads for each car, the field the race ranks against,
//! the token the events carry. A replay brings its boosts with it (`replay_opened`), so a replay
//! plays as the race did whether or not any program is there. A car's durability is one of its
//! boosts, read by the damage step (`durability`). The look and the rain or snow a program gives
//! its race (read by `race::given_look`) are the race's too, and a replay's: the race's sections
//! take them (`conditions`).
//!
//! The set-ups are written on the players' records once the event has set its own
//! (`install_race_setups` just before a single race, `event_begun` each time a rally's event is
//! begun before its first stage, so before its first service); the start states are applied by `race::single_rally` as the player's record is taken
//! into the race; the boosts here, as the car's figures are loaded each step (`boost_car`).

use crate::game_data::players_store::PlayerSlots;
use crate::physics::tables_store::PhysicsTables;
use crate::race::given_look::{GivenLook, GivenStage};
use rc2k_core::programs::race_events::InRally;
use rc2k_core::programs::race_setup::{
    Boosts, FallRecord, Field, PlayRecord, RaceSetup, SETUP_FIELDS, kept_out_of_records,
    rival_times,
};
use rc2k_core::race::replay_v2::Rival;
use rc2k_program::limits::DAMAGE_GAUGES;
use rc2k_program::results::Outcome;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// A race asked for by a program, waiting for the menus to start it.
struct Pending {
    setup: RaceSetup,
    /// The look the description asks for, read.
    look: Option<GivenLook>,
    /// The mod whose program asked for the race.
    owner: String,
}

/// A whole rally a program asked for, run on the championship's flow: its description stays from
/// the pick to the rally's end, each of its stages being a race made of it.
struct Rally {
    setup: RaceSetup,
    /// The look every stage is run in, read.
    look: Option<GivenLook>,
    owner: String,
    /// The stages started so far. With several players taking turns, a stage is started once
    /// for all of them: by its first race.
    stage: u32,
    /// The stages of `stage` that were driven before the state the rally went on from was kept.
    before: u32,
    /// The player (0 for the first) of the last race started: a race of a player not after it
    /// is the next stage's first.
    race_player: Option<u32>,
    /// The stages the player finished.
    finished: u32,
    /// How the last stage ended for the player, and the gauges it left.
    last: Option<LastStage>,
    /// Whether every stage the player drove so far counts (`drive::pilot::counts`).
    counts: bool,
    /// The championship's drivers as they were before the field replaced them (the table's bytes)
    /// and the player's class as the car gave it.
    kept: Option<(Vec<u8>, u32)>,
}

impl Rally {
    /// The next rally of the series, in the place of this one: its made rally, its number of
    /// stages, and the counts of its stages started and finished, which go on from the `before`
    /// stages that a state kept inside the rally has behind it (0 for a rally from its start). A
    /// player who goes on with a rally finished every one of those.
    fn next_of_series(&mut self, made: rc2k_core::programs::race_setup::MadeRally, before: u32) {
        if let Some(plan) = self.setup.rally.as_mut() {
            plan.stages = made.stages.len() as u32;
        }
        self.setup.made = Some(made);
        self.stage = before;
        self.before = before;
        self.race_player = None;
        self.finished = before;
        self.last = None;
        self.counts = true;
    }
}

/// How the last stage of a rally ended for the player.
#[derive(Clone, Copy)]
pub(crate) struct LastStage {
    pub outcome: Outcome,
    /// Why it retired (`RETIRED_*`, 0 for none).
    pub retirement: u8,
    pub gauges: [u32; DAMAGE_GAUGES],
}

/// How far a rally has come.
pub(crate) struct RallyProgress {
    /// The stages the player finished.
    pub finished: u32,
    pub stages: u32,
    pub last: Option<LastStage>,
    /// Whether every stage the player drove so far counts.
    pub counts: bool,
}

/// What the race that runs now is made of.
struct Active {
    token: u64,
    /// The rally's stage this race is, and how many stages the rally has (both 0: no rally).
    in_rally: InRally,
    /// The mod whose program started the race; none for the game's own races and replays.
    owner: Option<String>,
    boosts: Vec<Boosts>,
    /// The look the race runs in, in place of the stage's own.
    look: Option<GivenLook>,
    /// The rain or snow it runs in, in place of the look's.
    fall: Option<FallRecord>,
    /// The rivals the race ranks against, when a program gave the field.
    rivals: Option<Vec<Rival>>,
    /// How many of the rows are the field's own.
    field_size: usize,
}

/// The description that waits, the race that runs and whether the last race was not the game's
/// own race of its rally.
#[derive(Default)]
struct State {
    pending: Option<Pending>,
    /// The whole rally that runs.
    rally: Option<Rally>,
    active: Option<Active>,
    /// Its times are not for the game's best times.
    apart: bool,
    /// The mod whose program started the last race driven, while the last race's replay is that
    /// race's (none for a race of the game's own, or once a saved replay took its place).
    last_driven: Option<String>,
}

static STATE: Mutex<State> = Mutex::new(State {
    pending: None,
    rally: None,
    active: None,
    apart: false,
    last_driven: None,
});
/// Whether any car of the race that runs has a boost (read every physics step, so it is the
/// only thing a plain race looks at).
static BOOSTED: AtomicBool = AtomicBool::new(false);

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What a race that starts takes of the program's description (once: later races of the same
/// menu flow are the player's own).
pub(crate) struct Started {
    pub setup: RaceSetup,
}

/// The look and the rain or snow a race runs in, in place of the stage's own: what its sections
/// take.
pub(crate) struct Conditions {
    /// The look's preferences (a stage's, `PREFS_SIZE` bytes); none: the course's own.
    pub look: Option<Arc<Vec<u8>>>,
    /// The fall; none: the look's own.
    pub fall: Option<rc2k_core::race::look::Fall>,
}

impl State {
    /// `stage` is the look and the rain or snow the stage's rally gives it, read: what a program's
    /// race does not give in place of the stage's own is the stage's.
    fn race_starting(
        &mut self,
        rivals: impl FnOnce(&Field) -> Result<Vec<Rival>, String>,
        stage: Option<GivenStage>,
        player: u32,
    ) -> Result<Option<Started>, String> {
        let (setup, look, owner, in_rally) = match (self.pending.take(), self.rally.as_mut()) {
            (Some(Pending { setup, look, owner }), _) => (setup, look, owner, InRally::default()),
            // A stage of the rally that runs: the description again, the start state of the
            // first stage only (the car goes on from the damage it has).
            (None, Some(rally)) => {
                // The players drive a stage in turn, in their order (one who sits out is passed
                // over): a player not after the last one begins the next stage.
                if rally.race_player.is_none_or(|last| player <= last) {
                    rally.stage += 1;
                }
                rally.race_player = Some(player);
                let mut setup = rally.setup.clone();
                if rally.stage > 1 {
                    for car in &mut setup.cars {
                        car.start.clear();
                    }
                }
                let stages = rally.setup.rally.map_or(0, |plan| plan.stages);
                let in_rally = InRally {
                    stage: u8::try_from(rally.stage).unwrap_or(u8::MAX),
                    stages: u8::try_from(stages).unwrap_or(u8::MAX),
                };
                (setup, rally.look.clone(), rally.owner.clone(), in_rally)
            }
            // The game's own race, in what its stage's rally gives it: no program has a part in
            // it. The look and the rain or snow are the rally's own, so its times count in the
            // rally's records (`kept_out_of_records`).
            (None, None) => {
                self.active = stage.map(|given| Active {
                    token: 0,
                    in_rally: InRally::default(),
                    owner: None,
                    boosts: Vec::new(),
                    look: given.look,
                    fall: given.fall,
                    rivals: None,
                    field_size: 0,
                });
                self.apart = kept_out_of_records(None);
                return Ok(None);
            }
        };
        let (look, fall) = match stage {
            Some(given) => (look.or(given.look), setup.conditions.fall.or(given.fall)),
            None => (look, setup.conditions.fall),
        };
        // A rally's stages rank against the standings the championship's flow made of its field
        // (the times each stage's results show); only a single race's field is made here.
        let rivals = match &setup.field {
            Some(field) if setup.rally.is_none() => Some(rivals(field)?),
            _ => None,
        };
        if let (Some(field), Some(rows)) = (&setup.field, &rivals) {
            crate::program_log::log(&format!(
                "mods: race {}: ranked against {} rivals of skill {}, the first's time {} cs",
                setup.token,
                field.cars.len(),
                field.skill,
                rows.first().map_or(0, |r| r.time)
            ));
        }
        // What the program asked decides; the stage's rally's look and fall do not.
        self.apart = kept_out_of_records(Some(&setup));
        self.active = Some(Active {
            token: setup.token,
            in_rally,
            owner: Some(owner),
            boosts: setup.cars.iter().map(|c| c.boosts).collect(),
            look,
            fall,
            field_size: setup.field.as_ref().map_or(0, |f| f.cars.len()),
            rivals,
        });
        Ok(Some(Started { setup }))
    }

    /// `look` is the record's look, read (`given_look::read_recorded`).
    fn replay_opened(&mut self, record: Option<&PlayRecord>, look: Option<GivenLook>) {
        self.active = match record {
            Some(record) if record.changes_play() => Some(Active {
                token: 0,
                in_rally: InRally::default(),
                field_size: 0,
                owner: None,
                boosts: record.boosts.clone(),
                look,
                fall: record.fall,
                rivals: None,
            }),
            _ => None,
        };
    }

    fn play_record(&self) -> Option<PlayRecord> {
        let active = self.active.as_ref()?;
        let record = PlayRecord {
            boosts: active.boosts.clone(),
            look: active.look.as_ref().map(|look| look.record.clone()),
            fall: active.fall,
        };
        record.changes_play().then_some(record)
    }

    fn conditions(&self) -> Option<Conditions> {
        let active = self.active.as_ref()?;
        (active.look.is_some() || active.fall.is_some()).then(|| Conditions {
            look: active.look.as_ref().map(|look| look.prefs.clone()),
            fall: active.fall.map(FallRecord::engine_fall),
        })
    }

    /// The conditions the program's race that waits, or its whole rally that runs, gives, if any.
    fn asked_conditions(&self) -> Option<Conditions> {
        let (look, fall) = match (&self.pending, &self.rally) {
            (Some(pending), _) => (&pending.look, pending.setup.conditions.fall),
            (None, Some(rally)) => (&rally.look, rally.setup.conditions.fall),
            (None, None) => return None,
        };
        (look.is_some() || fall.is_some()).then(|| Conditions {
            look: look.as_ref().map(|look| look.prefs.clone()),
            fall: fall.map(FallRecord::engine_fall),
        })
    }

    fn event_begun(&self, slots: &PlayerSlots) {
        if let Some(rally) = self.rally.as_ref().filter(|rally| rally.stage == 0) {
            install_setups(&rally.setup, slots);
        }
    }

    fn durability(&self, slot: usize) -> u16 {
        self.active
            .as_ref()
            .and_then(|a| a.boosts.get(slot))
            .map_or(Boosts::NEUTRAL.durability, |b| b.durability)
    }

    fn any_boost(&self) -> bool {
        self.active
            .as_ref()
            .is_some_and(|a| a.boosts.iter().any(|b| !b.is_neutral()))
    }
}

/// A program's race waits for the menus' own flow to start it, with its look read.
pub(crate) fn wait_for_start(setup: RaceSetup, look: Option<GivenLook>, owner: &str) {
    state().pending = Some(Pending {
        setup,
        look,
        owner: owner.to_string(),
    });
}

/// The set-up values `setup` gives its cars, written over what the event set on the players'
/// records (the first car is the first player's). A value not given is left as the event has it.
fn install_setups(setup: &RaceSetup, slots: &PlayerSlots) {
    for (n, car) in setup.cars.iter().enumerate() {
        let Some(record) = crate::game_data::player::player(slots, n as u32) else {
            continue;
        };
        if !car.setup.is_given() {
            continue;
        }
        record.update(|p| car.setup.install(p));
        crate::program_log::log(&format!(
            "mods: race {}: player {}'s set-up given {:?}, now {:?} (gear ratio, tyre, ride height, stiffness, brake balance, steering)",
            setup.token,
            n + 1,
            car.setup.0,
            SETUP_FIELDS.map(|field| field.get(record.get()))
        ));
    }
}

/// The set-up of the cars of the race that waits, if a program's does: written on the players'
/// records just before the race, after the event has set its own.
pub(crate) fn install_race_setups(slots: &PlayerSlots) {
    if let Some(pending) = state().pending.as_ref() {
        install_setups(&pending.setup, slots);
    }
}

/// An event has just been begun, which sets every player's car up (`menu::begin_event`): while a
/// program's whole rally has not started a stage, the set-up its description gives is written
/// over the event's own, so the rally's first service shows it and may change it. Once a stage
/// has started the car's set-up is the service's to change, and nothing is written.
pub(crate) fn event_begun(slots: &PlayerSlots) {
    state().event_begun(slots);
}

/// A whole rally waits for the championship's flow to run it: its stages are the races that
/// start from now until `end_rally`.
pub(crate) fn begin_rally(setup: RaceSetup, look: Option<GivenLook>, owner: &str) {
    state().rally = Some(Rally {
        setup,
        look,
        owner: owner.to_string(),
        stage: 0,
        before: 0,
        race_player: None,
        finished: 0,
        last: None,
        counts: true,
        kept: None,
    });
}

/// The next rally of the series that runs takes the place of the one before
/// (`Rally::next_of_series`).
pub(crate) fn series_rally(made: rc2k_core::programs::race_setup::MadeRally, before: u32) {
    if let Some(rally) = state().rally.as_mut() {
        rally.next_of_series(made, before);
    }
}

/// How many stages of the rally that runs have started.
pub(crate) fn rally_stages_started() -> u32 {
    state().rally.as_ref().map_or(0, |r| r.stage)
}

/// Whether a stage of the rally that runs has started since the rally began, or went on from a
/// kept state.
pub(crate) fn rally_was_driven() -> bool {
    state().rally.as_ref().is_some_and(|r| r.stage > r.before)
}

/// The rally is over (or was refused): what it kept is given back.
pub(crate) fn end_rally() -> Option<(Vec<u8>, u32)> {
    state().rally.take().and_then(|r| r.kept)
}

/// The championship's section of the rally that runs.
pub(crate) fn rally_section() -> Option<u32> {
    Some(state().rally.as_ref()?.setup.rally?.section)
}

/// The rally of the mods in force (counted from 0 among them) that runs whole, if it is a mod's.
pub(crate) fn rally_of_mod() -> Option<usize> {
    Some(state().rally.as_ref()?.setup.rally?.mod_rally? as usize)
}

/// Whether the rally that runs whole is one made of its program's list of stages, which is no
/// mod's rally: its times are for nobody's records.
pub(crate) fn rally_is_made() -> bool {
    state()
        .rally
        .as_ref()
        .is_some_and(|rally| rally.setup.made.is_some())
}

/// The field of the rally that runs.
pub(crate) fn rally_field() -> Option<Field> {
    state().rally.as_ref()?.setup.field.clone()
}

/// The drivers the field replaced and the player's class, kept to be given back.
pub(crate) fn keep_drivers(bytes: Vec<u8>, class: u32) {
    if let Some(rally) = state().rally.as_mut() {
        rally.kept = Some((bytes, class));
    }
}

/// A stage of the rally ended: how, the gauges the car has, and whether the player's race of it
/// `counts`.
/// With several players taking turns, the first player's race alone is the rally's.
pub(crate) fn stage_ended(
    outcome: Outcome,
    retirement: u8,
    gauges: [u32; DAMAGE_GAUGES],
    counts: bool,
) {
    if let Some(rally) = state()
        .rally
        .as_mut()
        .filter(|rally| rally.race_player.is_none_or(|player| player == 0))
    {
        rally.finished += u32::from(outcome == Outcome::Finished);
        rally.counts &= counts;
        rally.last = Some(LastStage {
            outcome,
            retirement,
            gauges,
        });
    }
}

/// How the rally stands: the stages finished, how many it has and how the last ended.
pub(crate) fn rally_progress() -> Option<RallyProgress> {
    let state = state();
    let rally = state.rally.as_ref()?;
    Some(RallyProgress {
        finished: rally.finished,
        stages: rally.setup.rally?.stages,
        last: rally.last,
        counts: rally.counts,
    })
}

/// The token and the owner of the rally that runs (the race that last ran is over by the time the
/// rally ends).
pub(crate) fn rally_token() -> u64 {
    state().rally.as_ref().map_or(0, |r| r.setup.token)
}

pub(crate) fn rally_owner() -> Option<String> {
    state().rally.as_ref().map(|r| r.owner.clone())
}

/// Which stage of a whole rally the race that runs is (all 0 for a race that is not one).
pub(crate) fn in_rally() -> InRally {
    state()
        .active
        .as_ref()
        .map_or(InRally::default(), |a| a.in_rally)
}

/// The field's times on the stage the race that runs is, in hundredths of a second.
pub(crate) fn field_times() -> Vec<u32> {
    state().active.as_ref().map_or_else(Vec::new, |a| {
        a.rivals
            .iter()
            .flatten()
            .take(a.field_size)
            .map(|r| r.time)
            .collect()
    })
}

/// The menus' flow the race was asked for ended: a race that was not made does not wait for the
/// next one the player makes.
pub(crate) fn stop_waiting() {
    state().pending = None;
}

/// A race of player `player` (0 for the first) starts: the description that waits is taken, or
/// none is and the race is the game's. Sets what the race's steps read; `rivals` makes the field's
/// table from the stage (`rival_rows`).
pub(crate) fn race_starting(
    rivals: impl FnOnce(&Field) -> Result<Vec<Rival>, String>,
    stage: Option<GivenStage>,
    player: u32,
) -> Result<Option<Started>, String> {
    let mut state = state();
    let started = state.race_starting(rivals, stage, player);
    state.last_driven = state.active.as_ref().and_then(|a| a.owner.clone());
    BOOSTED.store(state.any_boost(), Ordering::Relaxed);
    started
}

/// The mod whose program started the last race driven, while the last race's replay is still
/// that race's: what a program's review acts on (none for a race of the game's own).
pub(crate) fn last_race_owner() -> Option<String> {
    state().last_driven.clone()
}

/// A saved replay was copied over the last race's: the last race's replay is no program's race.
pub(crate) fn last_race_replaced() {
    state().last_driven = None;
}

/// The token of the race that runs (0 for a race the player started in the menus).
pub(crate) fn token() -> u64 {
    state().active.as_ref().map_or(0, |a| a.token)
}

/// The mod whose program started the race that runs (none for a race of the game's own).
pub(crate) fn owner() -> Option<String> {
    state().active.as_ref()?.owner.clone()
}

/// The race is over (or a replay is closed): the next one is made of nothing but what it is
/// given.
pub(crate) fn race_over() {
    state().active = None;
    BOOSTED.store(false, Ordering::Relaxed);
}

/// Whether the last race's times are kept out of the best times (`kept_out_of_records`).
pub(crate) fn records_apart() -> bool {
    state().apart
}

/// A replay opens, with its own mods in force: its boosts, its look and its rain or snow, if it
/// has any, are the race's. Refused, in words: the look it names cannot be read as the race read
/// it (`given_look::read_recorded`); nothing is then the race's.
pub(crate) fn replay_opened(record: Option<&PlayRecord>) -> Result<(), String> {
    let look = record
        .and_then(|r| r.look.as_ref())
        .map(crate::race::given_look::read_recorded)
        .transpose();
    let mut state = state();
    let opened = look.map(|look| state.replay_opened(record, look));
    if opened.is_err() {
        state.replay_opened(None, None);
    }
    BOOSTED.store(state.any_boost(), Ordering::Relaxed);
    opened
}

/// The look and the rain or snow the race that runs (or the replay that plays) is given, if it is
/// given either.
pub(crate) fn conditions() -> Option<Conditions> {
    state().conditions()
}

/// Whether the race that runs was started by a mod's program (or a replay of one plays).
pub(crate) fn is_running() -> bool {
    state().active.is_some()
}

/// The look and the rain or snow a program's race gives, while it waits for the menus to start it
/// or (a whole rally) while its rally runs: what the stage page says of the stage
/// (`given_look::page_words`).
pub(crate) fn asked_conditions() -> Option<Conditions> {
    state().asked_conditions()
}

/// What the race that runs keeps of what changes its play, for its replay's file.
pub(crate) fn play_record() -> Option<PlayRecord> {
    state().play_record()
}

/// The rivals the race ranks against, if a program set the field.
pub(crate) fn rivals() -> Option<Vec<Rival>> {
    state().active.as_ref()?.rivals.clone()
}

/// The table of rivals for `field` on a stage whose classes' times are `classes`: the field's
/// rivals first, then the table's other rows as absent ones (their car and name the default's).
pub(crate) fn rival_rows(field: &Field, classes: [u32; 4]) -> Vec<Rival> {
    use rc2k_core::physics::splits::default_rival;
    use rc2k_core::programs::race_setup::{ABSENT_RIVAL_TIME, RIVAL_ROWS};
    use rc2k_core::saves::name_id::NameId;
    let times = rival_times(field, classes);
    (0..RIVAL_ROWS as u32)
        .map(|c| {
            let (_, car, name) = default_rival(c);
            let n = c as usize;
            Rival {
                name: NameId::String(name).to_file(),
                car: field.cars.get(n).copied().unwrap_or(car),
                time: times.get(n).copied().unwrap_or(ABSENT_RIVAL_TIME),
            }
        })
        .collect()
}

/// How well car `slot` stands wear and hits in the race that runs, in thousandths of the car's
/// own (`MODIFIER_NEUTRAL` for a car nothing changed). A race with no boost never gets past the
/// first line.
pub(crate) fn durability(slot: usize) -> u16 {
    if !BOOSTED.load(Ordering::Relaxed) {
        return Boosts::NEUTRAL.durability;
    }
    state().durability(slot)
}

/// The boosts of car `slot` put into the physics tables, after its spec was loaded this step. A
/// race with no boost never gets past the first line.
pub(crate) fn boost_car(slot: usize, tables: &mut PhysicsTables) {
    if !BOOSTED.load(Ordering::Relaxed) {
        return;
    }
    let boost = state()
        .active
        .as_ref()
        .and_then(|a| a.boosts.get(slot).copied());
    let Some(boost) = boost else { return };
    boost_tables(boost, tables);
}

/// `boost` applied to the tables a car's spec has just been loaded into (they are loaded afresh each
/// step, so the scaling never builds up): the engine's torque curve, the two grip figures and the
/// brakes' and handbrake's force.
fn boost_tables(boost: Boosts, tables: &mut PhysicsTables) {
    if boost.is_neutral() {
        return;
    }
    for bits in &mut tables.spec_torque {
        *bits = Boosts::scale(f32::from_bits(*bits), boost.power).to_bits();
    }
    for grip in [&mut tables.grip_scale, &mut tables.side_grip_scale] {
        *grip = Boosts::scale(*grip, boost.grip);
    }
    for force in &mut tables.spec_drive {
        *force = Boosts::scale(*force, boost.brakes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_core::programs::race_setup::{CarSetup, RallyPlan, SetupValues};

    fn setup(boost: Boosts, token: u64) -> RaceSetup {
        RaceSetup {
            token,
            cars: vec![CarSetup {
                setup: SetupValues::default(),
                boosts: boost,
                start: Vec::new(),
            }],
            field: None,
            rally: None,
            time_trial: false,
            conditions: Default::default(),
            made: None,
            series: None,
        }
    }

    fn waiting(state: &mut State, boost: Boosts, token: u64) {
        state.pending = Some(Pending {
            setup: setup(boost, token),
            look: None,
            owner: "prog_a".into(),
        });
    }

    fn token_of(state: &State) -> u64 {
        state.active.as_ref().map_or(0, |a| a.token)
    }

    #[test]
    fn a_waiting_race_is_taken_once_and_a_plain_race_leaves_the_records_alone() {
        let mut state = State::default();
        assert!(
            state
                .race_starting(|_| Ok(Vec::new()), None, 0)
                .unwrap()
                .is_none()
        );
        waiting(&mut state, Boosts::NEUTRAL, 9);
        let started = state
            .race_starting(|_| Ok(Vec::new()), None, 0)
            .unwrap()
            .unwrap();
        assert_eq!(started.setup.token, 9);
        assert_eq!(token_of(&state), 9);
        assert_eq!(
            state.active.as_ref().unwrap().owner.as_deref(),
            Some("prog_a")
        );
        assert!(!state.apart);
        // The next race of the same flow is the player's.
        assert!(
            state
                .race_starting(|_| Ok(Vec::new()), None, 0)
                .unwrap()
                .is_none()
        );
        assert_eq!(token_of(&state), 0);
        assert!(state.active.is_none(), "the next race has no owner");
    }

    #[test]
    fn a_boosted_race_is_kept_apart_and_in_its_replay_s_record() {
        let boosted = Boosts {
            power: 1100,
            ..Boosts::NEUTRAL
        };
        let mut state = State::default();
        waiting(&mut state, boosted, 3);
        state.race_starting(|_| Ok(Vec::new()), None, 0).unwrap();
        assert!(state.apart && state.any_boost());
        assert_eq!(state.play_record().unwrap().boosts, [boosted]);
        // A race after it that waits for nothing is the game's.
        state.race_starting(|_| Ok(Vec::new()), None, 0).unwrap();
        assert!(!state.apart && !state.any_boost());
        assert!(state.play_record().is_none());
        // A replay's boosts are the race's, and a replay without any clears them.
        state.replay_opened(
            Some(&PlayRecord {
                boosts: vec![boosted],
                look: None,
                fall: None,
            }),
            None,
        );
        assert_eq!(state.play_record().unwrap().boosts, [boosted]);
        state.replay_opened(None, None);
        assert!(state.play_record().is_none());
    }

    #[test]
    fn a_cars_durability_is_the_races_then_its_replays_and_no_other_cars() {
        let durable = Boosts {
            durability: 250,
            ..Boosts::NEUTRAL
        };
        let mut state = State::default();
        assert_eq!(state.durability(0), 1000);
        waiting(&mut state, durable, 4);
        state.race_starting(|_| Ok(Vec::new()), None, 0).unwrap();
        // The race is not the game's own, its replay keeps the durability, and a car the
        // description does not name (a rival's slot) is as it is.
        assert!(state.apart && state.any_boost());
        assert_eq!((state.durability(0), state.durability(1)), (250, 1000));
        let record = state.play_record().expect("a record");
        assert_eq!(record.boosts, [durable]);
        // The next race is the game's; the replay opened after it plays as the race did.
        state.race_starting(|_| Ok(Vec::new()), None, 0).unwrap();
        assert_eq!(state.durability(0), 1000);
        let read = PlayRecord::from_bytes(&record.to_bytes()).unwrap();
        state.replay_opened(Some(&read), None);
        assert!(state.any_boost());
        assert_eq!((state.durability(0), state.durability(1)), (250, 1000));
        state.replay_opened(None, None);
        assert_eq!(state.durability(0), 1000);
    }

    #[test]
    fn a_look_and_a_fall_are_the_races_then_its_replays_and_the_next_races_are_not() {
        use rc2k_core::programs::race_setup::LookRecord;
        use rc2k_program::action::FallKind;
        let look = GivenLook {
            record: LookRecord::OfStage(45),
            prefs: Arc::new(vec![7; 4]),
        };
        let snow = FallRecord {
            kind: FallKind::Snow,
            amount: 90,
        };
        let mut state = State::default();
        let mut asked = setup(Boosts::NEUTRAL, 5);
        asked.conditions.fall = Some(snow);
        state.pending = Some(Pending {
            setup: asked,
            look: Some(look.clone()),
            owner: "prog_a".into(),
        });
        state.race_starting(|_| Ok(Vec::new()), None, 0).unwrap();
        // Out of the records, though no car is boosted.
        assert!(state.apart && !state.any_boost());
        let given = state.conditions().expect("conditions");
        assert_eq!(given.look.as_deref(), Some(&vec![7; 4]));
        assert_eq!(given.fall, Some(snow.engine_fall()));
        let record = state.play_record().expect("a record");
        assert_eq!(
            (&record.look, record.fall),
            (&Some(LookRecord::OfStage(45)), Some(snow))
        );
        assert!(record.boosts.iter().all(Boosts::is_neutral));
        // The next race is the game's, in the stage's own look.
        state.race_starting(|_| Ok(Vec::new()), None, 0).unwrap();
        assert!(state.conditions().is_none() && state.play_record().is_none());
        // The replay of the race runs in them again.
        let read = PlayRecord::from_bytes(&record.to_bytes()).unwrap();
        state.replay_opened(Some(&read), Some(look));
        assert_eq!(state.play_record(), Some(record));
        assert!(state.conditions().is_some());
        state.replay_opened(None, None);
        assert!(state.conditions().is_none());
    }

    #[test]
    fn a_rally_stages_look_and_fall_are_its_race_s_and_its_replays_and_a_programs_win_over_them() {
        use rc2k_core::programs::race_setup::LookRecord;
        use rc2k_program::action::FallKind;
        let night = || GivenLook {
            record: LookRecord::OfStage(31),
            prefs: Arc::new(vec![3; 4]),
        };
        let rain = FallRecord {
            kind: FallKind::Rain,
            amount: 120,
        };
        let given = || GivenStage {
            look: Some(night()),
            fall: Some(rain),
        };
        // The game's own race of the stage: no program, but the rally's look and rain, counted in
        // the rally's records (they are the rally's own) and kept in the replay's record.
        let mut state = State::default();
        assert!(
            state
                .race_starting(|_| Ok(Vec::new()), Some(given()), 0)
                .unwrap()
                .is_none()
        );
        assert!(!state.apart && !state.any_boost());
        assert_eq!(state.conditions().unwrap().fall, Some(rain.engine_fall()));
        let record = state.play_record().expect("a record");
        assert_eq!(
            (&record.look, record.fall, record.boosts.len()),
            (&Some(LookRecord::OfStage(31)), Some(rain), 0)
        );
        let read = PlayRecord::from_bytes(&record.to_bytes()).unwrap();
        state.replay_opened(Some(&read), Some(night()));
        assert_eq!(state.play_record(), Some(record));
        // A program's race the menus could have started, on such a stage: counted as well.
        state.pending = Some(Pending {
            setup: setup(Boosts::NEUTRAL, 7),
            look: None,
            owner: "prog_a".into(),
        });
        state
            .race_starting(|_| Ok(Vec::new()), Some(given()), 0)
            .unwrap();
        assert!(!state.apart && state.conditions().is_some());
        // A program's race on such a stage giving its own fall: what it gives wins, the rest is
        // the stage's, and the race is kept out of the records.
        let snow = FallRecord {
            kind: FallKind::Snow,
            amount: 40,
        };
        let mut asked = setup(Boosts::NEUTRAL, 8);
        asked.conditions.fall = Some(snow);
        state.pending = Some(Pending {
            setup: asked,
            look: None,
            owner: "prog_a".into(),
        });
        state
            .race_starting(|_| Ok(Vec::new()), Some(given()), 0)
            .unwrap();
        let record = state.play_record().expect("a record");
        assert_eq!(
            (&record.look, record.fall),
            (&Some(LookRecord::OfStage(31)), Some(snow))
        );
        assert!(state.apart);
        // The next race on a stage given nothing is the game's own again.
        state.race_starting(|_| Ok(Vec::new()), None, 0).unwrap();
        assert!(!state.apart && state.conditions().is_none() && state.play_record().is_none());
    }

    #[test]
    fn a_field_the_stage_cannot_make_refuses_the_start_and_keeps_nothing() {
        let mut state = State::default();
        let mut one = setup(Boosts::NEUTRAL, 1);
        one.field = Some(Field {
            cars: vec![1],
            skill: 5,
        });
        state.pending = Some(Pending {
            setup: one,
            look: None,
            owner: "prog_a".into(),
        });
        let why = state
            .race_starting(|_| Err("no times".into()), None, 0)
            .err()
            .unwrap();
        assert_eq!(why, "no times");
        assert!(state.active.is_none() && state.pending.is_none());
    }

    /// The tables of a car whose spec was just loaded.
    fn loaded() -> PhysicsTables {
        PhysicsTables {
            spec_torque: std::array::from_fn(|k| (100.0 + k as f32 * 10.0).to_bits()),
            grip_scale: 1.5,
            side_grip_scale: 0.8,
            spec_drive: [4000.0, 900.0],
            gravity: 9.8,
            ..PhysicsTables::default()
        }
    }

    #[test]
    fn a_boost_scales_the_torque_grip_and_brakes_of_a_freshly_loaded_spec_and_no_other_figure() {
        let boost = Boosts {
            power: 1100,
            grip: 800,
            brakes: 1250,
            // The durability is the damage step's: no figure of the tables is its.
            durability: 250,
        };
        let before = loaded();
        let mut tables = loaded();
        boost_tables(boost, &mut tables);
        for (now, was) in tables.spec_torque.iter().zip(before.spec_torque) {
            assert_eq!(*now, Boosts::scale(f32::from_bits(was), 1100).to_bits());
        }
        assert_eq!(tables.grip_scale, Boosts::scale(1.5, 800));
        assert_eq!(tables.side_grip_scale, Boosts::scale(0.8, 800));
        assert_eq!(tables.spec_drive, [5000.0, 1125.0]);
        assert_eq!(tables.gravity, 9.8, "what the modifiers do not name stays");
        // The next step loads the spec again: the same boost on the same load is the same figures,
        // never the first step's boost boosted again.
        let mut again = loaded();
        boost_tables(boost, &mut again);
        assert_eq!(again.spec_torque, tables.spec_torque);
        assert_eq!(again.spec_drive, tables.spec_drive);
        assert_eq!(again.grip_scale, tables.grip_scale);
    }

    #[test]
    fn a_durability_alone_leaves_the_loaded_spec_as_it_is() {
        let mut tables = loaded();
        boost_tables(
            Boosts {
                durability: 250,
                ..Boosts::NEUTRAL
            },
            &mut tables,
        );
        let before = loaded();
        assert_eq!(tables.spec_torque, before.spec_torque);
        assert_eq!(tables.spec_drive, before.spec_drive);
        assert_eq!(
            (tables.grip_scale, tables.side_grip_scale),
            (before.grip_scale, before.side_grip_scale)
        );
    }

    #[test]
    fn a_boost_at_either_end_of_the_range_leaves_every_figure_finite() {
        use rc2k_core::programs::race_setup::MODIFIER_RANGE;
        for end in [*MODIFIER_RANGE.start(), *MODIFIER_RANGE.end()] {
            let mut tables = loaded();
            boost_tables(
                Boosts {
                    power: end,
                    grip: end,
                    brakes: end,
                    ..Boosts::NEUTRAL
                },
                &mut tables,
            );
            assert!(
                tables
                    .spec_torque
                    .iter()
                    .all(|bits| f32::from_bits(*bits).is_finite()),
                "torque at {end}"
            );
            assert!(tables.grip_scale.is_finite() && tables.side_grip_scale.is_finite());
            assert!(tables.spec_drive.iter().all(|f| f.is_finite()));
        }
    }

    #[test]
    fn a_neutral_boost_leaves_every_figure_as_it_is_to_the_bit() {
        let mut tables = loaded();
        boost_tables(Boosts::NEUTRAL, &mut tables);
        let was = loaded();
        assert_eq!(tables.spec_torque, was.spec_torque);
        assert_eq!(tables.grip_scale.to_bits(), was.grip_scale.to_bits());
        assert_eq!(tables.spec_drive, was.spec_drive);
        // A boost that names one figure leaves the other two exactly as they were.
        let mut only_power = loaded();
        boost_tables(
            Boosts {
                power: 1250,
                ..Boosts::NEUTRAL
            },
            &mut only_power,
        );
        assert_eq!(only_power.grip_scale.to_bits(), was.grip_scale.to_bits());
        assert_eq!(only_power.spec_drive, was.spec_drive);
        assert_ne!(only_power.spec_torque, was.spec_torque);
    }

    #[test]
    fn the_table_of_rivals_has_the_field_first_and_absent_rows_after() {
        let rows = rival_rows(
            &Field {
                cars: vec![4, 5],
                skill: 100,
            },
            [5000, 5200, 5400, 5600],
        );
        assert_eq!(rows.len(), 90);
        assert_eq!((rows[0].car, rows[0].time), (4, 5000));
        assert_eq!((rows[1].car, rows[1].time), (5, 5416));
        assert!(rows[2..].iter().all(|r| r.time == 8_640_000));
    }

    #[test]
    fn a_set_up_is_written_before_a_single_race_and_a_rallys_until_its_first_stage_starts() {
        use rc2k_core::programs::race_setup::setup_values;
        let tuned = |token: u64| {
            let mut setup = setup(Boosts::NEUTRAL, token);
            setup.cars[0].setup = setup_values(&[(1, 4), (4, 65)]).unwrap();
            setup
        };
        let values = |slots: &PlayerSlots| {
            let player = crate::game_data::player::player(slots, 0).unwrap().get();
            (player.tyre, player.brake_balance, player.ride_height)
        };
        let begun = |slots: &PlayerSlots| {
            crate::game_data::player::player(slots, 0)
                .unwrap()
                .update(Player::default_setup);
        };
        use rc2k_core::menu::player::Player;
        let slots = PlayerSlots::new();
        // A single race: the values given, over the event's own; the others as the event has
        // them.
        begun(&slots);
        install_setups(&tuned(1), &slots);
        assert_eq!(values(&slots), (4, 65, 0x46));
        // A rally: each time its event is begun before its first stage, and never after.
        let mut state = State {
            rally: Some(Rally {
                setup: RaceSetup {
                    rally: Some(RallyPlan {
                        section: 0,
                        stages: 2,
                        mod_rally: None,
                    }),
                    ..tuned(2)
                },
                look: None,
                owner: "prog_a".into(),
                stage: 0,
                before: 0,
                race_player: None,
                finished: 0,
                last: None,
                counts: true,
                kept: None,
            }),
            ..State::default()
        };
        begun(&slots);
        assert_eq!(values(&slots), (3, 0x32, 0x46));
        state.event_begun(&slots);
        assert_eq!(values(&slots), (4, 65, 0x46));
        state
            .race_starting(|_| Err("a rally's stage makes no table".into()), None, 0)
            .unwrap();
        // The service has changed the tyres; an event begun now leaves them.
        crate::game_data::player::player(&slots, 0)
            .unwrap()
            .update(|p| p.tyre = 1);
        state.event_begun(&slots);
        assert_eq!(values(&slots).0, 1);
    }

    fn fielded(rally: Option<RallyPlan>) -> RaceSetup {
        RaceSetup {
            field: Some(Field {
                cars: vec![4, 5],
                skill: 100,
            }),
            rally,
            ..setup(Boosts::NEUTRAL, 7)
        }
    }

    /// The tables kept in the game's files stay the game's own while a mod's rally runs whole:
    /// a mod's rally table is made, never written.
    #[test]
    fn a_mod_rally_running_leaves_the_kept_tables_the_games_own() {
        use crate::records::stages_store::{RecordTable, StageTables};
        let plan = RallyPlan {
            section: 0,
            stages: 3,
            mod_rally: Some(0),
        };
        begin_rally(fielded(Some(plan)), None, "mod");
        let tables = StageTables::new().made_up_tables();
        end_rally();
        assert_eq!(tables[0], RecordTable::Championship);
    }

    #[test]
    fn a_rallys_stages_rank_against_the_standings_and_a_single_race_against_its_table() {
        let table = |_: &Field| -> Result<Vec<Rival>, String> {
            Ok(rival_rows(
                &Field {
                    cars: vec![4, 5],
                    skill: 100,
                },
                [5000, 5200, 5400, 5600],
            ))
        };
        let refused = |_: &Field| -> Result<Vec<Rival>, String> {
            Err("a rally's stage does not make a table".to_owned())
        };
        let plan = RallyPlan {
            section: 0,
            stages: 3,
            mod_rally: None,
        };
        let mut rally = State {
            rally: Some(Rally {
                setup: fielded(Some(plan)),
                look: None,
                owner: "mod".to_owned(),
                stage: 0,
                before: 0,
                race_player: None,
                finished: 0,
                last: None,
                counts: true,
                kept: None,
            }),
            ..State::default()
        };
        assert!(rally.race_starting(refused, None, 0).unwrap().is_some());
        assert!(rally.active.as_ref().unwrap().rivals.is_none());
        let mut single = State {
            pending: Some(Pending {
                setup: fielded(None),
                look: None,
                owner: "mod".to_owned(),
            }),
            ..State::default()
        };
        assert!(single.race_starting(table, None, 0).unwrap().is_some());
        assert_eq!(
            single
                .active
                .as_ref()
                .unwrap()
                .rivals
                .as_ref()
                .unwrap()
                .len(),
            90
        );
    }

    #[test]
    fn players_taking_turns_start_a_stage_together_and_the_first_players_race_is_the_rallys() {
        let mut state = State {
            rally: Some(Rally {
                setup: fielded(Some(RallyPlan {
                    section: 0,
                    stages: 3,
                    mod_rally: None,
                })),
                look: None,
                owner: "mod".to_owned(),
                stage: 0,
                before: 0,
                race_player: None,
                finished: 0,
                last: None,
                counts: true,
                kept: None,
            }),
            ..State::default()
        };
        let none = |_: &Field| -> Result<Vec<Rival>, String> { Ok(Vec::new()) };
        // Two players drive the first stage, then the second sits out the next, then both again.
        for (player, stage) in [(0, 1), (1, 1), (0, 2), (0, 3), (1, 3)] {
            state.race_starting(none, None, player).unwrap();
            assert_eq!(
                state.rally.as_ref().unwrap().stage,
                stage,
                "player {player}"
            );
        }
    }

    /// The first stage driven after a kept state is told as the stage it is, and starts with the
    /// damage the car has, not with the start's.
    #[test]
    fn a_rally_gone_on_with_counts_the_stages_behind_it() {
        use rc2k_core::programs::race_setup::MadeRally;
        use rc2k_program::action::StageRef;
        let mut setup = fielded(Some(RallyPlan {
            section: 0,
            stages: 1,
            mod_rally: None,
        }));
        setup.cars[0].start = vec![(3, 50)];
        let mut state = State {
            rally: Some(Rally {
                setup,
                look: None,
                owner: "mod".to_owned(),
                stage: 0,
                before: 0,
                race_player: None,
                finished: 0,
                last: None,
                counts: true,
                kept: None,
            }),
            ..State::default()
        };
        // The rally's stages behind the player, the stage told and the car's start in it.
        for (before, stage, start) in [(2, 3, vec![]), (0, 1, vec![(3, 50)])] {
            let made = MadeRally {
                table: 0,
                stages: vec![StageRef::new(41, false); 3],
                course: None,
            };
            let rally = state.rally.as_mut().unwrap();
            rally.next_of_series(made, before);
            assert_eq!((rally.stage, rally.finished), (before, before));
            let none = |_: &Field| -> Result<Vec<Rival>, String> { Ok(Vec::new()) };
            let started = state.race_starting(none, None, 0).unwrap().unwrap();
            assert_eq!(started.setup.cars[0].start, start);
            let told = state.active.as_ref().unwrap().in_rally;
            assert_eq!((told.stage, told.stages), (stage, 3));
        }
    }
}
