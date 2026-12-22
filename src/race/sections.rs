//! A race on a course made of sections (`rc2k_core::race::sections`): the look of the race (light,
//! fog, sun, lamps, rain or snow) follows the first player's place along the course, the sky each
//! view shows follows its own car's, and the time of every car at the end of each section is kept.
//!
//! The table comes from the mod stage being driven (`stages/<id>/sections.toml` and the looks it
//! names), from the sections a mod in force gives a stage of the game
//! (`srclvls/level<NN>/sections.toml`, kept beside its edit list) or from a course program's result
//! (`offer`). A race a program gave a look or a rain or snow of its own
//! (`programs::race_setup::conditions`) has them laid over every section's look, on a table of one
//! section when the course has none. A race on any other course has none, and nothing here runs
//! for it. The table is read where the course's checkpoints are set up
//! (`set_up`), emptied at the next race's set-up and kept after a race for its results.
//!
//! The look is a pure function of the car's checkpoint, set before each tick of the race (so the
//! tick and the drawing after it read the same), in a replay as in a race.

use crate::errors::{BadInput, Recover, Refused};
use crate::race::owner::Race;
use rc2k_core::mods::sections::SectionsDef;
use rc2k_core::race::look::Skies;
pub use rc2k_core::race::sections::OWN_SKY_SLOT;
use rc2k_core::race::sections::{Ledger, Look, Mix, Section, Sections, whole_course};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// What the player is told when the sections cannot be used (the reason is in the log).
const NOT_USABLE: Recover =
    Recover("The stage's sections cannot be used (see rc2k.log for the reason).");

/// Whether the race in progress is on a course with sections: read by the drawing and the HUD.
static ACTIVE: AtomicBool = AtomicBool::new(false);

/// What `GAME_STAGE` holds when the course loaded is not a stage of the game's own.
const NO_STAGE: u32 = u32::MAX;

/// The stage of the game the course last loaded is (its number), or `NO_STAGE` when the course is a
/// stage of a mod.
static GAME_STAGE: AtomicU32 = AtomicU32::new(NO_STAGE);

/// The course loaded is the game's stage `stage` (as edited by the mods' lists), or, `None`, a
/// stage of a mod: where the sections a mod gives a stage of the game are looked for.
pub fn note_game_stage(stage: Option<u32>) {
    GAME_STAGE.store(stage.unwrap_or(NO_STAGE), Ordering::Release);
}

/// The file `file` of the sections a mod in force gives the game's stage `stage`.
pub fn read_edit_file(stage: u32, file: &str) -> Result<Vec<u8>, String> {
    let path =
        crate::files::resolve_path::resolve(format!("srclvls\\level{stage:02}\\{file}").as_bytes())
            .map_err(|e| format!("{file}: {}", e.0))?;
    crate::files::read_game_file(&path).map_err(|e| format!("{file}: {e}"))
}

