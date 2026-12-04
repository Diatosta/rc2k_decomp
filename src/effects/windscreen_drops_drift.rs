//! `effects::windscreen_drops_drift`: the windscreen drops' drift from the view's moves. The drift
//! is 0 on the first two calls; after that the view's move (the settings' `listener_car_place` less
//! the kept place, times the clock constant) less the decayed last move is turned by the adjugate of the
//! view's turn and by a turn about x by the drift's angle, then negated into the drops' move and
//! scaled into the drift; the move and place are kept for the next frame.
//!
//! Works on the effects settings.
//!
//! The x87 runs are plain Rust on the x87 model (`math::x87_float`) (the three values it keeps on
//! the x87 stack across the two calls kept as 80 bits). Refuses null settings, before anything.

use crate::effects::adjugate3::adjugate3;
use crate::effects::setup_store::MarksClock;
use crate::effects::turn_point::by_rows_wide;
use crate::effects::windscreen_drop_vars_store::{WindscreenDropVars, WindscreenDrops};
use crate::errors::Refused;
use crate::math::matrix3::{Axis, extended, turn_matrix3_plain};
use crate::math::x87_float::{self as bh, stf};
use crate::race::effects_settings_store::EffectsSettings;
use crate::race::owner_frame::Frame;

pub(super) fn windscreen_drops_drift(
    frame: &Frame,
    drops: &WindscreenDrops,
    effects: &crate::effects::owner::Effects,
) -> Result<(), Refused> {
    let m = effects.settings()?;
    let marks = effects.settings()?;
    drops.tilt.borrow_mut().point = [0.0; 3];
    let mut hex = drops.hex.borrow_mut();
    let first: u32 = hex.started;
    hex.started = 1;
    if first != 0 {
        let second: u32 = hex.moved;
        hex.moved = 1;
        if second != 0 {
            view_moved_x87(&mut hex, &m, &effects.setup.clock.borrow());
            let view = frame.view_kept.borrow().view_place;
            for col in 0..3usize {
                let v = [view[col], view[4 + col], view[8 + col]];
                for (k, x) in v.into_iter().enumerate() {
                    hex.turn[3 * col + k] = x;
                }
            }
            hex.adjugate = {
                let mut adjugate = hex.adjugate;
                adjugate3(&hex.turn, &mut adjugate);
                adjugate
            };
            // Two temporaries and the three 80-bit values kept across the two calls.
            let mut temps = [0.0f32; 2];
            let mut kept = [0u8; 30];
            let adjugate = hex.adjugate;
            drift_turned_x87(&hex, &adjugate, &mut temps, &mut kept);
            let angle = hex.angle;
            turn_matrix3_plain(Axis::X, &mut hex.turn, extended(angle))?;
            let turn = hex.turn;
            drift_back_x87(&mut hex, drops, &turn, &mut temps, &kept);
        }
        move_kept_x87(&mut hex, &m, &effects.setup.clock.borrow());
    }
    for (k, v) in [
        marks.listener_car_place[0],
        marks.listener_car_place[1],
        marks.listener_car_place[2],
    ]
    .into_iter()
    .enumerate()
    {
        hex.kept_place[k] = v;
    }
    Ok(())
}

/// How far the view's place (the settings' `listener_car_place`) has moved from the kept place,
/// times the clock constant.
fn place_moved(hex: &WindscreenDropVars, m: &EffectsSettings, c: &MarksClock) -> [f32; 3] {
    std::array::from_fn(|k| {
        stf((ld_word(m.listener_car_place[k]) - bh::ld(hex.kept_place[k])) * bh::ld(c.reciprocal))
    })
}

/// The view's move (the settings' `listener_car_place` less the kept place, times the clock
/// constant), less the last move, plus the last move times the drift's decay, as plain Rust on
/// the x87 model, in the same order.
fn view_moved_x87(hex: &mut WindscreenDropVars, m: &EffectsSettings, c: &MarksClock) {
    hex.view_move = place_moved(hex, m, c);
    for k in 0..3 {
        hex.move_change[k] = stf(bh::ld(hex.view_move[k]) - bh::ld(hex.kept_move[k]));
    }
    for k in 0..3 {
        hex.move_change[k] =
            stf(bh::ld(hex.kept_move[k]) * bh::ld(hex.decay[k]) + bh::ld(hex.move_change[k]));
    }
}

/// The arithmetic before the matrix turn as plain Rust on the x87 model, in the same order: the
/// move change turned by `m`; the first two results go through floats (`t` keeps them), the third
/// stays whole, and the three are kept as 80-bit values in `l`.
fn drift_turned_x87(hex: &WindscreenDropVars, m: &[f32; 9], t: &mut [f32; 2], l: &mut [u8; 30]) {
    let turned = by_rows_wide(m, hex.move_change.map(bh::ld));
    *t = [stf(turned[0]), stf(turned[1])];
    let parts = [bh::ld(t[0]), bh::ld(t[1]), turned[2]];
    for (n, part) in parts.into_iter().enumerate() {
        l[10 * n..10 * n + 10].copy_from_slice(&bh::f80(part));
    }
}

/// The arithmetic after the matrix turn as plain Rust on the x87 model, in the same order: the
/// three kept 80-bit values turned by `m` (the first two results go through floats, `t` keeps
/// them) are the drift (the first negated) and, times `result_k`, the tilt's point.
fn drift_back_x87(
    hex: &mut WindscreenDropVars,
    drops: &WindscreenDrops,
    m: &[f32; 9],
    t: &mut [f32; 2],
    l: &[u8; 30],
) {
    let kept = |at: usize| bh::from_f80(std::array::from_fn(|i| l[at + i]));
    let turned = by_rows_wide(m, [kept(0), kept(10), kept(20)]);
    *t = [stf(turned[0]), stf(turned[1])];
    let drift = [-bh::ld(t[0]), bh::ld(t[1]), turned[2]];
    for (k, part) in drift.into_iter().enumerate() {
        hex.drift[k] = stf(part);
        drops.tilt.borrow_mut().point[k] = stf(part * bh::ld(hex.result_k[k]));
    }
}

/// `move_kept`'s arithmetic as plain Rust on the x87 model, in the same order.
fn move_kept_x87(hex: &mut WindscreenDropVars, m: &EffectsSettings, c: &MarksClock) {
    hex.kept_move = place_moved(hex, m, c);
}

use crate::effects::plain::ld_word;

#[cfg(test)]
mod tests;
