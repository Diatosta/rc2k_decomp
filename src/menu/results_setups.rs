//! The set-ups of the players' results screens:
//! - `rank_stage_times` / `rank_totals`: the four players sorted by stage time (or total); the
//!   order goes into `results.order` and the places 1 .. 4 into the players' figures.
//! - `score_four_players`: per player the total before, the place's points, the time bonus (the
//!   stage record's time less the player's, 0 when greater), the player's top speed as extra
//!   points, their sum and the new total.
//! - `score_two_players`: the same for two, with the places worked out here (1 and 2, or 2 and 1
//!   when the second's time is below the first's).
//!
//! Refused before anything is written: a missing player record or stage record, a position past
//! 16, an offset past the four.

use crate::errors::{BadInput, Refused};
use crate::menu::captions_store;
use crate::menu::owner::Menus;
use crate::menu::owner::Screens;
use crate::system::owner::System;

const POSITION_LIMIT: u32 = 16;

fn players<'a>(
    n: u32,
    data: &'a crate::game_data::owner::GameData,
) -> Result<Vec<crate::menu::standings::PlayerCell<'a>>, Refused> {
    (0..n)
        .map(|k| {
            crate::game_data::player::player(&data.slots, k)
                .ok_or_else(|| BadInput("a player past the four").into())
        })
        .collect()
}

/// The index of the player whose record is at byte `offset` of the player table.
fn player_at(offset: u32) -> Result<usize, Refused> {
    if offset > 12 || !offset.is_multiple_of(4) {
        return Err(BadInput("an offset past the four players").into());
    }
    Ok(offset as usize / 4)
}

/// The ranking of `rank_stage_times` (`by_totals` false) or `rank_totals`.
pub fn rank(
    menus: &Menus,
    by_totals: bool,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    let values: Vec<u32> = if by_totals {
        menus
            .play
            .results
            .read()
            .players
            .iter()
            .map(|p| p.total)
            .collect()
    } else {
        players(4, data)?.iter().map(|&r| r.get().time).collect()
    };
    let pairs =
        rc2k_core::menu::results::rank([values[0], values[1], values[2], values[3]], by_totals);
    let targets: Vec<usize> = pairs
        .iter()
        .map(|&(o, _)| player_at(o))
        .collect::<Result<_, _>>()?;
    {
        let mut results = menus.play.results.write();
        for (k, &(o, _)) in pairs.iter().enumerate() {
            results.order[k] = o;
        }
    }
    menus.screens.draw_work.write().button_y = 3;
    {
        let mut results = menus.play.results.write();
        for (k, &to) in targets.iter().enumerate() {
            results.players[to].position = k as u32 + 1;
        }
    }
    Ok(())
}

/// The stage record's `race_stage`, the time the bonus is counted from.
fn stage_time(screens: &Screens, system: &System) -> Result<u32, Refused> {
    let records = system.records().stage_tables().group_event_table(
        screens.event.read().stage.group,
        screens.event.read().stage.sub,
    )?;
    Ok(crate::records::stages_store::row(
        &system.records().stage_tables(),
        records,
        screens.event.read().stage.number,
    )?
    .record(&system.records().stage_tables())?
    .race_stage())
}

fn points(position: u32) -> Result<u32, Refused> {
    if position >= POSITION_LIMIT {
        return Err(BadInput("a position past the points table").into());
    }
    Ok(captions_store::PLACE_POINTS[position as usize])
}

/// `menu::score_four_players` (`n` 4) or `score_two_players` (`n` 2).
pub fn score(
    menus: &Menus,
    system: &System,
    n: usize,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    let records = players(n as u32, data)?;
    let target = stage_time(&menus.screens, system)?;
    let times: Vec<u32> = records.iter().map(|&r| r.get().time).collect();
    let positions: Vec<u32> = if n == 2 {
        rc2k_core::menu::results::two_places([times[0], times[1]]).to_vec()
    } else {
        (0..n)
            .map(|k| menus.play.results.read().players[k].position)
            .collect()
    };
    let earned: Vec<u32> = positions
        .iter()
        .map(|&q| points(q))
        .collect::<Result<_, _>>()?;
    let mut results = menus.play.results.write();
    for player in &mut results.players[..n] {
        player.before = player.total;
    }
    if n == 2 {
        results.players[0].position = positions[0];
        results.players[1].position = positions[1];
    }
    for (k, player) in results.players[..n].iter_mut().enumerate() {
        let sc = rc2k_core::menu::results::score(
            player.before,
            earned[k],
            times[k],
            target,
            records[k].get().figure,
        );
        player.points = sc.points;
        player.time_bonus = sc.bonus;
        player.extra = sc.extra;
        player.sum = sc.sum;
        player.total = sc.total;
    }
    Ok(())
}

pub(super) fn rank_stage_times(
    menus: &Menus,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    rank(menus, false, data)
}

pub(super) fn rank_totals(
    menus: &Menus,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    rank(menus, true, data)
}

pub(super) fn score_four_players(
    menus: &Menus,
    system: &System,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    score(menus, system, 4, data)
}

pub(super) fn score_two_players(
    menus: &Menus,
    system: &System,
    data: &crate::game_data::owner::GameData,
) -> Result<(), Refused> {
    score(menus, system, 2, data)
}
