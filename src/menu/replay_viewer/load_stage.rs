//! With a replay open (`replay_open`), loads its stage for the
//! viewer. The front end's 3D is tidied (`race::render3d_tidy`, `race::objects_tidy`,
//! `race::release_textures`), the race's screen mode is set (`race::set_race_screen_mode`) and
//! the loading picture shown (`menu::show_loading_picture`). From the replay's header come the
//! game mode, players, cars and options (`header_mode` and the words after it go into
//! `RaceState.settings.run_kind`, `one_player`, `car_kind_current`, `car_kind_first` and both
//! cars' `codriver_sex`; both cars' `controller` are set to 0 and `race_mode` to the players'
//! count; the co-driver's door goes into `RaceState.settings.cars[0].race_number` and the cars'
//! block, logged as "doornr="). The cars' tyres (`RaceVars::car_tyres`) are those the replay's
//! first second has. The race's graphics options (`RaceVars::graphics`) are the
//! player's (the options pages'), as a race's are, so that a replay looks the same opened at the
//! game's start or after a race. Then the race's sounds are set up
//! (`race::set_up_race_sound_objects`, `sound::set_up_race_sounds`), the fonts built unless there
//! are some (`gfx::build_fonts`, `viewer_fonts_built` 1), the header read in
//! (`race::read_replay_header`), an arcade race's level and its settings put back as the race had
//! them (`race::arcade_level::set_for_replay`), the stage loaded (`race::load_stage`), the sounds reset
//! (`race::reset_race_sounds`), the page's palettes made (`palettes`) and
//! `viewer_stage_loaded` set to 1. In every case the pending key is taken last
//! (`input::take_key`).

use crate::errors::Refused;
use crate::owners::Owners;
use crate::race::owner::Race;
use crate::race::state_store::{Word, state_word};
use rc2k_core::words::optional_to_word;

const DOOR_TEXT: &std::ffi::CStr = c"doornr=";

/// The header's settings as (to, from).
fn settings(race: &Race) -> [(Word, u32); 5] {
    let work = race.replay_work();
    [
        (state_word!(settings.run_kind), work.header_mode),
        (state_word!(settings.car_kind_current), work.header_kind_0),
        (state_word!(settings.car_kind_first), work.header_kind_1),
        (
            state_word!(settings.cars[0].codriver_sex),
            work.header_codriver_sex_0,
        ),
        (
            state_word!(settings.cars[1].codriver_sex),
            work.header_codriver_sex_1,
        ),
    ]
}

/// The stage of a mod the replay was made on, in force for its load, or the course of a mod's
/// program it was made on (chosen, to be built where the race loads); the game's own stage when it
/// was made on one. Refused, naming it, when the replay was made on a stage of a mod this
/// install does not have switched on: its course would be another stage's.
fn select_replays_stage(race: &Race) -> Result<(), Refused> {
    let (named, program) = {
        let v2 = race.replay.v2().lock();
        let ext = v2.ext.as_ref();
        (
            ext.and_then(|e| e.stage.clone()),
            ext.and_then(|e| e.program.clone()),
        )
    };
    if let Some(program) = program {
        // The course is built again (or read from the kept build) where the race loads, and
        // refused there unless it is the program and the course the replay was made on.
        crate::mods::stage_redirect::clear();
        crate::race::program_course::choose(Some(crate::race::program_course::Chosen {
            rally: program.rally.clone(),
            // A replay plays one course, which no ledger of the rally's drives is kept from.
            drive: 0,
            mod_id: program.mod_id.clone(),
            args: program.args.clone(),
            stages: program.stages.clone(),
            document: program.document.clone(),
            // The rules the race was driven under, not the settings in force now.
            rules: program.rules,
            may_differ: race.replay.v2().lock().course_may_differ,
            expect: Some(program),
        }));
        return Ok(());
    }
    let Some(named) = named else {
        crate::mods::stage_redirect::clear();
        crate::race::program_course::finish();
        return Ok(());
    };
    let Some(stage) = crate::mods::stage(&named) else {
        crate::program_log::log(&format!(
            "replay: made on the stage {named} of a mod that is not in force"
        ));
        return Err(crate::errors::Recover(
            "This replay was made on a stage of a mod that is not switched on (see rc2k.log).",
        )
        .into());
    };
    crate::race::program_course::finish();
    crate::mods::stage_redirect::select(Some(&stage));
    Ok(())
}

