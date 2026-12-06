//! A race on a course made of sections (`rc2k_core::race::sections`): the look of the race (light,
//! fog, sun, lamps, rain or snow) follows the first player's place along the course, the sky each
//! view shows follows its own car's, and the time of every car at the end of each section is kept
//! for the progress bar's parts.
//!
//! The table comes from the mod stage being driven (`stages/<id>/sections.toml` and the looks it
//! names) or from a course program's result (`offer`); a race on any other course has none, and
//! nothing here runs for it. The table is read where the course's checkpoints are set up
//! (`set_up`), emptied at the next race's set-up and kept after a race for its results.
//!
//! The look is a pure function of the car's checkpoint, set before each tick of the race (so the
//! tick and the drawing after it read the same), in a replay as in a race.

use crate::errors::{Recover, Refused};
use crate::race::owner::Race;
use rc2k_core::mods::sections::SectionsDef;
use rc2k_core::race::look::Skies;
pub use rc2k_core::race::sections::OWN_SKY_SLOT;
use rc2k_core::race::sections::{Crossing, Ledger, Look, Mix, Section, Sections};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// What the player is told when the sections cannot be used (the reason is in the log).
const NOT_USABLE: Recover =
    Recover("The stage's sections cannot be used (see rc2k.log for the reason).");

/// Whether the race in progress is on a course with sections: read by the drawing and the HUD.
static ACTIVE: AtomicBool = AtomicBool::new(false);

struct State {
    /// The sections a course program offered for the next race.
    offered: Option<Vec<Section>>,
    /// The table of the race.
    table: Option<Arc<Sections>>,
    ledger: Ledger,
    /// The look last written into the race's preferences (`None` before the first).
    applied: Option<Mix>,
    /// The cars' lights default of that look.
    lights_default: Option<bool>,
}

static STATE: Mutex<State> = Mutex::new(State {
    offered: None,
    table: None,
    ledger: Ledger::new(),
    applied: None,
    lights_default: None,
});

fn state() -> MutexGuard<'static, State> {
    STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Whether the race is on a course with sections.
pub fn is_active() -> bool {
    ACTIVE.load(Ordering::Acquire)
}

/// The race's table, when it has one.
pub fn table() -> Option<Arc<Sections>> {
    if !is_active() {
        return None;
    }
    state().table.clone()
}

/// Offers the sections of a course a program made to the next race (the table is checked against
/// the course's checkpoints where the race is set up). Kept until `withdraw`.
pub fn offer(sections: Vec<Section>) {
    state().offered = Some(sections);
}

/// Takes back what `offer` gave.
pub fn withdraw() {
    state().offered = None;
}

/// Nothing of a race's sections: the table, the crossings and the look in force.
pub fn clear() {
    ACTIVE.store(false, Ordering::Release);
    let mut kept = state();
    kept.table = None;
    kept.ledger = Ledger::new();
    kept.applied = None;
    kept.lights_default = None;
}

/// A race's sections, set up where the checkpoints are: the table the course carries, if it
/// carries one (an offer, or the mod stage's file), read against the course. Refused: the
/// sections are not right for the course (the reason in the log).
pub fn set_up(race: &Race) -> Result<(), Refused> {
    clear();
    let finish = race.shared.vars().last_checkpoint;
    let offered = state().offered.clone();
    let made = match offered {
        Some(sections) => Some(Sections::new(sections, finish)),
        None => crate::mods::stage_redirect::current()
            .filter(crate::mods::stage_redirect::Selected::has_sections)
            .map(|stage| from_stage(race, &stage, finish)),
    };
    let Some(made) = made else {
        return Ok(());
    };
    let table = made.map_err(|why| {
        crate::program_log::log(&format!("race::sections: {why}"));
        NOT_USABLE
    })?;
    crate::program_log::log(&format!(
        "race::sections: {} sections, finishing at checkpoint {finish}",
        table.len()
    ));
    state().table = Some(Arc::new(table));
    ACTIVE.store(true, Ordering::Release);
    Ok(())
}

/// The table the mod stage's `sections.toml` describes, its looks laid over the stage's own.
fn from_stage(
    race: &Race,
    stage: &crate::mods::stage_redirect::Selected,
    finish: u32,
) -> Result<Sections, String> {
    let id = &stage.def.id;
    let text = stage
        .read_file(rc2k_core::mods::sections::FILE)
        .map_err(|e| format!("{id}: {e}"))?;
    let text = String::from_utf8(text).map_err(|_| format!("{id}: sections.toml is not text"))?;
    let def = SectionsDef::parse(id, &text)?;
    let own = race.course.stage_prefs.borrow().to_le_bytes();
    let mut files: Vec<(&str, Vec<u8>)> = Vec::new();
    let mut sections = Vec::with_capacity(def.sections.len());
    for s in &def.sections {
        let prefs = match s.look.as_deref() {
            None => own.clone(),
            Some(file) => {
                if !files.iter().any(|(name, _)| *name == file) {
                    let bytes = stage.read_file(file).map_err(|e| format!("{id}: {e}"))?;
                    files.push((file, bytes));
                }
                let bytes = &files.iter().find(|(name, _)| *name == file).unwrap().1;
                rc2k_core::race::look::laid_over(&own, bytes)
                    .map_err(|why| format!("{id}/{file}: {why}"))?
            }
        };
        sections.push(Section {
            name: s.name.clone(),
            start: s.start,
            blend: s.blend,
            look: Look {
                prefs,
                sky_slot: s.sky_slot,
            },
        });
    }
    Sections::new(sections, finish)
}

