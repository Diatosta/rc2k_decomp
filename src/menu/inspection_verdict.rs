//! `menu::inspection_verdict`: the current player's (`event.current_player`) inspection
//! verdict. The penalties (the penalties ..) of its inspected parts at or past their
//! limits whose flag in the service box flags (index + 2) is 0 added up; 100
//! less that into the inspection score; the player's `entry` 1 when that is at least 100 (no
//! penalty), else 2.
//!
//! Refuses a current player past 3 or missing, before anything.
use crate::errors::{BadInput, Refused};
use crate::menu::owner::Menus;
use crate::menu::standings::*;

pub fn inspection_verdict(
    menus: &Menus,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    let n: u32 = menus.screens.event.read().current_player;
    if n >= 4 {
        return Err(BadInput("a current player past 3 or missing").into());
    }
    let p = player(&data.slots, n);

    let fault = crate::errors::Fault::default();
    let v = rc2k_core::menu::inspection::verdict(
        |k| fault.ok(past_limit(&menus.screens, p, k as u32)),
        |k| data.service.repair_flags.get(k + 2),
        |k| menus.screens.state.read().driver_stats.penalties[k],
    );
    fault.check()?;
    menus.screens.state.write().driver_stats.score = v.score;
    p.update(|q| q.set_participation(v.kind));

    Ok(())
}