/// The way the replay's stage was driven, which the stage is loaded in (`RaceVars::direction`):
/// the one the file records, else the one its sealed header keeps for its stage. Refused, with
/// the reason, when neither says: the stage loaded the other way would not be the one driven.
fn set_replays_direction(race: &Race) -> Result<(), Refused> {
    let recorded = race
        .replay
        .v2()
        .lock()
        .ext
        .as_ref()
        .and_then(|e| e.direction);
    let header_stage = race.replay_work().header_stage;
    let sealed = crate::race::replay::sealed_choice(race);
    let direction = rc2k_core::race::replay::replay_direction(recorded, sealed, header_stage)
        .map_err(|reason| {
            crate::program_log::log(&format!(
                "replay: its stage's way is not known (recorded {recorded:?}, sealed {sealed:?}, stage {header_stage})"
            ));
            crate::errors::Recover(reason)
        })?;
    race.shared.vars_mut().direction = direction;
    Ok(())
}

pub fn viewer_load_stage(race: &'static Race, o: Owners<'static>) -> Result<(), Refused> {
    let (gfx, sound, scene) = (o.gfx, o.sound, o.scene);
    let shared = &race.shared;
    use crate::race::{race_end, race_shell, sound_tables, stage_free, stage_loading};
    crate::remote::shots_loading(race, o.race.effects.get(), &o.system.session.picture_clock);
    if shared.replay_open() {
        stage_free::render3d_tidy(race, &scene.scratch)?;
        stage_free::objects_tidy(race, &scene.scratch)?;
        race_end::release_textures(o.scene, o.gfx);
        race_shell::set_race_screen_mode(gfx, o.system);

        crate::menu::show_loading_picture::show_loading_picture_in(o)?;
        for (to, from) in settings(race) {
            shared.state.set_word(to, from);
        }
        // The player's graphics options, as a race takes them (`settings_copy::copy_settings_in`).
        shared.vars_mut().graphics = o.menus.options.snapshot().visual();
        // The sound module's player count takes the header's setting too.
        sound
            .threads
            .shared
            .set_players(race.replay_work().header_one_player);
        shared.state.controls[0].set_controller(0);
        shared.state.controls[1].set_controller(0);
        shared.state.data_mut().settings.race_mode = sound.threads.shared.players();
        // The door number is the low byte of the first dword of `after_header`.
        let door = race.replay_work().after_header[0] & 0xFF;
        shared.state.data_mut().settings.cars[0].race_number = door;
        race.car_blocks_mut().cars[0].start_slot_value = door;
        crate::logfile::log_write::log_nul(&DOOR_TEXT, false, 1);
        crate::logfile::log_int::log_int(door as i32, true, 1);

        // A network race's replay is a one-player one with a car for each machine: its sound
        // objects serve both of the first two cars, as a two-player race's.
        let both_cars =
            race.replay_work().header_one_player == 1 && race.replay_work().header_cars >= 2;
        // A replay of more than two cars (the own format's) is heard with every car.
        let every_car = crate::race::heard_cars::every_car_kinds(race);
        sound_tables::set_up_viewer_race_sound_objects(
            o,
            &sound_tables::ObjectVars::of(sound),
            both_cars,
            every_car.as_deref(),
        )?;
        crate::sound::set_up_race_sounds::set_up_race_sounds(o)?;
        if gfx.fonts.font_block.palettes.get() == 0 {
            crate::gfx::build_fonts::build_fonts_in(gfx, o.system, o.strings)?;
            shared.replay_file_mut().viewer_fonts_built = 1;
        }
        crate::race::read_replay_header::read_replay_header(race)?;
        race_shell::set_replay_needle_signs(race);
        // The tyres the replay's cars raced on, which their wheels' pictures go by, not those last
        // chosen in the menus.
        shared.vars_mut().car_tyres = race.viewer_buffers().start_tyres.map(optional_to_word);
        select_replays_stage(race)?;
        set_replays_direction(race)?;
        // An arcade race's level, stage, rivals, pace and clock as its race had them.
        let arcade = race.replay.v2().lock().ext.as_ref().and_then(|e| e.arcade);
        crate::race::arcade_level::set_for_replay(&mut shared.vars_mut(), arcade);
        // The opponents' settings and ghost mode its race was played by.
        let rules = race.replay.v2().lock().ext.as_ref().and_then(|e| e.rules);
        crate::race::opponents::begin_replay(race, rules);
        // A replay looks the same at every viewing: its random numbers start from its own seed.
        crate::menu::launch::seed_next_stage(rc2k_core::race::replay::viewing_seed(
            race.replay_work().header_seed,
        ));
        { stage_loading::load_stage(race, o) }?;
        race_end::reset_race_sounds(&race_end::SoundVars::game(sound), o)?;
        crate::menu::replay_viewer::palettes::viewer_palettes(shared, scene, gfx, o.system)?;
        // A network race's replay is lit by its players' cars (`frame_draw::lamp_cars`).
        let players = race.replay.v2().lock().network_players();
        shared.view_mut().network_replay_players = players.map_or(0, |cars| u32::from(cars.0));
        shared.replay_file_mut().viewer_stage_loaded = 1;
    }
    crate::input::take_key::take_key(o.input);
    Ok(())
}
