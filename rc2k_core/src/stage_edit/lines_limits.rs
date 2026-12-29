//! The limits of the numbers a line's panel takes, in one place: the panel clamps what is typed
//! to them (the `clamp_*` functions) and the file loader refuses a line past them
//! (`beyond_limits`), so that the editor can never save a value its own loader refuses.

use super::lines::{
    LEAST_SPACING, Line, MOST_HEIGHT, MOST_OFFSET, MOST_SPACING, Poles, Spec, Wall,
};
use super::lines_follow::{LEAST_REACH, MOST_REACH};

/// The most thickness of a wall's block, in millimetres.
pub const MOST_THICKNESS: i32 = 20_000;
/// The furthest along a road a tie may reach, in millimetres: 100 km, twice the width of the world
/// box the road's points lie in.
pub const MOST_ALONG: i32 = 100_000_000;
fn outside(what: &str, label: &str, value: i32, least: i32, most: i32) -> String {
    format!("{label}: the {what} is {value} mm, it must be {least} to {most}")
}

/// Why a line's numbers are past the limits, if any is. Checked when a file is read.
pub fn beyond(line: &Line) -> Option<String> {
    let label = line.label();
    let spacing = line
        .spec
        .spacing()
        .filter(|s| !(LEAST_SPACING..=MOST_SPACING).contains(s))
        .map(|s| outside("spacing", &label, s, LEAST_SPACING, MOST_SPACING));
    let own = match line.spec {
        Spec::Wall(w) => wall_beyond(&w, &label),
        Spec::Poles(p) => poles_beyond(&p, &label),
        Spec::Road(r) => r.limit_problem(&label),
        Spec::Stream(t) => t.limit_problem(&label),
    };
    spacing.or(own).or_else(|| {
        let tie = line.tie?;
        if tie.to > MOST_ALONG {
            return Some(outside("end of the tie", &label, tie.to, 0, MOST_ALONG));
        }
        (!(0..=MOST_ALONG).contains(&tie.from))
            .then(|| outside("start of the tie", &label, tie.from, 0, MOST_ALONG))
    })
}

fn wall_beyond(w: &Wall, label: &str) -> Option<String> {
    if w.snap && !(LEAST_REACH..=MOST_REACH).contains(&w.reach) {
        return Some(outside(
            "snap reach",
            label,
            w.reach,
            LEAST_REACH,
            MOST_REACH,
        ));
    }
    if !(1..=MOST_HEIGHT).contains(&w.height) {
        return Some(outside("height", label, w.height, 1, MOST_HEIGHT));
    }
    if !(0..=MOST_THICKNESS).contains(&w.thickness) {
        return Some(outside("thickness", label, w.thickness, 0, MOST_THICKNESS));
    }
    w.more
        .iter()
        .find(|b| b.height > MOST_HEIGHT)
        .map(|b| outside("height of a layer", label, b.height, 1, MOST_HEIGHT))
}

fn poles_beyond(p: &Poles, label: &str) -> Option<String> {
    (p.offset.unsigned_abs() > MOST_OFFSET.unsigned_abs())
        .then(|| outside("offset", label, p.offset, -MOST_OFFSET, MOST_OFFSET))
}