struct State {
    /// The sections a course program offered for the next race.
    offered: Option<Vec<Section>>,
    /// What the stage editor makes the table of: nothing (`None`: the editor leaves the table to
    /// the course), no table (`Some(None)`) or this one.
    editing: Option<Option<Vec<Section>>>,
    /// The stage's own preferences as the race set them up, before any look was written (what the
    /// stage editor needs).
    #[cfg(debug_ui)]
    own: Option<Vec<u8>>,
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
    editing: None,
    #[cfg(debug_ui)]
    own: None,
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
    let (offered, editing) = {
        #[cfg(debug_ui)]
        {
            state().own = Some(race.course.stage_prefs.borrow().to_le_bytes());
        }
        let kept = state();
        (kept.offered.clone(), kept.editing.clone())
    };
    let made = match (editing, offered) {
        (Some(editing), _) => editing.map(|sections| Sections::new(sections, finish)),
        (None, Some(sections)) => Some(Sections::new(sections, finish)),
        (None, None) => match crate::mods::stage_redirect::current() {
            Some(stage) => stage
                .has_sections()
                .then(|| from_stage(race, &stage, finish)),
            // The stage of the game as the mods in force have it (a course a program builds is
            // not it, whatever stage it stands on).
            None => match GAME_STAGE.load(Ordering::Acquire) {
                _ if crate::race::program_course::is_active() => None,
                NO_STAGE => None,
                game => crate::mods::edit_sections_holder(game).map(|_| {
                    from_files(race, &format!("stage {game}"), finish, &mut |file| {
                        read_edit_file(game, file)
                    })
                }),
            },
        },
    };
    // A look or a rain or snow a program gave the race is laid over every section's look; a
    // course with no table of its own is one section for it.
    let given = crate::programs::race_setup::conditions();
    let made = match (made, given) {
        (made, None) => made,
        (made, Some(given)) => Some(
            made.unwrap_or_else(|| {
                let own = race.course.stage_prefs.borrow().to_le_bytes();
                Sections::new(vec![whole_course(own)], finish)
            })
            .and_then(|table| table.given(given.look.as_deref().map(Vec::as_slice), given.fall))
            .map_err(|why| format!("the race's own look: {why}")),
        ),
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
    from_files(race, &stage.def.id, finish, &mut |file| {
        stage.read_file(file)
    })
}

/// The table the file `sections.toml` of the stage `id` (`read` gives it and the looks it names)
/// describes, its looks laid over the stage's own.
fn from_files(
    race: &Race,
    id: &str,
    finish: u32,
    read: &mut dyn FnMut(&str) -> Result<Vec<u8>, String>,
) -> Result<Sections, String> {
    let text = read(rc2k_core::mods::sections::FILE).map_err(|e| format!("{id}: {e}"))?;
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
                    let bytes = read(file).map_err(|e| format!("{id}: {e}"))?;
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

/// The fog drawn for a view whose car is at `checkpoint`, by the noise at the car and the view's
/// fog `settings` from the preferences in force (`level` the draw distance's): between two
/// sections' looks, each look's own fog mixed (`look::fog_between`), so that it goes one way from
/// the one to the other, with each look's own sky level and fog colour (the old look's first);
/// elsewhere, and on a course with no sections, the fog of `settings` and no skies' own.
/// `follows_reach`: the view's table is as long as the grid's reach in force makes it (a car's
/// view; a mirror's is not), so each look's own sky level is taken over its own reach's length.
/// Refused: a look's own reach makes a table past its room.
pub fn fog_for(
    checkpoint: u32,
    noise: u32,
    settings: &rc2k_core::race::view::FogSettings,
    level: u32,
    follows_reach: bool,
) -> Result<
    (
        rc2k_core::race::view::Fog,
        Option<[rc2k_core::race::look::OwnSky; 2]>,
    ),
    BadInput,
> {
    use rc2k_core::race::look::{OwnSky, fog_between, fog_colour_of};
    if is_active()
        && let Some(table) = table()
        && let Some((from, to, t)) = table.looks_between(checkpoint)
    {
        let between = fog_between(
            noise,
            &look_fog(&from.prefs, level, settings, follows_reach)?,
            &look_fog(&to.prefs, level, settings, follows_reach)?,
            t,
            settings.length,
        );
        let [old, new] = between.skies;
        let skies = [
            OwnSky {
                level: old,
                colour: fog_colour_of(&from.prefs),
            },
            OwnSky {
                level: new,
                colour: fog_colour_of(&to.prefs),
            },
        ];
        return Ok((between.fog, Some(skies)));
    }
    Ok((rc2k_core::race::view::fog_table(noise, settings), None))
}

/// A look's own fog settings in a view whose fog `settings` are the ones in force: its figures at
/// the draw distance's `level`, and (`follows_reach`) the length its own grid reach gives the
/// table, as `frame_draw::view_reach` sets the reach in force. Refused: a length past the table's
/// room.
fn look_fog(
    prefs: &[u8],
    level: u32,
    settings: &rc2k_core::race::view::FogSettings,
    follows_reach: bool,
) -> Result<rc2k_core::race::view::FogSettings, BadInput> {
    use rc2k_core::race::look::{fog_settings, reach_of};
    let mut own = fog_settings(prefs, level, settings);
    if follows_reach {
        let reach = crate::race::frame_draw::view_reach(reach_of(prefs, level));
        own.length = rc2k_core::race::view::fog_length_of_reach(reach);
        if own.length == 0 || own.length as usize > crate::scene::fog::TABLE_LEN {
            return Err(BadInput(
                "a look's grid reach makes a fog table past its room",
            ));
        }
    }
    Ok(own)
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
    let mut bytes = race.course.stage_prefs.borrow().to_le_bytes();
    table.write_look(&mut bytes, checkpoint);
    put_prefs(race, scene, &bytes)
}

#[cfg(debug_ui)]
/// The stage's own preferences as the race set them up (before any section's look was written):
/// what the stage editor lays the sections' looks over. `None` before a race was set up.
pub fn own_prefs() -> Option<Vec<u8>> {
    state().own.clone()
}

#[cfg(debug_ui)]
/// The stage's own preferences when they are not `held` (the stage was loaded again since).
pub fn own_prefs_other_than(held: &[u8]) -> Option<Vec<u8>> {
    state()
        .own
        .as_ref()
        .filter(|own| own.as_slice() != held)
        .cloned()
}

#[cfg(debug_ui)]
/// The stage editor takes the table over: `Some(sections)` is the table the race follows from now
/// on (and when the stage is loaded again), `None` no table at all, the stage's own look. Refused:
/// the sections are not a table for the course (the reason is in the log).
pub fn edit(
    race: &Race,
    scene: &crate::scene::owner::Scene,
    sections: Option<Vec<Section>>,
) -> Result<(), Refused> {
    let finish = race.shared.vars().last_checkpoint;
    let table = sections
        .clone()
        .map(|sections| Sections::new(sections, finish))
        .transpose()
        .map_err(|why| {
            crate::program_log::log(&format!("race::sections: {why}"));
            NOT_USABLE
        })?;
    let (has_table, own) = {
        let mut kept = state();
        kept.editing = Some(sections);
        kept.applied = None;
        kept.lights_default = None;
        kept.table = table.map(Arc::new);
        let has_table = kept.table.is_some();
        ACTIVE.store(has_table, Ordering::Release);
        (has_table, kept.own.clone())
    };
    match (has_table, own) {
        (true, _) => apply_look(race, scene),
        // No table: the look the race had before any section's was written.
        (false, Some(own)) => put_prefs(race, scene, &own),
        (false, None) => Ok(()),
    }
}

#[cfg(debug_ui)]
/// The stage editor is done: the table is the course's own again at the next load.
pub fn stop_editing() {
    state().editing = None;
}

/// `bytes` as the race's preferences, with the light tables made from them.
fn put_prefs(race: &Race, scene: &crate::scene::owner::Scene, bytes: &[u8]) -> Result<(), Refused> {
    // A preferences file's own rule (`race::stage_prefs`): no rain or snow when it is switched off.
    let mut prefs = rc2k_core::race::stage_files::StagePrefsFile::from_held(bytes)?;
    prefs.clear_precipitation_range(race.shared.work().no_precipitation != 0);
    race.course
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

#[cfg(debug_ui)]
/// Where each checkpoint is on the course (the first point of its face, in the course file's
/// numbers), up to `most` of them: for the stage editor's drawing of the route. Refused: the course
/// is not held, or a checkpoint's face or point is outside it.
pub fn checkpoint_places(race: &Race, most: usize) -> Result<Vec<[i32; 3]>, BadInput> {
    let count = (race.shared.vars().checkpoint_count as usize).min(most);
    let checkpoints = race.shared.checkpoints();
    crate::race::course_places::with_faces_and_points(
        &race.course.stage.course,
        |faces, points| {
            let outside = BadInput("a checkpoint's face or point is outside the course");
            let mut places = Vec::with_capacity(count);
            for c in 0..count {
                let face = crate::race::checkpoints_store::face(checkpoints, c);
                let point = faces((face << 6).wrapping_add(4) as usize).ok_or(outside)?;
                let at = point.wrapping_mul(12) as usize;
                let (Some(x), Some(y), Some(z)) = (points(at), points(at + 4), points(at + 8))
                else {
                    return Err(outside);
                };
                places.push([x as i32, y as i32, z as i32]);
            }
            Ok(places)
        },
    )?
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

#[cfg(test)]
mod tests {
    use rc2k_core::race::look::{fog_between, fog_settings, overlay, reach_of};
    use rc2k_core::race::view::{Fog, FogSettings, fog_length_of_reach, fog_table, sky_level};

    /// The places of a change of look looked at: 0 to 1 in 512 steps.
    fn ts() -> impl Iterator<Item = f64> {
        (0..=512).map(|n| f64::from(n) / 512.0)
    }

    /// Whether a run of values never turns back (it may stand still).
    fn one_way<T: PartialOrd>(values: &[T]) -> bool {
        !(values.windows(2).any(|w| w[1] > w[0]) && values.windows(2).any(|w| w[1] < w[0]))
    }

    /// Whether the fogs along a change of look go one way: the sky's, and each level of the table
    /// (as far as the shortest table drawn).
    fn goes_one_way(fogs: &[Fog]) -> bool {
        let shortest = fogs.iter().map(|f| f.table.len()).min().unwrap_or(0);
        let sky: Vec<u32> = fogs.iter().map(|f| f.next).collect();
        one_way(&sky)
            && (0..shortest).all(|n| {
                let level: Vec<u8> = fogs.iter().map(|f| f.table[n]).collect();
                one_way(&level)
            })
    }

    /// The sky seen `t` of the way through a change of look: the old look's sky under its level,
    /// the new one's over it as see-through as the change has still to go (a level of 0 the sky
    /// clear, 0xFF all fog), in thousandths.
    fn sky_seen(levels: [u32; 2], t: f64) -> i64 {
        let clear = |level: u32| f64::from(0xFF - level);
        ((clear(levels[0]) * (1.0 - t) + clear(levels[1]) * t) * 1000.0).round() as i64
    }

    /// A car's view's own parts of the fog (a sun; the table `length` long).
    fn view(length: u32) -> FogSettings {
        FogSettings {
            low: 0,
            high: 0,
            scale: [0x40, 0x100],
            near: 0,
            far: 0,
            start: 0,
            end: 0,
            length,
        }
    }

    /// Every kept build of a course program in a folder of the programs' cache (`RC2K_KEPT_BUILDS`,
    /// e.g. a copy of `var/cache/programs` after the connected rallies were driven): at every change
    /// of look of its sections, at every draw distance level and for several noises, as a car's
    /// view draws it (the reach in force mixed as the rest of the look, so the table drawn changes
    /// its length in steps), the fog goes one way from the one look to the other, each sky keeps
    /// its own look's level and the sky seen goes one way. Printed: the changes whose sky seen
    /// turned back with the fog made from the mixed figures, and with each sky's level taken over
    /// the length drawn.
    #[test]
    #[ignore = "needs a folder of kept course builds (RC2K_KEPT_BUILDS)"]
    fn every_kept_courses_changes_of_look_fog_one_way() {
        use rc2k_core::programs::{cache, key::CacheKey, key::Digest, prepared::Prepared};
        let dir = std::env::var("RC2K_KEPT_BUILDS").expect("RC2K_KEPT_BUILDS");
        let mut names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| n.ends_with(".bin"))
            .collect();
        names.sort();
        let (mut changes, mut turned_mixed, mut turned_drawn) = (0, 0, 0);
        for name in &names {
            let key = CacheKey(Digest::from_hex(name.trim_end_matches(".bin")).unwrap());
            let bytes = std::fs::read(std::path::Path::new(&dir).join(name)).unwrap();
            let output = cache::decode_build(&bytes, &key).unwrap();
            let result = rc2k_core::programs::output::decode_course_result(
                &output,
                &crate::programs::course_build::RESULT_CONTEXT,
            )
            .unwrap();
            let sections = Prepared::new(result).unwrap().sections();
            for (n, pair) in sections.windows(2).enumerate() {
                if pair[1].blend.is_none() {
                    continue;
                }
                let (a, b) = (&pair[0].look.prefs, &pair[1].look.prefs);
                changes += 1;
                let (mut mixed, mut drawn_level) = (false, false);
                for level in 0..5 {
                    let own = |p: &[u8]| {
                        let length = fog_length_of_reach(reach_of(p, level));
                        fog_settings(p, level, &view(length))
                    };
                    let (sa, sb) = (own(a), own(b));
                    for noise in [0, 0x8000, 0xFF00] {
                        let mut live = a.clone();
                        let (mut fogs, mut seen, mut seen_mixed, mut seen_drawn) =
                            (vec![], vec![], vec![], vec![]);
                        for t in ts() {
                            overlay(&mut live, a, b, t);
                            let length = fog_length_of_reach(reach_of(&live, level));
                            let between = fog_between(noise, &sa, &sb, t, length);
                            assert_eq!(
                                between.skies,
                                [sa, sb].map(|s| sky_level(noise, &s)),
                                "{name}: section {}",
                                n + 2
                            );
                            seen.push(sky_seen(between.skies, t));
                            fogs.push(between.fog);
                            let mixed =
                                fog_table(noise, &fog_settings(&live, level, &view(length)));
                            seen_mixed.push(sky_seen([mixed.next; 2], t));
                            let at_drawn = [a, b]
                                .map(|p| sky_level(noise, &fog_settings(p, level, &view(length))));
                            seen_drawn.push(sky_seen(at_drawn, t));
                        }
                        let what = format!(
                            "{name}: the change into section {}, level {level}, noise {noise}",
                            n + 2
                        );
                        assert!(goes_one_way(&fogs), "{what}: the fog");
                        assert!(one_way(&seen), "{what}: the sky seen");
                        mixed |= !one_way(&seen_mixed);
                        drawn_level |= !one_way(&seen_drawn);
                    }
                }
                turned_mixed += usize::from(mixed);
                turned_drawn += usize::from(drawn_level);
                if mixed || drawn_level {
                    eprintln!(
                        "{name}: the change into section {} turned back with the mixed figures: {mixed}, with the skies' levels over the length drawn: {drawn_level}",
                        n + 2
                    );
                }
            }
        }
        assert!(
            changes > 0,
            "no change of look in {} kept builds",
            names.len()
        );
        eprintln!(
            "{} kept builds, {changes} changes of look one way; the sky seen turned back at {turned_mixed} with the mixed figures, at {turned_drawn} with the skies' levels over the length drawn",
            names.len()
        );
    }
}