/// The look for the place of the first player's car, written into the race's preferences when it
/// is not the one in force, and the light tables made from it. Before each tick of the race.
pub fn apply_look(race: &Race, scene: &crate::scene::owner::Scene) -> Result<(), Refused> {
    let Some(table) = table() else {
        return Ok(());
    };
    let checkpoint = race
        .shared
        .race_car(race.shared.view().local_car as usize)?
        .checkpoint;
    let mix = table.look_at(checkpoint);
    {
        let mut kept = state();
        if kept.applied == Some(mix) {
            return Ok(());
        }
        kept.applied = Some(mix);
    }
    let course = &race.course;
    let mut bytes = course.stage_prefs.borrow().to_le_bytes();
    table.write_look(&mut bytes, checkpoint);
    // A preferences file's own rule (`race::stage_prefs`): no rain or snow when it is switched off.
    let mut prefs = rc2k_core::race::stage_files::StagePrefsFile::from_held(&bytes)?;
    prefs.clear_precipitation_range(race.shared.work().no_precipitation != 0);
    course
        .stage_prefs
        .borrow_mut()
        .set_from_le_bytes(prefs.bytes())?;
    set_lights(race, scene);
    crate::scene::fill_scene_light_tables::fill_scene_light_tables(race, scene)?;
    Ok(())
}

/// The marks', cars' and lamps' lights for the look in force: the cars' lights go to the look's
/// default when it is not the one before's (dusk falls: they go on) and keep the car's own state,
/// the player's switch included, when it is.
fn set_lights(race: &Race, scene: &crate::scene::owner::Scene) {
    let flags = race.course.stage_prefs.borrow().refresh_flags_a;
    scene.light_work_mut().marks_mask = (flags & 2) >> 1;
    scene.light_work_mut().lamps_mask = race.course.stage_prefs.borrow().refresh_flags_b & 1;
    let now = flags & 1 != 0;
    let before = state().lights_default.replace(now);
    if before == Some(now) {
        return;
    }
    for car in &mut race.car_blocks_mut().cars[..8] {
        car.lights_on = now;
    }
}

/// The skies to draw for the car whose view it is (`None`: the stage's own, drawn as ever).
pub fn skies_for(checkpoint: u32) -> Option<Skies> {
    Some(table()?.skies_at(checkpoint))
}

/// After a tick of the race: every car's crossings of the ends of sections.
pub fn after_tick(race: &Race) -> Result<(), Refused> {
    let Some(table) = table() else {
        return Ok(());
    };
    for car in 0..race
        .shared
        .work()
        .car_blocks
        .len()
        .min(rc2k_core::race::sections::CARS)
    {
        if !race.shared.work().has_car_block(car) {
            continue;
        }
        let (checkpoint, time) = {
            let block = race.shared.race_car(car)?;
            // A car that crossed the finish line has reached the course's end: the race stops it
            // at the line's own checkpoint, a few before the course's last.
            let at = if block.finish_flag != 0 {
                table.finish()
            } else {
                block.checkpoint
            };
            (at, block.stage_time)
        };
        let (crossed, done) = {
            let mut kept = state();
            let crossed = kept.ledger.observe(&table, car, checkpoint, time);
            (crossed, kept.ledger.crossings(car).len())
        };
        for n in done - crossed..done {
            crate::program_log::log(&format!(
                "race::sections: car {car} finished {} at {time}",
                table.name(n)
            ));
        }
    }
    Ok(())
}

/// What car `car` crossed so far, in order.
pub fn crossings(car: usize) -> Vec<Crossing> {
    state().ledger.crossings(car).to_vec()
}

/// The progress bar's parts: the lengths of the sections in the course's own distances, from the
/// first place the engine times. `None` for a race with no sections.
pub fn part_spans(race: &Race, first: u32) -> Result<Option<Vec<u32>>, Refused> {
    let Some(table) = table() else {
        return Ok(None);
    };
    let checkpoints = race.checkpoints();
    let spans = rc2k_core::race::sections::part_lengths(&table, first, |checkpoint| {
        checkpoints.read(|tables| tables.distances.get(checkpoint as usize).copied())
    })
    .ok_or(crate::errors::BadInput(
        "a section's end past the course's checkpoints",
    ))?;
    Ok(Some(spans))
}
