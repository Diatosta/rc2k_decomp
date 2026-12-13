//! `menu::service_pass`: the service area between stages. The money is cleared, the service
//! minutes go up by 900 and `event_goes_on` is set; for each counted player taking part when the
//! service is due: the inspection's screen, the fade in, the figures (`menu::driver_stats`),
//! the repair flags cleared, the service page (`menu::service_area::service_area_loop`; a yes to leaving
//! ends it all), the repairs (`service::apply_repairs`), the entry kind; a player now out
//! (`entry` 2) gets the faults and the inspection page and is counted in `event_out`, its `service_spent`
//! takes the money x 100. When every player is out, `event_goes_on` is cleared; `service_due`
//! is cleared at the end.
//!
//! Refuses a player count of 0 or past 4, a player missing, a taking-part player's car without its
//! table, before anything.

use crate::errors::Refused;
use crate::menu::owner::Menus;
use crate::menu::screen_id::ScreenId;
use crate::menu::screen_loop::{Entry, run_screen};
use crate::menu::standings::*;
// service::service_area_loop
pub fn service_pass(menus: &Menus, entry: &Entry) -> Result<(), Refused> {
    let data = entry.owners.data;
    let screens = &menus.screens;
    // The logic is in `rc2k_core::menu::passes` (who is serviced, the minutes, the money, the
    // pauses, `goes_on`).
    use rc2k_core::menu::passes;
    let players = counted_players(&menus.screens, &data.slots)?;
    let due = menus.screens.event.read().service.due;
    for &p in &players {
        if due && passes::takes_part(p.get().participation()) {
            crate::menu::driver_stats::car_table(p, data)?;
        }
    }
    menus.screens.state.write().driver_stats.money = 0u32;
    menus.screens.event.write().service.minutes =
        passes::more_minutes(menus.screens.event.read().service.minutes);
    menus.screens.event.write().event_goes_on = true;
    'all: {
        for (n, &p) in players.iter().enumerate() {
            menus.screens.event.write().current_player = n as u32;
            let taking = p.get().participation();
            if !passes::serviced(taking, || menus.screens.event.read().service.due) {
                continue;
            }
            crate::menu::inspection_screen::inspection_screen(entry.owners)?;
            crate::system::pause::pause(entry.owners, passes::SCREEN_PAUSE);
            crate::menu::fade_in::fade_in(entry.owners)?;
            crate::system::pause::pause(entry.owners, passes::FADE_PAUSE);
            data.service.repair_time.set(0);
            crate::menu::driver_stats::driver_stats(screens, data)?;
            menus.screens.state.write().menus.service_flag = false;
            crate::menu::reset_driver_condition::reset_driver_condition(data)?;
            crate::service::clear_repair_flags::clear_repair_flags(&data.service);
            for _ in 0..passes::DROPPED_KEYS {
                crate::input::take_key::take_key(entry.owners.input);
            }
            // A program's rally may have its own service (pages that repair the car as the player
            // chooses); without one the game's service area is shown and its work done.
            if crate::programs::rally::service(entry.owners, p)?
                == crate::programs::rally::Service::Game
            {
                run_screen(ScreenId::ServiceArea, entry)?;
                if menus.tables.pages.read().said_yes {
                    break 'all;
                }
                crate::service::apply_repairs::apply_workshop_repairs(entry.owners)?;
            }
            crate::menu::set_player_entry_kind::set_player_entry_kind(menus, data)?;
            if passes::failed_inspection(p.get().participation()) {
                crate::menu::inspection_faults::inspection_faults(menus, data)?;
                run_screen(ScreenId::InspectionArea, entry)?;
                if menus.tables.pages.read().said_yes {
                    break 'all;
                }
                menus.screens.event.write().event_out =
                    menus.screens.event.read().event_out.wrapping_add(1);
            }
            let spent = passes::spent(menus.screens.state.read().driver_stats.money);
            p.update(|q| q.service_spent = spent);
        }
        if !passes::goes_on(
            menus.screens.event.read().event_out,
            menus.screens.event.read().player_count,
        ) {
            menus.screens.event.write().event_goes_on = false;
        }
    }
    menus.screens.event.write().service.due = false;
    Ok(())
}
