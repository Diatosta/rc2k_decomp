//! One network race ("NET: Lets rally"): sets the race up, then runs empty frames until Escape
//! or until everyone is waiting (`net::race_wait`); then the messages are taken and the race
//! driven (`net::lets_race`); afterwards everything is tidied and the menus' state restored. If
//! the race was not left (Escape, or the car not finishing), its time is recorded
//! (`net::race_over`).

use crate::errors::Refused;
use crate::net::lobby::{log_bytes, run_frame};
use crate::owners::Owners;
use crate::race::viewer_screen_store::texts;
use rc2k_core::net::record;

/// True when the link ends: no player but the host, Escape, or the car not finished.
pub(crate) fn lets_rally(o: Owners<'static>) -> Result<bool, Refused> {
    let (race, net, sound) = (o.race, o.net, o.sound);
    use crate::race::sound_tables;
    log_bytes(
        &crate::race::viewer_screen_store::NET_TEXTS.text(texts::NET_LETS_RALLY),
        true,
        2,
    );
    net.lobby().vals_mut().racing = true;
    let own = net.vars.player_block(net.race_slot.player())?.record.get();
    race.shared.state.data_mut().settings.race_mode = 1;
    race.shared.state.data_mut().settings.run_kind = 0;
    // The logic is in `rc2k_core::net::record` (`CAR`, `COLOURS`, `first_not_host`).
    race.shared.state.data_mut().settings.car_kind_current = own.byte(record::CAR) as u32;
    race.shared.state.controls[0].set_gearing(own.byte(record::COLOURS) as u32);
    let state = |n: u32| net.vars.player_block_or_end(n).record.state();
    if record::first_not_host(net.race_slot.players(), state).is_none() {
        return Ok(true);
    }
    // The host's computer drivers, known before the sound objects are made for the cars.
    net.race_slot.set_bots(crate::net::bots::listed_count(net));
    crate::sound::stop_music::stop_music(o);
    crate::race::race_shell::set_race_screen_mode(o.gfx, o.system);
    crate::menu::show_loading_picture::show_loading_picture_in(o)?;
    sound_tables::set_up_race_sound_objects(o, &sound_tables::ObjectVars::of(sound))?;
    crate::sound::set_up_race_sounds::set_up_race_sounds(o)?;
    crate::net::set_up_race::set_up_race(race, &net.vars, o)?;
    // On a course a program builds, the others hear what this machine built.
    crate::net::course::tell_built(net);
    let tick = crate::clock::tick_count::tick_count(&o.system.session.picture_clock).get();
    net.lobby().vals_mut().listed_at = tick;
    net.lobby().vals_mut().sync_clock = tick;
    net.vars.sync_first.set(true);
    crate::net::list_players::refresh_players(net)?;
    // The race's time and whether the car did not finish; Escape leaves the second 1.
    // The pad's Back sends Escape; Start (the race's pause button) leaves too.
    let pad_at_start = o.input.pad_marker();
    let waited = loop {
        run_frame(o, || Ok::<(), Refused>(()))?;
        if crate::input::take_key::take_key(o.input) == 1 || o.input.pad_start_since(pad_at_start) {
            break Waited::Raced(1, true);
        }
        // The host found a machine that built another course: no race, back to the lobby.
        if let Some(why) = crate::net::course::called_off() {
            break Waited::CalledOff(why);
        }
        if crate::net::race_wait::race_wait(net, &o.system.session.picture_clock)? {
            crate::gfx::clear_front_surface::clear_front_surface(o.gfx, o.system)?;
            crate::net::copy_received::copy_received(net, &mut net.lock_received())?;
            let (time, not_finished) = crate::net::lets_race::lets_race(o)?;
            break Waited::Raced(time, not_finished);
        }
    };
    crate::race::race_end::tidy_everything(race, o)?;
    // The race's course is not the next one's: the menus choose their own.
    crate::mods::stage_redirect::clear();
    crate::net::course::finish();
    crate::sound::stop_music::stop_music(o);
    crate::shell::screen::set_menu_mode_now(o.gfx, o.system);
    crate::menu::show_loading_picture::show_loading_picture_in(o)?;
    sound_tables::clear_race_sound_objects(o)?;
    crate::sound::apply_settings::apply_settings(o)?;
    crate::scene::set_up_engine::set_up_engine_in(race, o.scene)?;
    crate::scene::set_up_front_end_scene::set_up_front_end_scene_in(o)?;
    crate::scene::set_up_engine::set_up_engine_in(race, o.scene)?;
    let (time, not_finished) = match waited {
        Waited::Raced(time, not_finished) => (time, not_finished),
        Waited::CalledOff(why) => {
            // Back in the lobby as before the race: not ready, not waiting, no time.
            net.vars.all_raced.set(false);
            net.vars.race_over.set(false);
            net.vars.own.set_state(net.vars.own.state().called_off());
            crate::net::list_players::refresh_players(net)?;
            crate::menu::net_screens::show_message::show_text(
                o,
                &crate::notices::text_with(rc2k_core::strings::own::id::NET_RACE_CALLED_OFF, &why),
            )?;
            return Ok(false);
        }
    };
    if not_finished {
        return Ok(true);
    }
    net.lobby().vals_mut().replay_kept = race.shared.replay_file().replay_closed == 1;
    crate::saves::auto_save::save_network_replay(o)?;
    crate::net::race_over::race_over(net, time)?;
    Ok(false)
}

/// How the wait for the race's start ended.
enum Waited {
    /// The race was driven (or left with Escape): this machine's time and whether its car did not
    /// finish.
    Raced(u32, bool),
    /// The host called the race off, for the reason given: a machine built another course.
    CalledOff(String),
}
