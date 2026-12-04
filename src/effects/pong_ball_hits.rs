//! `effects::pong_ball_hits`: when the pong ball overlaps the bat (`effects::pong`'s four
//! compares): a hit (`PongState.hits` plus 1), four more steps a frame (`PongState.steps`), the
//! ball a step back, and its new way: from the bat's centre to the ball's
//! (`PongState.ball_centre[0]` .. `PongState.difference[1]`; an across of exactly 0 bits less
//! `PongRules.nudge`), made one long times `MarksFloats.one`, times `PongRules.way_scale[0]` /
//! `PongRules.way_scale[1]`.
//!
//! The x87 runs are plain Rust on the x87 model (`math::x87_float`).

use crate::effects::pong::{self};
use crate::effects::pong_store::{Pong, PongRules, PongState};
use crate::math::x87;

/// The centres and their difference.
fn centres(pong: &Pong) {
    centres_x87(&mut pong.state.borrow_mut(), &pong.rules);
}

/// The difference made one long, scaled.
fn new_way(pong: &Pong, effects: &crate::effects::owner::Effects) {
    new_way_x87(
        &mut pong.state.borrow_mut(),
        &pong.rules,
        effects.setup.floats.one,
    );
}

pub fn pong_ball_hits(pong: &Pong, effects: &crate::effects::owner::Effects) {
    let (over, _) = pong::overlap(pong);
    if !over {
        return;
    }
    {
        let mut p = pong.state.borrow_mut();
        p.hits = p.hits.wrapping_add(1);
        p.steps = p.steps.wrapping_add(4);
        for n in 0..2 {
            p.ball[n] = x87::sub(p.ball[n], p.ball_way[n]);
        }
    }
    centres(pong);
    let across = pong.state.borrow().difference[0];
    if across == 0.0 && across.is_sign_positive() {
        let mut p = pong.state.borrow_mut();
        p.difference[0] = x87::sub(p.difference[0], pong.rules.nudge);
    }
    new_way(pong, effects);
    let mut p = pong.state.borrow_mut();
    p.ball_way = p.difference;
}

use crate::math::x87_float::{self as bh, ld};

/// `centres`'s arithmetic as plain Rust on the x87 model, in the same order: the ball's and the
/// bat's centres (size times the rule's centre factor, plus the place) and their difference.
fn centres_x87(p: &mut PongState, r: &PongRules) {
    for k in 0..2 {
        p.ball_centre[k] = bh::stf(bh::ld(p.ball_size[k]) * ld(r.centre[k]) + bh::ld(p.ball[k]));
    }
    for k in 0..2 {
        p.bat_centre[k] = bh::stf(bh::ld(p.bat_size[k]) * ld(r.centre[2 + k]) + bh::ld(p.bat[k]));
    }
    for k in 0..2 {
        p.difference[k] = bh::stf(bh::ld(p.ball_centre[k]) - bh::ld(p.bat_centre[k]));
    }
}

/// `new_way`'s x87 block as plain Rust on the x87 model (19 instructions), same order and
/// memory places; `length` the bits of `MarksFloats.one`.
fn new_way_x87(p: &mut PongState, r: &PongRules, length: f32) {
    let difference = p.difference.map(bh::ld);
    let scale = ld(length) / (difference[0] * difference[0] + difference[1] * difference[1]).sqrt();
    for k in 0..2 {
        p.difference[k] = bh::stf(difference[k] * scale);
    }
    for k in 0..2 {
        p.difference[k] = bh::stf(bh::ld(p.difference[k]) * ld(r.way_scale[k]));
    }
}

#[cfg(test)]
mod tests;
