//! The generated road between two stages: a centre line from the first stage's last checkpoint to
//! the second's first, its ground (the road, and the land from its edge to the wall) and the hedge
//! or tree walls beside it made from what the two stages' own ends look like, the route's
//! checkpoints along it, and objects from the stages' own sets standing beside it.

use super::BuildError;
use super::course::{
    CHAIN, CourseImage, FACE, HIDE_PAIR_BITS, LAMP_LIT_BIT, UNIT, WAY_BITS, dword, is_geometry,
    is_marker, set_dword, set_second_opacity,
};
use super::joins::{Fixes, Picture, Run};
use super::land::{LAND_FACE, Land, RIPPLE_GROWS, smooth};
use super::laying::Laying;
use super::maths;
use super::profile::{
    Alternate, BANDS, Barrier, FENCE_HEIGHT, Profile, Style, TREE_WALL_LEAST, TWO_SIDED, WALL_ROWS,
    pattern_place,
};
use super::roadside::{Rng, least_offset, mix};
use super::sides::{HILL_SCALE, Spread, Wander, Waves, normal, unit};
use super::strip::{Stack, Want};

/// The metres of road over which the textures fade, centred on the road's middle: the first
/// stage's pictures alone before it, the second's alone after it.
pub const FADE_LENGTH: f64 = 400.0;

/// The share of the textures' fade over the middle at `along` metres of a road of `total`: 0 up
/// to 1 over the stretch the textures fade over, below 0 before it and above 1 after it.
fn middle_share(along: f64, total: f64) -> f64 {
    (along - (total - FADE_LENGTH) / 2.0) / FADE_LENGTH
}

/// How a ground face lies in a fade: the face's own picture, and the other end's picture laid over
/// it, with its opacity at the face's two rows (0 .. 255) and the order it is laid in.
struct Mix {
    style: Style,
    over: Option<(Style, [u8; 2], u8)>,
    /// Where the face keeps the second picture its own style lays (a blend of the stage's): the
    /// share (0 up to 1) of that picture's own opacity it has at the face's two rows.
    own_second: Option<[f64; 2]>,
}

/// Over how many rows from a join the stage's ground as it is at its line lies over the road's
/// own and fades away (`Strip::end_style`).
const END_LOOK_ROWS: f64 = 2.0;

/// The share of a fade's way that a style's own second picture takes to fade in or out, at the
/// end of the fade the style is at (`mix_between`).
const SECOND_LEG: f64 = 0.25;

/// Why a face in a fade could not be given the two pictures: it changes at once, from one picture
/// to the other, and the builder reports it (`FadeMiss`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FadeWhy {
    /// The far picture has no texture.
    NoTexture,
    /// The far picture's corners cannot be laid on the face as its own stage lays them.
    Corners,
}

impl FadeWhy {
    /// The reason in words.
    pub fn words(self) -> &'static str {
        match self {
            Self::NoTexture => "the far picture has no texture",
            Self::Corners => "the far picture's corners cannot be laid as its stage lays them",
        }
    }
}

/// A face of a fade that could not show both pictures, and where it is.
#[derive(Clone, Debug, PartialEq)]
pub struct FadeMiss {
    /// The face's number in the course.
    pub face: usize,
    /// The band it is in (`Band` as a number: road, verge, left strip, right strip).
    pub band: usize,
    /// Whether it is in the fade over the road's middle (or at one of the road's ends).
    pub middle: bool,
    /// Where its centre lies (metres).
    pub at: [f64; 3],
    pub why: FadeWhy,
}

/// `style` without its second texture where that is never drawn: the blend the stages' pictures
/// have (every record of the texture files) shows a second texture by the opacity at the face's
/// corners, and a style whose four are 0 shows none.
fn without_dead_second(mut style: Style) -> Style {
    if style.template[0x22..0x26].iter().all(|&b| b == 0) {
        style.template[0x20] = 0;
        style.template[0x21] = 0;
    }
    style
}

/// `style` with its first picture alone.
fn without_second(mut style: Style) -> Style {
    style.template[0x20..0x26].fill(0);
    style
}

/// The pictures a ground face shows in a fade from the style `before` to the style `after`, when
/// its two rows lie at the shares `on` of the way (0 .. 1): the face's own picture is the nearer
/// one (`own_after`: the later; what the wheels feel follows it) and the other is laid over it, as
/// the face's second picture, opaque in the share of the way on the rows are (the renderer
/// blends the face's corners' opacity across it), so the pictures change smoothly along the road
/// with no step and no new picture.
///
/// A face holds two pictures, so a style that lays a second picture of its own (a blend of the
/// stage's: grass down the middle of a track, a verge fading into the road) fades in legs: over
/// the first `SECOND_LEG` of the way the first style's second picture fades out over its own,
/// then the first pictures fade one into the other, and over the last `SECOND_LEG` the last
/// style's second picture fades in. A face is in the leg its middle lies in.
///
/// Refused: the second's corners cannot be laid as its stage lays them on the face's, or it has
/// no texture.
fn mix_between(
    (before, after): (Style, Style),
    on: [f64; 2],
    own_after: bool,
) -> Result<Mix, FadeWhy> {
    let (before, after) = (without_dead_second(before), without_dead_second(after));
    let lead = if before.template[0x21] != 0 {
        SECOND_LEG
    } else {
        0.0
    };
    let trail = if after.template[0x21] != 0 {
        SECOND_LEG
    } else {
        0.0
    };
    let alike = before.entries() == after.entries()
        && before.pattern == after.pattern
        && before.orders() == after.orders();
    let middle = (on[0] + on[1]) / 2.0;
    if !alike && middle < lead {
        return Ok(Mix {
            style: before,
            over: None,
            own_second: Some(on.map(|p| 1.0 - (p / lead).clamp(0.0, 1.0))),
        });
    }
    if !alike && trail > 0.0 && middle >= 1.0 - trail {
        return Ok(Mix {
            style: after,
            over: None,
            own_second: Some(on.map(|p| ((p - (1.0 - trail)) / trail).clamp(0.0, 1.0))),
        });
    }
    let (before, after, on) = if alike || lead + trail == 0.0 {
        (before, after, on)
    } else {
        (
            without_second(before),
            without_second(after),
            on.map(|p| (p - lead) / (1.0 - lead - trail)),
        )
    };
    let (first, second) = if own_after {
        (after, before)
    } else {
        (before, after)
    };
    let opacity = on.map(|p| {
        let share = p.clamp(0.0, 1.0);
        let share = if own_after { 1.0 - share } else { share };
        (share * f64::from(OVER_OPAQUE)).round() as u8
    });
    let plain = |style| Mix {
        style,
        over: None,
        own_second: None,
    };
    if opacity == [0, 0]
        || first.entries() == second.entries()
            && first.pattern == second.pattern
            && first.orders() == second.orders()
    {
        return Ok(plain(first));
    }
    if opacity == [OVER_OPAQUE; 2] {
        return Ok(plain(second));
    }
    if second.texture == 0 {
        return Err(FadeWhy::NoTexture);
    }
    let order = Laying {
        pattern: second.pattern,
        order: second.orders()[0],
    }
    .order_on(first.pattern)
    .ok_or(FadeWhy::Corners)?;
    Ok(Mix {
        style: first,
        over: Some((second, opacity, order)),
        own_second: None,
    })
}

/// Which end of a road a fade lies at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoadEnd {
    Start,
    Finish,
}

/// The fade of the ground's bands at one end of a road: from the stage's own pictures at the join
/// (`first`) to the road's (`last`) going away from it: the stage's pictures are the face's second
/// picture, fading out over the road's. A band that is none in `first` keeps the road's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndFade {
    pub end: RoadEnd,
    /// The styles of the bands at the join and away from it (the order of `Band`; the walls have
    /// none: their pieces are not faded).
    pub first: [Option<Style>; BANDS],
    pub last: [Option<Style>; BANDS],
    /// For each side (`[left, right]`) the pictures the stage's land beside the edge strip has in
    /// turn at the join (`Profile::rim_cycle`), the nearest to it first: where there are some,
    /// the first station of the verge on that side is laid in them near the join (`cycle_style`).
    pub cycle: [Vec<Style>; 2],
    /// The same for the edge strips (`Profile::edge_cycle`): each strip's face is laid in them.
    pub edge_cycle: [Vec<Style>; 2],
}

impl EndFade {
    /// The metres from the join to a place of the road at `along`.
    fn metres_from_join(&self, along: f64, total: f64) -> f64 {
        match self.end {
            RoadEnd::Start => along,
            RoadEnd::Finish => total - along,
        }
    }

    /// The picture of the stage's land cycle that the row whose middle is `along` metres of a road
    /// of `total` has on `side` (0 left, 1 right), where the draw (0 up to 1) puts it in the
    /// cycle: the stage lays its pictures in turn along the route, so the road's rows go on the
    /// order backwards from the join (the row at the join has the picture before the stage's
    /// first), and each row is in the cycle with the chance of how near the join it is, the rest
    /// being the fade's. None where the stage has no cycle on the side, or past the fade.
    fn cycle_style(
        &self,
        cycle: &[Style],
        along: f64,
        total: f64,
        row_length: f64,
        draw: f64,
    ) -> Option<Style> {
        let share = self.share(along, total)?;
        if cycle.is_empty() || !(0.0..1.0).contains(&share) || draw >= 1.0 - share {
            return None;
        }
        let row = (self.metres_from_join(along, total) / row_length).floor() as usize;
        Some(cycle[(cycle.len() - 1 - row % cycle.len()) % cycle.len()])
    }

    /// The metres the fade lasts on a road of `total` metres: the stretch outside the middle's
    /// fade, none where it would be too short.
    fn length(total: f64) -> Option<f64> {
        let room = ((total - FADE_LENGTH) / 2.0).min(END_FADE_LENGTH);
        (room >= END_FADE_LEAST).then_some(room)
    }

    /// The metres from the join the stage's own pictures are kept for on a road of `total` metres
    /// (the first step's), while the road still eases from the width the stage's end has: none
    /// where the road has not room for them and the whole fade.
    fn hold(total: f64) -> f64 {
        let hold = ROAD_EASE;
        if (total - FADE_LENGTH) / 2.0 >= hold + END_FADE_LENGTH {
            hold
        } else {
            0.0
        }
    }

    /// The share (0 at the join, up to 1 where the fade ends) at `along` metres of a road of
    /// `total`: none outside the fade.
    fn share_at(&self, along: f64, total: f64) -> Option<f64> {
        let share = self.share(along, total)?;
        (0.0..1.0).contains(&share).then_some(share)
    }

    /// The share at `along` metres of a road of `total`, outside the fade too (below 0 on the
    /// far side of the join, above 1 beyond the fade); none where the road has no room for one.
    fn share(&self, along: f64, total: f64) -> Option<f64> {
        let length = Self::length(total)?;
        let hold = Self::hold(total);
        let metres = self.metres_from_join(along, total);
        let metres = if metres > 0.0 {
            (metres - hold).max(0.0)
        } else {
            metres
        };
        Some(metres / length)
    }

    /// The style of the band's picture at rung `rung` of the fade (0 the stage's own at the join,
    /// 1 the road's, `plain`) with the light of a place `share` of the way: the light runs from
    /// the stage's to the road's, and the switches are the road's.
    fn rung(&self, plain: &Style, band: usize, rung: usize, share: f64) -> Style {
        let light = |own: &Option<Style>| own.map_or(plain.light, |s| s.light);
        let (near, far) = (light(&self.first[band]), light(&self.last[band]));
        let mut out = if rung == 0 {
            self.first[band].unwrap_or(*plain)
        } else {
            *plain
        };
        out.switches = plain.switches;
        out.light = light_between(near, far, share);
        out
    }
}

/// The light `share` (0 up to 1) of the way from `near` to `far`.
fn light_between(near: u8, far: u8, share: f64) -> u8 {
    (f64::from(near) + (f64::from(far) - f64::from(near)) * share)
        .round()
        .clamp(0.0, 255.0) as u8
}

/// The metres between two checkpoints, and the length of a row of the road's faces.
pub const ROW: f64 = 8.0;
/// The ends of a road are at least this far apart, in metres.
pub const LEAST_CHORD: f64 = 250.0;
/// A road is at least this long, in metres: its middle is clear of both
/// stages (and a little over: the clear is measured between the checkpoints, a little inside the
/// road's ends).
pub const LEAST_LENGTH: f64 = 2.0 * super::MIDDLE_CLEAR + 20.0;
/// The most a smooth road (a cubic curve) turns in `BEND_SPAN` metres, in degrees.
pub const MOST_BEND: f64 = 45.0;
/// The tightest turn of a road made of arcs and straights, in metres of radius: it turns about 52
/// degrees in `BEND_SPAN` metres, and the walls, land and backdrop (at most about 30 m from the
/// centre) stay well inside the bend.
pub const MIN_RADIUS: f64 = 110.0;
/// The radii tried for such a road, in multiples of `MIN_RADIUS`, tightest first.
const RADII: [f64; 6] = [1.0, 1.2, 1.5, 2.0, 3.0, 5.0];
/// The metres a bend is measured over.
const BEND_SPAN: f64 = 100.0;
/// Two parts of a road that are further apart than `SELF_SPAN` metres along it lie at least this
/// far apart in the plan, in metres: the ground's faces, walls and backdrop of the one part may
/// not lie over the other's (the car finds the ground by its place in the plan only).
const SELF_CLEAR: f64 = 110.0;
/// The metres along a road beyond which `SELF_CLEAR` is asked of two points.
const SELF_SPAN: f64 = 220.0;
/// The curve points measured to place a cubic road's points: for the road, and for finding the
/// tangents that make one.
const FINE: usize = 2000;
const ROUGH: usize = 300;
/// The lengths of the cubic's end tangents tried, as multiples of the chord, shortest road first.
const TANGENTS: [f64; 22] = [
    0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.1, 1.25, 1.4, 1.6, 1.8, 2.0, 2.4, 2.8, 3.4, 4.0, 5.0,
    6.0, 8.0, 10.0,
];
/// The least height a wall has anywhere along a road, in metres: the land always ends in a wall a
/// car cannot pass (nothing lies behind it).
const LEAST_WALL: f64 = 3.0;
/// The least land between the ground's edge and a wall, in metres.
const LEAST_LAND: f64 = 1.0;
/// A band of the ground narrower than this, on both of a face's rows, has no face, in metres.
const LAND_LEAST: f64 = 0.05;
/// The most stations between a wall's foot and the backdrop's, which follow the stages' land
/// behind a fence.
const FLOOR_STATIONS: usize = 5;
/// The land beside the ground is one face across up to this many times the stages' face width
/// (`LAND_FACE`); wider it is split into the fewest equal faces no wider than that.
const SHOULDER_FACES_WIDE: f64 = 1.5;
/// The most stations between the ground's edge and a wall's foot (the land between is that many
/// plus one faces).
const SHOULDER_STATIONS: usize = 7;
/// How far, in metres, a wall's shade reaches over the land before it: the stages' land is dark at
/// the wall's foot and as bright as the open land by about this far from it.
const FOOT_SHADE_REACH: f64 = 4.0;
/// Where in the distribution of the light at the stages' walls' feet (least first) the light at
/// the road's walls' feet is taken: in the dark part, which most of the stages' feet are, so that
/// the foot of every wall is shaded and none is left bright by a draw.
const FOOT_DRAW: f64 = 0.35;
/// The metres over which the road's ground eases from the stage's own at a join into the road's
/// own shape.
const MEET: f64 = 80.0;
/// The metres from a join over which the road's width eases from the width the stage's end
/// has (often a flare a stage widens its road to at its end) to the road's own: the land's meeting
/// is longer, the road itself narrows sooner so that a flare is not carried on as a road far wider
/// than the stage's. The stage's own pictures of the ground are kept for as far.
const ROAD_EASE: f64 = 16.0;
/// A wall lower than this (metres) has no faces.
const WALL_LEAST: f64 = 0.15;
/// The metres of road a fence takes to run from where the stage has it to the road's wall, for
/// each metre between them (the angle it closes on the wall at), and the least and most of them
/// (the most is under the meeting's, over which the wall behind it grows).
const FUNNEL_SLOPE: f64 = 2.5;
const FUNNEL_LEAST: f64 = 12.0;
const FUNNEL_MOST: f64 = 40.0;
/// The height, in metres, up to which the stage's land at a join counts as level with its road: the
/// road's own level ground reaches that far there, easing to its usual width.
const JOIN_LEVEL: f64 = 0.15;
/// The land between the ground's edge and a barrier the stage has at a join, in metres, at least.
const EDGE_GAP: f64 = 0.5;
/// The waves of the land's ripple: their lengths in metres (a least and a spread) and their
/// weights.
const RIPPLE_WAVES: [(f64, f64, f64); 3] =
    [(70.0, 60.0, 1.0), (40.0, 30.0, 0.8), (22.0, 18.0, 0.5)];
/// The seed part of the land's hills.
const HILLS: u64 = 0x6F92;
/// Fields of a checkpoint marker the road's checkpoints do not carry over from a neighbour's: the
/// pace notes, the map place and the second figure.
const CLEARED: [usize; 12] = [
    0x19, 0x1A, 0x1B, 0x20, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F,
];
/// The part of the road over which the roadside changes from the first stage's to the second's
/// (the shares of its length): the first stage's alone before it, the second's alone after it.
/// Every object kind is drawn all along the route (the object slots are one table for the whole
/// rally), so both stages' kinds may stand on either side of the middle.
const BLEND: (f64, f64) = (0.4, 0.6);
/// How close to a wall (metres) an object may stand.
const WALL_CLEAR: f64 = 0.8;
/// How far an object's foot is sunk into the ground, in metres (the ground is faces, flat between
/// the points the cross-section lays).
const SINK: f64 = 0.1;
/// The backdrop wall stands this many metres behind the wall, stacked of the same pictures, and
/// is this many times as tall (at least `BACK_LEAST` metres), so that what lies beyond the wall
/// is not seen over it, and the ground is floored from the wall to it and from it on.
const BACK_GAP: f64 = 6.0;
/// At a join the backdrop begins this many metres behind the wall, and has opened to `BACK_GAP`
/// this many metres on.
const BACK_MEET: f64 = 0.5;
const BACK_OPENS: f64 = 24.0;
const BACK_SCALE: f64 = 1.5;
const BACK_LEAST: f64 = 14.0;
/// A backdrop of a stage's dense layer this tall (metres) or taller is opaque to the eye: nothing
/// is laid beyond it.
const OPAQUE_BACK_LEAST: f64 = TREE_WALL_LEAST;
/// The rows about a place where a wall rises, sinks or begins in which the land behind an
/// opaque wall is laid all the same (`Terrain::seen_over`): the eye sees over the wall there.
const SEEN_OVER_MARGIN: usize = 3;
/// The rows on either side of a row whose walls must hide the land behind them as well for
/// that land to be left out (`Terrain::hides_about`).
const HIDDEN_ABOUT: usize = 2;
/// A copied wall goes on from a stage's own wall at the join that stands within this many
/// metres of it, from the road: it begins as tall as that one, not out of the ground.
const WALL_GOES_ON: f64 = 8.0;

/// The land beyond the backdrop: this many stretches of this many metres, each rising by the
/// slope (metres per metre).
const HILL_STEPS: u32 = 2;
const HILL_STEP: f64 = 40.0;
const HILL_SLOPE: f64 = 0.15;
/// The seed parts of the land's lumps, its light, and the wall's wander and ragged top.
const LUMPS: u64 = 0x1A4D;
const LIGHT: u64 = 0x2B5E;
/// The metres, from where the stage's own faces end, over which the land's light eases from the
/// stage's shading at the join to the road's own.
const LIGHT_MEET: f64 = 60.0;
const WANDER: u64 = 0x3C6F;
const RAGGED: u64 = 0x4D70;
const ALTERNATE: u64 = 0x5E81;
const CYCLE_DRAW: u64 = 0x6F92;
/// The metres from a join over which the stage's own pictures of the ground (`Profile::rim`) fade
/// into the road's (`EndFade`), at most: a short road has the stretch between its two ends' fades
/// and the middle's.
pub const END_FADE_LENGTH: f64 = 160.0;
/// A fade at a road's end shorter than this (metres) is not made: the pictures change at the join.
const END_FADE_LEAST: f64 = 32.0;

/// A point of the road's centre line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CentrePoint {
    pub x: f64,
    pub z: f64,
    /// The metres from the start along the line.
    pub along: f64,
    /// The line's direction here (radians in the plan: atan2(z, x)).
    pub heading: f64,
}

/// A place and direction: a road's end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub x: f64,
    pub z: f64,
    pub y: f64,
    /// Radians: atan2(z, x).
    pub heading: f64,
}

/// The wrapped difference of two headings, -pi ..= pi.
pub fn heading_gap(a: f64, b: f64) -> f64 {
    (a - b + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI
}

/// The cubic curve from `from` to `to` leaving and arriving along the two headings with end
/// tangents `tangent` metres long, the points a `step` metres of its length apart (the last is
/// `to`); `samples` curve points are measured to place them.
fn cubic_line(from: Place, to: Place, tangent: f64, step: f64, samples: usize) -> Vec<CentrePoint> {
    let (m0, m1) = (
        (
            maths::cos(from.heading) * tangent,
            maths::sin(from.heading) * tangent,
        ),
        (
            maths::cos(to.heading) * tangent,
            maths::sin(to.heading) * tangent,
        ),
    );
    let at = |t: f64| {
        let (h00, h10, h01, h11) = (
            2.0 * t.powi(3) - 3.0 * t * t + 1.0,
            t.powi(3) - 2.0 * t * t + t,
            -2.0 * t.powi(3) + 3.0 * t * t,
            t.powi(3) - t * t,
        );
        (
            h00 * from.x + h10 * m0.0 + h01 * to.x + h11 * m1.0,
            h00 * from.z + h10 * m0.1 + h01 * to.z + h11 * m1.1,
        )
    };
    let fine: Vec<(f64, f64)> = (0..=samples)
        .map(|i| at(i as f64 / samples as f64))
        .collect();
    let mut length = vec![0.0f64];
    for w in fine.windows(2) {
        let last = *length.last().unwrap_or(&0.0);
        length.push(last + maths::hypot(w[1].0 - w[0].0, w[1].1 - w[0].1));
    }
    let total = *length.last().unwrap_or(&0.0);
    let count = (total / step).round().max(2.0) as usize;
    let mut out = Vec::with_capacity(count + 1);
    let mut j = 0;
    for r in 0..=count {
        let want = total * r as f64 / count as f64;
        while j + 1 < samples && length[j + 1] < want {
            j += 1;
        }
        let span = (length[j + 1] - length[j]).max(1e-9);
        let f = ((want - length[j]) / span).clamp(0.0, 1.0);
        let (a, b) = (fine[j], fine[j + 1]);
        out.push(CentrePoint {
            x: a.0 + (b.0 - a.0) * f,
            z: a.1 + (b.1 - a.1) * f,
            along: want,
            heading: 0.0,
        });
    }
    for i in 0..out.len() {
        let a = out[i.saturating_sub(1)];
        let b = out[(i + 1).min(out.len() - 1)];
        out[i].heading = maths::atan2(b.z - a.z, b.x - a.x);
    }
    // The first and last directions are the ends' own.
    out[0].heading = from.heading;
    let last = out.len() - 1;
    out[last].heading = to.heading;
    out
}

/// Why a line is not a road: the most it turns in `BEND_SPAN` metres, in degrees, if that is more
/// than `most_bend`; or the least distance between two parts of it that are further apart along it
/// than `SELF_SPAN`, if that is under `SELF_CLEAR`.
fn flaw(line: &[CentrePoint], step: f64, most_bend: f64) -> Option<String> {
    let span = (BEND_SPAN / step).round().max(1.0) as usize;
    let mut worst: f64 = 0.0;
    for i in 0..line.len().saturating_sub(span) {
        worst = worst.max(heading_gap(line[i + span].heading, line[i].heading).abs());
    }
    if worst.to_degrees() > most_bend {
        return Some(format!(
            "a road that bends {:.0} degrees in {BEND_SPAN} m",
            worst.to_degrees()
        ));
    }
    // Every few points are enough to find two parts too near (the clearance is many steps).
    let every = (SELF_CLEAR / 8.0 / step).round().max(1.0) as usize;
    let thin: Vec<&CentrePoint> = line.iter().step_by(every).collect();
    let mut least = f64::MAX;
    for (i, a) in thin.iter().enumerate() {
        for b in &thin[i + 1..] {
            if b.along - a.along > SELF_SPAN {
                least = least.min(maths::hypot(b.x - a.x, b.z - a.z));
            }
        }
    }
    (least < SELF_CLEAR - 8.0)
        .then(|| format!("a road that comes back within {least:.0} m of itself"))
}

/// The centre line from `from` to `to` (a cubic curve leaving and arriving along the two headings),
/// a point every `step` metres of its length; the last is `to`. The tangents are the shortest
/// that make a road `LEAST_LENGTH` long (the ends may be nearer than that: the road then bends
/// more, as an S or a U), that bends at most `MOST_BEND` degrees in `BEND_SPAN` metres and keeps
/// `SELF_CLEAR` metres from itself. Refused: ends closer than `LEAST_CHORD`, or no such line.
pub fn centre_line(from: Place, to: Place, step: f64) -> Result<Vec<CentrePoint>, BuildError> {
    let chord = maths::hypot(to.x - from.x, to.z - from.z);
    if chord < LEAST_CHORD {
        return Err(BuildError::new(format!(
            "a road between two ends closer than {LEAST_CHORD:.0} m"
        )));
    }
    let mut why = String::new();
    for scale in TANGENTS {
        // A rough curve tells whether the tangent will do; the road is then drawn finely.
        let rough = cubic_line(from, to, chord * scale, step, ROUGH);
        if rough.last().map_or(0.0, |p| p.along) < LEAST_LENGTH {
            continue;
        }
        match flaw(&rough, step, MOST_BEND) {
            None => {
                let line = cubic_line(from, to, chord * scale, step, FINE);
                match flaw(&line, step, MOST_BEND) {
                    None if line.last().map_or(0.0, |p| p.along) >= LEAST_LENGTH => {
                        return Ok(line);
                    }
                    None => {}
                    Some(f) => why = f,
                }
            }
            Some(f) => why = f,
        }
    }
    // Ends too near (or turned too far) for a smooth curve: arcs and straights.
    let mut best: Option<Vec<CentrePoint>> = None;
    for scale in RADII {
        if let Some(line) = arc_line(from, to, MIN_RADIUS * scale, step) {
            match flaw(&line, step, ARC_BEND) {
                None => {
                    let along = |l: &Vec<CentrePoint>| l.last().map_or(0.0, |p| p.along);
                    if best.as_ref().is_none_or(|b| along(&line) < along(b)) {
                        best = Some(line);
                    }
                }
                Some(f) => why = f,
            }
        }
    }
    best.ok_or_else(|| {
        BuildError::new(if why.is_empty() {
            "no road of the least length between the two ends".to_string()
        } else {
            why
        })
    })
}

/// One piece of a path of arcs and straights.
#[derive(Clone, Copy, Debug)]
enum Piece {
    Straight(f64),
    /// A turn of this many radians (positive to the left, negative to the right) on this radius.
    Arc(f64, f64),
}

impl Piece {
    fn length(&self) -> f64 {
        match *self {
            Piece::Straight(l) => l,
            Piece::Arc(turn, radius) => turn.abs() * radius,
        }
    }

    /// The place and heading after the first `metres` of the piece, from `at` (x, z, heading).
    fn walk(&self, at: (f64, f64, f64), metres: f64) -> (f64, f64, f64) {
        let (x, z, h) = at;
        match *self {
            Piece::Straight(_) => (x + metres * maths::cos(h), z + metres * maths::sin(h), h),
            Piece::Arc(turn, radius) => {
                let side = turn.signum();
                let h2 = h + side * metres / radius;
                // The circle's centre is `side * radius` to the left of the heading.
                let centre = (
                    x - side * radius * maths::sin(h),
                    z + side * radius * maths::cos(h),
                );
                (
                    centre.0 + side * radius * maths::sin(h2),
                    centre.1 - side * radius * maths::cos(h2),
                    h2,
                )
            }
        }
    }
}

/// The pieces (on `radius`) of the shortest path of two arcs and a straight between them from the
/// start to the end, the ends `distance` metres apart, the start's heading `a` and the end's `b`
/// radians off the line between them (0 to 2 pi); `None` if there is no such path.
fn arcs_between(distance: f64, a: f64, b: f64, radius: f64) -> Option<[Piece; 3]> {
    let wrap = |x: f64| x.rem_euclid(std::f64::consts::TAU);
    let d = distance / radius;
    let (sa, sb, ca, cb) = (maths::sin(a), maths::sin(b), maths::cos(a), maths::cos(b));
    let cab = maths::cos(a - b);
    let mut best: Option<(f64, [Piece; 3])> = None;
    // A word's first turn, straight (in radii) and second turn, the turns' directions.
    let mut consider = |first: f64, run: f64, second: f64, sides: (f64, f64)| {
        let total = first + run + second;
        if best.as_ref().is_none_or(|(t, _)| total < *t) {
            best = Some((
                total,
                [
                    Piece::Arc(first * sides.0, radius),
                    Piece::Straight(run * radius),
                    Piece::Arc(second * sides.1, radius),
                ],
            ));
        }
    };
    // Left, straight, left.
    let p2 = 2.0 + d * d - 2.0 * cab + 2.0 * d * (sa - sb);
    if p2 >= 0.0 {
        let k = maths::atan2(cb - ca, d + sa - sb);
        consider(wrap(-a + k), p2.sqrt(), wrap(b - k), (1.0, 1.0));
    }
    // Right, straight, right.
    let p2 = 2.0 + d * d - 2.0 * cab + 2.0 * d * (sb - sa);
    if p2 >= 0.0 {
        let k = maths::atan2(ca - cb, d - sa + sb);
        consider(wrap(a - k), p2.sqrt(), wrap(-b + k), (-1.0, -1.0));
    }
    // Left, straight, right.
    let p2 = -2.0 + d * d + 2.0 * cab + 2.0 * d * (sa + sb);
    if p2 >= 0.0 {
        let p = p2.sqrt();
        let k = maths::atan2(-ca - cb, d + sa + sb) - maths::atan2(-2.0, p);
        consider(wrap(-a + k), p, wrap(-b + k), (1.0, -1.0));
    }
    // Right, straight, left.
    let p2 = d * d - 2.0 + 2.0 * cab - 2.0 * d * (sa + sb);
    if p2 >= 0.0 {
        let p = p2.sqrt();
        let k = maths::atan2(ca + cb, d - sa - sb) - maths::atan2(2.0, p);
        consider(wrap(a - k), p, wrap(b - k), (-1.0, 1.0));
    }
    best.map(|(_, pieces)| pieces)
}

/// The most a road of arcs bends in `BEND_SPAN` metres, in degrees: `MIN_RADIUS` over the span,
/// and a little over.
const ARC_BEND: f64 = 58.0;
/// The metres by which the extra straight is grown in a search for the road of the least length.
const EXTRA_STEP: f64 = 10.0;
/// The longest extra straight tried, in metres.
const EXTRA_MOST: f64 = 1500.0;

/// The shortest road of at least `LEAST_LENGTH` metres from `from` to `to` made of straights and
/// arcs of `radius` metres (a straight before the first arc and after the second makes the road
/// as long as it must be), a point every `step` metres; `None` if the ends allow none.
fn arc_line(from: Place, to: Place, radius: f64, step: f64) -> Option<Vec<CentrePoint>> {
    let mut best: Option<Vec<Piece>> = None;
    let mut best_length = f64::MAX;
    // The extra straight is laid at the start, at the end or half at each.
    for (first, last) in [(1.0, 0.0), (0.0, 1.0), (0.5, 0.5)] {
        let mut extra = 0.0;
        while extra <= EXTRA_MOST {
            let (head, tail) = (extra * first, extra * last);
            let start = (
                from.x + head * maths::cos(from.heading),
                from.z + head * maths::sin(from.heading),
            );
            let end = (
                to.x - tail * maths::cos(to.heading),
                to.z - tail * maths::sin(to.heading),
            );
            let (dx, dz) = (end.0 - start.0, end.1 - start.1);
            let distance = maths::hypot(dx, dz);
            extra += EXTRA_STEP;
            if distance < 1.0 {
                continue;
            }
            let line = maths::atan2(dz, dx);
            let wrap = |x: f64| x.rem_euclid(std::f64::consts::TAU);
            let Some(arcs) = arcs_between(
                distance,
                wrap(from.heading - line),
                wrap(to.heading - line),
                radius,
            ) else {
                continue;
            };
            let mut pieces = vec![Piece::Straight(head)];
            pieces.extend(arcs);
            pieces.push(Piece::Straight(tail));
            let length: f64 = pieces.iter().map(Piece::length).sum();
            if length >= LEAST_LENGTH {
                if length < best_length {
                    best_length = length;
                    best = Some(pieces);
                }
                break;
            }
        }
    }
    let pieces = best?;
    let count = (best_length / step).round().max(2.0) as usize;
    let mut out = Vec::with_capacity(count + 1);
    for r in 0..=count {
        let mut left = best_length * r as f64 / count as f64;
        let mut at = (from.x, from.z, from.heading);
        for piece in &pieces {
            let length = piece.length();
            if left <= length {
                at = piece.walk(at, left);
                break;
            }
            at = piece.walk(at, length);
            left -= length;
        }
        out.push(CentrePoint {
            x: at.0,
            z: at.1,
            along: best_length * r as f64 / count as f64,
            heading: at.2,
        });
    }
    // The path ends where it should (a path that does not has the wrong formulas for these
    // ends: refused).
    let last = out[out.len() - 1];
    if maths::hypot(last.x - to.x, last.z - to.z) > 1.0
        || heading_gap(last.heading, to.heading).abs() > 0.02
    {
        return None;
    }
    out[0].heading = from.heading;
    let n = out.len() - 1;
    out[n].x = to.x;
    out[n].z = to.z;
    out[n].heading = to.heading;
    Some(out)
}

/// The metres over which the road takes the grade its stage ends or begins with down to the level
/// (`road_height`): a car that crosses the crest at speed stays on the road when the road's bend
/// is no tighter than gravity allows at about 150 km/h.
const GRADE_EASE: f64 = 80.0;
/// The steepest grade (metres up per metre along) the road takes from a stage's end.
const GRADE_MOST: f64 = 0.25;

/// The road's height at `along` of `total` metres: from the first end's to the second's, eased,
/// with a gentle swell between. The road leaves the first stage with the grade it ends on and
/// arrives at the second with the grade it begins with (`grades`, metres up per metre along the
/// way the road runs), each easing out over `GRADE_EASE` metres: a road that leaves a climb level
/// makes a crest the car jumps from.
fn road_height(from: f64, to: f64, grades: [f64; 2], along: f64, total: f64) -> f64 {
    let t = (along / total).clamp(0.0, 1.0);
    let ease = t * t * (3.0 - 2.0 * t);
    let swell = 1.2 * maths::sin(along / 150.0) * maths::sin(std::f64::consts::PI * t);
    let reach = GRADE_EASE.min(total / 3.0);
    // Zero at the end it starts from and where it stops, with the grade `grade` at the end.
    let run_out = |grade: f64, metres: f64| {
        let left = (1.0 - metres / reach).max(0.0);
        grade.clamp(-GRADE_MOST, GRADE_MOST) * metres.max(0.0) * left * left
    };
    from + (to - from) * ease + swell + run_out(grades[0], along)
        - run_out(grades[1], total - along)
}

/// The road's level at `along` metres from its first end, with the joins file's corrections.
fn level_at(spec: &RoadSpec, along: f64, total: f64) -> f64 {
    road_height(spec.from.y, spec.to.y, spec.grades, along, total) + spec.fixes.level(total, along)
}

/// How much of the road's roadside at `t` (the share of the road's length) is the first stage's
/// (`first`) or the second's.
fn roadside_share(first: bool, t: f64) -> f64 {
    let later = ((t - BLEND.0) / (BLEND.1 - BLEND.0)).clamp(0.0, 1.0);
    if first { 1.0 - later } else { later }
}

/// Which kind of ground a band of the cross-section is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Band {
    Road = 0,
    Verge,
    EdgeLeft,
    EdgeRight,
    Wall,
    /// The backdrop wall standing behind the wall.
    Back,
    /// The station at a backdrop's foot: the band that ends in it (from the wall's top) has no
    /// face; the floor between the foot of what stands before it and this one has (`floor_between`).
    Gap,
    /// A station on the floor before a backdrop, between the wall's foot and the backdrop's: where
    /// the stage's land goes on behind its fence the floor is in faces as wide as the stage's are.
    /// The band that ends in it has a floor face like a gap's.
    Floor,
}

/// One station of the cross-section: metres to the left of the centre line, the height above the
/// road, and the band between it and the next station towards the centre.
#[derive(Clone, Copy, Debug)]
struct Station {
    left: f64,
    up: f64,
    inward: Band,
    /// For a station on a wall: the row of the wall's stack it is the top of (0 the lowest).
    row: usize,
    /// For a station on a wall that is the stage's fence running on: the fence's style.
    fence: Option<Style>,
    /// For a station on a wall or a backdrop: the stage's own face stands there for the metres its
    /// barrier is kept (`Terrain::kept`), where the road's own face begins.
    covered: bool,
}

/// The bits of a face's kind that say how its picture is turned on it.
const TURN_BITS: u8 = 7;

/// How a side's wall is drawn at a row's stations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seen {
    /// As the place has it by itself.
    Own,
    /// Where a fence closes on the road's wall: as the fence's stack (`true`) or as the tree
    /// wall's, the faces of the row before ending on the stack of their own kind.
    Stack(bool),
    /// As tall as the faces of the given built row are: a wall copied from a stage's rows ends at
    /// its own height where the row after it has another wall.
    Row(usize),
}

/// The widths at a place along the road, blended from the first end's to the second's.
#[derive(Clone, Copy)]
struct Widths {
    road: f64,
    /// The edge strip's outer edge, between the road's and the ground's.
    edge: f64,
    ground: f64,
}

/// The land's ripple along one side of the road: a few waves of fixed seeded lengths and phases,
/// about one metre deep (the standard deviation), so that each side of the road rises and dips
/// of its own along it.
struct Ripple {
    waves: [(f64, f64, f64); 3],
}

impl Ripple {
    fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        Self {
            waves: RIPPLE_WAVES.map(|(least, spread, weight)| {
                let length = least + spread * rng.unit();
                (
                    std::f64::consts::TAU / length,
                    rng.unit() * std::f64::consts::TAU,
                    weight,
                )
            }),
        }
    }

    /// The ripple `along` metres from the road's start (about one metre either way).
    fn at(&self, along: f64) -> f64 {
        self.waves
            .iter()
            .map(|&(k, phase, weight)| weight * maths::sin(k * along + phase))
            .sum::<f64>()
            / 1.4
    }
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// The height of the wall's row `k` in a profile's stack (the first row, then its crown's rows).
fn row_height(profile: &Profile, k: usize) -> f64 {
    match (profile.wall, k) {
        (None, _) => 0.0,
        (Some(_), 0) => profile.wall_height,
        (Some(_), k) => profile.crown.get(k - 1).map_or(0.0, |c| c.1),
    }
}

/// The height of row `k` of the backdrop's stack: the stage's dense layer and the crown it has
/// over it at this end where it has a dense layer, else the wall's own rows.
fn back_row_height(profile: &Profile, k: usize) -> f64 {
    match &profile.dense {
        Some(dense) if k == 0 => dense.height,
        Some(dense) => dense.crown.get(k - 1).map_or(0.0, |c| c.1),
        None => row_height(profile, k),
    }
}

/// The least a wall's first row keeps of its own height when the crown above it is kept whole.
const FOOT_LEAST_SHARE: f64 = 0.5;

/// How much each row of a wall's stack rises when the wall is `tall` metres high. The crown's rows
/// (a ragged edge's picture) keep their own heights, so that the picture is not stretched into
/// streaks, and the first row (a whole picture of trees) takes the rest; when the wall is lower
/// than that allows, the rows are all scaled together.
fn row_rises(rows: &[f64], tall: f64) -> Vec<f64> {
    let stack: f64 = rows.iter().sum();
    let crown: f64 = rows.iter().skip(1).sum();
    let foot = rows.first().copied().unwrap_or(0.0);
    if crown > 1e-9 && tall >= crown + foot * FOOT_LEAST_SHARE {
        return rows
            .iter()
            .enumerate()
            .map(|(k, &height)| if k == 0 { tall - crown } else { height })
            .collect();
    }
    rows.iter()
        .enumerate()
        .map(|(k, &height)| {
            if stack > 1e-9 {
                tall * height / stack
            } else if k == 0 {
                tall
            } else {
                0.0
            }
        })
        .collect()
}

/// The wall's style for row `k` of the stack: from the profile the road is nearer, or the other
/// one's where that has no such row.
fn wall_style(near: &Profile, far: &Profile, k: usize) -> Option<Style> {
    let of = |p: &Profile| match (p.wall, k) {
        (None, _) => None,
        (Some(first), 0) => Some(first),
        (Some(_), k) => p.crown.get(k - 1).map(|c| c.0),
    };
    of(near)
        .or_else(|| of(far))
        .or(near.wall)
        .or(far.wall)
        // Two ends without a wall: a barrier of the terrain's picture and a wall's kind, so that
        // the land has an edge a car cannot pass.
        .or_else(|| {
            (k == 0).then_some(Style {
                kind: 0,
                ..near.terrain
            })
        })
}

/// The profile the wall's style for row `k` comes from (as `wall_style`), where it has the row's own
/// picture.
fn wall_source<'a>(near: &'a Profile, far: &'a Profile, k: usize) -> Option<&'a Profile> {
    let has = |p: &Profile| match (p.wall, k) {
        (None, _) => false,
        (Some(_), 0) => true,
        (Some(_), k) => p.crown.get(k - 1).is_some(),
    };
    [near, far].into_iter().find(|p| has(p))
}

/// The barrier the stage has at a join on a side, where the road continues it: a wall where the end's
/// profile has the wall's style, a fence wherever.
fn stage_barrier(end: &Profile, left: bool) -> Option<Barrier> {
    end.meeting.sides[usize::from(!left)]
        .wall
        .filter(|b| end.wall.is_some() || b.height <= FENCE_HEIGHT)
}

/// The walls a stage has on a side where it is joined, each with its metres from the road and
/// its height: its barrier and the wall behind it, where they stand beside the last of the
/// stage's road (`WALL_MEETS`), and what stands beside the stage's last row as its rows have it
/// (a wall whose last face ends a few metres short of the line is still there to go on from).
fn stage_walls_at_join(end: &Profile, left: bool) -> Vec<(f64, f64)> {
    let side = &end.meeting.sides[usize::from(!left)];
    [side.wall, side.far]
        .into_iter()
        .flatten()
        .filter(|b| b.short <= WALL_MEETS)
        .map(|b| (b.distance, b.height))
        .chain((end.strip.end_walls(left).iter()).map(|s| (s.distance, s.height())))
        .collect()
}

/// Settles a stage's barriers measured at a join with the walls that stand beside its last row
/// (`Strip::end_walls`). A tall barrier is measured where a few of its faces stand nearest the
/// road, which for a wall that wanders may be well inwards of the line and metres off the place
/// the wall has at the line: where a tall wall stands beside the last row within `WALL_GOES_ON`
/// of such a barrier, the barrier is that wall, standing where it stands and reaching the line,
/// so the road's wall goes on from it at once and at its place.
pub fn settle_barriers(profile: &mut Profile) {
    for left in [true, false] {
        let ends: Vec<f64> = (profile.strip.end_walls(left).iter())
            .filter(|stack| stack.height() > FENCE_HEIGHT)
            .map(|stack| stack.distance)
            .collect();
        let side = &mut profile.meeting.sides[usize::from(!left)];
        for barrier in [side.wall.as_mut(), side.far.as_mut()]
            .into_iter()
            .flatten()
        {
            let nearest = (ends.iter().copied())
                .filter(|distance| (distance - barrier.distance).abs() <= WALL_GOES_ON)
                .min_by(|a, b| {
                    (a - barrier.distance)
                        .abs()
                        .total_cmp(&(b - barrier.distance).abs())
                });
            if let Some(distance) = nearest
                && barrier.height > FENCE_HEIGHT
                && barrier.short > WALL_MEETS
            {
                barrier.distance = distance;
                barrier.short = 0.0;
            }
        }
    }
}

/// The width of the faces of the land a stage has between its fence and the tree wall behind it
/// (the floor it ends in at the join): the floor's width in as many faces of at most `LAND_FACE`
/// as it takes. None where the stage has no such floor.
fn floor_face(end: &Profile, left: bool) -> Option<f64> {
    let near = stage_barrier(end, left).filter(|b| b.height <= FENCE_HEIGHT)?;
    let far = end.meeting.sides[usize::from(!left)].far?;
    let width = far.distance - near.distance;
    (width > LAND_LEAST).then(|| width / (width / LAND_FACE).ceil())
}

/// How many rows a road of `total` metres is laid in: rows as long as `ROW` as near as its length
/// allows.
fn rows_of(total: f64) -> usize {
    ((total / ROW).round() as usize).max(2)
}

/// The shape of the ground beside a road, from the two ends' profiles.
struct Terrain<'a> {
    from: &'a Profile,
    to: &'a Profile,
    total: f64,
    /// The faces a wall is stacked of.
    wall_rows: usize,
    /// The stations between the wall's foot and the backdrop's where the stage's land goes on
    /// behind its fence (every side has as many).
    floor_stations: usize,
    /// The stations between the ground's edge and the wall's foot (every side has as many): the land
    /// there is in faces as wide as the stages' where the wall stands further out than one face.
    shoulder_stations: usize,
    /// The left and the right side's ripple.
    ripples: [Ripple; 2],
    /// The left and the right side's hills.
    hills: [Waves; 2],
    /// The left and the right side's wander of the wall's distance and of its height.
    wanders: [[Waves; 2]; 2],
    /// The road's seed, for the draws of each row's and station's own.
    seed: u64,
    /// The metres the stage's wall and ground take to turn into the road's, at the first and the
    /// last end.
    meet: [f64; 2],
    /// The joins file's corrections.
    fixes: &'a Fixes,
}

impl<'a> Terrain<'a> {
    fn new(
        from: &'a Profile,
        to: &'a Profile,
        total: f64,
        seed: u64,
        meet: [Option<f64>; 2],
        fixes: &'a Fixes,
    ) -> Self {
        let rows = |p: &Profile| {
            let wall = if p.wall.is_some() {
                1 + p.crown.len()
            } else {
                1
            };
            // The backdrop's rows are the stack of the dense layer where the profile has one.
            wall.max(p.dense.as_ref().map_or(1, |d| 1 + d.crown.len()))
                .max(p.strip.most_tiers())
        };
        // The land the stages have between their fence and the tree wall behind it, at the joins.
        let floor = [from, to]
            .iter()
            .flat_map(|p| [true, false].map(|left| (*p, left)))
            .filter_map(|(p, left)| {
                let near = stage_barrier(p, left).filter(|b| b.height <= FENCE_HEIGHT)?;
                let far = p.meeting.sides[usize::from(!left)].far?;
                Some(far.distance - near.distance)
            })
            .fold(0.0, f64::max);
        // The widest the land between the ground and the wall can be: the furthest the walls stand
        // (their place, the wander of it and the stage's own barrier) from the nearest ground edge.
        let reach = [from, to]
            .iter()
            .flat_map(|p| {
                let barriers =
                    [true, false].map(|left| stage_barrier(p, left).map_or(0.0, |b| b.distance));
                [
                    p.wall_left.max(p.ground_half + LEAST_LAND + 0.5) + p.wander.distance.up,
                    barriers[0],
                    barriers[1],
                    p.strip.wall_reach(),
                ]
            })
            .fold(0.0, f64::max);
        let narrowest = from.ground_half.min(to.ground_half);
        Self {
            from,
            to,
            total,
            shoulder_stations: (((reach - narrowest) / (LAND_FACE * SHOULDER_FACES_WIDE)).ceil()
                as usize)
                .saturating_sub(1)
                .min(SHOULDER_STATIONS),
            floor_stations: ((floor / LAND_FACE).ceil() as usize)
                .saturating_sub(1)
                .min(FLOOR_STATIONS),
            wall_rows: rows(from).max(rows(to)).clamp(1, WALL_ROWS),
            ripples: [Ripple::new(mix(&[seed, 1])), Ripple::new(mix(&[seed, 2]))],
            hills: [0, 1].map(|side| Waves::new(mix(&[seed, HILLS, side]), HILL_SCALE)),
            wanders: [0, 1].map(|side| {
                [
                    Waves::new(
                        mix(&[seed, WANDER, side, 0]),
                        (from.wander.distance_scale + to.wander.distance_scale) / 2.0,
                    ),
                    Waves::new(
                        mix(&[seed, WANDER, side, 1]),
                        (from.wander.height_scale + to.wander.height_scale) / 2.0,
                    ),
                ]
            }),
            seed,
            meet: meet.map(|m| m.unwrap_or(MEET)),
            fixes,
        }
    }

    /// The metres of a side's wall (and of the backdrop behind a fence) that the stage's own faces
    /// stand for beyond each end of the road: the road's faces begin there.
    fn kept(&self, left: bool, back: bool) -> [f64; 2] {
        [self.from, self.to].map(|end| {
            let near = stage_barrier(end, left);
            if back {
                near.filter(|b| b.height <= FENCE_HEIGHT)
                    .and(end.meeting.sides[usize::from(!left)].far)
                    .map_or(0.0, |far| far.kept)
            } else {
                near.map_or(0.0, |b| b.kept)
            }
        })
    }

    /// The metres of a side's floor between the wall and its backdrop that the stage's own faces
    /// stand for beyond each end of the road: only the land a fence has behind it, as the stages'
    /// tree walls have none and the road's backdrop stands behind them from the first metre.
    fn floor_kept(&self, left: bool) -> [f64; 2] {
        [self.from, self.to].map(|end| {
            stage_barrier(end, left)
                .filter(|b| b.height <= FENCE_HEIGHT)
                .map_or(0.0, |b| b.kept)
        })
    }

    /// The end the road is nearer at `along` metres, how far from it the road is there and the
    /// metres the stage's wall and ground take to turn into the road's at that end.
    /// The stage ends at its line: the ground, the wall and the fence move from the stage's to
    /// the road's own from there.
    fn nearer_end(&self, along: f64) -> (&'a Profile, f64, f64) {
        let (end, metres, meet) = if along < self.total / 2.0 {
            (self.from, along, self.meet[0])
        } else {
            (self.to, self.total - along, self.meet[1])
        };
        (end, metres, meet)
    }

    /// Whether the backdrop on a side at `along` metres carries on the tree wall the stage has
    /// behind its fence at the join (it stands where that wall does and eases to the road's own):
    /// the stage's land may run on under it there, and it is the stage's wall all the same.
    fn carries_stage_wall(&self, along: f64, left: bool) -> bool {
        let (end, metres, meet) = self.nearer_end(along);
        metres < meet
            && stage_barrier(end, left).is_some_and(|b| b.height <= FENCE_HEIGHT)
            && end.meeting.sides[usize::from(!left)].far.is_some()
    }

    /// Whether the stage nearer `along` metres has a dense layer to its tree wall: the backdrop's
    /// lowest row is laid in that layer's faces there.
    fn has_dense_at(&self, along: f64) -> bool {
        let near = if self.later(along) < 0.5 {
            self.from
        } else {
            self.to
        };
        near.dense.is_some()
    }

    /// The share (0 to 1) of the second stage's look at `along` metres: the first's alone before
    /// the blend's start, the second's after its end.
    fn later(&self, along: f64) -> f64 {
        smooth(roadside_share(false, along / self.total))
    }

    /// The walls an end's stage has itself beside the row of its strip that built row `row`
    /// takes (as the ground's rows are taken: the first stage's go on from its end in the order
    /// driven, the second's lead up to its start), the nearest the road first. None where the
    /// stage gave no strip or its side is open.
    fn walls_of(&self, first: bool, row: usize, left: bool) -> &'a [Stack] {
        let rows = rows_of(self.total);
        let profile = if first { self.from } else { self.to };
        let n = profile.strip.len();
        if n == 0 {
            return &[];
        }
        let strip_row = if first {
            row % n
        } else {
            n - 1 - (rows - row.min(rows)) % n
        };
        profile.strip.walls(strip_row, left)
    }

    /// Whether built row `row` is laid in the first stage's look (the half of the road nearer it).
    fn is_first(&self, row: usize) -> bool {
        let rows = rows_of(self.total);
        (row.min(rows) as f64 + 0.5) / (rows as f64) < 0.5
    }

    /// The walls built row `row` copies on a side: those of the stage whose half of the road it
    /// lies in (`walls_of`). None where the wall is made by the measured rules instead.
    fn walls(&self, row: usize, left: bool) -> &'a [Stack] {
        self.walls_of(self.is_first(row), row, left)
    }

    /// Whether the copied walls of built row `row` on a side hide what lies behind them: a wall
    /// of trees (`OPAQUE_BACK_LEAST` tall or more, all along the row) that is not seen through
    /// (its faces drawn from one side). `beyond_all`: behind the last of the side's walls, else
    /// behind the first. No land is needed there: it would only show at the wall's ends.
    fn hides(&self, row: usize, left: bool, beyond_all: bool) -> bool {
        let (here, after) = (self.walls(row, left), self.walls(row + 1, left));
        let opaque = |stack: &Stack| {
            stack.height() >= OPAQUE_BACK_LEAST
                && (stack.tiers.first()).is_some_and(|tier| tier.style.kind & TWO_SIDED == 0)
        };
        let walls = if beyond_all { here.len() } else { 1 };
        (0..walls.min(here.len())).any(|k| opaque(&here[k]) && after.get(k).is_some_and(opaque))
    }

    /// Whether the copied walls hide what lies behind them (`hides`) in built row `row` and in
    /// the `HIDDEN_ABOUT` rows on either side of it: the land behind is left out only within a
    /// stretch of such rows. Left out row by row, where a stage's wood changes between kinds of
    /// faces, it lay in strips with the sky between them, seen from above and over the wall.
    fn hides_about(&self, row: usize, left: bool, beyond_all: bool) -> bool {
        let rows = rows_of(self.total);
        (row.saturating_sub(HIDDEN_ABOUT)..=(row + HIDDEN_ABOUT).min(rows.saturating_sub(1)))
            .all(|r| self.hides(r, left, beyond_all))
    }

    /// Whether what lies behind the copied walls of built row `row` on a side may be seen over
    /// them though they are opaque: where a wall comes up out of the ground (`risen`), at the
    /// road's two ends (the stage's own wall there may be lower, or brought down to its foot)
    /// and at its middle (the two stages' walls change there, one sinking and one rising),
    /// each with `SEEN_OVER_MARGIN` rows about it. The land behind is laid there.
    fn seen_over(&self, row: usize, left: bool, risen: &[Sunk]) -> bool {
        let rows = rows_of(self.total);
        let change = (0..=rows).find(|&r| !self.is_first(r)).unwrap_or(rows);
        let near = |range: &std::ops::Range<usize>| {
            row + SEEN_OVER_MARGIN >= range.start && row < range.end + SEEN_OVER_MARGIN
        };
        near(&(0..0))
            || near(&(rows..rows))
            || near(&(change..change))
            || self.comes_up(row, left, risen)
    }

    /// Whether a wall of built row `row` on a side stands part of its height in the ground
    /// there or within `SEEN_OVER_MARGIN` rows of there (`risen`: the stretches where one comes
    /// up or goes down): the eye sees over it whatever stands in it.
    fn comes_up(&self, row: usize, left: bool, risen: &[Sunk]) -> bool {
        (risen.iter()).any(|s| {
            s.left == left
                && row + SEEN_OVER_MARGIN >= s.rows.start
                && row < s.rows.end + SEEN_OVER_MARGIN
        })
    }

    /// Whether the walls of built row `row` on a side go on in the row after it: the same stage's,
    /// as many, each in the same pictures from the foot up. The faces of the row then end as
    /// tall as the next begin, as the stage's own do; else each row's faces keep their own height.
    fn walls_go_on(&self, row: usize, left: bool) -> bool {
        let (here, after) = (self.walls(row, left), self.walls(row + 1, left));
        self.is_first(row) == self.is_first(row + 1)
            && here.len() == after.len()
            && here.iter().zip(after).all(|(a, b)| a.goes_on_as(b))
    }

    /// All stations from the rightmost to the leftmost, at `along` metres.
    fn cross_section(&self, widths: &Widths, along: f64, row: usize) -> Vec<Station> {
        self.cross_section_as(widths, along, row, [Seen::Own; 2])
    }

    /// `cross_section` with each side's wall drawn as `kinds` has it (`Seen`): the left's, then the
    /// right's.
    fn cross_section_as(
        &self,
        widths: &Widths,
        along: f64,
        row: usize,
        kinds: [Seen; 2],
    ) -> Vec<Station> {
        let mut right = self.side_as(widths, along, row, false, kinds[1]);
        right.reverse();
        right.extend(self.side_as(widths, along, row, true, kinds[0]));
        right
    }

    /// A side's stations from the centre strip outwards, for the road's row `row`.
    #[cfg(test)]
    fn side(&self, widths: &Widths, along: f64, row: usize, left: bool) -> Vec<Station> {
        self.side_as(widths, along, row, left, Seen::Own)
    }

    /// `side`, the wall drawn as `seen` has it.
    ///
    /// Where the stage whose half of the road the row lies in gave its own walls (`walls`), the
    /// wall and the one behind it are copies of the stage's: each face as tall as the stage's
    /// own and in its picture, nothing stretched or eased in height, standing as far out as the
    /// stage's (the two stages' distances eased into one another along the road). Elsewhere the
    /// wall is made from what the profiles measured.
    fn side_as(
        &self,
        widths: &Widths,
        along: f64,
        row: usize,
        left: bool,
        seen: Seen,
    ) -> Vec<Station> {
        let sign = if left { 1.0 } else { -1.0 };
        let (kind, face_row) = match seen {
            Seen::Own => (None, row),
            Seen::Stack(kind) => (Some(kind), row),
            Seen::Row(face_row) => (None, face_row),
        };
        // The walls copied from the stage: their heights are the face row's, their places the
        // station's own (so that a row's faces end where the next begin).
        let copied = self.walls(face_row, left);
        let placed = [true, false].map(|first| self.walls_of(first, row, left));
        let later = self.later(along);
        let (end, metres, meet) = self.nearer_end(along);
        let ease = smooth(metres / meet);
        let side_land = &end.meeting.sides[usize::from(!left)];
        let wall_style = |p: &Profile| p.wall.is_some();
        // The road's own wall: where it stands and how tall.
        let own_left = |p: &Profile| p.wall_left.max(widths.ground + LEAST_LAND + 0.5);
        let own_total = |p: &Profile| {
            if wall_style(p) {
                p.wall_total.max(LEAST_WALL)
            } else {
                LEAST_WALL
            }
        };
        // The wall wanders along the road as the stages' do, and its top is ragged from one row
        // to the next.
        let side_index = usize::from(!left);
        let wander = |f: fn(&Wander) -> Spread, draw: f64| {
            Spread::between(f(&self.from.wander), f(&self.to.wander), later).of(draw)
        };
        let stood = |k: usize, p: &Profile| {
            placed[k]
                .first()
                .map_or_else(|| own_left(p), |s| s.distance)
        };
        let own_wall = lerp(stood(0, self.from), stood(1, self.to), later)
            + if placed.iter().all(|stacks| stacks.is_empty()) {
                wander(|w| w.distance, self.wanders[side_index][0].at(along))
            } else {
                // A copied wall stands where its stage's does, row by row.
                0.0
            };
        let jitter = lerp(self.from.wander.jitter, self.to.wander.jitter, later);
        let own_tall = (lerp(own_total(self.from), own_total(self.to), later)
            + wander(|w| w.height, self.wanders[side_index][1].at(along))
            + jitter * normal(&[self.seed, RAGGED, side_index as u64, row as u64]))
        .max(LEAST_WALL);
        // The stage's barrier at the join, where there is one: a wall where the end's profile has
        // the wall's style, a fence wherever.
        let local = stage_barrier(end, left);
        // A fence runs on from the join at its own distance and height, then angles out to the
        // road's wall and closes on it, which grows out of the ground behind it; a wall eases
        // to the road's own over the whole meeting.
        // (A copied wall begins at the join as it is: the stage's fence ends where it ends.)
        let fence = local.filter(|b| b.height <= FENCE_HEIGHT && copied.is_empty());
        let funnel = fence.map_or(meet, |b| {
            (FUNNEL_SLOPE * (own_wall - b.distance).abs())
                .clamp(FUNNEL_LEAST, FUNNEL_MOST)
                .min(meet / 2.0)
        });
        // How far the wall has eased from the stage's to the road's own place: the fence's by its
        // angle, a wall's over the whole meeting; the wall's height grows once the fence has closed.
        let (shift, grown) = match fence {
            Some(_) => (
                smooth(metres / funnel),
                smooth((metres - funnel) / (meet - funnel)),
            ),
            None => (ease, ease),
        };
        // (A copied wall eases from the place of the stage's wall it goes on from, where there
        // is one: the stage's barrier may be another wall, a low one before a wood.)
        let from_place = match copied.first() {
            Some(stack) => (stage_walls_at_join(end, left).into_iter())
                .filter(|(distance, height)| {
                    (distance - stack.distance).abs() <= WALL_GOES_ON
                        && (*height > FENCE_HEIGHT) == (stack.height() > FENCE_HEIGHT)
                })
                .map(|(distance, _)| distance)
                .min_by(|a, b| {
                    (a - stack.distance)
                        .abs()
                        .total_cmp(&(b - stack.distance).abs())
                })
                .unwrap_or(own_wall),
            None => local.map_or(own_wall, |w| w.distance),
        };
        // The road's level ground reaches only as far as the stage's does at the join (it may rise
        // beside the road, or end at a barrier), and widens from there.
        let level = side_land.level_to(JOIN_LEVEL);
        let (widen, lower) = self.fixes.land(self.total, along, left);
        // The level ground beyond the road's edge strip is a face of its own only where the
        // stages' rows have one there: where the stage's face beyond its edge runs on (up a
        // bank, to its wall), the land begins at the edge strip, one face in that face's
        // picture (cut in two at the level ground's end it showed the picture twice across,
        // the far side of the one meeting the near side of the other in a straight seam).
        let verge_of =
            |p: &Profile| f64::from(p.strip.has_verge_face(left, p.edge_half, p.ground_half));
        let level_ground = lerp(
            widths.edge,
            widths.ground,
            lerp(verge_of(self.from), verge_of(self.to), later),
        );
        // A copied wall stands where the stage's does, and the level ground ends before it.
        let own_ground = if copied.is_empty() {
            level_ground
        } else {
            level_ground
                .min(own_wall - EDGE_GAP)
                .max(widths.road + EDGE_GAP)
        };
        // The road's edge strip begins at a join as the face the stage has beside its road
        // there: as wide (up to the stage's wall, where the face runs to its foot) and rising
        // as it rises, one face in one picture as the stage's is (a bank up to a fence laid
        // as a level strip and a bank beyond it showed the stage's picture twice, at another
        // scale). It eases to the road's own edge strip, level with the road, as the wall
        // eases to the road's own.
        let stage_edge = (end.strip.end_edge(left, end.join_road_half))
            .map(|reach| reach.min(from_place))
            .filter(|reach| *reach > widths.road + EDGE_GAP);
        let edge_to_wall = stage_edge.is_some_and(|reach| reach > from_place - EDGE_GAP);
        // (At the join too the level ground is no wider than the edge strip where the end's
        // stage has no face of its own there: it tapered from the profile's width to the
        // strip's along the meeting, a wedge in the verge's picture on the stage's bank.)
        let join_level = lerp(widths.edge, widths.ground, verge_of(end));
        let join_ground = local
            .map_or(level, |b| level.min(b.distance - EDGE_GAP))
            .min(join_level)
            .max(widths.road + EDGE_GAP);
        let join_ground = stage_edge.map_or(join_ground, |reach| join_ground.max(reach));
        let ground = lerp(join_ground, own_ground, shift) + widen;
        let edge =
            lerp(stage_edge.unwrap_or(widths.edge), widths.edge, shift).clamp(widths.road, ground);
        let least_land = if local.is_some() || !copied.is_empty() {
            if edge_to_wall {
                lerp(0.0, EDGE_GAP, shift)
            } else {
                EDGE_GAP
            }
        } else {
            LEAST_LAND + 1.0
        };
        let wall_left = lerp(from_place, own_wall, shift).max(ground + least_land);
        // The joins file may stand the wall elsewhere.
        let wall_left = match self.fixes.moved_wall(self.total, along, left) {
            Some((distance, share)) => {
                lerp(wall_left, distance, share).max(ground + LEAST_LAND + 1.0)
            }
            None => wall_left,
        };
        let eased_tall = lerp(
            local.map_or(LEAST_WALL, |w| {
                if fence.is_some() {
                    w.height
                } else {
                    w.height.max(LEAST_WALL)
                }
            }),
            own_tall,
            grown,
        );
        // A fence and the tree wall it closes on each keep their own height: the fence's stack
        // stands up to where it closes, and the tree wall's starts there, upright at its full
        // height (no slant between the two heights).
        let fence_stack = fence.map(|_| kind.unwrap_or(metres < funnel));
        let wall_tall = match (fence, fence_stack) {
            (Some(b), Some(true)) => b.height,
            (Some(_), Some(false)) => own_tall,
            _ => eased_tall,
        };
        // The crown's rows stand only over the tree wall, not over the fence.
        let crown_share = if fence_stack == Some(true) { 0.0 } else { 1.0 };
        let fenced = fence.filter(|_| fence_stack == Some(true)).map(|b| b.style);
        let ripple = lerp(self.from.ripple, self.to.ripple, later);
        let wave = self.ripples[usize::from(!left)].at(along);
        // The road's own height of the land `offset` metres beyond the ground's edge, before
        // the wall.
        // The faces' lumps: each station's height differs by itself, as the stages' land does.
        let roughness = match (self.from.land.roughness, self.to.land.roughness) {
            (Some(a), Some(b)) => lerp(a, b, later),
            (Some(r), None) | (None, Some(r)) => r,
            (None, None) => 0.0,
        };
        // The hills the stages' land has beside the road, taller the farther from it.
        let hill_wave = self.hills[side_index].at(along);
        let own = |offset: f64, station: usize| {
            lerp(self.from.rise_at(offset), self.to.rise_at(offset), later)
                + ripple * wave * smooth(offset / RIPPLE_GROWS)
                + lerp(self.from.hills.at(offset), self.to.hills.at(offset), later) * hill_wave
                + roughness
                    * smooth(offset / RIPPLE_GROWS)
                    * normal(&[
                        self.seed,
                        LUMPS,
                        side_index as u64,
                        row as u64,
                        station as u64,
                    ])
        };
        // The height at a station `metres` from the road before the wall, over the stage's own land
        // at the join easing into the road's own.
        let blended = |metres: f64, own_up: f64| {
            // A wall's foot is the stage's land as near the wall as it goes.
            let seen = match local {
                Some(w) if metres >= w.distance - 0.3 => side_land.edge_up(w.distance - 0.3),
                _ => side_land.up_at(metres),
            };
            seen.map_or(own_up, |up| lerp(up, own_up, ease))
        };
        // The height of the road's own level ground `metres` from the road: the stage's land
        // there at a join where the edge strip goes on from the stage's face (`stage_edge`),
        // easing down to the road's level.
        let level_up = |metres: f64| {
            if stage_edge.is_some() && metres > widths.road {
                blended(metres, 0.0)
            } else {
                0.0
            }
        };
        let mut out = vec![
            Station {
                left: sign * widths.road,
                up: 0.0,
                inward: Band::Road,
                row: 0,
                fence: None,
                covered: false,
            },
            Station {
                left: sign * edge,
                up: level_up(edge),
                inward: if left {
                    Band::EdgeLeft
                } else {
                    Band::EdgeRight
                },
                row: 0,
                fence: None,
                covered: false,
            },
            Station {
                left: sign * ground,
                up: level_up(ground),
                inward: Band::Verge,
                row: 0,
                fence: None,
                covered: false,
            },
        ];
        // The land from the ground's edge to the wall is one face across (a picture laid over the
        // whole of it, as over the floor behind a wall), rising or falling from the ground's edge
        // to the wall's foot as the stages' does; where the shoulder is narrower the two
        // stations meet at the wall, and the face between them has no width.
        let shoulder_to = wall_left - ground;
        let foot = blended(ground + shoulder_to, own(shoulder_to, 1)) - lower;
        // The land is one face across until it is much wider than the stages' faces (their picture
        // laid over it once); wider it is the fewest equal faces none wider than one and a half times theirs (a
        // picture over one wide face would be streaks), the stations that are not needed meeting
        // at the wall's foot; each is as high as the stage's land is there.
        let faces = ((shoulder_to / (LAND_FACE * SHOULDER_FACES_WIDE)).ceil() as usize).max(1);
        // One more station lies between the last of those that are not at the foot and the foot,
        // so that the wall's shade ends where the stages' does (`FOOT_SHADE_REACH`): only where
        // the last face is wider than a face of the stages' (else it lies at the foot: the
        // stages lay such land in one face, lit from the open land's light to the foot's shade
        // across it, and two narrow faces showed the picture twice over a bank a face wide).
        let mut offsets: Vec<f64> = (1..=self.shoulder_stations)
            .map(|k| shoulder_to * (k.min(faces) as f64 / faces as f64))
            .collect();
        let before_foot = offsets.partition_point(|&o| o < shoulder_to - LAND_LEAST);
        let apart = if before_foot > 0 {
            offsets[before_foot - 1]
        } else {
            0.0
        };
        let shade_at = if shoulder_to - apart > LAND_FACE {
            shoulder_to - FOOT_SHADE_REACH
        } else {
            shoulder_to
        };
        offsets.insert(before_foot, shade_at);
        for (k, &offset) in offsets.iter().enumerate() {
            let up = if offset >= shoulder_to - LAND_LEAST / 2.0 {
                foot
            } else {
                blended(ground + offset, own(offset, 2 + k))
                    - lower * (offset / shoulder_to.max(LAND_LEAST))
            };
            out.push(Station {
                left: sign * (ground + offset),
                up,
                inward: Band::Verge,
                row: 0,
                fence: None,
                covered: false,
            });
        }
        out.push(Station {
            left: sign * wall_left,
            up: foot,
            inward: Band::Verge,
            row: 0,
            fence: None,
            covered: false,
        });
        // The rows of the stack are as tall as the stages' faces are, scaled to the wall's height.
        let stack_of = |row_of: fn(&Profile, usize) -> f64, crown_share: f64| -> Vec<f64> {
            (0..self.wall_rows)
                .map(|k| {
                    let (a, b) = (row_of(self.from, k), row_of(self.to, k));
                    // A crown row only one end has is whole for the half of the road that is that end's
                    // and none after: shrinking it would leave a thin strip of its picture above the
                    // wall's top for the whole stretch between.
                    let height = if k > 0 && (a <= 0.0 || b <= 0.0) {
                        if (along < self.total / 2.0) == (a > 0.0) {
                            a.max(b)
                        } else {
                            0.0
                        }
                    } else {
                        lerp(a, b, later)
                    };
                    if k == 0 { height } else { height * crown_share }
                })
                .collect()
        };
        let stack_rows = |crown_share: f64| stack_of(row_height, crown_share);
        let rows = stack_rows(crown_share);
        // The backdrop is the tree wall wherever it stands: it keeps its crown behind a fence too.
        let back_rows = stack_of(back_row_height, 1.0);
        // A copied stack's faces are as tall as the stage's own, a row it has none of has no height.
        let copied_rises = |stack: Option<&Stack>| -> Vec<f64> {
            (0..self.wall_rows)
                .map(|k| stack.and_then(|s| s.tiers.get(k)).map_or(0.0, |t| t.height))
                .collect()
        };
        let wall_rises = if copied.is_empty() {
            row_rises(&rows, wall_tall)
        } else {
            copied_rises(copied.first())
        };
        let mut up = foot;
        for (k, rise) in wall_rises.iter().enumerate() {
            up += rise;
            out.push(Station {
                left: sign * wall_left,
                up,
                inward: Band::Wall,
                row: k,
                fence: fenced,
                covered: true,
            });
        }
        // The backdrop: a second wall of the same rows behind the first, from the land's height at
        // the wall's foot, taller than it; it grows out of the ground from the join on.
        // Where the stage's fence has a tall wall of trees behind it, that wall is the backdrop at
        // the join, as far out and as tall, and eases to the road's own with the rest.
        // At a join it begins right behind the wall, where the stage's own wall ends, and opens
        // to its distance: the stage's wall and the two that go on from it meet at one place.
        let own_back = wall_left + lerp(BACK_MEET, BACK_GAP, smooth(metres / BACK_OPENS));
        // A backdrop is a wall of trees: where the stages have hedges or low walls instead, none
        // stands (their picture stretched to a backdrop's height would be streaks), and the land
        // runs on and rises beyond the wall as the stages' does.
        let trees = lerp(
            f64::from(self.from.tree_wall()),
            f64::from(self.to.tree_wall()),
            later,
        );
        // The backdrop is as tall as each stage's dense layer with its crown stands at that end (and
        // never lower than the wall in front of it), or taller than the wall where the end has no
        // dense layer.
        let back_total = |p: &Profile| {
            p.dense.as_ref().map_or_else(
                || (eased_tall * BACK_SCALE).max(BACK_LEAST),
                |d| (d.height + d.crown.iter().map(|c| c.1).sum::<f64>()).max(p.wall_total),
            )
        };
        let own_back_tall = lerp(back_total(self.from), back_total(self.to), later) * trees;
        // The backdrop stands behind the road's end from the first metre, so that what lies beyond
        // is not seen through the stage's one layer of wall: as tall as the wall there, or as tall
        // as the least a backdrop is where a fence stands. It then grows to the road's own.
        // (An end whose wall is no wall of trees has none there either: a hedge's picture as
        // tall as a backdrop stood as a sheet behind the hedge.)
        let join_back_tall = if !end.tree_wall() {
            0.0
        } else if fence.is_some() {
            BACK_LEAST
        } else {
            wall_tall
        };
        // The backdrop is the second tree wall behind the first, and a stage end has it only where
        // the stage has one there (`Profile::back_wall`). Where one end has it and the other not,
        // it is whole for the half of the road that is the end's that has it and none after: it
        // starts or ends at a section of the road, a wall ending cleanly rather than thinning to
        // a sliver.
        let second = end.back_wall();
        let stage_far = side_land.far.filter(|_| fence.is_some());
        // Where the stage's tree wall stands on higher land than the road's foot there, the backdrop
        // is as much taller: its top is the stage's.
        let (back_left, back_foot, back_tall) = match stage_far {
            Some(far) if second => (
                lerp(far.distance, own_back, ease).max(wall_left + 1.0),
                // The backdrop stands on the stage's own land beside it (the tree wall's foot,
                // which is higher than the road's wall's where the land rises), and goes down to
                // the road's own foot as the stage's land eases into it.
                lerp(far.foot, foot, ease),
                lerp(far.height, own_back_tall, ease),
            ),
            // An end with one tree wall, which stands behind the stage's fence: that wall runs on
            // behind the road's fence and comes in to where the fence closes on the road's wall,
            // which goes on from there (the one wall of the stage is never left out).
            Some(far) => (
                lerp(far.distance, own_wall, shift).max(wall_left + 1.0),
                lerp(far.foot, foot, shift),
                lerp(far.height, own_tall, shift),
            ),
            None => (own_back, foot, lerp(join_back_tall, own_back_tall, ease)),
        };
        let behind_fence = stage_far.is_some() && fence_stack == Some(true);
        // Where the stage's usual wall is none of trees (a hedge, a low wall), the tall wall it
        // has behind its fence at the join is another kind of wall: it goes on behind the road's
        // fence as itself, in its own picture and as tall as its own faces stand, and ends
        // upright where the fence closes on the road's wall. (Laid in the road's wall's picture
        // and eased to its height it was a hedge's picture stretched as tall as a wood.)
        let far_alone = stage_far
            .filter(|far| behind_fence && !second && !end.tree_wall() && far.height > FENCE_HEIGHT);
        let back_tall = far_alone.map_or(back_tall, |far| far.face);
        let back_tall = if second || behind_fence {
            back_tall
        } else {
            0.0
        };
        // A dense layer with a crown over it is the dark depth of the wood, seen between the
        // trunks of the wall before it and never over them: it is no taller than that wall's
        // first row (the trunks; the wall's height wanders), and the crown stands on it there. A row
        // of faces is laid in the layer of the end its middle is nearer, so the rule holds at
        // both ends of every row of such a layer (the place where the other stage's rows end too).
        let back_crown: f64 = back_rows.iter().skip(1).sum();
        let half_row = self.total / rows_of(self.total) as f64 / 2.0;
        let crowned = [along - half_row, along + half_row].iter().any(|&middle| {
            let nearer = if middle < self.total / 2.0 {
                self.from
            } else {
                self.to
            };
            nearer.dense.as_ref().is_some_and(|d| !d.crown.is_empty())
        });
        let back_tall = if crowned && fence_stack != Some(true) {
            back_tall.min(wall_rises[0] + back_crown)
        } else {
            back_tall
        };
        // Behind a copied wall stands the stage's second wall, where its rows have one, as far
        // behind it as the stage's (eased between the two stages), on the wall's own foot.
        let (back_left, back_foot, back_rises) = if far_alone.is_some() {
            let mut rises = vec![0.0; back_rows.len().max(1)];
            rises[0] = back_tall;
            (back_left, back_foot, rises)
        } else if copied.is_empty() {
            (back_left, back_foot, row_rises(&back_rows, back_tall))
        } else {
            let behind = |k: usize| match placed[k] {
                [wall, back, ..] => (back.distance - wall.distance).max(BACK_MEET),
                _ => BACK_GAP,
            };
            (
                wall_left + lerp(behind(0), behind(1), later),
                foot,
                copied_rises(copied.get(1)),
            )
        };
        // The land behind the wall begins at a join as the stage's own lies there, where the
        // stage has land that far out (a bank a wood stands on), and eases into the road's over
        // the meeting as the land before the wall does: level with the wall's foot from the
        // line, it lay metres under the stage's, with the sky showing between the two.
        // (Beyond the stage's farthest land it begins as high as that land ends: the land
        // laid on from the stage's edge near the line, `outland`, lies at that height.)
        let outermost = side_land.outermost();
        let behind = |metres: f64, own_up: f64| {
            (side_land.land_across(metres).or(outermost))
                .map_or(own_up, |up| lerp(up, own_up, ease))
        };
        // (A wall that stands right behind the first, a hedge's far side, stands on the
        // first's foot: the stage's land a backdrop's gap behind is reached over that gap.)
        let back_foot = if stage_far.is_none() {
            lerp(
                back_foot,
                behind(back_left, back_foot),
                smooth((back_left - wall_left) / BACK_GAP),
            )
        } else {
            back_foot
        };
        // The land between the wall and the backdrop, in faces as wide as the stages': where the
        // stage's land goes on behind its fence the stages' faces have corners at this spacing, and
        // the builder's land is laid on them from the outside (`stitch`).
        // The faces keep the width the stages' have as the backdrop closes on the wall: the
        // stations stay a face's width apart and the ones the backdrop has overtaken meet at its
        // foot, where their faces have no width (squeezed over the narrowing floor they would
        // be streaks of the picture).
        let floor_width = (back_left - wall_left).max(LAND_LEAST);
        let face_width = lerp(
            floor_face(self.from, left).unwrap_or(LAND_FACE),
            floor_face(self.to, left).unwrap_or(LAND_FACE),
            later,
        );
        for k in 1..=self.floor_stations {
            let share = (k as f64 * face_width).min(floor_width) / floor_width;
            out.push(Station {
                left: sign * lerp(wall_left, back_left, share),
                up: lerp(foot, back_foot, share),
                inward: Band::Floor,
                row: 0,
                fence: None,
                covered: false,
            });
        }
        out.push(Station {
            left: sign * back_left,
            up: back_foot,
            inward: Band::Gap,
            row: 0,
            fence: None,
            covered: false,
        });
        let mut up = back_foot;
        for (k, rise) in back_rises.iter().enumerate() {
            up += rise;
            out.push(Station {
                left: sign * back_left,
                up,
                inward: Band::Back,
                row: k,
                fence: far_alone.map(|far| far.style),
                covered: true,
            });
        }
        // The land runs on beyond the backdrop: the hills behind it close the view, so no second
        // backdrop stands there (three sets of trees were more than the view needs).
        let far_left = back_left + BACK_GAP;
        out.push(Station {
            left: sign * far_left,
            up: behind(far_left, back_foot),
            inward: Band::Gap,
            row: 0,
            fence: None,
            covered: false,
        });
        // The land rising on beyond: its floors (`Band::Gap`) are what is seen above and beyond a
        // low wall where no backdrop stands. At a join it begins as the stage's own land lies
        // there (level with the backdrop's foot where that was not measured so far out) and
        // eases into its rise over the meeting: risen at once, it stood metres over the land
        // the stage ends in, with the sky showing under it.
        for k in 1..=HILL_STEPS {
            let beyond = f64::from(k) * HILL_STEP;
            let at_join =
                (side_land.land_across(far_left + beyond).or(outermost)).unwrap_or(back_foot);
            out.push(Station {
                left: sign * (far_left + beyond),
                up: lerp(at_join, back_foot + HILL_SLOPE * beyond, ease),
                inward: Band::Gap,
                row: 0,
                fence: None,
                covered: false,
            });
        }
        out
    }
}

/// A face of `style` over a quad of points `quad[along][across]` (the row, the station; for a wall
/// the second index is the lower or the upper one): the first triangle is corners 0, 1, 2 and
/// the second 3, 2, 1, and the corners are in the order the stage's faces of the style have them,
/// which is what lays the picture the way it runs in the stage. It is a copy of a face of the stage
/// that has the style, with the points made the quad's and the baked light as `lit` has it (the
/// back of a two-sided face lit as its front). Its switches take none of the bits that hide faces from the
/// near views when the face under the car has the other bit of a pair (`HIDE_PAIR_BITS`): the
/// stages' faces have them in the order their routes need, and a road made of the profile of a
/// stage's far end has ground and walls of different pairs, so a wall of one pair would vanish
/// for a car on the road of the other.
fn face(style: &Style, ground: bool, quad: [[usize; 2]; 2], lit: Lit) -> [u8; FACE] {
    let points: [usize; 4] = std::array::from_fn(|k| {
        let (along, across) = pattern_place(style.pattern, k);
        quad[along][across]
    });
    let mut f = style.template;
    f[0] = style.kind;
    f[1] = style.texture;
    // Nor the bit that adds the stage's lamps' light: the face's lamp bytes were baked for the
    // place of the stage's face, and where a look with lamps is drawn (a night stage's) a copy
    // elsewhere would shine at full light.
    let switches = if ground {
        style.switches & !0xC0
    } else {
        style.switches | 0x80
    } & !(HIDE_PAIR_BITS | LAMP_LIT_BIT);
    f[2..4].copy_from_slice(&switches.to_le_bytes());
    for (k, p) in points.into_iter().enumerate() {
        set_dword(&mut f, 4 + 4 * k, p as u32);
    }
    // What the file holds only for the game to work out: the normals.
    f[0x18..0x20].fill(0);
    f[0x30..0x40].fill(0);
    let two_sided = f[0x28..0x2C].iter().any(|&b| b != 0);
    match lit {
        Lit::Flat => {
            f[0x14..0x18].fill(style.light);
            if two_sided {
                f[0x28..0x2C].fill(style.light);
            }
        }
        // A wall keeps the stage's own light of the face the style comes from: dark at its foot,
        // bright at its top, as the stages' walls are lit.
        Lit::Kept => {}
        Lit::Vertices(lights) => {
            for k in 0..4 {
                let (along, across) = pattern_place(style.pattern, k);
                f[0x14 + k] = lights[along][across];
                if two_sided {
                    f[0x28 + k] = lights[along][across];
                }
            }
        }
    }
    f
}

/// The style `base` in the picture of `picture`, laid as that lays it: a face of the land taken
/// from a stage's strip may be one the car does not drive on, lit and drawn by other rules than
/// the land beside the road, and only its look is wanted. The look is the picture, the way it is
/// turned on the face (the corners' order and the kind's turn, which go together: a kerb's line
/// drawn in a picture runs along the road only when both are the picture's own) and the picture
/// the stage's face lays over it, with its opacities.
fn pictured(base: Style, picture: Style) -> Style {
    let mut template = base.template;
    template[1] = picture.texture;
    template[SECOND_LOOK].copy_from_slice(&picture.template[SECOND_LOOK]);
    // (The byte of the last corner's opacity also says which way driven the face is for: the
    // road's faces are for both, as the verge's is.)
    template[0x25] = (template[0x25] & !WAY_BITS) | (base.template[0x25] & WAY_BITS);
    Style {
        kind: (base.kind & !TURN_BITS) | (picture.kind & TURN_BITS),
        texture: picture.texture,
        pattern: picture.pattern,
        template,
        ..base
    }
}

/// The bytes of a face that hold the picture laid over its own: that picture's turn, its
/// texture, its opacity at the four corners and the two pictures' high texture bits.
const SECOND_LOOK: std::ops::Range<usize> = 0x20..0x27;

/// How the light at a face's corners is set.
#[derive(Clone, Copy)]
enum Lit {
    /// All four corners the style's light.
    Flat,
    /// The corners' light the style's template face has.
    Kept,
    /// The light at each corner by its place on the quad (`quad[along][across]`).
    Vertices([[u8; 2]; 2]),
}

/// The plan part (x and z) of the normal of a face whose corners are `p`, taken over the whole quad
/// (the triangles 0, 1, 2 and 3, 2, 1 are its halves, so the polygon runs 0, 1, 3, 2): a half that
/// is a line, as at the foot of a wall that rises over a join, does not decide it.
fn quad_normal(p: [[f64; 3]; 4]) -> (f64, f64) {
    let ring = [p[0], p[1], p[3], p[2]];
    let mut n = (0.0, 0.0);
    for k in 0..4 {
        let (a, b) = (ring[k], ring[(k + 1) % 4]);
        n.0 += a[1] * b[2] - a[2] * b[1];
        n.1 += a[0] * b[1] - a[1] * b[0];
    }
    n
}

/// A wall face of `style` over `quad` that faces `toward` (a place in the plan, in the scene's
/// units): the corners are in the stage's order, or its along axis reversed where that would turn
/// the face's back to the road. It is drawn from its back too.
fn face_toward(
    image: &CourseImage,
    style: &Style,
    quad: [[usize; 2]; 2],
    toward: (f64, f64),
) -> [u8; FACE] {
    let made = face(style, false, quad, Lit::Kept);
    let p: [[f64; 3]; 4] =
        std::array::from_fn(|k| image.points[dword(&made, 4 + 4 * k) as usize].map(f64::from));
    let normal = quad_normal(p);
    let facing = normal.0 * (toward.0 - p[0][0]) + normal.1 * (toward.1 - p[0][2]);
    let mut made = if facing >= 0.0 {
        made
    } else {
        face(style, false, [quad[1], quad[0]], Lit::Kept)
    };
    // A copied wall wanders as its stage's does, beside a road that does not bend as the
    // stage's did: a stretch of it may turn its back to the eye some way up the road, and a
    // face drawn from one side only would leave a hole in the wall there, with the sky in it.
    // Every face is drawn from both sides, the back lit as the front.
    made[0] |= TWO_SIDED;
    if made[0x28..0x2C].iter().all(|&light| light == 0) {
        made.copy_within(0x14..0x18, 0x28);
    }
    made
}

/// A wall whose lowest faces are flatly lit darker than this is the dark depth of a wood (a
/// dense layer): its stack is lit as one (`stack_lights`).
const DARK_WALL_BELOW: u8 = 96;
/// How much lighter such a wall grows with each metre of its height.
const DARK_WALL_RISE: f64 = 3.0;

/// The light of a wall's rows from the foot up where the wall is the dark depth of a wood:
/// its lowest row flatly lit and dark (`flat`: each row's light where its four corners have
/// one, with the row's height in metres). Such a wall's rows were each lit flatly by their own
/// stage's faces, a dark band under a bright one; they are lit as one instead, from the lowest
/// row's light at the foot and a little lighter with each metre up, each row beginning as
/// light as the one under it ends. The light at each row's foot and top; none for a wall
/// that is lit otherwise, and from the first row up that is not flatly lit.
fn stack_lights(flat: &[(Option<u8>, f64)]) -> Vec<Option<[u8; 2]>> {
    let mut out = vec![None; flat.len()];
    let Some(&(Some(foot), _)) = flat.first() else {
        return out;
    };
    if foot >= DARK_WALL_BELOW {
        return out;
    }
    let mut light = f64::from(foot);
    for (row, &(own, height)) in flat.iter().enumerate() {
        if own.is_none() {
            break;
        }
        let top = (light + DARK_WALL_RISE * height).min(255.0);
        out[row] = Some([light.round() as u8, top.round() as u8]);
        light = top;
    }
    out
}

/// The light a style's faces have where all four corners have the same.
fn flat_light(style: &Style) -> Option<u8> {
    let lights = &style.template[0x14..0x18];
    lights.iter().all(|&l| l == lights[0]).then_some(lights[0])
}

/// Lights the wall face `made` over `quad` (`quad[along]`: the two points at one end of it)
/// with `lights` at its lower corners and at its upper ones, both sides of it where it is drawn
/// from both.
fn light_wall(image: &CourseImage, made: &mut [u8; FACE], quad: [[usize; 2]; 2], lights: [u8; 2]) {
    let two_sided = made[0x28..0x2C].iter().any(|&b| b != 0);
    for end in quad {
        let upper = usize::from(image.points[end[1]][1] > image.points[end[0]][1]);
        for k in 0..4 {
            let point = dword(made, 4 + 4 * k) as usize;
            let Some(at) = end.iter().position(|&p| p == point) else {
                continue;
            };
            let light = lights[usize::from(at == upper)];
            made[0x14 + k] = light;
            if two_sided {
                made[0x28 + k] = light;
            }
        }
    }
}

/// What a generated road added to a course, where the chain's links need joining.
#[derive(Clone, Debug, PartialEq)]
pub struct RoadMade {
    /// The road's first checkpoint (a face number).
    pub first: usize,
    /// The road's last checkpoint.
    pub last: usize,
    /// All the road's checkpoints, in order.
    pub checkpoints: Vec<usize>,
    /// How many of the road's checkpoints are in its first half (the later stage's half begins
    /// with the next): where the road's middle is.
    pub first_half: usize,
    /// How many faces and objects it holds.
    pub faces: usize,
    pub objects: usize,
    /// The road's length in metres.
    pub length: f64,
    /// The faces that may take another of their stage's pictures.
    pub swaps: Vec<Swap>,
    /// The faces of the texture fades that could not show both pictures.
    pub fade_misses: Vec<FadeMiss>,
    /// How many ground faces lie in a texture fade (over the middle or at an end), those that
    /// could not show both pictures included.
    pub fade_faces: usize,
    /// The faces of the land beyond the backdrop's foot (their numbers in the course): large
    /// faces whose pictures `land_pictures` lays again from the world.
    pub far_land: Vec<usize>,
    /// The feet (two places in the plan, metres) of the backdrop's faces that carry on a stage's
    /// tree wall behind its fence: walls that stay where a stage's own land runs on under them
    /// (`over_stage::drop_on_stage_land`).
    pub stage_walls: Vec<[[f64; 2]; 2]>,
}

/// A face laid in its style's own picture that takes another picture its stage has for such a face
/// where the banks' texture entries hold it (the entries are planned for all the roads first, so
/// that these never cost a road's fades): the stage's own entries `texture` and `second` (0 for
/// none), to be named in the stage's bank as the road's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swap {
    /// The face's number in the course.
    pub face: usize,
    /// Whether the picture is the road's first stage's (or the second's).
    pub first: bool,
    pub texture: u8,
    pub second: u8,
    /// Some: the texture is laid as the face's second one, over the picture the face already has,
    /// with these opacities at the face's four corners (the face's own order): a patch of another
    /// picture then fades out into the land around it.
    pub over: Option<[u8; 4]>,
}

/// The metres from a road's end within which the stage's ground is looked at for the road's last row.
const END_LAND_REACH: f64 = 60.0;
/// How far (metres) a face of the road may lie from a stage's ground over it to be on it.
const ON_LAND: f64 = 0.5;
/// How far along a road's quad of ground (its points as `[along][across]`, the share 0 at the
/// first row's edge up to 1) the ground `land` has is under it: the share where the quad's middle
/// line first lies on it (within `ON_LAND` of its surface), or none where it never does.
fn stage_ground_from(land: &Land, image: &CourseImage, quad: [[usize; 2]; 2]) -> Option<f64> {
    let at = |id: usize| image.points[id].map(|v| f64::from(v) / f64::from(UNIT));
    let edge = |row: [usize; 2]| -> [f64; 3] {
        let (a, b) = (at(row[0]), at(row[1]));
        std::array::from_fn(|k| (a[k] + b[k]) / 2.0)
    };
    let (from, to) = (edge(quad[0]), edge(quad[1]));
    (0..=ON_LAND_SAMPLES).find_map(|k| {
        let share = k as f64 / ON_LAND_SAMPLES as f64;
        let p: [f64; 3] = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * share);
        land.top(p[0], p[2])
            .is_some_and(|top| (top - p[1]).abs() <= ON_LAND)
            .then_some(share)
    })
}

/// How many steps the length of a face is looked along for the stage's ground under it.
const ON_LAND_SAMPLES: usize = 64;
/// The share of a face that goes on past where the stage's ground begins under it, so that no
/// sliver is left between the two.
const ON_LAND_LAP: f64 = 0.02;

/// The opacity of a land patch's picture at the corner that drew it (the others have none).
const OVER_OPAQUE: u8 = 0xFF;

/// The alternate a draw of 0 up to 1 picks, each taking its share of the range, the style's own
/// the rest.
fn pick_alternate(options: &[Alternate], draw: f64) -> Option<&Alternate> {
    alternate_index(options, draw).map(|k| &options[k])
}

/// The place in `options` of the alternate a draw picks (none: the style's own).
fn alternate_index(options: &[Alternate], draw: f64) -> Option<usize> {
    let mut taken = 0.0;
    options.iter().position(|a| {
        taken += a.share;
        draw < taken
    })
}

/// The variant a column of a wall takes when the lowest row has `alternates` alternates: the
/// columns go round the style's own picture (variant 0) and the alternates in their order, so
/// that no two neighbouring columns look alike while there is more than one picture.
fn wall_variant(column: usize, alternates: usize) -> usize {
    column % (alternates + 1)
}

/// The alternate picture of a face in row `row` of a wall's stack, `rows` being each row's
/// alternates: the stack's rows are pictures of one wall (a trunk row below, its crown above), so
/// a column of faces takes the same variant in every row. The column's place along the wall picks
/// the variant (`wall_variant`, by the lowest row's alternates) and each row above takes the
/// alternate in that place, or its own style where the row has fewer.
fn wall_alternate(rows: &[Vec<Alternate>], row: usize, column: usize) -> Option<&Alternate> {
    let variant = wall_variant(column, rows.first()?.len()).checked_sub(1)?;
    rows.get(row)?.get(variant)
}

/// What the road is made from.
pub struct RoadSpec<'a> {
    pub from: Place,
    pub to: Place,
    pub from_profile: &'a Profile,
    pub to_profile: &'a Profile,
    /// A checkpoint marker to copy (a plain stretch of the first stage's route).
    pub marker: [u8; FACE],
    /// The first stage's last checkpoint and the second's first (face numbers in the course).
    pub from_marker: usize,
    pub to_marker: usize,
    /// Whether the textures fade over the middle of the road (or change at it).
    pub fade: bool,
    /// The fades of the ground at the road's start and at its finish, from the stage's own
    /// pictures there; none: the pictures change at the join.
    pub ends: [Option<EndFade>; 2],
    /// The joins file's easing lengths at the first and last end (`MEET` where none), and its
    /// runs of wall or fence.
    pub ease: [Option<f64>; 2],
    pub runs: Vec<super::joins::Run>,
    /// The joins file's corrections of the road's land, tree wall, light and ends.
    pub fixes: super::joins::Fixes,
    /// How far each object slot's model reaches from its place, in metres
    /// (`roadside::model_reach`): every slot the profiles' roadsides name.
    pub reach: std::collections::HashMap<u8, f64>,
    /// The grades the route has where the road leaves the first stage and where it arrives at the
    /// second, in metres up per metre along the way the road runs (`road_height`).
    pub grades: [f64; 2],
}

/// Appends the road to `image` and joins the route's links: the first stage's last checkpoint
/// links to the road's first, its last to the second stage's first. Refused as `centre_line`.
pub fn generate(image: &mut CourseImage, spec: &RoadSpec) -> Result<RoadMade, BuildError> {
    let turned = |place: Place, first: bool| Place {
        heading: place.heading + spec.fixes.heading(first),
        ..place
    };
    let line = centre_line(turned(spec.from, true), turned(spec.to, false), ROW / 2.0)?;
    let total = line[line.len() - 1].along;
    // The rows are as long as `ROW` as near as the road's length allows; the checkpoints are at the
    // rows' middles. One row more, past the second stage's first checkpoint, lies over the
    // ground that stage has there (the faces of that row hold no checkpoint).
    let rows = rows_of(total);
    let row_length = total / rows as f64;
    let height_at = |along: f64| level_at(spec, along, total);
    // The sequences the ground's ripple and the objects follow depend on the road's own numbers.
    let seed = mix(&[
        rows as u64,
        millimetres(total),
        millimetres(spec.from.x),
        millimetres(spec.from.z),
        millimetres(spec.to.x),
        millimetres(spec.to.z),
    ]);
    let terrain = Terrain::new(
        spec.from_profile,
        spec.to_profile,
        total,
        seed,
        spec.ease,
        &spec.fixes,
    );
    let first_face = image.faces.len();
    let point = |image: &mut CourseImage, x: f64, y: f64, z: f64| -> usize {
        image.points.push([
            (x * f64::from(UNIT)).round() as i32,
            (y * f64::from(UNIT)).round() as i32,
            (z * f64::from(UNIT)).round() as i32,
        ]);
        image.points.len() - 1
    };
    // The rows' stations as points, row by row.
    let mut grid: Vec<Vec<usize>> = Vec::with_capacity(rows + 2);
    let mut grid_sections: Vec<Vec<Station>> = Vec::with_capacity(rows + 2);
    let mut grid_places: Vec<(CentrePoint, Widths)> = Vec::with_capacity(rows + 2);
    for r in 0..=rows + 1 {
        let c = along_line(&line, r as f64 * row_length);
        let t = (c.along / total).clamp(0.0, 1.0);
        let blend = |a: f64, b: f64| a * (1.0 - t) + b * t;
        let mut road = blend(spec.from_profile.road_half, spec.to_profile.road_half);
        let mut edge = blend(spec.from_profile.edge_half, spec.to_profile.edge_half);
        // The road starts as wide as each stage's own is where it ends, and eases to its own
        // width as the stage's ground does; the edge strip keeps its width beside it.
        let strip = edge - road;
        for (k, profile) in [spec.from_profile, spec.to_profile].into_iter().enumerate() {
            let metres = if k == 0 { c.along } else { total - c.along };
            let share = 1.0 - smooth(metres / terrain.meet[k].min(ROAD_EASE));
            road = lerp(road, profile.join_road_half, share);
        }
        edge = road + strip;
        let widths = Widths {
            road,
            edge,
            // The land lies beyond the edge strip.
            ground: blend(spec.from_profile.ground_half, spec.to_profile.ground_half)
                .max(edge + EDGE_GAP),
        };
        let stations = terrain.cross_section(&widths, c.along, r);
        let (nx, nz) = (-maths::sin(c.heading), maths::cos(c.heading));
        let y = height_at(c.along);
        let ids: Vec<usize> = stations
            .iter()
            .map(|s| point(image, c.x + nx * s.left, y + s.up, c.z + nz * s.left))
            .collect();
        grid.push(ids);
        grid_sections.push(stations);
        grid_places.push((c, widths));
    }
    let sections_match = grid_sections.windows(2).all(|w| w[0].len() == w[1].len());
    if !sections_match {
        return Err(BuildError::new(
            "the road's cross-section changes with the road's ends",
        ));
    }
    // Where a fence closes on the road's wall (or the wall ends in a fence) the faces of the row
    // before the change stand on the row's other stack: the fence's face ends at its own height
    // and the tree wall's at its full height, the two sharing the foot. `next[r]` is the row
    // `r + 1` as those faces have it, where it differs from the grid's.
    let walled = |sections: &[Station], left: bool| {
        sections
            .iter()
            .any(|s| s.inward == Band::Wall && (s.left > 0.0) == left && s.fence.is_some())
    };
    let mut next: Vec<Option<RowAs>> = vec![None; rows + 1];
    for (r, slot) in next.iter_mut().enumerate() {
        let kinds: [Seen; 2] = [true, false].map(|left| {
            // A wall copied from a stage's rows: a row's faces end as tall as the next begin
            // only where the same wall goes on.
            if !terrain.walls(r, left).is_empty() || !terrain.walls(r + 1, left).is_empty() {
                return if terrain.walls_go_on(r, left) {
                    Seen::Own
                } else {
                    Seen::Row(r)
                };
            }
            match (
                walled(&grid_sections[r], left),
                walled(&grid_sections[r + 1], left),
            ) {
                (true, false) => Seen::Stack(true),
                (false, true) => Seen::Stack(false),
                _ => Seen::Own,
            }
        });
        if kinds == [Seen::Own; 2] {
            continue;
        }
        let (c, widths) = &grid_places[r + 1];
        let stations = terrain.cross_section_as(widths, c.along, r + 1, kinds);
        let (nx, nz) = (-maths::sin(c.heading), maths::cos(c.heading));
        let y = height_at(c.along);
        let ids: Vec<usize> = stations
            .iter()
            .enumerate()
            .map(|(k, s)| {
                // Only the heights are the row's own: the faces stand where the next row's do.
                let own = grid_sections[r + 1][k];
                if matches!(s.inward, Band::Wall | Band::Back) && (s.up - own.up).abs() > 1e-9 {
                    point(image, c.x + nx * own.left, y + s.up, c.z + nz * own.left)
                } else {
                    grid[r + 1][k]
                }
            })
            .collect();
        *slot = Some((stations, ids));
    }
    // Faces: for each row and band, the quad; walls get both windings. Each row's centre quad is
    // the ground under that row's checkpoint.
    let centre_band = grid_sections[0].len() / 2 - 1;
    let mut lights = land_lights(
        image,
        &grid,
        &grid_sections,
        centre_band,
        &terrain,
        row_length,
    );
    // The joins file's light, set over what the rules gave the land.
    for (r, row) in lights.iter_mut().enumerate() {
        let along = r as f64 * row_length;
        for (s, light) in row.iter_mut().enumerate() {
            let left = grid_sections[0][s].left > 0.0;
            if let (Some(old), Some((value, share))) =
                (*light, spec.fixes.light(total, along, left))
            {
                *light = Some(
                    lerp(f64::from(old), f64::from(value), share)
                        .round()
                        .clamp(0.0, 255.0) as u8,
                );
            }
        }
    }
    // The stage's own ground near the road's end: the last row lies on it.
    let stage_land = {
        let mut land = Land::default();
        for face in image.faces[..first_face].iter().filter(|f| is_geometry(f)) {
            let c = image.corner(face, 0);
            let near = |c: [i32; 3]| {
                let (dx, dz) = (
                    f64::from(c[0]) / f64::from(UNIT) - spec.to.x,
                    f64::from(c[2]) / f64::from(UNIT) - spec.to.z,
                );
                maths::hypot(dx, dz) < END_LAND_REACH
            };
            if near(c) {
                land.add_face(&std::array::from_fn::<_, 4, _>(|k| image.corner(face, k)));
            }
        }
        land
    };
    // The road's picture at a row for an end's stage: the stage's own, or where it lays several
    // in turn (`Profile::road_cycle`) the one whose turn it is, counted from the stage's own
    // face at the join (the first stage's on from its last, the second's back from its first).
    let road_picture = |profile: &Profile, r: usize| -> Style {
        let n = profile.road_cycle.len();
        if n == 0 {
            return profile.road;
        }
        let at_end = profile.road_cycle_end.unwrap_or(0);
        let place = if std::ptr::eq(profile, spec.from_profile) {
            at_end + 1 + r
        } else {
            at_end + n - 1 - (rows - r) % n
        };
        profile.road_cycle[place % n]
    };
    // The style an end's stage has itself at a place across the road, in the row of its strip
    // that built row `r` takes: the first stage's rows go on from its end in the order driven, the
    // second's lead up to its start. None where the stage gave no strip. `usual`: the land and
    // the road's edge in the picture most of the strip's rows lay at the place, not the row's
    // own (where the two stages' looks fade into each other over the road's middle); the road
    // keeps its rows' pictures, which the stages lay in turn.
    let from_strip = |profile: &Profile,
                      r: usize,
                      across: (f64, f64),
                      want: Want,
                      usual: bool|
     -> Option<Style> {
        let n = profile.strip.len();
        if n == 0 {
            return None;
        }
        let row = if std::ptr::eq(profile, spec.from_profile) {
            r % n
        } else {
            n - 1 - (rows - r) % n
        };
        // The land clear of the road's edge takes no picture of the stage's road's rim.
        if want == Want::Land {
            let band = if across.0 + across.1 > 0.0 {
                Band::EdgeLeft
            } else {
                Band::EdgeRight
            };
            let edge = (grid_sections[r].iter())
                .find(|s| s.inward == band)
                .map_or(grid_places[r].1.edge, |s| s.left.abs());
            if usual {
                profile.strip.usual_land(across, edge)
            } else {
                profile.strip.land_beyond(row, across, edge)
            }
        } else if usual && want == Want::Any {
            profile.strip.usual_over(across, want)
        } else {
            profile.strip.style_over(row, across, want)
        }
    };
    let risen = terrain.risen(row_length);
    // Every stretch where a wall stands part of its height in the ground: where it comes up at
    // a join, and where the one stage's walls are handed over to the other's at the middle.
    // The eye sees over the wall there, to the land behind it.
    let low_walls: Vec<Sunk> = (risen.iter().cloned())
        .chain(terrain.handed_over(row_length))
        .collect();
    let mut centre_faces = Vec::with_capacity(rows + 1);
    let mut swaps = Vec::new();
    let mut fade_misses = Vec::new();
    let mut fade_faces = 0;
    let mut far_land = Vec::new();
    let mut stage_walls = Vec::new();
    for r in 0..=rows {
        let t = ((r as f64 + 0.5) * row_length / total).min(1.0);
        let dominant = if t < 0.5 {
            spec.from_profile
        } else {
            spec.to_profile
        };
        let other = if t < 0.5 {
            spec.to_profile
        } else {
            spec.from_profile
        };
        // The dense layer the backdrop is laid in along this row: both of its ends have it.
        let dense_row = dominant.dense.as_ref().filter(|_| {
            [r, r + 1]
                .into_iter()
                .all(|row| terrain.has_dense_at(row as f64 * row_length))
        });
        let mid = spec
            .fade
            .then(|| middle_share((r as f64 + 0.5) * row_length, total))
            .filter(|share| (0.0..1.0).contains(share));
        for b in 0..grid_sections[r].len() - 1 {
            let band = band_of(&grid_sections[r], b, centre_band);
            // The station of the pair further from the road: it carries the wall's row and fence
            // (the right side's stations run towards the road, the left's away from it).
            let outer = if b < centre_band { b } else { b + 1 };
            // The floor between a backdrop's foot and the foot before it.
            if matches!(band, Band::Gap | Band::Floor) {
                if let Some((lo, hi)) = floor_between(&grid_sections[r], b, centre_band) {
                    // Nothing is laid beyond a backdrop of the stage's dense layer: it is opaque
                    // (but where the side's walls come up out of the ground, the backdrop with
                    // them: the land behind shows over them there).
                    if dense_row.is_some()
                        && !terrain.comes_up(r, grid_sections[r][outer].left > 0.0, &low_walls)
                        && is_beyond_backdrop(&grid_sections[r], (lo, hi), b, centre_band)
                        && [r, r + 1].into_iter().all(|row| {
                            back_height(&grid_sections[row], grid_sections[r][outer].left > 0.0)
                                >= OPAQUE_BACK_LEAST
                        })
                    {
                        continue;
                    }
                    // Nor behind a copied wall of trees that is not seen through, where it
                    // stands whole (not where it may be seen over: `Terrain::seen_over`).
                    {
                        let left = grid_sections[r][outer].left > 0.0;
                        let beyond =
                            is_beyond_backdrop(&grid_sections[r], (lo, hi), b, centre_band);
                        let middle = (r as f64 + 0.5) * row_length;
                        if terrain.hides_about(r, left, beyond)
                            && !terrain.seen_over(r, left, &low_walls)
                            && ![false, true]
                                .into_iter()
                                .any(|back| spec.fixes.dropped(total, middle, left, back))
                        {
                            continue;
                        }
                    }
                    // Where the tree wall behind a fence still stands there is no floor behind it,
                    // as the stages have none; a stage's wall that is its tree wall has the road's
                    // backdrop behind it from the first metre, and the floor lies before that.
                    let behind_wall = grid_sections[r][lo].inward == Band::Gap;
                    let left = grid_sections[r][outer].left > 0.0;
                    let kept = if behind_wall {
                        terrain.kept(left, true)
                    } else {
                        terrain.floor_kept(left)
                    };
                    let Some((from, to)) = row_clip(r, row_length, total, kept) else {
                        continue;
                    };
                    // Stations that have met (the floor narrower than its faces) have no face.
                    if (grid_sections[r][lo].left - grid_sections[r][hi].left).abs() < LAND_LEAST
                        && (grid_sections[r + 1][lo].left - grid_sections[r + 1][hi].left).abs()
                            < LAND_LEAST
                    {
                        continue;
                    }
                    let quad = clip_quad(image, &grid, r, [lo, hi], (from, to));
                    let light = |row: usize, s: usize| {
                        floor_light(&terrain, &grid_sections[row], row, s, row_length)
                    };
                    let lit = match [
                        light(r, lo),
                        light(r, hi),
                        light(r + 1, lo),
                        light(r + 1, hi),
                    ] {
                        [Some(a), Some(b), Some(c), Some(d)] => Lit::Vertices([[a, b], [c, d]]),
                        _ => Lit::Flat,
                    };
                    if is_beyond_backdrop(&grid_sections[r], (lo, hi), b, centre_band) {
                        far_land.push(image.faces.len());
                    }
                    // The land out there is the stage's open land (most of its land on that
                    // side: its own at that place may be a strip along its road, a wood's floor
                    // or a field behind walls that are not built here); a stage with no land
                    // beside its road takes the other stage's.
                    let on_left = grid_sections[r][lo].left + grid_sections[r][hi].left > 0.0;
                    let land_of = |near: &Profile| {
                        [near, spec.from_profile, spec.to_profile]
                            .into_iter()
                            .find_map(|p| p.strip.open_land(on_left))
                            .map_or(dominant.verge, |style| pictured(dominant.verge, style))
                    };
                    let land = land_of(dominant);
                    // Over the road's middle the one stage's open land fades into the other's
                    // along the road, as the ground's pictures do. Elsewhere the land right
                    // behind the wall's foot begins in the picture of the land before the wall
                    // and fades across into the open land's, so the two do not meet in a
                    // straight seam where the wall is low or seen through.
                    let (inner, station) = if on_left { (0, lo) } else { (1, hi) };
                    let over: Option<(Style, Style, [u8; 4])> = if mid.is_some() {
                        let on = [r, r + 1].map(|row| middle_share(row as f64 * row_length, total));
                        let own_after = (on[0] + on[1]) / 2.0 >= 0.5;
                        let ends = (land_of(spec.from_profile), land_of(spec.to_profile));
                        mix_between(ends, on, own_after).ok().and_then(|mix| {
                            let (over, opacity, _) = mix.over?;
                            let corners = std::array::from_fn(|k| {
                                opacity[pattern_place(mix.style.pattern, k).0]
                            });
                            Some((mix.style, over, corners))
                        })
                    } else if grid_sections[r][station].inward == Band::Verge {
                        let foot = grid_sections[r][station].left;
                        let before = (foot - foot.signum() * LAND_SEAM, foot);
                        from_strip(dominant, r, before, Want::Land, mid.is_some())
                            .filter(|near| near.texture != land.texture)
                            .map(|near| {
                                let corners = std::array::from_fn(|k| {
                                    if pattern_place(land.pattern, k).1 == inner {
                                        OVER_OPAQUE
                                    } else {
                                        0
                                    }
                                });
                                (land, pictured(land, near), corners)
                            })
                    } else {
                        None
                    };
                    let made = match over {
                        Some((own, over, corners)) => {
                            let order = Laying {
                                pattern: over.pattern,
                                order: over.orders()[0],
                            }
                            .order_on(own.pattern);
                            let mut made = face(&own, false, quad, lit);
                            if let Some(order) = order {
                                made[0x20] = order;
                                made[0x21] = over.texture;
                                set_second_opacity(&mut made, corners);
                            }
                            made
                        }
                        None => face(&land, false, quad, lit),
                    };
                    image.faces.push(made);
                }
                continue;
            }
            let wall = matches!(band, Band::Wall | Band::Back);
            // A copied wall that rises out of the ground at a join is laid sunk instead
            // (`lay_sunk_walls`).
            if wall && {
                let left = grid_sections[r][outer].left > 0.0;
                !terrain.walls(r, left).is_empty()
                    && risen.iter().any(|s| s.left == left && s.rows.contains(&r))
            } {
                continue;
            }
            // The joins file may leave the wall's or the backdrop's face out.
            if wall
                && spec.fixes.dropped(
                    total,
                    (r as f64 + 0.5) * row_length,
                    grid_sections[r][outer].left > 0.0,
                    band == Band::Back,
                )
            {
                continue;
            }
            // The profile whose style the face has, where that stage has other pictures for it.
            // A face of the ground takes the style of the stage's own face at its place across,
            // where the stage gave a strip.
            let across = (grid_sections[r][b].left, grid_sections[r][b + 1].left);
            let want = match band {
                Band::Road => Some(Want::Road),
                Band::Verge => Some(Want::Land),
                Band::EdgeLeft | Band::EdgeRight => Some(Want::Any),
                _ => None,
            };
            // A face of the stage's ground as the band's face of a built row.
            let dressed = |profile: &Profile, want: Want, style: Style| {
                // The light is the band's usual one: a row's own may be a tree's shade or a
                // bank's, which did not come with it.
                let light = match band {
                    Band::Road => profile.road.light,
                    Band::Verge => profile.verge.light,
                    Band::EdgeLeft => profile.edge[0].light,
                    _ => profile.edge[1].light,
                };
                match want {
                    Want::Land => Style {
                        light,
                        ..pictured(profile.verge, style)
                    },
                    // The road's and its edge's faces are the band's kind of face with its
                    // switches, in the row's picture laid as the row lays it (its turn, its
                    // second picture): a row's own kind may be one drawn by other rules.
                    _ => {
                        let base = match band {
                            Band::Road => profile.road,
                            Band::EdgeLeft => profile.edge[0],
                            _ => profile.edge[1],
                        };
                        Style {
                            light,
                            kind: (base.kind & !TURN_BITS) | (style.kind & TURN_BITS),
                            switches: base.switches,
                            ..style
                        }
                    }
                }
            };
            let own = |profile: &Profile| {
                let want = want?;
                [profile, spec.from_profile, spec.to_profile]
                    .into_iter()
                    .filter(|p| want == Want::Land || std::ptr::eq(*p, profile))
                    .find_map(|p| from_strip(p, r, across, want, mid.is_some()))
                    .map(|style| dressed(profile, want, style))
            };
            let stripped = own(dominant);
            let (style, ground, source) = match band {
                _ if stripped.is_some() => (stripped.unwrap_or(dominant.road), true, None),
                Band::Road => (road_picture(dominant, r), true, Some(dominant)),
                Band::Verge => (dominant.verge, true, Some(dominant)),
                Band::EdgeLeft => (dominant.edge[0], true, None),
                Band::EdgeRight => (dominant.edge[1], true, None),
                Band::Gap | Band::Floor => continue,
                // A wall copied from the stage's rows: each face in the picture of the stage's
                // face at its place in the stack (the wall, then the one behind it).
                Band::Wall | Band::Back
                    if !terrain
                        .walls(r, grid_sections[r][outer].left > 0.0)
                        .is_empty() =>
                {
                    let stacks = terrain.walls(r, grid_sections[r][outer].left > 0.0);
                    let tier = stacks
                        .get(usize::from(band == Band::Back))
                        .and_then(|stack| stack.tiers.get(grid_sections[r][outer].row));
                    match tier {
                        Some(tier) => (tier.style, false, None),
                        None => continue,
                    }
                }
                Band::Wall | Band::Back => match grid_sections[r][outer].fence {
                    Some(fence) => (fence, false, None),
                    // The backdrop of a dense layer is laid in the layer's rows as the stage has them:
                    // the layer, then the crown over it (a row the stage has none of has no face).
                    None if band == Band::Back
                        && let Some(layer) = dense_row =>
                    {
                        match grid_sections[r][outer].row {
                            0 => (layer.style, false, Some(dominant)),
                            row => match layer.crown.get(row - 1) {
                                Some(crown) => (crown.0, false, None),
                                None => continue,
                            },
                        }
                    }
                    None => {
                        // One kind of wall stands at any place: the nearer stage's whole
                        // stack (the rows' heights follow the same half), the other's only for
                        // a row this one has not, so that two walls' tops never overlap.
                        let (near, far) = (dominant, other);
                        let row = grid_sections[r][outer].row;
                        match wall_style(near, far, row) {
                            Some(style) => (style, false, wall_source(near, far, row)),
                            None => continue,
                        }
                    }
                },
            };
            // The textures of the ground fade, the first picture into the second laid over it; the
            // wall's pieces are mixed instead. The face's own picture, the one the wheels feel, is
            // the nearer one (at a join, the road's).
            let plain = style;
            let row_middle = (r as f64 + 0.5) * row_length;
            let narrow = |row: usize, k: usize| {
                (grid_sections[row][k].left - grid_sections[row][k + 1].left).abs() < LAND_LEAST
            };
            let bands = band as usize;
            let (mix, in_middle) = if wall {
                (None, false)
            } else if let Some(share) = mid {
                let (from, to) = (spec.from_profile, spec.to_profile);
                let picture = |profile: &Profile| {
                    own(profile).unwrap_or_else(|| {
                        if band == Band::Road {
                            road_picture(profile, r)
                        } else {
                            profile.styles()[bands].copied().unwrap_or(plain)
                        }
                    })
                };
                let eased = light_between(picture(from).light, picture(to).light, share);
                let rung = |profile: &Profile| Style {
                    switches: plain.switches,
                    light: eased,
                    ..picture(profile)
                };
                let on = [r, r + 1].map(|row| middle_share(row as f64 * row_length, total));
                let own_after = (on[0] + on[1]) / 2.0 >= 0.5;
                (
                    Some(mix_between((rung(from), rung(to)), on, own_after)),
                    true,
                )
            } else if let Some(row_style) = stripped {
                // The strip's rows are the stage's own, taken from where its road is usual; what
                // its ground is at its line (a yard, mud, a finish in another surface) lies over
                // the road's first rows and fades away along them, so that it does not end on
                // the line as if cut off.
                let first = t < 0.5;
                let on = [r, r + 1].map(|line| {
                    let from_join = if first {
                        line as f64
                    } else {
                        rows as f64 - line as f64
                    };
                    (from_join / END_LOOK_ROWS).clamp(0.0, 1.0)
                });
                let ended = want
                    .filter(|_| on[0].min(on[1]) < 1.0)
                    .and_then(|want| {
                        let style = dominant.strip.end_style(across, want)?;
                        Some(dressed(dominant, want, style))
                    })
                    .map(|ended| Style {
                        light: row_style.light,
                        ..ended
                    });
                match ended {
                    Some(ended) if first => {
                        (Some(mix_between((ended, row_style), on, true)), false)
                    }
                    Some(ended) => (
                        Some(mix_between((row_style, ended), on.map(|s| 1.0 - s), false)),
                        false,
                    ),
                    None => (None, false),
                }
            } else {
                let found = spec.ends.iter().flatten().find_map(|end| {
                    let share = end.share_at(row_middle, total)?;
                    let on = [r, r + 1]
                        .map(|row| end.share(row as f64 * row_length, total).unwrap_or(0.0));
                    let pair = (
                        end.rung(&plain, bands, 0, share),
                        end.rung(&plain, bands, 1, share),
                    );
                    Some(mix_between(pair, on, true))
                });
                (found, false)
            };
            let (mix, miss) = match mix {
                Some(Ok(mix)) => (Some(mix), None),
                Some(Err(why)) => (None, Some((why, in_middle))),
                None => (None, None),
            };
            let style = mix.as_ref().map_or(style, |m| m.style);
            // The first station of the verge on a side near a join is laid in the pictures the
            // stage lays its land in, in turn (`EndFade::cycle_style`), its light easing into the
            // fade's.
            let cycle_side = (band == Band::Verge && {
                // A station of the verge before it that has no land (the stations that have met)
                // is not the first.
                let land_before = |k: usize| {
                    band_of(&grid_sections[r], k, centre_band) == Band::Verge
                        && !(narrow(r, k) && narrow(r + 1, k))
                };
                if b > centre_band {
                    !(centre_band + 1..b).any(land_before)
                } else {
                    !(b + 1..centre_band).any(land_before)
                }
            })
            .then_some(usize::from(b < centre_band));
            // The edge strips go in the stage's cycle of its own strip.
            let edge_side = match band {
                Band::EdgeLeft => Some(0),
                Band::EdgeRight => Some(1),
                _ => None,
            };
            let cycle_pick = cycle_side
                .or(edge_side)
                .filter(|_| stripped.is_none())
                .and_then(|side| {
                    let draw = unit(&[seed, CYCLE_DRAW, r as u64, side as u64]);
                    spec.ends.iter().flatten().find_map(|end| {
                        let cycle = if edge_side.is_some() {
                            &end.edge_cycle[side]
                        } else {
                            &end.cycle[side]
                        };
                        let picture =
                            end.cycle_style(cycle, row_middle, total, row_length, draw)?;
                        let share = end.share(row_middle, total)?.clamp(0.0, 1.0);
                        let light = f64::from(picture.light)
                            + (f64::from(style.light) - f64::from(picture.light)) * share;
                        Some(Style {
                            light: light.round().clamp(0.0, 255.0) as u8,
                            ..picture
                        })
                    })
                });
            // Beyond the end's fade the stage nearer (up to the road's middle) lays its edge strip's
            // pictures along the road in the cycle it has at the join, row after row from it. (The
            // land beside has its own band of pictures on the stage, at other places across and on
            // another slope: only the strip, whose place is the road's edge, is carried on.)
            let cycle_pick = cycle_pick.or_else(|| {
                let side = edge_side.filter(|_| stripped.is_none())?;
                let cycle = &dominant.edge_cycle[side];
                let metres = if t < 0.5 {
                    row_middle
                } else {
                    total - row_middle
                };
                let row = (metres / row_length).floor() as usize;
                let picture = cycle.get(
                    (cycle.len().checked_sub(1)? + cycle.len() - row % cycle.len()) % cycle.len(),
                )?;
                Some(Style {
                    light: style.light,
                    ..*picture
                })
            });
            let (mix, style, miss) = match cycle_pick {
                Some(picture) => (None, picture, None),
                None => (mix, style, miss),
            };
            // Where nothing fades, a face may have one of the stage's other pictures: the faces
            // are laid in the style's own, and the swap is made once the roads' entries are
            // all planned (`Swap`).
            // (The road's faces keep their picture of the fade's steps: only the picture matters
            // to them, not its light.)
            let unchanged = match band {
                Band::Road => {
                    style.texture == plain.texture
                        && style.template[0x21] == plain.template[0x21]
                        && style.pattern == plain.pattern
                }
                _ => style == plain,
            };
            // (A face that has a second picture of the fade has no room for another.)
            let room = mix.as_ref().is_none_or(|m| m.over.is_none());
            let alternate = source.filter(|_| unchanged && room).and_then(|profile| {
                if band == Band::Road {
                    // A road laid in pictures in turn has each row's already.
                    if !profile.road_cycle.is_empty() {
                        return None;
                    }
                    let draw = unit(&[seed, ALTERNATE, r as u64, outer as u64, b as u64]);
                    return pick_alternate(profile.alternates.road.as_slice(), draw)
                        .map(|a| (profile, *a, None));
                }
                if band == Band::Verge && style.template[0x21] == 0 {
                    // The land's other pictures lie as patches that fade out into its own: a
                    // vertex of the land draws one, and the faces around it show it at that
                    // corner (the face's second picture, opaque there and clear at the others).
                    let corners: [Option<&Alternate>; 4] = std::array::from_fn(|k| {
                        let (along, across) = pattern_place(style.pattern, k);
                        let station = b + across;
                        let draw = unit(&[seed, ALTERNATE, (r + along) as u64, station as u64]);
                        pick_alternate(profile.alternates.verge.as_slice(), draw)
                    });
                    // Faces have one second picture: the one most of the corners drew.
                    let picked = corners.iter().flatten().max_by_key(|a| {
                        corners
                            .iter()
                            .flatten()
                            .filter(|c| c.texture == a.texture)
                            .count()
                    })?;
                    let weights = corners.map(|c| match c {
                        Some(c) if c.texture == picked.texture => OVER_OPAQUE,
                        _ => 0,
                    });
                    return Some((profile, **picked, Some(weights)));
                }
                if band == Band::Verge {
                    let draw = unit(&[seed, ALTERNATE, r as u64, outer as u64, b as u64]);
                    return pick_alternate(profile.alternates.verge.as_slice(), draw)
                        .map(|a| (profile, *a, None));
                }
                // The dense layer's pictures go round its columns as a wall's do.
                if band == Band::Back
                    && grid_sections[r][outer].row == 0
                    && let Some(layer) = dense_row
                {
                    return wall_alternate(std::slice::from_ref(&layer.alternates), 0, r)
                        .map(|a| (profile, *a, None));
                }
                // A wall's variant belongs to the column of faces (its row along the road, the
                // same in every row of the stack and kept across the pieces of the wall).
                wall_alternate(&profile.alternates.wall, grid_sections[r][outer].row, r)
                    .map(|a| (profile, *a, None))
            });
            // A row of the wall that has no height there (the stage it comes out of has no such
            // row, or no wall) has no face, nor has one that has none at one of its ends: two of
            // its corners lie at one place, the face is a triangle, and the picture of a face
            // laid over four corners shows on it cut and out of its shape.
            if wall {
                let height = |sections: &[Station]| (sections[b].up - sections[b + 1].up).abs();
                let after = next[r].as_ref().map_or(&grid_sections[r + 1], |n| &n.0);
                if height(&grid_sections[r]) < WALL_LEAST || height(after) < WALL_LEAST {
                    continue;
                }
            }
            // Land that is narrower than the road's widest has stations that meet: no face there.
            if !wall
                && (grid_sections[r][b].left - grid_sections[r][b + 1].left).abs() < LAND_LEAST
                && (grid_sections[r + 1][b].left - grid_sections[r + 1][b + 1].left).abs()
                    < LAND_LEAST
            {
                continue;
            }
            // The quad's second index is across the road (towards the left), or, for a wall,
            // from the lower station to the upper.
            let (low, high) = if wall && grid_sections[r][b].up > grid_sections[r][b + 1].up {
                (b + 1, b)
            } else {
                (b, b + 1)
            };
            let after = next[r].as_ref().map_or(&grid[r + 1], |n| &n.1);
            let mut quad = [[grid[r][low], grid[r][high]], [after[low], after[high]]];
            // The row past the second stage's first checkpoint lies over the ground that stage
            // has there: the road's own ground ends where the stage's begins under it (a hair
            // further, so that no sliver is left), and none is laid where the stage's lies
            // under the whole of it (the two would lie one on the other).
            if r == rows
                && matches!(band, Band::Road | Band::EdgeLeft | Band::EdgeRight)
                && let Some(from) = stage_ground_from(&stage_land, image, quad)
            {
                if from <= 0.0 {
                    continue;
                }
                let to = from + ON_LAND_LAP;
                if to < 1.0 {
                    quad = clip_quad(image, &grid, r, [low, high], (0.0, to));
                }
            }
            // Where the stage's own wall or fence still stands the road's begins after it: the
            // row's face is left out, or starts where the stage's ends.
            if wall && grid_sections[r][outer].covered {
                let kept = terrain.kept(grid_sections[r][outer].left > 0.0, band == Band::Back);
                let Some((from, to)) = row_clip(r, row_length, total, kept) else {
                    continue;
                };
                if from > 0.0 || to < 1.0 {
                    quad = clip_quad(image, &grid, r, [low, high], (from, to));
                }
            }
            // A wall made by the measured rules that would begin as an upright slab (at the
            // road's middle beside a copied one, at a join where the stage has none) rises out
            // of the ground from there: its faces whole, lowered by as much as it stands sunk at
            // each of the row's lines, and not laid while their tops are under the land.
            if wall
                && let left = grid_sections[r][outer].left > 0.0
                && terrain.walls(r, left).is_empty()
                && let Some((foot, top)) = stack_span(&grid_sections[r], left, band)
            {
                let tall = grid_sections[r][top].up - grid_sections[r][foot].up;
                let lines = [(r, &grid[r]), (r + 1, after)];
                let deep = lines.map(|(line, _)| {
                    let along = line as f64 * row_length;
                    terrain.measured_depth(r, along, left, band == Band::Back, tall)
                });
                if deep.iter().any(|d| *d > 0.0) {
                    let height = |id: usize| f64::from(image.points[id][1]) / f64::from(UNIT);
                    let seen = (0..2).any(|e| {
                        height(quad[e][1]) - deep[e] > height(lines[e].1[foot]) + WALL_LEAST
                    });
                    if !seen {
                        continue;
                    }
                    quad = std::array::from_fn(|e| {
                        quad[e].map(|id| {
                            let mut p = image.points[id];
                            p[1] -= (deep[e] * f64::from(UNIT)).round() as i32;
                            image.points.push(p);
                            image.points.len() - 1
                        })
                    });
                }
            }
            // A wall is one face, seen from the road's side (the stages' have no back).
            let corners = [
                lights[r][b],
                lights[r][b + 1],
                lights[r + 1][b],
                lights[r + 1][b + 1],
            ];
            // The road's edge strip is lit across as the stages light theirs (bright where it
            // meets the road, in shade at the trees' feet): the usual lights of its two sides
            // about the strip's own, the one stage's easing into the other's over the middle,
            // the far side's reached at the foot of the side's wall.
            let slope = match band {
                Band::EdgeLeft | Band::EdgeRight => {
                    let side = usize::from(band == Band::EdgeRight);
                    let of = |p: &Profile| edge_slope(p, side).unwrap_or([0.0; 2]);
                    let slope = match mid {
                        Some(share) => {
                            let (from, to) = (of(spec.from_profile), of(spec.to_profile));
                            [0, 1].map(|k| lerp(from[k], to[k], share))
                        }
                        None => of(dominant),
                    };
                    slope.iter().any(|s| s.abs() >= 1.0).then_some(slope)
                }
                _ => None,
            };
            let lit = match (band, corners) {
                _ if let Some([near, far]) = slope => {
                    let lines = [&grid_sections[r], &grid_sections[r + 1]];
                    Lit::Vertices(lines.map(|section| {
                        [b, b + 1].map(|k| {
                            let share = towards_wall(section, section[k].left);
                            let light = f64::from(style.light) + lerp(near, far, share);
                            light.round().clamp(0.0, 255.0) as u8
                        })
                    }))
                }
                (Band::Verge, [Some(a), Some(c), Some(d), Some(e)]) => {
                    Lit::Vertices([[a, c], [d, e]])
                }
                // A face of the verge with a corner that has no light of its own (its stations
                // have met) takes the mean of those that have: the style's flat light is not the
                // land's where the land is lit by its shape.
                (Band::Verge, _) if corners.iter().any(Option::is_some) => {
                    let known: Vec<u32> = corners.iter().flatten().map(|&l| u32::from(l)).collect();
                    let mean = (known.iter().sum::<u32>() / known.len() as u32) as u8;
                    Lit::Vertices([[mean; 2]; 2])
                }
                _ => Lit::Flat,
            };
            let made = if wall {
                let centre = |k: usize| {
                    let [a, b] =
                        [grid[r][centre_band], grid[r][centre_band + 1]].map(|i| image.points[i]);
                    f64::from(a[k] + b[k]) / 2.0
                };
                let wall_toward = (centre(0), centre(2));
                let mut made = face_toward(image, &style, quad, wall_toward);
                // The backdrop of a dense layer is lit as one wall from its foot up.
                if band == Band::Back
                    && grid_sections[r][outer].fence.is_none()
                    && let Some(layer) = dense_row
                {
                    let rows: Vec<(Option<u8>, f64)> =
                        std::iter::once((Some(layer.style.light), layer.height))
                            .chain(
                                layer
                                    .crown
                                    .iter()
                                    .map(|(crown, tall)| (Some(crown.light), *tall)),
                            )
                            .collect();
                    if let Some(Some(lights)) = stack_lights(&rows).get(grid_sections[r][outer].row)
                    {
                        light_wall(image, &mut made, quad, *lights);
                    }
                }
                made
            } else {
                let mut made = face(&style, ground, quad, lit);
                if let Some((over, opacity, order)) = mix.as_ref().and_then(|m| m.over) {
                    // The next picture over the face's own, opaque in the share of its row.
                    made[0x20] = order;
                    made[0x21] = over.texture;
                    set_second_opacity(
                        &mut made,
                        std::array::from_fn(|k| opacity[pattern_place(style.pattern, k).0]),
                    );
                }
                if let Some(shares) = mix.as_ref().and_then(|m| m.own_second) {
                    // The style's own second picture, in the share of it the face's rows have.
                    let own: [u8; 4] = std::array::from_fn(|k| made[0x22 + k]);
                    set_second_opacity(
                        &mut made,
                        std::array::from_fn(|k| {
                            let share = shares[pattern_place(style.pattern, k).0];
                            (f64::from(own[k]) * share).round() as u8
                        }),
                    );
                }
                made
            };
            image.faces.push(made);
            if band == Band::Back
                && grid_sections[r][outer].row == 0
                && terrain.carries_stage_wall(row_middle, grid_sections[r][outer].left > 0.0)
            {
                stage_walls.push([quad[0][0], quad[1][0]].map(|point| {
                    let p = image.points[point];
                    [0, 2].map(|k| f64::from(p[k]) / f64::from(UNIT))
                }));
            }
            if !wall && (mix.is_some() || miss.is_some()) {
                fade_faces += 1;
            }
            if let Some((why, middle)) = miss.filter(|_| !wall) {
                let face = image.faces.len() - 1;
                let at = std::array::from_fn(|k| {
                    (0..4)
                        .map(|c| {
                            f64::from(image.corner(&image.faces[face], c)[k]) / f64::from(UNIT)
                        })
                        .sum::<f64>()
                        / 4.0
                });
                fade_misses.push(FadeMiss {
                    face,
                    band: bands,
                    middle,
                    at,
                    why,
                });
            }
            if let Some((profile, a, over)) = alternate {
                swaps.push(Swap {
                    face: image.faces.len() - 1,
                    first: std::ptr::eq(profile, spec.from_profile),
                    texture: a.texture,
                    second: if over.is_some() { 0 } else { a.second },
                    over,
                });
            }
            if b == centre_band {
                centre_faces.push(image.faces.len() - 1);
            }
        }
    }
    lay_caps(
        image,
        &terrain,
        spec,
        (&grid, &grid_sections),
        (&next, &risen),
        row_length,
    );
    let ended = terrain.ended(row_length);
    for sunk in (terrain.handed_over(row_length).iter())
        .chain(&risen)
        .chain(&ended)
    {
        let staying = lay_sunk_walls(
            image,
            &terrain,
            spec,
            (&grid_sections, &grid_places),
            row_length,
            &height_at,
            sunk,
        );
        stage_walls.extend(staying);
    }
    // The joins file's runs of wall or fence, laid over what the rules made.
    for run in &spec.runs {
        lay_run(image, spec, &line, &grid_sections, row_length, run)?;
    }
    // The checkpoints at the middles of the rows.
    let mut checkpoints = Vec::with_capacity(rows);
    for (r, &named) in centre_faces.iter().take(rows).enumerate() {
        let m = along_line(&line, (r as f64 + 0.5) * row_length);
        let mut marker = spec.marker;
        for at in CLEARED {
            marker[at] = 0;
        }
        marker[0x26] = 0;
        let y = height_at(m.along);
        let p = point(image, m.x, y, m.z);
        set_dword(&mut marker, 4, p as u32);
        set_dword(&mut marker, 0x3C, named as u32);
        image.faces.push(marker);
        checkpoints.push(image.faces.len() - 1);
    }
    for pair in checkpoints.windows(2) {
        set_dword(&mut image.faces[pair[0]], 0x0C, pair[1] as u32);
    }
    let (first, last) = (checkpoints[0], checkpoints[checkpoints.len() - 1]);
    set_dword(&mut image.faces[last], 0x0C, spec.to_marker as u32);
    if !is_marker(&image.faces[spec.from_marker], CHAIN)
        || !is_marker(&image.faces[spec.to_marker], CHAIN)
    {
        return Err(BuildError::new(
            "a road joined to something that is not a checkpoint",
        ));
    }
    set_dword(&mut image.faces[spec.from_marker], 0x0C, first as u32);
    // Objects beside the road: each stage's roadside, laid again with its own rhythm, the first
    // stage's on the first part of the road and the second's on the last.
    let mut placed = Vec::new();
    for (k, profile) in [spec.from_profile, spec.to_profile].into_iter().enumerate() {
        let keep = |t: f64| roadside_share(k == 0, t);
        placed.extend(
            profile
                .roadside
                .scatter(mix(&[seed, k as u64]), total, &keep),
        );
    }
    placed.sort_by(|a, b| a.along.total_cmp(&b.along));
    let mut objects = 0;
    for obj in placed {
        let at = ((obj.along / row_length) as usize).min(rows - 1);
        let (before, after) = (&grid_sections[at], &grid_sections[at + 1]);
        let t = obj.along / total;
        let ground = spec.from_profile.ground_half * (1.0 - t) + spec.to_profile.ground_half * t;
        let dominant = if ((at as f64 + 0.5) * row_length / total) < 0.5 {
            spec.from_profile
        } else {
            spec.to_profile
        };
        // There is no land beyond the wall (the stages have none either), so what stands behind
        // the stage's wall is left out; the rest keeps its side of the wall the row has.
        if obj.behind_wall {
            continue;
        }
        let reach = spec.reach.get(&obj.marker[1]).copied().ok_or_else(|| {
            BuildError::new(format!(
                "a roadside object of slot {} has no measured model",
                obj.marker[1]
            ))
        })?;
        // The model stays off the road, whatever its size.
        let least = least_offset(reach);
        let mut away = ground + obj.offset.max(least);
        if dominant.wall.is_some()
            && let Some(wall) = before
                .iter()
                .find(|s| s.inward == Band::Wall && (s.left > 0.0) == obj.left)
                .map(|s| s.left.abs())
        {
            away = away.min(wall - WALL_CLEAR);
        }
        if away < ground + least {
            continue;
        }
        let left = if obj.left { away } else { -away };
        let c = along_line(&line, obj.along);
        let (nx, nz) = (-maths::sin(c.heading), maths::cos(c.heading));
        // The ground's height there: between the two rows' cross-sections.
        let share = (obj.along - at as f64 * row_length) / row_length;
        let (a0, a1) = (at as f64 * row_length, (at + 1) as f64 * row_length);
        let y = (1.0 - share) * (height_at(a0) + height_between(before, left))
            + share * (height_at(a1) + height_between(after, left))
            - SINK;
        let p = point(image, c.x + nx * left, y, c.z + nz * left);
        let mut marker = obj.marker;
        set_dword(&mut marker, 4, p as u32);
        set_dword(&mut marker, 0x3C, centre_faces[at] as u32);
        let yaw = (c.heading * 256.0 / std::f64::consts::TAU).round() as i64
            + i64::from(obj.yaw_from_route);
        marker[8] = yaw.rem_euclid(256) as u8;
        image.faces.push(marker);
        objects += 1;
    }
    let first_half = (0..rows)
        .take_while(|&r| (r as f64 + 0.5) * row_length / total < 0.5)
        .count();
    Ok(RoadMade {
        first,
        last,
        checkpoints,
        first_half,
        faces: image.faces.len() - first_face,
        objects,
        length: total,
        swaps,
        fade_misses,
        fade_faces,
        far_land,
        stage_walls,
    })
}

/// How many metres of the land before a wall's foot tell the picture the land behind the wall
/// begins in.
const LAND_SEAM: f64 = 1.0;

/// A row line as the faces of the row before it have it where that differs from the line's own
/// (`Seen`): its stations and their points.
type RowAs = (Vec<Station>, Vec<usize>);

/// The most a copied wall's top and the top of the wall behind it may differ in height, in
/// metres, for the cap between them to be laid (`lay_caps`): the stages' caps lie about flat.
const CAP_STEP: f64 = 2.0;

/// The caps of the copied walls: where the stage has a face lying from its wall's top to the
/// top of the wall behind it (a hedge's top between its two sides, `Stack::cap`), the road's
/// copy has it too, row by row, from the one top to the other. Without it a hedge seen from
/// above is two thin lines with the land between them. None where the stage's own wall still
/// stands (the first metres at a join) or the two tops are not about level.
fn lay_caps(
    image: &mut CourseImage,
    terrain: &Terrain,
    spec: &RoadSpec,
    (grid, sections): (&[Vec<usize>], &[Vec<Station>]),
    (next, risen): (&[Option<RowAs>], &[Sunk]),
    row_length: f64,
) {
    let rows = rows_of(terrain.total);
    for r in 0..rows {
        for left in [true, false] {
            if risen.iter().any(|s| s.left == left && s.rows.contains(&r)) {
                continue;
            }
            let Some(cap) = (match terrain.walls(r, left) {
                [wall, _behind, ..] => wall.cap,
                _ => None,
            }) else {
                continue;
            };
            let middle = (r as f64 + 0.5) * row_length;
            let whole = [false, true].into_iter().all(|back| {
                !spec.fixes.dropped(terrain.total, middle, left, back)
                    && row_clip(r, row_length, terrain.total, terrain.kept(left, back))
                        == Some((0.0, 1.0))
            });
            if !whole {
                continue;
            }
            // The stations at the top of the wall and of the one behind it.
            let tops = |line: &[Station]| {
                [Band::Wall, Band::Back].map(|band| {
                    (0..line.len())
                        .filter(|&k| line[k].inward == band && (line[k].left > 0.0) == left)
                        .max_by(|&a, &b| line[a].up.total_cmp(&line[b].up))
                })
            };
            let (after, after_points) = match &next[r] {
                Some((stations, points)) => (stations.as_slice(), points.as_slice()),
                None => (sections[r + 1].as_slice(), grid[r + 1].as_slice()),
            };
            let ([Some(a), Some(b)], [Some(c), Some(d)]) = (tops(&sections[r]), tops(after)) else {
                continue;
            };
            if (sections[r][a].up - sections[r][b].up).abs() > CAP_STEP
                || (after[c].up - after[d].up).abs() > CAP_STEP
            {
                continue;
            }
            // Across the road towards the left: the left side's wall, then the one behind it.
            let quad = if left {
                [[grid[r][a], grid[r][b]], [after_points[c], after_points[d]]]
            } else {
                [[grid[r][b], grid[r][a]], [after_points[d], after_points[c]]]
            };
            image.faces.push(face(&cap, false, quad, Lit::Kept));
        }
    }
}

/// How many metres along the road a wall takes to sink one metre into the ground where it is
/// handed over or begins at a join (`lay_sunk_walls`).
const SINK_RUN: f64 = 3.0;
/// The most metres a wall takes to sink: a taller wall sinks faster.
const SINK_MOST: f64 = 48.0;
/// How far behind the other stage's wall a handed-over wall stands, in metres (closer than a
/// second wall stands behind its first, `BACK_MEET`).
const HAND_OVER_BEHIND: f64 = 0.3;
/// How far across, in metres, a copied wall that would rise out of the ground at a join may
/// stand from what the stage has standing there to begin on its end instead (`Terrain::risen`).
const JOINED_MOST: f64 = 24.0;
/// How many metres along the road a wall that begins on the end of a stage's own takes to come
/// in (or go out) one metre across to its own place: the stage's wall is seen to carry on and
/// draw near, not to turn a corner at the line.
const JOINED_RUN: f64 = 3.0;
/// A copied wall rises out of the ground at a join where it is this many metres taller than
/// the stage's own wall of its kind there: a lower step is not seen as one.
const RISE_STEP: f64 = 1.0;

/// A stretch of a side's copied walls that stands sunk into the ground (`lay_sunk_walls`).
#[derive(Clone, Debug)]
struct Sunk {
    left: bool,
    /// Whether the walls are the first stage's.
    first: bool,
    /// The rows of the stretch.
    rows: std::ops::Range<usize>,
    /// The row line the walls leave the side's own wall's line at (`behind`).
    line: usize,
    /// The metres along the road the walls sink away from (or rise towards), and how deep the
    /// side's wall and the one behind it stand there.
    from: f64,
    deep: [f64; 2],
    /// The metres along the road in which they sink one metre going away from the line
    /// (negative: they rise from that depth).
    run: f64,
    /// How far behind the side's wall they stand once a row from the line.
    behind: f64,
    /// The walls laid where they are not the road's copied ones of those rows: the stage's own
    /// at its end, each standing as far from the road as it does there (`ended`).
    own: Option<Vec<Stack>>,
    /// Where the walls are a stage's own carried on to the road's middle (`ended`): the metres
    /// along the road of their stage's join. On their stage's side of `from` they stand at
    /// their full height, coming up from `deep` at the join (a wall that ends short of the
    /// stage's line has nothing to go on from there), and sink only beyond `from`. None: the
    /// walls sink on both sides of `from`.
    carried_from: Option<f64>,
    /// Where the side's wall begins at the join on the end of what the stage has standing
    /// there (`risen`).
    joined: Option<Joined>,
}

/// The place a wall begins at on the end of what a stage has standing at a join.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Joined {
    /// That thing's metres from the road.
    distance: f64,
    /// Its foot's height over the road's end (none: it stands further into the stage, and the
    /// wall begins on the land at the line).
    foot: Option<f64>,
    /// The metres along the road in which the wall comes from there to its own place.
    ease: f64,
}

impl Sunk {
    /// How many metres under the land the feet of wall `k` (the side's, the one behind it) are
    /// `along` metres along the road.
    fn at(&self, along: f64, k: usize) -> f64 {
        match self.carried_from {
            Some(join) if (along < self.from) == self.first => {
                (self.deep[k] - (along - join).abs() / self.run).max(0.0)
            }
            Some(_) => (along - self.from).abs() / self.run,
            None => (self.deep[k] + (along - self.from).abs() / self.run).max(0.0),
        }
    }
}

impl Terrain<'_> {
    /// The walls handed over where the road's walls change from the first stage's copies to
    /// the second's (the road's middle): each stage's walls go on past the change, right
    /// behind the other's, and sink into the ground along the way, the first stage's after the
    /// change and the second's before it (rising towards it), so no wall ends as a cut slab:
    /// the taller of the two is seen over the other and comes down behind it.
    fn handed_over(&self, row_length: f64) -> Vec<Sunk> {
        let rows = rows_of(self.total);
        let change = (0..=rows).find(|&r| !self.is_first(r)).unwrap_or(rows);
        let reach = (SINK_MOST / row_length).ceil() as usize;
        let mut out = Vec::new();
        for (left, first) in [(true, true), (true, false), (false, true), (false, false)] {
            let handed = if first {
                change..(change + reach).min(rows)
            } else {
                change.saturating_sub(reach)..change
            };
            let tallest = (handed.clone())
                .flat_map(|r| self.walls_of(first, r, left).iter().map(Stack::height))
                .fold(0.0, f64::max);
            if tallest >= WALL_LEAST {
                out.push(Sunk {
                    left,
                    first,
                    rows: handed,
                    line: change,
                    from: change as f64 * row_length,
                    deep: [0.0; 2],
                    run: SINK_RUN.min(SINK_MOST / tallest),
                    behind: HAND_OVER_BEHIND,
                    own: None,
                    carried_from: None,
                    joined: None,
                });
            }
        }
        out
    }

    /// How deep a wall made by the measured rules stands sunk `along` metres along the road,
    /// in built row `row` on a side, where it is `tall` (`back`: the wall behind a fence). Such
    /// a wall would begin as an upright slab in two places, and rises out of the ground there
    /// as a copied wall does at a join (a metre in `SINK_RUN`, in `SINK_MOST` metres at most):
    /// at the road's middle, where the other half's walls are copied from its stage's rows
    /// (the two kinds do not ease into each other), and at a join where the stage has no such
    /// wall beside the last of its road for it to go on from, if it is taller than a fence.
    fn measured_depth(&self, row: usize, along: f64, left: bool, back: bool, tall: f64) -> f64 {
        if tall < WALL_LEAST {
            return 0.0;
        }
        let first = self.is_first(row);
        let run = SINK_RUN.min(SINK_MOST / tall);
        let rising_from = |begins: f64| (tall - (along - begins).abs() / run).max(0.0);
        let from_middle = if self.walls_of(!first, row, left).is_empty() {
            0.0
        } else {
            let rows = rows_of(self.total);
            let change = (0..=rows).find(|&r| !self.is_first(r)).unwrap_or(rows);
            rising_from(change as f64 * self.total / rows as f64)
        };
        let end = if first { self.from } else { self.to };
        let side = &end.meeting.sides[usize::from(!left)];
        let own = if back { side.far } else { side.wall };
        let from_join = if tall <= FENCE_HEIGHT || own.is_some_and(|b| b.short <= WALL_MEETS) {
            0.0
        } else {
            let kept = self.kept(left, back)[usize::from(!first)];
            rising_from(if first { kept } else { self.total - kept })
        };
        from_middle.max(from_join)
    }

    /// The copied walls that rise out of the ground at the road's ends. A stage's rows are
    /// copied from where its road is usual, and its own wall where it ends may be lower than
    /// they are, or absent: a copy that began at its full height there would stand over the
    /// stage's as an upright slab with the sky beside it. Each copied wall taller than a fence
    /// begins as tall as the stage's own wall of its kind at the join (its tall wall, or the
    /// one behind its fence, that stands beside the last of the stage's road; none: from the
    /// ground) and comes up along the road; a fence
    /// begins upright, as the stages' do. The road's own faces of those rows are not laid.
    fn risen(&self, row_length: f64) -> Vec<Sunk> {
        let rows = rows_of(self.total);
        let reach = (SINK_MOST / row_length).ceil() as usize;
        let mut out = Vec::new();
        for (left, first) in [(true, true), (true, false), (false, true), (false, false)] {
            let (end, kept) = if first {
                (self.from, self.kept(left, false)[0])
            } else {
                (self.to, self.kept(left, false)[1])
            };
            // The rows that may rise: from the one the stage's own wall ends in.
            let beyond = (kept / row_length).floor() as usize;
            let (line, from, risen) = if first {
                (beyond, kept, beyond..(beyond + reach).min(rows / 2))
            } else {
                let line = rows.saturating_sub(beyond);
                let risen = line.saturating_sub(reach).max(rows / 2 + 1)..line;
                (line, self.total - kept, risen)
            };
            let Some(nearest) = (if first {
                risen.clone().next()
            } else {
                risen.clone().next_back()
            }) else {
                continue;
            };
            // The stage's own tall walls at the join.
            // Each with its metres from the road: a copy goes on from the stage's wall only
            // where it stands about as far out; a wall far behind it is another.
            let own: Vec<(f64, f64)> = (stage_walls_at_join(end, left).into_iter())
                .filter(|(_, height)| *height > FENCE_HEIGHT)
                .collect();
            let mut deep = [0.0; 2];
            for (k, stack) in self.walls(nearest, left).iter().enumerate().take(2) {
                let met = (own.iter())
                    .filter(|(distance, _)| (distance - stack.distance).abs() <= WALL_GOES_ON)
                    .map(|(_, height)| *height)
                    .fold(0.0, f64::max);
                let over = stack.height() - met;
                if stack.height() > FENCE_HEIGHT && over > RISE_STEP {
                    deep[k] = over;
                }
            }
            let deepest = deep[0].max(deep[1]);
            if deepest <= 0.0 {
                continue;
            }
            let run = SINK_RUN.min(SINK_MOST / deepest);
            let long = (deepest * run / row_length).ceil() as usize + 1;
            let within = risen.clone();
            let risen = if first {
                risen.start..(risen.start + long).min(risen.end)
            } else {
                risen.end.saturating_sub(long).max(risen.start)..risen.end
            };
            // A wall that comes up out of the ground beside the end of a fence or a wall of
            // the stage's lets a car through between the two. Where the stage has something
            // standing beside its last row within `JOINED_MOST` of the side's wall, the wall
            // begins on its end at its full height instead, and runs out to its own place
            // over its first row: the stage's tall wall going on (the nearest of them), else
            // a wood's corner at the end of the stage's fence.
            let joined = (self.walls(nearest, left).first())
                .filter(|_| deep[0] > 0.0 && kept <= 0.0)
                .and_then(|stack| {
                    // Each with its metres from the road, its height and its foot's. (A tall
                    // wall of the stage's that begins a little way into the stage is gone on
                    // from as well, at its distance: a wood behind the fence at the line.)
                    let side = &end.meeting.sides[usize::from(!left)];
                    let further_in = [side.wall, side.far].into_iter().flatten().filter(|b| {
                        b.height > FENCE_HEIGHT && b.short > WALL_MEETS && b.short <= JOINED_MOST
                    });
                    let standing: Vec<(f64, f64, Option<f64>)> = (end.strip.end_walls(left).iter())
                        .zip(end.strip.end_wall_feet(left))
                        .map(|(s, foot)| (s.distance, s.height(), Some(*foot)))
                        .chain(
                            stage_barrier(end, left)
                                .filter(|b| b.short <= WALL_MEETS)
                                .map(|b| (b.distance, b.height, Some(b.foot))),
                        )
                        .chain(further_in.map(|b| (b.distance, b.height, None)))
                        .filter(|(d, _, _)| (d - stack.distance).abs() <= JOINED_MOST)
                        .collect();
                    let nearest_of = |tall: bool| {
                        (standing.iter())
                            .filter(|(_, height, _)| (*height > FENCE_HEIGHT) == tall)
                            .map(|(d, _, foot)| (*d, *foot))
                            .min_by(|a, b| {
                                (a.0 - stack.distance)
                                    .abs()
                                    .total_cmp(&(b.0 - stack.distance).abs())
                            })
                    };
                    let (distance, foot) = nearest_of(true).or_else(|| nearest_of(false))?;
                    Some(Joined {
                        distance,
                        foot,
                        ease: ((distance - stack.distance).abs() * JOINED_RUN).max(row_length),
                    })
                });
            // (Its rows reach as far as it takes to come to its own place.)
            let risen = match joined {
                Some(joined) => {
                    deep[0] = 0.0;
                    let long = long.max((joined.ease / row_length).ceil() as usize);
                    if first {
                        risen.start..(risen.start + long).min(within.end)
                    } else {
                        risen.end.saturating_sub(long).max(within.start)..risen.end
                    }
                }
                None => risen,
            };
            out.push(Sunk {
                left,
                first,
                rows: risen,
                line,
                from,
                deep,
                run: -run,
                behind: 0.0,
                own: None,
                carried_from: None,
                joined,
            });
        }
        out
    }

    /// The stages' own walls that go on past a join. A stage's rows are copied from where its
    /// road is usual, and the wall it has beside its last row may be none of theirs (a wood the
    /// stage ends in, where the copied rows have open land or a fence): ended at the line it
    /// was an upright slab, cut through, with the sky beside it. Each wall of the stage's last
    /// row taller than a fence that no copied wall stands for (one as near the road or nearer,
    /// and as tall), and each such barrier measured at the join that ends within `SINK_MOST`
    /// metres of the line, is laid on from the join where it stands, in its own pictures, as
    /// far as the road's middle, and comes down from there as a handed-over wall does. One
    /// that ends short of the line comes up out of the ground at the join.
    fn ended(&self, row_length: f64) -> Vec<Sunk> {
        let rows = rows_of(self.total);
        let reach = (SINK_MOST / row_length).ceil() as usize;
        let mut out = Vec::new();
        for (left, first) in [(true, true), (true, false), (false, true), (false, false)] {
            let end = if first { self.from } else { self.to };
            let nearest = if first { 0 } else { rows.saturating_sub(1) };
            let copied = self.walls_of(first, nearest, left);
            // (Where the side's wall is made by the measured rules, it stands for the stage's
            // barrier it goes on from at the line.)
            let measured_wall = stage_barrier(end, left)
                .filter(|b| copied.is_empty() && b.height > FENCE_HEIGHT && b.short <= WALL_MEETS);
            let stood_for = |own: &Stack| {
                copied.iter().any(|c| {
                    c.distance <= own.distance + WALL_MEETS
                        && c.height() + RISE_STEP >= own.height()
                }) || measured_wall.is_some_and(|b| {
                    (b.distance - own.distance).abs() <= WALL_MEETS
                        && b.height + RISE_STEP >= own.height()
                })
            };
            // What the stage has beside its last row, then its barriers as they were measured
            // where they end short of the line (a wood behind a fence that stops some way before
            // the finish): each once.
            let side = &end.meeting.sides[usize::from(!left)];
            // (With how deep each begins at the join: one that ends short of the line comes up
            // out of the ground there.)
            let mut own: Vec<(Stack, f64)> = Vec::new();
            // (A measured barrier tells its height and its lowest picture alone: it is laid
            // as the stage stacks a wall of that picture in its rows, face over face, and not
            // at all where the rows have none, lest one picture be stretched over its height.)
            let measured = [side.wall, side.far]
                .into_iter()
                .flatten()
                .filter(|b| b.short <= SINK_MOST)
                .filter_map(|b| {
                    let like = end.strip.stack_like(b.style.texture, b.height)?;
                    let stack = Stack {
                        distance: b.distance,
                        tiers: like.tiers.clone(),
                        cap: None,
                    };
                    let deep = if b.short <= WALL_MEETS {
                        0.0
                    } else {
                        stack.height()
                    };
                    Some((stack, deep))
                });
            let at_end = end.strip.end_walls(left).iter().cloned().map(|s| (s, 0.0));
            for (stack, deep) in at_end.chain(measured) {
                // (A barrier measured within `WALL_GOES_ON` of a wall beside the last row is
                // that wall, measured further in.)
                let known = own.iter().any(|(o, _)| {
                    (o.distance - stack.distance).abs() <= WALL_GOES_ON
                        && o.height() + RISE_STEP >= stack.height()
                });
                if stack.height() > FENCE_HEIGHT && !stood_for(&stack) && !known && own.len() < 2 {
                    own.push((stack, deep));
                }
            }
            own.sort_by(|a, b| a.0.distance.total_cmp(&b.0.distance));
            let tallest = own.iter().map(|(s, _)| s.height()).fold(0.0, f64::max);
            if own.is_empty() {
                continue;
            }
            let deep = std::array::from_fn(|k| own.get(k).map_or(0.0, |o| o.1));
            let own: Vec<Stack> = own.into_iter().map(|o| o.0).collect();
            // The wall goes on to the road's middle, where the other stage's walls begin, and
            // sinks from there as the copied walls handed over do.
            let change = (0..=rows).find(|&r| !self.is_first(r)).unwrap_or(rows);
            let (line, sinking) = if first {
                (0, 0..(change + reach).min(rows))
            } else {
                (rows, change.saturating_sub(reach)..rows)
            };
            out.push(Sunk {
                left,
                first,
                rows: sinking,
                line,
                from: change as f64 * row_length,
                deep,
                run: SINK_RUN.min(SINK_MOST / tallest),
                behind: 0.0,
                own: Some(own),
                carried_from: Some(if first { 0.0 } else { self.total }),
                joined: None,
            });
        }
        out
    }
}

/// The stations of a side's wall (`Band::Wall`) or of the one behind it (`Band::Back`) in a
/// row line's section: the one at its foot and the one at its top. None where the side has no
/// such wall.
fn stack_span(section: &[Station], left: bool, band: Band) -> Option<(usize, usize)> {
    let side = (0..section.len()).filter(|&k| (section[k].left > 0.0) == left);
    let outward: Vec<usize> = if left {
        side.collect()
    } else {
        side.rev().collect()
    };
    let first = outward.iter().position(|&k| section[k].inward == band)?;
    let top = outward.iter().rposition(|&k| section[k].inward == band)?;
    Some((outward[first.checked_sub(1)?], outward[top]))
}

/// A stage's own wall goes on into the road's where it stands beside the last of the stage's
/// road: its nearest face there begins no more than this many metres inwards of the stage's end.
const WALL_MEETS: f64 = 4.0;

/// How high above the road the land of a row line lies `left` metres left of the route: between
/// its stations on the ground (not the walls' tops), the nearest one's beyond them.
fn land_up(section: &[Station], left: f64) -> f64 {
    let mut ground: Vec<(f64, f64)> = (section.iter())
        .filter(|s| !matches!(s.inward, Band::Wall | Band::Back))
        .map(|s| (s.left, s.up))
        .collect();
    ground.sort_by(|a, b| a.0.total_cmp(&b.0));
    let Some(after) = ground.iter().position(|g| g.0 >= left) else {
        return ground.last().map_or(0.0, |g| g.1);
    };
    if after == 0 {
        return ground[0].1;
    }
    let (a, b) = (ground[after - 1], ground[after]);
    let share = if b.0 > a.0 {
        (left - a.0) / (b.0 - a.0)
    } else {
        0.0
    };
    a.1 + (b.1 - a.1) * share
}

/// Lays the copied walls of `sunk`'s rows sunk into the ground: a wall's faces stay whole and
/// upright, their tops and feet sloping down together (a picture is neither cut nor squeezed, a
/// line of trees seems to stand on falling ground) until the top is under the land. The feet
/// of the faces that begin on the end of a stage's own (`Sunk::joined`) are returned: the two
/// ends of each on the plan.
fn lay_sunk_walls(
    image: &mut CourseImage,
    terrain: &Terrain,
    spec: &RoadSpec,
    (sections, places): (&[Vec<Station>], &[(CentrePoint, Widths)]),
    row_length: f64,
    height_at: &dyn Fn(f64) -> f64,
    sunk: &Sunk,
) -> Vec<[[f64; 2]; 2]> {
    let mut staying = Vec::new();
    let left = sunk.left;
    let sign = if left { 1.0 } else { -1.0 };
    // The stations at the feet of the wall and of the one behind it, on this side.
    let feet = |line: usize| -> [Option<usize>; 2] {
        let side = (0..sections[line].len()).filter(|&k| (sections[line][k].left > 0.0) == left);
        let outward: Vec<usize> = if left {
            side.collect()
        } else {
            side.rev().collect()
        };
        [Band::Wall, Band::Back].map(|band| {
            let at = (outward.iter()).position(|&k| sections[line][k].inward == band)?;
            Some(outward[at.checked_sub(1)?])
        })
    };
    // A stage's own wall carried on to the road's middle (`Terrain::ended`) may stand tens of
    // metres from the wall the other half of the road has there (a wood far behind the stage's
    // fence): ended where it stands, the two walls of trees stood one behind the other with
    // the sky between them. It comes across to the line of the other half's first wall of
    // trees, `JOINED_RUN` metres along for each metre across, reaches it at the middle and
    // sinks behind it. Here: that line's metres from the road, where the other half has such
    // a wall.
    let carried_to = sunk.own.as_ref().and_then(|_| {
        let change = ((sunk.from / row_length).round() as usize).min(sections.len() - 1);
        // (The row of the other half's that lies at the middle.)
        let other_row = if sunk.first {
            change
        } else {
            change.checked_sub(1)?
        };
        let copied = terrain.walls_of(!sunk.first, other_row, left);
        let other_line = if sunk.first { change } else { other_row };
        let tall = |band: Band, k: usize| match copied.get(k) {
            Some(stack) => stack.height() > FENCE_HEIGHT,
            None if copied.is_empty() => {
                stack_span(&sections[other_line], left, band).is_some_and(|(foot, top)| {
                    sections[other_line][top].up - sections[other_line][foot].up > FENCE_HEIGHT
                })
            }
            None => false,
        };
        let band = [Band::Wall, Band::Back]
            .into_iter()
            .enumerate()
            .find_map(|(k, band)| tall(band, k).then_some(band))?;
        let (foot, _) = stack_span(&sections[change], left, band)?;
        Some(sections[change][foot].left.abs())
    });
    // Where a foot stands at a row line: metres left of the route and above the road. Where the
    // side has no wall of its own at the line (the other stage has none), the foot keeps the
    // place across the road of the nearest line towards the walls' own that has one, on the land
    // as it lies there.
    let own_place = |line: usize, k: usize| -> Option<(f64, f64)> {
        // A stage's own wall stands on the road's land as far out as it stood at the join, and
        // comes to the other half's wall of trees by the road's middle (`carried_to`).
        if let Some(own) = &sunk.own {
            let at_join = own.get(k)?.distance;
            // (Only inwards: a wall that stands nearer the road than the other half's keeps
            // its place; taken out to that line it left the road's side open before it.)
            let behind = HAND_OVER_BEHIND * (k + 2) as f64;
            let metres = match (carried_to, sunk.carried_from) {
                (Some(to), Some(join)) if to + behind < at_join => {
                    let to = to + behind;
                    let run = ((at_join - to).abs() * JOINED_RUN)
                        .min((sunk.from - join).abs())
                        .max(row_length);
                    let along = line as f64 * row_length;
                    let before = if sunk.first {
                        sunk.from - along
                    } else {
                        along - sunk.from
                    };
                    lerp(to, at_join, (before / run).clamp(0.0, 1.0))
                }
                _ => at_join,
            };
            let across = sign * metres;
            return Some((across, land_up(&sections[line], across)));
        }
        if let Some(at) = feet(line)[k] {
            return Some((sections[line][at].left, sections[line][at].up));
        }
        // (The walls' own rows lie before the line for the first stage's walls handed over and
        // the second's risen, after it for the others.)
        let before = sunk.first == (sunk.run > 0.0);
        let mut near = line;
        let at = loop {
            if let Some(at) = feet(near)[k] {
                break at;
            }
            near = if before {
                near.checked_sub(1)?
            } else {
                Some(near + 1).filter(|&n| n < sections.len())?
            };
        };
        let kept = sections[near][at].left;
        Some((kept, land_up(&sections[line], kept)))
    };
    // A wall that begins on the end of what the stage has standing at the join comes from
    // there to its own place along `Joined::ease`, on the land as it lies under it (at the
    // line: at that thing's foot, on the stage's land).
    let stands = |line: usize, k: usize| -> Option<(f64, f64)> {
        let own = own_place(line, k)?;
        let Some(joined) = sunk.joined.filter(|_| k == 0 && sunk.own.is_none()) else {
            return Some(own);
        };
        let share = 1.0 - line.abs_diff(sunk.line) as f64 * row_length / joined.ease;
        if share <= 0.0 {
            return Some(own);
        }
        let across = lerp(own.0, sign * joined.distance, share);
        let up = (joined.foot.filter(|_| line == sunk.line))
            .unwrap_or_else(|| land_up(&sections[line], across));
        Some((across, up))
    };
    let stacks_at = |r: usize| match &sunk.own {
        Some(own) => own.as_slice(),
        None => terrain.walls_of(sunk.first, r, left),
    };
    for r in sunk.rows.clone() {
        let (stacks, after) = (stacks_at(r), stacks_at(r + 1));
        let goes_on =
            stacks.len() == after.len() && stacks.iter().zip(after).all(|(a, b)| a.goes_on_as(b));
        let centre = places[r].0;
        let toward = (centre.x * f64::from(UNIT), centre.z * f64::from(UNIT));
        for (k, stack) in stacks.iter().enumerate().take(2) {
            let middle = (r as f64 + 0.5) * row_length;
            if spec.fixes.dropped(terrain.total, middle, left, k == 1) {
                continue;
            }
            // Where the stage's own wall still stands the copy begins after it.
            let clip = if sunk.own.is_some() {
                Some((0.0, 1.0))
            } else {
                row_clip(r, row_length, terrain.total, terrain.kept(left, k == 1))
            };
            let Some(clip) = clip else {
                continue;
            };
            let ends = [(r, stack), (r + 1, if goes_on { &after[k] } else { stack })];
            let (Some(from), Some(to)) = (stands(r, k), stands(r + 1, k)) else {
                continue;
            };
            let foot = [from, to];
            // A point of the wall at one of the row's two lines, `over` metres above its foot
            // (not sunk), and the metres along the road there.
            let at_line = |e: usize, over: f64| -> ([f64; 3], f64) {
                let line = ends[e].0;
                let (c, _) = places[line];
                let (across, up) = foot[e];
                // It leaves the side's own wall's line over its first row.
                let behind = sunk.behind * (line.abs_diff(sunk.line) as f64).min(1.0);
                let out = across + sign * behind;
                let (nx, nz) = (-maths::sin(c.heading), maths::cos(c.heading));
                (
                    [
                        c.x + nx * out,
                        height_at(c.along) + up + over,
                        c.z + nz * out,
                    ],
                    c.along,
                )
            };
            // The same at an end of the part of the row that is laid, sunk as deep as the wall
            // stands there.
            let corner = |e: usize, over: [f64; 2]| -> ([f64; 3], f64) {
                let share = [clip.0, clip.1][e];
                let ((a, a_along), (b, b_along)) = (at_line(0, over[0]), at_line(1, over[1]));
                let deep = sunk.at(lerp(a_along, b_along, share), k);
                let mut p: [f64; 3] = std::array::from_fn(|i| lerp(a[i], b[i], share));
                p[1] -= deep;
                (p, lerp(over[0], over[1], share) - deep)
            };
            let rows: Vec<(Option<u8>, f64)> = (stack.tiers.iter())
                .map(|tier| (flat_light(&tier.style), tier.height))
                .collect();
            let lights = stack_lights(&rows);
            let mut lows = [0.0; 2];
            for (t, tier) in stack.tiers.iter().enumerate() {
                let tops: [f64; 2] = std::array::from_fn(|e| lows[e] + ends[e].1.tiers[t].height);
                let seen = (0..2).any(|e| corner(e, tops).1 > WALL_LEAST);
                let stands = (0..2).all(|e| tops[e] - lows[e] >= WALL_LEAST);
                if seen && stands {
                    let quad: [[usize; 2]; 2] = std::array::from_fn(|e| {
                        [lows, tops].map(|over| {
                            let (p, _) = corner(e, over);
                            (image.points).push(p.map(|v| (v * f64::from(UNIT)).round() as i32));
                            image.points.len() - 1
                        })
                    });
                    let mut made = face_toward(image, &tier.style, quad, toward);
                    if let Some(lights) = lights[t] {
                        light_wall(image, &mut made, quad, lights);
                    }
                    image.faces.push(made);
                    // The row that begins on the end of the stage's own stands with a foot
                    // on that stage's land: it stays there.
                    if k == 0 && sunk.joined.is_some() && (r == sunk.line || r + 1 == sunk.line) {
                        staying.push([quad[0][0], quad[1][0]].map(|point| {
                            let p = image.points[point];
                            [0, 2].map(|k| f64::from(p[k]) / f64::from(UNIT))
                        }));
                    }
                }
                lows = tops;
            }
        }
    }
    staying
}

/// Lays one run of the joins file as faces one row long at most: a wall or fence standing on the
/// land's height, beside the road, facing it.
fn lay_run(
    image: &mut CourseImage,
    spec: &RoadSpec,
    line: &[CentrePoint],
    sections: &[Vec<Station>],
    row_length: f64,
    run: &Run,
) -> Result<(), BuildError> {
    let total = line[line.len() - 1].along;
    let profile = if run.at_first_end {
        spec.from_profile
    } else {
        spec.to_profile
    };
    let barrier = profile.meeting.sides[usize::from(!run.left)].wall;
    let missing = |what: &str| {
        BuildError::new(format!(
            "a run of the joins file wants the stage's {what}, which has none at that end"
        ))
    };
    let base = match run.picture {
        Picture::Barrier => barrier.map(|b| b.style).ok_or_else(|| missing("barrier"))?,
        Picture::Wall => profile.wall.ok_or_else(|| missing("wall"))?,
        Picture::Terrain => profile.terrain,
        Picture::Texture(_) => profile
            .wall
            .or(barrier.map(|b| b.style))
            .ok_or_else(|| missing("wall"))?,
    };
    let mut style = base;
    if let Picture::Texture(t) = run.picture {
        style.texture = t;
        style.template[1] = t;
    }
    let distance = run
        .distance
        .or(barrier.map(|b| b.distance))
        .ok_or_else(|| missing("barrier"))?;
    let height = run
        .height
        .or(barrier.map(|b| b.height))
        .ok_or_else(|| missing("barrier"))?;
    // Metres from the road's first end.
    let (from, to) = if run.at_first_end {
        (run.from, run.to)
    } else {
        (total - run.to, total - run.from)
    };
    let (from, to) = (from.max(0.0), to.min(total));
    if to <= from {
        return Ok(());
    }
    let pieces = ((to - from) / ROW).ceil().max(1.0) as usize;
    let sign = if run.left { 1.0 } else { -1.0 };
    let ends: Vec<[usize; 2]> = (0..=pieces)
        .map(|k| {
            let along = from + (to - from) * k as f64 / pieces as f64;
            let c = along_line(line, along);
            let (nx, nz) = (-maths::sin(c.heading), maths::cos(c.heading));
            let row = ((along / row_length) as usize).min(sections.len() - 1);
            let foot =
                level_at(spec, along, total) + height_between(&sections[row], sign * distance);
            [foot, foot + height].map(|y| {
                image.points.push([
                    ((c.x + nx * sign * distance) * f64::from(UNIT)).round() as i32,
                    (y * f64::from(UNIT)).round() as i32,
                    ((c.z + nz * sign * distance) * f64::from(UNIT)).round() as i32,
                ]);
                image.points.len() - 1
            })
        })
        .collect();
    for k in 0..pieces {
        let along = from + (to - from) * (k as f64 + 0.5) / pieces as f64;
        let c = along_line(line, along);
        let toward = (c.x * f64::from(UNIT), c.z * f64::from(UNIT));
        let made = face_toward(image, &style, [ends[k], ends[k + 1]], toward);
        image.faces.push(made);
    }
    Ok(())
}

/// The quad of row `r` between the stations `across` (the stations' points, `grid[row][station]`)
/// from `span.0` to `span.1` of the row's length: new points on the row's lines.
fn clip_quad(
    image: &mut CourseImage,
    grid: &[Vec<usize>],
    r: usize,
    across: [usize; 2],
    span: (f64, f64),
) -> [[usize; 2]; 2] {
    let mut between = |k: usize, share: f64| -> usize {
        let (a, b) = (image.points[grid[r][k]], image.points[grid[r + 1][k]]);
        image.points.push(std::array::from_fn(|i| {
            (f64::from(a[i]) + (f64::from(b[i]) - f64::from(a[i])) * share).round() as i32
        }));
        image.points.len() - 1
    };
    let (from, to) = span;
    if from <= 0.0 && to >= 1.0 {
        return [
            [grid[r][across[0]], grid[r][across[1]]],
            [grid[r + 1][across[0]], grid[r + 1][across[1]]],
        ];
    }
    [
        [between(across[0], from), between(across[1], from)],
        [between(across[0], to), between(across[1], to)],
    ]
}

/// The part of row `r` (rows `row_length` metres long on a road of `total`) that a wall's face covers
/// where the stage's own wall stands `kept` metres beyond the first and the last end: its start and
/// its end as shares of the row, or none where the stage's covers the whole row.
fn row_clip(r: usize, row_length: f64, total: f64, kept: [f64; 2]) -> Option<(f64, f64)> {
    let (a, b) = (r as f64 * row_length, (r as f64 + 1.0) * row_length);
    let from = ((kept[0] - a) / row_length).clamp(0.0, 1.0);
    let to = 1.0 - ((kept[1] - (total - b)) / row_length).clamp(0.0, 1.0);
    (to - from > ROW_CLIP_LEAST).then_some((from, to))
}

/// The share of a row a clipped face of a wall must still have to be laid.
const ROW_CLIP_LEAST: f64 = 0.02;

/// The light at each vertex of the land (the verge's stations) from how the vertex stands over its
/// neighbours: the stages' land is lit by its shape (`LandLight`), blended from the two ends'
/// stages' by how far along the road the row is; none for the stations that are not land, and for
/// a road whose stages' land gave no measure of its light.
fn land_lights(
    image: &CourseImage,
    grid: &[Vec<usize>],
    sections: &[Vec<Station>],
    centre_band: usize,
    terrain: &Terrain,
    row_length: f64,
) -> Vec<Vec<Option<u8>>> {
    // (Every row line has the same stations; where they stand differs from line to line: a
    // wall stands further out at a join, the land before it is wider there.)
    let stations = &sections[0];
    let width = stations.len();
    let is_land: Vec<bool> = (0..width)
        .map(|s| {
            [s.checked_sub(1), (s + 1 < width).then_some(s)]
                .into_iter()
                .flatten()
                .any(|b| band_of(stations, b, centre_band) == Band::Verge)
        })
        .collect();
    let height = |r: usize, s: usize| f64::from(image.points[grid[r][s]][1]) / f64::from(UNIT);
    let lit: Vec<Vec<Option<u8>>> = (0..grid.len())
        .map(|r| {
            let later = terrain.later(r as f64 * row_length);
            (0..width)
                .map(|s| {
                    if !is_land[s] {
                        return None;
                    }
                    let mut around = Vec::new();
                    for r2 in r.saturating_sub(1)..=(r + 1).min(grid.len() - 1) {
                        let near = is_land
                            .iter()
                            .enumerate()
                            .take(s + 2)
                            .skip(s.saturating_sub(1));
                        for (s2, &land) in near {
                            if land && (r2, s2) != (r, s) {
                                around.push(height(r2, s2));
                            }
                        }
                    }
                    if around.len() < 3 {
                        return None;
                    }
                    let curvature = height(r, s) - around.iter().sum::<f64>() / around.len() as f64;
                    let at = unit(&[terrain.seed, LIGHT, r as u64, s as u64]);
                    let own = drawn_light(terrain, curvature, at, later)
                        .map(|own| beside_road(terrain, &sections[r], s, later, own));
                    eased_light(terrain, &sections[r], s, r as f64 * row_length, own)
                })
                .collect()
        })
        .collect();
    // Twice over, so that the dark and the bright of the stages' light lie in patches a few faces wide.
    let mut lit = smoothed(&smoothed(&lit));
    // The land at the foot of a wall takes the stages' baked shade there, vertex by vertex as
    // the stages' do (smoothed it would lose the dark and the bright of it), eased from the
    // stage's own light beside a join; the shade fades out over `FOOT_SHADE_REACH` from the
    // foot, so the land a little way before the wall is as dark as the foot it nearly touches
    // (a narrow strip of it lit bright at one corner showed as a wedge at the wall's foot) and
    // the open land further from the trees is lit as open land is.
    // (The shade is a wall of trees': measured from the foot of the side's first wall taller
    // than a fence, the wall or the one behind it. A fence or a hedge alone throws none: the
    // one face of land before a fence carried the shade as a grey band along its foot.)
    let from_foot = |stations: &[Station], s: usize| {
        let side = stations[s].left;
        let wall = stations
            .iter()
            .find(|o| o.inward == Band::Wall && o.left * side > 0.0)?;
        // (Only the land before the wall: what lies behind it has its own light.)
        if side.abs() > wall.left.abs() + LAND_LEAST {
            return None;
        }
        let trees = [Band::Wall, Band::Back].into_iter().find_map(|band| {
            let (foot, top) = stack_span(stations, side > 0.0, band)?;
            (stations[top].up - stations[foot].up > FENCE_HEIGHT).then_some(stations[foot].left)
        })?;
        Some((trees - side).abs())
    };
    for (r, row) in lit.iter_mut().enumerate() {
        let along = r as f64 * row_length;
        let stations = &sections[r];
        for (s, light) in row.iter_mut().enumerate() {
            let (Some(open), Some(apart)) = (*light, from_foot(stations, s)) else {
                continue;
            };
            if apart >= FOOT_SHADE_REACH {
                continue;
            }
            let shade = drawn_foot(terrain, stations[s].left > 0.0, terrain.later(along))
                .and_then(|shade| eased_light(terrain, stations, s, along, Some(shade)));
            if let Some(shade) = shade {
                *light = Some(foot_shade(shade, open, apart));
            }
        }
    }
    lit
}

/// The light of the land `apart` metres before the foot of a wall, where the foot's is `shade`
/// and the open land's `open`: the foot's shade fading out over `FOOT_SHADE_REACH`.
fn foot_shade(shade: u8, open: u8, apart: f64) -> u8 {
    light_between(shade, open, smooth(apart / FOOT_SHADE_REACH))
}

/// The light a vertex of `curvature` has in the stages' land at `unit` of the way through its
/// distribution: the first stage's and the second's mixed by `later` (0 up to 1); none for a road
/// whose stages' land gave no measure.
fn drawn_light(terrain: &Terrain, curvature: f64, unit: f64, later: f64) -> Option<u8> {
    mixed_light(
        terrain
            .from
            .land
            .light
            .as_ref()
            .map(|m| m.draw(curvature, unit)),
        terrain
            .to
            .land
            .light
            .as_ref()
            .map(|m| m.draw(curvature, unit)),
        later,
    )
}

/// The light `own` drawn for the land's vertex at station `s`, eased from the light of the
/// road's edge strip beside it: the stages light their land beside the road as they light the
/// road's edge, and darken or brighten it away from the road (a forest's floor lies in shade
/// and the snow at its road's side does not), while the measure of a stage's land is of all of
/// it. The land has the edge strip's light where it meets the strip and its own from
/// `EDGE_LIGHT_REACH` metres on.
fn beside_road(terrain: &Terrain, stations: &[Station], s: usize, later: f64, own: u8) -> u8 {
    let left = stations[s].left;
    let (band, side) = if left > 0.0 {
        (Band::EdgeLeft, 0)
    } else {
        (Band::EdgeRight, 1)
    };
    let Some(edge) = (stations.iter())
        .find(|o| o.inward == band)
        .map(|o| o.left.abs())
    else {
        return own;
    };
    // (The strip's light as far towards the side's wall as the station lies.)
    let towards = towards_wall(stations, left);
    let there = |p: &Profile| {
        let slope = edge_slope(p, side).map_or(0.0, |[near, far]| lerp(near, far, towards));
        (f64::from(p.edge[side].light) + slope).clamp(0.0, 255.0)
    };
    let strip = lerp(there(terrain.from), there(terrain.to), later);
    let share = smooth(((left.abs() - edge) / EDGE_LIGHT_REACH).clamp(0.0, 1.0));
    lerp(strip, f64::from(own), share).round().clamp(0.0, 255.0) as u8
}

/// How the light of a stage's road's edge strip on a side (0: the left) differs across it from
/// the strip's own: at its side by the road and at its far side, about the mean of the two.
/// None where the stage gave no rows.
fn edge_slope(profile: &Profile, side: usize) -> Option<[f64; 2]> {
    let place = (profile.road_half + profile.edge_half) / 2.0;
    let lights = (profile.strip).usual_lights(if side == 0 { place } else { -place })?;
    let [right, left] = lights.map(f64::from);
    let mean = (right + left) / 2.0;
    let (near, far) = if side == 0 {
        (right, left)
    } else {
        (left, right)
    };
    Some([near - mean, far - mean])
}

/// How far from the road's side towards the foot of its side's wall a place `left` metres left
/// of the route lies in a row line's section (0 at the road, 1 at the wall's foot): the stages
/// light the ground between the two from the road's light down to the shade at the trees'
/// feet, however wide it is. A side with no wall has the far light from the edge strip's far
/// side on.
fn towards_wall(section: &[Station], left: f64) -> f64 {
    let is_left = left > 0.0;
    let band = if is_left {
        Band::EdgeLeft
    } else {
        Band::EdgeRight
    };
    let Some(strip) = (section.iter())
        .find(|o| o.inward == band)
        .map(|o| o.left.abs())
    else {
        return 1.0;
    };
    let road = (section.iter())
        .filter(|o| (o.left > 0.0) == is_left && o.inward == Band::Road)
        .map(|o| o.left.abs())
        .fold(0.0, f64::max)
        .min(strip);
    let foot = stack_span(section, is_left, Band::Wall)
        .map_or(strip, |(foot, _)| section[foot].left.abs())
        .max(strip);
    if foot - road < LAND_LEAST {
        return 1.0;
    }
    ((left.abs() - road) / (foot - road)).clamp(0.0, 1.0)
}

/// How far from the road's edge strip the land takes its own light, in metres (`beside_road`).
const EDGE_LIGHT_REACH: f64 = 16.0;

/// The light at the foot of the wall on a side, `FOOT_DRAW` of the way through the distribution of
/// the stages' land there (their baked shade): each stage's where it has walls on that side, the
/// open land's where it has none, the two mixed by `later`; none for a road whose stages' land
/// gave no measure.
fn drawn_foot(terrain: &Terrain, left: bool, later: f64) -> Option<u8> {
    let end = |p: &Profile| {
        let foot = p.land.foot[usize::from(!left)]
            .as_ref()
            .map(|m| m.draw(FOOT_DRAW));
        foot.or_else(|| p.land.light.as_ref().map(|m| m.draw(0.0, FOOT_DRAW)))
    };
    mixed_light(end(terrain.from), end(terrain.to), later)
}

/// The lights `a` of the first stage and `b` of the second mixed by `later` (0 up to 1); the one
/// there is where only one is.
fn mixed_light(a: Option<u8>, b: Option<u8>, later: f64) -> Option<u8> {
    match (a, b) {
        (Some(a), Some(b)) => Some(
            lerp(f64::from(a), f64::from(b), later)
                .round()
                .clamp(0.0, 255.0) as u8,
        ),
        (Some(l), None) | (None, Some(l)) => Some(l),
        (None, None) => None,
    }
}

/// `own`, the light the road's rules give the station `s` of the row `along` metres on, eased
/// from the stage's own light beside a join (the stage's land measured at that distance from the
/// route) into it.
fn eased_light(
    terrain: &Terrain,
    stations: &[Station],
    s: usize,
    along: f64,
    own: Option<u8>,
) -> Option<u8> {
    let (end, metres) = if along < terrain.total / 2.0 {
        (terrain.from, along)
    } else {
        (terrain.to, terrain.total - along)
    };
    let left = stations[s].left;
    let stage = end.meeting.sides[usize::from(left < 0.0)].light_at(left.abs());
    match (own, stage) {
        (Some(own), Some(stage)) => {
            let share = smooth(metres / LIGHT_MEET);
            Some(lerp(stage, f64::from(own), share).round().clamp(0.0, 255.0) as u8)
        }
        _ => own,
    }
}

/// The light at the stations of the floor between a wall's foot and a backdrop's (the faces of
/// `lo` and `hi` of the rows `r` and `r + 1`): the stages' own land's at that place across where
/// they gave their rows (`Strip::usual_light`), else the level land's, as the stages' lit land has
/// it (the middle of the distribution at no curvature); eased from the stage's own beside a join,
/// so that the floor is as bright as the land it joins. None where the stages' land gave no
/// measure.
fn floor_light(
    terrain: &Terrain,
    stations: &[Station],
    r: usize,
    s: usize,
    row_length: f64,
) -> Option<u8> {
    let along = r as f64 * row_length;
    let later = terrain.later(along);
    // Where the stages gave their rows, the floor is lit as their own land usually is at that
    // place across (a stage that shades all its land may still light the floor behind a wall
    // of bare trunks).
    let left = stations[s].left;
    let usual = |p: &Profile| p.strip.usual_light(left);
    let own = mixed_light(usual(terrain.from), usual(terrain.to), later)
        .or_else(|| drawn_light(terrain, 0.0, FLOOR_DRAW, later));
    eased_light(terrain, stations, s, along, own)
}

/// Where in the distribution of the land's light at no curvature the floor's light is taken.
const FLOOR_DRAW: f64 = 0.5;

/// The land's light with each vertex eased towards its neighbours' (the weights 4 for itself, 2 for
/// each of the four beside it and 1 for each of the four corners, of those that have land): a
/// vertex drawn dark among lighter ones would lay a wedge of shadow across the faces around it,
/// where the stages' own shading follows the shape of the ground.
fn smoothed(lit: &[Vec<Option<u8>>]) -> Vec<Vec<Option<u8>>> {
    (0..lit.len())
        .map(|r| {
            (0..lit[r].len())
                .map(|s| {
                    let own = lit[r][s]?;
                    let (mut sum, mut weight) = (0.0, 0.0);
                    for dr in -1i32..=1 {
                        for ds in -1i32..=1 {
                            let (r2, s2) = (r as i32 + dr, s as i32 + ds);
                            let near = usize::try_from(r2)
                                .ok()
                                .and_then(|r2| lit.get(r2))
                                .zip(usize::try_from(s2).ok())
                                .and_then(|(row, s2)| row.get(s2).copied().flatten());
                            let Some(near) = near else { continue };
                            let w = match dr.abs() + ds.abs() {
                                0 => LIGHT_SELF,
                                1 => 2.0,
                                _ => 1.0,
                            };
                            sum += w * f64::from(near);
                            weight += w;
                        }
                    }
                    Some(if weight > 0.0 {
                        (sum / weight).round().clamp(0.0, 255.0) as u8
                    } else {
                        own
                    })
                })
                .collect()
        })
        .collect()
}

/// The weight a vertex's own light has in `smoothed`.
const LIGHT_SELF: f64 = 4.0;

/// A length in whole millimetres (a seed's part).
fn millimetres(metres: f64) -> u64 {
    (metres * 1000.0).round() as i64 as u64
}

/// The centre line at `along` metres from its start: between its points, and beyond its end along
/// its last direction.
fn along_line(line: &[CentrePoint], along: f64) -> CentrePoint {
    let last = line[line.len() - 1];
    if along >= last.along {
        let beyond = along - last.along;
        return CentrePoint {
            x: last.x + maths::cos(last.heading) * beyond,
            z: last.z + maths::sin(last.heading) * beyond,
            along,
            heading: last.heading,
        };
    }
    let at = line.partition_point(|p| p.along <= along).saturating_sub(1);
    let (a, b) = (line[at], line[(at + 1).min(line.len() - 1)]);
    let share = if b.along > a.along {
        (along - a.along) / (b.along - a.along)
    } else {
        0.0
    };
    CentrePoint {
        x: a.x + (b.x - a.x) * share,
        z: a.z + (b.z - a.z) * share,
        along,
        heading: a.heading + heading_gap(b.heading, a.heading) * share,
    }
}

/// The band between station `b` and the next: the centre band is road; elsewhere the label of the
/// station further from the centre.
fn band_of(stations: &[Station], b: usize, centre_band: usize) -> Band {
    match b.cmp(&centre_band) {
        std::cmp::Ordering::Equal => Band::Road,
        std::cmp::Ordering::Less => stations[b].inward,
        std::cmp::Ordering::Greater => stations[b + 1].inward,
    }
}

/// The stations a floor lies between, where band `b` of a cross-section is a backdrop's gap: the
/// backdrop's foot and the foot of what stands before it (the last of the land before the wall, or
/// the foot of the backdrop before). Both are at the same height. None when `b` is not a gap's band.
fn floor_between(stations: &[Station], b: usize, centre_band: usize) -> Option<(usize, usize)> {
    let standing = |k: usize| matches!(stations[k].inward, Band::Wall | Band::Back);
    if b > centre_band {
        let gap = b + 1;
        let foot = (centre_band + 1..gap).rev().find(|&k| !standing(k))?;
        Some((foot, gap))
    } else {
        let gap = b;
        let foot = (gap + 1..=centre_band).find(|&k| !standing(k))?;
        Some((gap, foot))
    }
}

/// Whether the floor between the stations `pair` (`floor_between`'s, of band `b`) lies beyond the
/// backdrop's foot: the station of the pair nearer the road is a gap's, not the land before the wall.
fn is_beyond_backdrop(
    stations: &[Station],
    pair: (usize, usize),
    b: usize,
    centre_band: usize,
) -> bool {
    let inner = if b > centre_band { pair.0 } else { pair.1 };
    stations[inner].inward == Band::Gap
}

/// The height of the backdrop's lowest row on a side at a cross-section (0 where it has none):
/// from its foot to its top.
fn back_height(stations: &[Station], left: bool) -> f64 {
    let back = stations
        .iter()
        .filter(|s| s.inward == Band::Back && s.row == 0 && (s.left > 0.0) == left);
    let Some(top) = back.map(|s| s.up).reduce(f64::max) else {
        return 0.0;
    };
    let foot = stations
        .iter()
        .filter(|s| s.inward == Band::Gap && (s.left > 0.0) == left)
        .map(|s| s.up)
        .reduce(f64::min)
        .unwrap_or(top);
    top - foot
}

/// The cross-section's height above the road at `left` metres, between its stations.
fn height_between(stations: &[Station], left: f64) -> f64 {
    for w in stations.windows(2) {
        let (a, b) = (w[0], w[1]);
        if a.left <= left && left <= b.left && (b.left - a.left).abs() > 1e-9 {
            return a.up + (b.up - a.up) * (left - a.left) / (b.left - a.left);
        }
    }
    stations
        .iter()
        .min_by(|a, b| {
            (a.left - left)
                .abs()
                .partial_cmp(&(b.left - left).abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map_or(0.0, |s| s.up)
}

#[cfg(test)]
mod tests {
    /// No corrections.
    static NO_FIXES: Fixes = Fixes {
        ground: Vec::new(),
        walls: Vec::new(),
        lights: Vec::new(),
        starts: Vec::new(),
    };

    use super::*;
    use crate::course::{dword, tests::straight};
    use crate::profile::{Barrier, Dense, End, SideLand, TWO_SIDED, measure};
    use crate::roadside::{Cell, Item, Roadside};
    use crate::sides::Hills;

    #[test]
    fn a_dark_vertex_among_light_ones_is_eased_and_a_place_with_no_land_stays_none() {
        let mut lit = vec![vec![Some(200u8); 5]; 5];
        lit[2][2] = Some(0);
        lit[0][0] = None;
        let eased = smoothed(&lit);
        let centre = eased[2][2].unwrap();
        assert!(centre > 100 && centre < 200, "{centre}");
        assert_eq!(eased[0][0], None);
        assert_eq!(eased[4][4], Some(200));
        // Even light stays as it is.
        let even = vec![vec![Some(90u8); 3]; 3];
        assert_eq!(smoothed(&even), even);
    }

    fn is_ground_face(f: &[u8; FACE]) -> bool {
        crate::course::is_ground(f)
    }

    fn place(x: f64, z: f64, y: f64, heading_deg: f64) -> Place {
        Place {
            x,
            z,
            y,
            heading: heading_deg.to_radians(),
        }
    }

    /// A profile with a wall 12 m out and 8 m tall, land rising 0.1 m for each metre beyond the
    /// ground, and a stage's land at the join that rises 0.5 m + 0.05 m a metre.
    fn shaped(wall_total: f64) -> Profile {
        let mut p = Profile::plain(3);
        p.ground_half = 6.0;
        p.wall = Some(p.terrain);
        p.wall_left = 12.0;
        p.wall_height = 4.0;
        p.wall_total = wall_total;
        p.shoulder = vec![(1.0, 0.1), (3.0, 0.3), (5.0, 0.5)];
        p.ripple = 0.5;
        let up: Vec<Option<f64>> = (0..=160).map(|m| Some(0.5 + 0.05 * f64::from(m))).collect();
        p.meeting.sides = [
            SideLand {
                up: up.clone(),
                beyond: Vec::new(),
                light: Vec::new(),
                wall: Some(Barrier {
                    distance: 20.0,
                    height: 6.0,
                    face: 6.0,
                    foot: 0.0,
                    style: p.terrain,
                    kept: 0.0,
                    short: 0.0,
                }),
                far: None,
            },
            SideLand {
                up,
                beyond: Vec::new(),
                light: Vec::new(),
                wall: None,
                far: None,
            },
        ];
        p
    }

    fn widths() -> Widths {
        Widths {
            road: 4.0,
            edge: 4.0,
            ground: 6.0,
        }
    }

    #[test]
    fn the_edge_strip_begins_as_the_stages_face_beside_its_road_up_a_bank_to_its_fence() {
        use super::super::strip::{Cell, Ground, Strip};
        // The stage's last row: its road to 4 m, then on the left one face up a bank to the
        // foot of a fence 9 m out, 1.5 m over the road; on the right a kerb's face to 5 m.
        let mut a = shaped(8.0);
        let cell = |across, ground| Cell {
            across,
            ground,
            driven: true,
            style: a.terrain,
        };
        let row = vec![
            cell((-5.0, -4.0), Ground::Edge),
            cell((-4.0, 4.0), Ground::Road),
            cell((4.0, 9.0), Ground::Land),
        ];
        a.strip = Strip::of_rows(vec![row.clone(); 3]).with_end_row(row.clone());
        a.join_road_half = 4.0;
        a.meeting.sides[0].up = (0..=160)
            .map(|m| Some((0.3 * (f64::from(m) - 4.0)).clamp(0.0, 1.5)))
            .collect();
        a.meeting.sides[0].wall = Some(Barrier {
            distance: 9.0,
            height: 1.4,
            face: 1.4,
            foot: 1.5,
            style: a.terrain,
            kept: 0.0,
            short: 0.0,
        });
        let b = shaped(8.0);
        let terrain = Terrain::new(&a, &b, 2000.0, 7, [None; 2], &NO_FIXES);
        let widths = Widths {
            road: 4.0,
            edge: 6.0,
            ground: 7.0,
        };
        let at = |along: f64, left: bool| terrain.side(&widths, along, 0, left);
        let edge = |side: &[Station]| {
            *(side.iter())
                .find(|s| matches!(s.inward, Band::EdgeLeft | Band::EdgeRight))
                .unwrap()
        };
        // At the join the strip is the stage's one face: from the road up to the fence's foot,
        // with no land left between it and the fence.
        let join = at(0.0, true);
        let strip = edge(&join);
        assert!((strip.left - 9.0).abs() < 1e-9, "{strip:?}");
        assert!((strip.up - 1.5).abs() < 0.31, "{strip:?}");
        let foot = join.iter().find(|s| s.inward == Band::Wall).unwrap().left;
        assert!((foot - 9.0).abs() < 1e-9, "{foot}");
        assert!(
            join.iter()
                .filter(|s| s.inward == Band::Verge)
                .all(|s| (s.left - 9.0).abs() < 1e-9)
        );
        // On the right it is the kerb's face, a metre wide.
        assert!((edge(&at(0.0, false)).left + 5.0).abs() < 1e-9);
        // Past the meeting it is the road's own strip, level with the road.
        let own = edge(&at(400.0, true));
        assert!((own.left - 6.0).abs() < 1e-9 && own.up == 0.0, "{own:?}");
        // A last row unlike the stage's usual rows (a bank where they have a kerb) is not
        // gone on from: the strip is laid in the rows' pictures.
        let mut odd = a.clone();
        let kerb = vec![
            cell((-5.0, -4.0), Ground::Edge),
            cell((-4.0, 4.0), Ground::Road),
            cell((4.0, 5.0), Ground::Edge),
        ];
        odd.strip = Strip::of_rows(vec![kerb; 3]).with_end_row(row);
        let terrain = Terrain::new(&odd, &b, 2000.0, 7, [None; 2], &NO_FIXES);
        assert_eq!(edge(&terrain.side(&widths, 0.0, 0, true)).up, 0.0);
        // A stage that gives no such face has the strip as before: level, as wide as the
        // stage's level ground.
        let plain = Terrain::new(&b, &b, 2000.0, 7, [None; 2], &NO_FIXES);
        assert_eq!(edge(&plain.side(&widths, 0.0, 0, true)).up, 0.0);
    }

    #[test]
    fn the_ground_meets_the_stages_own_and_eases_into_the_roads() {
        let (a, b) = (shaped(8.0), shaped(8.0));
        let terrain = Terrain::new(&a, &b, 2000.0, 7, [None; 2], &NO_FIXES);
        let at = |along: f64, left: bool| terrain.side(&widths(), along, 0, left);
        // At the join the stations before the stage's wall are at the stage's own heights and its
        // wall is the stage's own: 20 m out, 6 m tall.
        let join = at(0.0, true);
        for st in join
            .iter()
            .filter(|s| s.inward == Band::Verge && s.left < 19.0 && s.left > 6.0)
        {
            assert!((st.up - (0.5 + 0.05 * st.left)).abs() < 1e-9, "{st:?}");
        }
        let walls: Vec<&Station> = join.iter().filter(|s| s.inward == Band::Wall).collect();
        assert!(walls.iter().all(|s| (s.left - 20.0).abs() < 1e-9));
        let foot = join.iter().find(|s| s.left == 20.0).unwrap().up;
        assert!((walls.last().unwrap().up - foot - 6.0).abs() < 1e-9);
        // The right side has no wall there: the land still ends in the least wall.
        let right = at(0.0, false);
        let top = right.iter().rfind(|s| s.inward == Band::Wall).unwrap();
        let foot = right
            .iter()
            .find(|s| s.left == top.left && s.inward == Band::Verge);
        assert!((top.up - foot.unwrap().up - LEAST_WALL).abs() < 1e-9);
        // Beyond the easing the road is its own: the wall is 8 m, and the stage's land counts no more.
        let own = at(MEET, true);
        let wall = own.iter().rfind(|s| s.inward == Band::Wall).unwrap();
        let foot = own
            .iter()
            .find(|s| s.left == wall.left && s.inward == Band::Verge);
        assert!((wall.up - foot.unwrap().up - 8.0).abs() < 1e-9);
        // The road and the verge stay level with the road; the road is one face across.
        for st in join.iter().filter(|s| s.left <= widths().ground) {
            assert_eq!(st.up, 0.0);
        }
        let across = terrain.cross_section(&widths(), 500.0, 0);
        let on_road: Vec<f64> = across
            .iter()
            .filter(|s| s.inward == Band::Road)
            .map(|s| s.left)
            .collect();
        assert_eq!(on_road, [-4.0, 4.0], "no strips inside the road's edges");
    }

    #[test]
    fn neighbouring_columns_of_a_wall_alternate_and_the_pattern_continues() {
        let alt = |texture: u8| Alternate {
            texture,
            second: 0,
            share: 0.3,
        };
        // A trunk row with one alternate besides its own: the columns go own, alternate, own ...
        let rows = vec![vec![alt(51)], vec![alt(45)], vec![]];
        let trunks: Vec<Option<u8>> = (0..8)
            .map(|c| wall_alternate(&rows, 0, c).map(|a| a.texture))
            .collect();
        for pair in trunks.windows(2) {
            assert_ne!(pair[0], pair[1]);
        }
        assert_eq!(trunks[0], None);
        assert_eq!(trunks[1], Some(51));
        assert_eq!(trunks[2], None);
        // A column's crown follows its trunk; a row with no alternates keeps its own style.
        for (c, trunk) in trunks.iter().enumerate() {
            let crown = wall_alternate(&rows, 1, c).map(|a| a.texture);
            assert_eq!(crown.is_some(), trunk.is_some());
            assert_eq!(wall_alternate(&rows, 2, c), None);
        }
        // With more alternates the columns go round all of them, each as often as the others.
        let rows = vec![vec![alt(51), alt(52)], vec![alt(45)]];
        let picked: Vec<Option<u8>> = (0..6)
            .map(|c| wall_alternate(&rows, 0, c).map(|a| a.texture))
            .collect();
        assert_eq!(picked, [None, Some(51), Some(52), None, Some(51), Some(52)]);
        assert_eq!(wall_alternate(&rows, 1, 2), None);
        // A wall with no alternates has only its own picture.
        assert_eq!(wall_alternate(&[vec![]], 0, 3), None);
    }

    #[test]
    fn a_crown_only_one_end_has_is_whole_for_that_ends_half_and_none_after() {
        let mut crowned = shaped(8.0);
        crowned.crown = vec![(crowned.terrain, 3.0)];
        let plain = shaped(8.0);
        let terrain = Terrain::new(&crowned, &plain, 2000.0, 7, [None; 2], &NO_FIXES);
        let crown = |along: f64| {
            let wall: Vec<f64> = terrain
                .side(&widths(), along, 0, true)
                .iter()
                .filter(|s| s.inward == Band::Wall)
                .map(|s| s.up)
                .collect();
            wall[1] - wall[0]
        };
        // The crown keeps its height until the middle of the road, where it is gone, not shrunk.
        assert!((crown(600.0) - 3.0).abs() < 1e-9, "{}", crown(600.0));
        assert!(crown(1400.0).abs() < 1e-9, "{}", crown(1400.0));
    }

    #[test]
    fn a_fence_the_stage_ends_in_runs_on_and_angles_out_to_close_on_the_roads_wall() {
        let mut fenced = shaped(8.0);
        let mut style = fenced.terrain;
        style.texture = 99;
        fenced.meeting.sides[0].wall = Some(Barrier {
            distance: 6.0,
            height: 1.5,
            face: 1.5,
            foot: 0.0,
            style,
            kept: 0.0,
            short: 0.0,
        });
        let other = shaped(8.0);
        let terrain = Terrain::new(&fenced, &other, 2000.0, 7, [None; 2], &NO_FIXES);
        let at = |along: f64| terrain.side(&widths(), along, 0, true);
        let walls = |along: f64| -> Vec<Station> {
            at(along)
                .into_iter()
                .filter(|s| s.inward == Band::Wall)
                .collect()
        };
        // At the join the fence stands where the stage has it, as tall as the stage's, in its style,
        // with the ground ending at it and no crown over it.
        let join = walls(0.0);
        assert!(
            join.iter()
                .all(|s| (s.left - 6.0).abs() < 1e-9 && s.fence.is_some())
        );
        assert!(join.iter().all(|s| s.fence.unwrap().texture == 99));
        let foot = at(0.0)
            .iter()
            .find(|s| s.left == 6.0 && s.inward == Band::Verge)
            .unwrap()
            .up;
        assert!((join.last().unwrap().up - foot - 1.5).abs() < 1e-9);
        let own_wall = 12.0;
        // Further on it angles out towards the road's wall, in the same style.
        let funnel = FUNNEL_SLOPE * (own_wall - 6.0);
        let mid = walls(funnel / 2.0);
        assert!(
            mid[0].left > 6.5 && mid[0].left < own_wall - 0.5,
            "{}",
            mid[0].left
        );
        assert!(mid.iter().all(|s| s.fence.is_some()));
        // Where it has closed on the wall the style is the wall's, which grows from the fence's
        // height to its own.
        let closed = walls(funnel);
        assert!((closed[0].left - own_wall).abs() < 1e-6);
        assert!(closed.iter().all(|s| s.fence.is_none()));
        let later = walls(funnel + MEET);
        let foot = at(funnel + MEET)
            .iter()
            .find(|s| s.left == later[0].left && s.inward == Band::Verge)
            .unwrap()
            .up;
        assert!((later.last().unwrap().up - foot - 8.0).abs() < 1e-9);
    }

    #[test]
    fn a_fence_and_the_tree_wall_it_closes_on_each_keep_their_own_height() {
        let mut from = walled(31);
        let mut fence = from.terrain;
        fence.texture = 99;
        fence.template[1] = 99;
        for side in &mut from.meeting.sides {
            side.up = vec![Some(0.0); 161];
            side.wall = Some(Barrier {
                distance: 7.0,
                height: 2.5,
                face: 2.5,
                foot: 0.0,
                style: fence,
                kept: 0.0,
                short: 0.0,
            });
        }
        let to = walled(31);
        let (image, at) = built(&from, &to, false);
        // The heights of a face's two upright edges, the one nearer the road's start first.
        let edges = |f: &[[f64; 3]; 4]| -> [(f64, f64); 2] {
            let mut by_x: Vec<[f64; 3]> = f.to_vec();
            by_x.sort_by(|a, b| a[0].total_cmp(&b[0]));
            let edge = |c: &[[f64; 3]]| {
                let (low, high) = c
                    .iter()
                    .fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p[1]), h.max(p[1])));
                (c[0][0], high - low)
            };
            [edge(&by_x[..2]), edge(&by_x[2..])]
        };
        // Tree wall (not backdrop) faces on the left, near the join.
        let walls: Vec<_> = faces_of(&image, at, 31)
            .into_iter()
            .filter(|f| f.iter().all(|c| c[2] > 0.0 && c[2] < 20.0 && c[0] < 700.0))
            .collect();
        let fences: Vec<_> = faces_of(&image, at, 99)
            .into_iter()
            .filter(|f| f.iter().all(|c| c[2] > 0.0 && c[0] < 700.0))
            .collect();
        assert!(!walls.is_empty() && !fences.is_empty());
        // The fence never rises above its own height.
        for f in &fences {
            for (_, height) in edges(f) {
                assert!(height < 3.0, "a fence {height} m tall");
            }
        }
        // The tree wall starts upright at its full height, where the fence ends.
        let first = walls
            .iter()
            .min_by(|a, b| edges(a)[0].0.total_cmp(&edges(b)[0].0))
            .unwrap();
        let [start, end] = edges(first);
        assert!(start.1 > 7.0 && end.1 > 7.0, "{start:?} {end:?}");
        // And no face of the wall stands between two very different heights.
        for f in &walls {
            let [a, b] = edges(f);
            assert!((a.1 - b.1).abs() < 1.0, "{a:?} {b:?}");
        }
    }

    #[test]
    fn the_backdrop_behind_a_fence_keeps_its_crown() {
        let mut from = walled(31);
        let mut crown = from.terrain;
        crown.texture = 77;
        crown.template[1] = 77;
        from.crown = vec![(crown, 3.0)];
        let mut fence = from.terrain;
        fence.texture = 99;
        fence.template[1] = 99;
        for side in &mut from.meeting.sides {
            side.up = vec![Some(0.0); 161];
            side.wall = Some(Barrier {
                distance: 7.0,
                height: 2.5,
                face: 2.5,
                foot: 0.0,
                style: fence,
                kept: 0.0,
                short: 0.0,
            });
        }
        from.wall_total = 14.0;
        let mut to = walled(31);
        to.wall_total = 14.0;
        let (image, at) = built(&from, &to, false);
        let crowns: Vec<_> = faces_of(&image, at, 77)
            .into_iter()
            // Beside the join, where the fence stands and no crown of the wall's own does: what
            // crowns stand there are the backdrop's.
            .filter(|f| f.iter().all(|c| c[0] < 472.0 + 2.0 * ROW))
            .collect();
        assert!(
            !crowns.is_empty(),
            "no crown over the backdrop beside a fence"
        );
        for f in &crowns {
            let top = f.iter().fold(f64::MIN, |h, c| h.max(c[1]));
            let low = f.iter().fold(f64::MAX, |h, c| h.min(c[1]));
            assert!(top - low > 1.0, "a crown {} m tall", top - low);
        }
    }

    #[test]
    fn a_fence_on_either_side_is_laid_in_the_fences_own_picture_and_the_tree_wall_behind_it_stays()
    {
        let mut from = walled(31);
        let mut fence = from.terrain;
        fence.texture = 99;
        fence.template[1] = 99;
        let tall = from.terrain;
        for side in &mut from.meeting.sides {
            side.up = vec![Some(0.0); 161];
            side.wall = Some(Barrier {
                distance: 7.0,
                height: 2.5,
                face: 2.5,
                foot: 0.0,
                style: fence,
                kept: 0.0,
                short: 0.0,
            });
            side.far = Some(Barrier {
                distance: 30.0,
                height: 14.0,
                face: 14.0,
                foot: 0.0,
                style: tall,
                kept: 0.0,
                short: 0.0,
            });
        }
        let to = walled(32);
        let (image, at) = built(&from, &to, false);
        for sign in [1.0, -1.0] {
            // The fence's faces stand beside the road's first stretch on this side, at about its
            // distance and height.
            let fences: Vec<_> = faces_of(&image, at, 99)
                .into_iter()
                .filter(|f| f.iter().all(|c| c[2] * sign > 0.0 && c[0] < 520.0))
                .collect();
            assert!(!fences.is_empty(), "no fence on the side {sign}");
            // The tree wall behind it: as tall as the stage's at the join, far out.
            let tall: Vec<_> = faces_of(&image, at, 31)
                .into_iter()
                .filter(|f| f.iter().all(|c| c[2] * sign > 20.0 && c[0] < 500.0))
                .collect();
            let top = tall
                .iter()
                .flat_map(|f| f.iter().map(|c| c[1]))
                .fold(f64::MIN, f64::max);
            assert!(top > 50.0 + 10.0, "the tree wall behind is {top}");
        }
    }

    #[test]
    fn the_road_leaves_and_arrives_with_the_grade_of_its_stages_easing_to_the_level() {
        let grade = |g: [f64; 2], along: f64| {
            let h = |a: f64| road_height(100.0, 100.0, g, a, 1000.0);
            (h(along + 0.5) - h(along - 0.5)) / 1.0
        };
        // Leaving a 10 % climb: it begins with the climb's grade and is level beyond the run-out.
        assert!((grade([0.1, 0.0], 0.6) - 0.1).abs() < 0.01);
        assert!(grade([0.1, 0.0], GRADE_EASE + 5.0).abs() < 0.01);
        // Arriving on a descent: it ends with the descent's grade.
        assert!((grade([0.0, -0.08], 999.4) + 0.08).abs() < 0.01);
        // The ends' heights are the stages' own, and no bend is tighter than the run-out gives.
        assert_eq!(road_height(100.0, 120.0, [0.1, -0.1], 0.0, 1000.0), 100.0);
        assert!((road_height(100.0, 120.0, [0.1, -0.1], 1000.0, 1000.0) - 120.0).abs() < 1e-9);
        let (a, b, c) = (
            grade([0.1, 0.0], 5.0),
            grade([0.1, 0.0], 10.0),
            grade([0.1, 0.0], 15.0),
        );
        assert!(a > b && b > c, "{a} {b} {c}");
    }

    #[test]
    fn the_land_between_the_ground_and_the_wall_is_one_face_until_it_is_much_wider_than_the_stages()
    {
        let mut far = shaped(8.0);
        far.wall_left = 30.0;
        let mut near = shaped(8.0);
        near.wall_left = 9.0;
        // The road runs from a wide shoulder to a narrow one: the stations are as many all along.
        let terrain = Terrain::new(&far, &near, 2000.0, 7, [None; 2], &NO_FIXES);
        let counts: Vec<usize> = [0.0, 500.0, 1000.0, 1500.0, 2000.0]
            .iter()
            .map(|&x| terrain.cross_section(&widths(), x, 0).len())
            .collect();
        assert!(counts.iter().all(|&n| n == counts[0]), "{counts:?}");
        // The land's faces are none wider than twice a stage's, however wide the shoulder is, and the
        // wall's foot is the last of its stations; where the shoulder is narrow the faces are
        // narrower, or the stations meet.
        let lefts = |x: f64| -> Vec<f64> {
            terrain
                .side(&widths(), x, 0, true)
                .iter()
                .filter(|s| s.inward == Band::Verge)
                .map(|s| s.left)
                .collect()
        };
        let wide = lefts(200.0);
        let faces: Vec<f64> = wide.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(
            faces
                .iter()
                .all(|&w| w <= SHOULDER_FACES_WIDE * LAND_FACE + 1e-9),
            "{wide:?}"
        );
        assert!(
            faces.iter().filter(|&&w| w > LAND_LEAST).count() >= 2,
            "{wide:?}"
        );
        assert!(wide.windows(2).all(|w| w[1] >= w[0]), "{wide:?}");
        let narrow = lefts(1900.0);
        assert_eq!(narrow.len(), wide.len());
        assert!(narrow.last() < wide.last(), "{narrow:?} {wide:?}");
        // A shoulder no wider than a face of the stages' is one face across: the shade's
        // station lies at the foot.
        let single: Vec<f64> = narrow.windows(2).map(|w| w[1] - w[0]).collect();
        assert_eq!(
            single.iter().filter(|&&w| w > LAND_LEAST).count(),
            1,
            "{narrow:?}"
        );
        // The last face of a wide shoulder ends in the stretch the wall's shade reaches.
        let last = faces.iter().rev().find(|&&w| w > LAND_LEAST).unwrap();
        assert!((last - FOOT_SHADE_REACH).abs() < 1e-9, "{wide:?}");
    }

    #[test]
    fn a_road_between_stages_without_walls_still_ends_its_land_in_a_wall() {
        let mut a = shaped(8.0);
        a.wall = None;
        a.wall_total = 0.0;
        a.meeting.sides[0].wall = None;
        let terrain = Terrain::new(&a, &a, 2000.0, 7, [None; 2], &NO_FIXES);
        for along in [0.0, 500.0, 1000.0, 2000.0] {
            for left in [true, false] {
                let side = terrain.side(&widths(), along, 0, left);
                let top = side.iter().rfind(|s| s.inward == Band::Wall).unwrap();
                let foot = side.iter().rfind(|s| s.inward == Band::Verge).unwrap();
                assert!(
                    (top.up - foot.up - LEAST_WALL).abs() < 1e-9,
                    "{along} {left}"
                );
            }
        }
        assert!(wall_style(&a, &a, 0).is_some_and(|s| s.kind == 0));
    }

    #[test]
    fn a_taller_wall_stretches_its_first_row_and_keeps_the_crown() {
        let rises = row_rises(&[6.0, 2.0, 1.0], 20.0);
        assert_eq!(rises, [17.0, 2.0, 1.0]);
        // Lower than the crown and half the first row allow: all rows scaled together.
        let rises = row_rises(&[6.0, 2.0, 1.0], 4.0);
        assert!((rises.iter().sum::<f64>() - 4.0).abs() < 1e-9);
        assert!((rises[0] / rises[1] - 3.0).abs() < 1e-9);
        // The wall as tall as its stack is the stack, and a wall of one row is as tall as asked.
        assert_eq!(row_rises(&[6.0, 4.0], 10.0), [6.0, 4.0]);
        assert_eq!(row_rises(&[6.0], 9.0), [9.0]);
        assert_eq!(row_rises(&[0.0, 0.0], 5.0), [5.0, 0.0]);
    }

    #[test]
    fn a_wall_is_stacked_of_the_stages_rows_scaled_to_its_height() {
        let mut a = shaped(10.0);
        a.wall_height = 6.0;
        a.crown = vec![(a.terrain, 4.0)];
        let b = a.clone();
        let terrain = Terrain::new(&a, &b, 2000.0, 7, [None; 2], &NO_FIXES);
        assert_eq!(terrain.wall_rows, 2);
        let own = terrain.side(&widths(), 1000.0, 0, false);
        let wall: Vec<&Station> = own.iter().filter(|s| s.inward == Band::Wall).collect();
        assert_eq!(wall.iter().map(|s| s.row).collect::<Vec<_>>(), [0, 1]);
        let foot = own
            .iter()
            .find(|s| s.left == wall[0].left && s.inward == Band::Verge)
            .unwrap();
        assert!((wall[0].up - foot.up - 6.0).abs() < 1e-9);
        assert!((wall[1].up - foot.up - 10.0).abs() < 1e-9);
        // A road whose second stage has a lower wall of one row has a row that is gone there.
        let mut c = shaped(6.0);
        c.wall_height = 6.0;
        let terrain = Terrain::new(&a, &c, 2000.0, 7, [None; 2], &NO_FIXES);
        let end = terrain.side(&widths(), 1990.0, 0, false);
        let rows: Vec<&Station> = end.iter().filter(|s| s.inward == Band::Wall).collect();
        assert!((rows[1].up - rows[0].up).abs() < 1e-9, "{rows:?}");
    }

    #[test]
    fn the_land_is_lumpy_by_the_roughness_measured_and_smooth_without() {
        let (mut a, mut b) = (shaped(8.0), shaped(8.0));
        (a.wall_left, b.wall_left) = (40.0, 40.0);
        let heights = |t: &Terrain| -> Vec<f64> {
            (0..60)
                .flat_map(|row| {
                    let along = 400.0 + 8.0 * row as f64;
                    t.side(&widths(), along, row, true)
                        .into_iter()
                        .filter(|s| s.inward == Band::Verge && s.left > 10.0)
                        .map(|s| s.up)
                        .collect::<Vec<_>>()
                })
                .collect()
        };
        // The same row's station keeps its lump, whoever asks.
        let smooth_land = Terrain::new(&a, &b, 2000.0, 7, [None; 2], &NO_FIXES);
        let plain_up = heights(&smooth_land);
        (a.land.roughness, b.land.roughness) = (Some(0.5), Some(0.5));
        let lumpy = Terrain::new(&a, &b, 2000.0, 7, [None; 2], &NO_FIXES);
        let lumpy_up = heights(&lumpy);
        assert_eq!(lumpy_up, heights(&lumpy));
        // The lumps are the neighbouring rows' difference: independent between rows.
        let step = |v: &[f64]| -> f64 {
            let d: Vec<f64> = v.windows(2).map(|w| w[1] - w[0]).collect();
            (d.iter().map(|x| x * x).sum::<f64>() / d.len() as f64).sqrt()
        };
        assert!(
            step(&lumpy_up) > 2.0 * step(&plain_up),
            "{} {}",
            step(&lumpy_up),
            step(&plain_up)
        );
    }

    #[test]
    fn the_land_has_hills_as_tall_as_the_stages_measured_that_rise_gently_from_the_edge() {
        let (mut a, mut b) = (shaped(8.0), shaped(8.0));
        (a.wall_left, b.wall_left) = (40.0, 40.0);
        let wave: Vec<Option<f64>> = (0..400)
            .map(|k| Some(2.0 * maths::sin(std::f64::consts::TAU * 8.0 * k as f64 / 240.0)))
            .collect();
        let measured = Hills::measure(&[(4.0, vec![wave.clone()]), (10.0, vec![wave])]);
        let rows = |t: &Terrain, edge_only: bool| -> Vec<f64> {
            (0..120)
                .map(|row| {
                    let side = t.side(&widths(), 400.0 + 8.0 * row as f64, row, true);
                    let verge: Vec<&Station> =
                        side.iter().filter(|s| s.inward == Band::Verge).collect();
                    if edge_only {
                        verge.first().unwrap().up
                    } else {
                        verge.last().unwrap().up
                    }
                })
                .collect()
        };
        let plain = Terrain::new(&a, &b, 2000.0, 7, [None; 2], &NO_FIXES);
        let (mut c, mut d) = (a.clone(), b.clone());
        (c.hills, d.hills) = (measured.beyond(|_| 0.0), measured.beyond(|_| 0.0));
        let hilly = Terrain::new(&c, &d, 2000.0, 7, [None; 2], &NO_FIXES);
        let spread = |v: &[f64]| -> f64 {
            let mean = v.iter().sum::<f64>() / v.len() as f64;
            (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / v.len() as f64).sqrt()
        };
        let (flat_far, hilly_far) = (rows(&plain, false), rows(&hilly, false));
        assert!(
            spread(&hilly_far) > spread(&flat_far) + 0.8,
            "{} {}",
            spread(&hilly_far),
            spread(&flat_far)
        );
        // The hills are long: neighbouring rows (8 m) differ by little.
        let step = hilly_far
            .windows(2)
            .zip(flat_far.windows(2))
            .map(|(h, f)| ((h[1] - h[0]) - (f[1] - f[0])).abs())
            .fold(0.0, f64::max);
        assert!(step < 0.8, "{step}");
        // The same every time, and the first station beside the ground's edge keeps the road's level
        // closely (the hills rise with the distance).
        assert_eq!(hilly_far, rows(&hilly, false));
        let near_hilly = rows(&hilly, true);
        let near_flat = rows(&plain, true);
        let most = near_hilly
            .iter()
            .zip(&near_flat)
            .map(|(h, f)| (h - f).abs())
            .fold(0.0, f64::max);
        assert!(most < 1.0, "{most}");
    }

    #[test]
    fn the_wall_wanders_in_distance_and_height_and_has_a_ragged_top() {
        let (mut a, mut b) = (shaped(8.0), shaped(8.0));
        let wall_at = |t: &Terrain, row: usize| -> (f64, f64) {
            let along = 400.0 + 8.0 * row as f64;
            let side = t.side(&widths(), along, row, false);
            let top = side.iter().rfind(|s| s.inward == Band::Wall).unwrap();
            let foot = side
                .iter()
                .find(|s| s.left == top.left && s.inward == Band::Verge)
                .unwrap();
            (top.left.abs(), top.up - foot.up)
        };
        let still = Terrain::new(&a, &b, 2000.0, 7, [None; 2], &NO_FIXES);
        for row in 0..30 {
            let (left, tall) = wall_at(&still, row);
            assert!((left - 12.0).abs() < 1e-9 && (tall - 8.0).abs() < 1e-9);
        }
        let wander = crate::sides::Wander {
            distance: Spread { down: 3.0, up: 3.0 },
            distance_scale: 60.0,
            height: Spread { down: 2.0, up: 2.0 },
            height_scale: 100.0,
            jitter: 0.3,
        };
        (a.wander, b.wander) = (wander, wander);
        let moving = Terrain::new(&a, &b, 2000.0, 7, [None; 2], &NO_FIXES);
        let walls: Vec<(f64, f64)> = (0..60).map(|row| wall_at(&moving, row)).collect();
        let range = |f: fn(&(f64, f64)) -> f64| {
            let v: Vec<f64> = walls.iter().map(f).collect();
            v.iter().cloned().fold(f64::MIN, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min)
        };
        assert!(range(|w| w.0) > 2.0, "{}", range(|w| w.0));
        assert!(range(|w| w.1) > 1.5, "{}", range(|w| w.1));
        // Never nearer than the land's least, never lower than the least wall.
        assert!(
            walls
                .iter()
                .all(|w| w.0 >= widths().ground + LEAST_LAND + 0.5 && w.1 >= LEAST_WALL)
        );
        // The top is ragged: the next row's height is not just the wander's slow change.
        let again: Vec<(f64, f64)> = (0..60).map(|row| wall_at(&moving, row)).collect();
        assert_eq!(walls, again);
    }

    #[test]
    fn a_walls_face_keeps_its_templates_light_and_land_corners_take_theirs() {
        let mut style = walled(31).wall.unwrap();
        style.template[0x14..0x18].copy_from_slice(&[10, 20, 30, 40]);
        let kept = face(&style, false, [[0, 1], [2, 3]], Lit::Kept);
        assert_eq!(kept[0x14..0x18], [10, 20, 30, 40]);
        let flat = face(&style, false, [[0, 1], [2, 3]], Lit::Flat);
        assert!(flat[0x14..0x18].iter().all(|&l| l == style.light));
        // Corner k sits at the quad place the style's pattern gives it.
        style.pattern = 0b01_00_11_10;
        let lit = face(
            &style,
            true,
            [[0, 1], [2, 3]],
            Lit::Vertices([[1, 2], [3, 4]]),
        );
        assert_eq!(lit[0x14..0x18], [2, 4, 1, 3]);
    }

    #[test]
    fn the_land_ripples_of_its_own_on_each_side_and_the_same_every_time() {
        let (a, b) = (shaped(8.0), shaped(8.0));
        let one = Terrain::new(&a, &b, 2000.0, 7, [None; 2], &NO_FIXES);
        let again = Terrain::new(&a, &b, 2000.0, 7, [None; 2], &NO_FIXES);
        let other = Terrain::new(&a, &b, 2000.0, 8, [None; 2], &NO_FIXES);
        let rise = |t: &Terrain, along: f64, left: bool| {
            t.side(&widths(), along, 0, left)
                .iter()
                .rfind(|s| s.inward == Band::Verge)
                .map(|s| s.up)
                .unwrap()
        };
        let spots: Vec<f64> = (0..20).map(|k| 400.0 + 30.0 * f64::from(k)).collect();
        let left: Vec<f64> = spots.iter().map(|&x| rise(&one, x, true)).collect();
        let right: Vec<f64> = spots.iter().map(|&x| rise(&one, x, false)).collect();
        assert_eq!(
            left,
            spots
                .iter()
                .map(|&x| rise(&again, x, true))
                .collect::<Vec<_>>()
        );
        assert_ne!(left, right);
        assert_ne!(
            left,
            spots
                .iter()
                .map(|&x| rise(&other, x, true))
                .collect::<Vec<_>>()
        );
        // It is a few tenths of a metre, not a wall.
        let spread = left.iter().cloned().fold(f64::MIN, f64::max)
            - left.iter().cloned().fold(f64::MAX, f64::min);
        assert!((0.1..3.0).contains(&spread), "{spread}");
        // The cross-section has as many stations at one place as at another.
        let n = one.cross_section(&widths(), 100.0, 0).len();
        assert!(
            spots
                .iter()
                .all(|&x| one.cross_section(&widths(), x, 0).len() == n)
        );
    }

    #[test]
    fn a_face_has_its_corners_in_the_stages_order() {
        let mut style = measure(
            &straight(60, 0, 0),
            &straight(60, 0, 0).chain().unwrap(),
            End::Start,
            &Default::default(),
        )
        .road;
        style.pattern = 0b01_00_11_10;
        let f = face(&style, true, [[10, 11], [20, 21]], Lit::Flat);
        let at = |k: usize| dword(&f, 4 + 4 * k);
        // Along first from the high side across: corners (0,1), (1,1), (0,0), (1,0).
        assert_eq!([at(0), at(1), at(2), at(3)], [11, 21, 10, 20]);
    }

    #[test]
    fn a_centre_line_runs_between_its_ends() {
        let line = centre_line(
            place(0.0, 0.0, 0.0, 0.0),
            place(2400.0, 300.0, 0.0, 20.0),
            4.0,
        )
        .unwrap();
        let (first, last) = (line[0], line[line.len() - 1]);
        assert_eq!((first.x, first.z), (0.0, 0.0));
        assert!((last.x - 2400.0).abs() < 1e-6 && (last.z - 300.0).abs() < 1e-6);
        assert!((last.along - 2420.0).abs() < 100.0);
        // The points are about a step apart.
        for w in line.windows(2) {
            let d = maths::hypot(w[1].x - w[0].x, w[1].z - w[0].z);
            assert!((d - 4.0).abs() < 0.5, "{d}");
        }
        assert!(line.iter().all(|p| p.heading.abs() < 1.0));
    }

    #[test]
    fn a_road_that_bends_too_far_or_is_too_short_is_refused() {
        assert!(centre_line(place(0.0, 0.0, 0.0, 0.0), place(200.0, 0.0, 0.0, 0.0), 4.0).is_err());
        // Ends whose headings no road reaches (too tight a turn for the space) are refused.
        assert!(
            centre_line(
                place(0.0, 0.0, 0.0, 0.0),
                place(300.0, 100.0, 0.0, 180.0),
                4.0
            )
            .is_ok()
        );
    }

    #[test]
    fn near_ends_are_joined_by_a_road_of_the_least_length() {
        // Ends 400 m apart that face the same way: an S of at least the least length.
        let line = centre_line(place(0.0, 0.0, 0.0, 0.0), place(400.0, 0.0, 0.0, 0.0), 4.0);
        if let Ok(line) = line {
            assert!(line[line.len() - 1].along >= LEAST_LENGTH);
        }
        // A U-turn to a start 350 m to the side, headed back.
        let line = centre_line(
            place(0.0, 0.0, 0.0, 0.0),
            place(0.0, 350.0, 0.0, 180.0),
            4.0,
        )
        .unwrap();
        let length = line[line.len() - 1].along;
        assert!((LEAST_LENGTH..1400.0).contains(&length), "{length}");
        let turned: f64 = line
            .windows(2)
            .map(|w| heading_gap(w[1].heading, w[0].heading))
            .sum();
        assert!((turned.abs().to_degrees() - 180.0).abs() < 5.0, "{turned}");
        // No two far parts of it come nearer than the clearance.
        for (i, a) in line.iter().enumerate() {
            for b in &line[i..] {
                if b.along - a.along > SELF_SPAN {
                    assert!(maths::hypot(b.x - a.x, b.z - a.z) > SELF_CLEAR - 10.0);
                }
            }
        }
    }

    /// A straight road from a walled, posted stage end to a far route, laid with objects whose
    /// models reach `reach` metres. Gives the course, what was made, the road's far marker, the
    /// first stage's last and the profile.
    fn post_road(reach: f64) -> (CourseImage, RoadMade, usize, usize, Profile) {
        let mut image = straight(60, 0, 0);
        let chain_a = image.chain().unwrap();
        let last = *chain_a.last().unwrap();
        // A second route elsewhere is the road's far end: its first checkpoint.
        let far = image.faces.len();
        let mut marker = image.faces[chain_a[3]];
        marker[0x26] = 0;
        let at = image.points.len();
        image.points.push([2400 * UNIT, 50 * UNIT, 0]);
        set_dword(&mut marker, 4, at as u32);
        set_dword(&mut marker, 0x0C, u32::MAX);
        image.faces.push(marker);
        let profile = measure(&image, &chain_a, End::Finish, &Default::default());
        let mut profile = profile;
        profile.wall = Some(profile.terrain);
        profile.wall_left = profile.ground_half + 6.0;
        profile.wall_height = 4.0;
        profile.wall_total = 8.0;
        // A roadside of one post every 20 m, 12 m beyond the ground on the left, in front of the
        // wall.
        let mut post = image.faces[image.faces.len() - 1];
        post[0] = 0xFF;
        post[1] = 6;
        let item = Item {
            gap: 20.0,
            marker: post,
            offset: 12.0,
            yaw_from_route: 3,
            behind_wall: false,
        };
        profile.roadside = Roadside {
            length: 1000.0,
            cells: vec![
                Cell {
                    left: true,
                    band: 2,
                    items: vec![item; 50],
                },
                // What the stage has behind its wall is left out (the road has no land there).
                Cell {
                    left: false,
                    band: 2,
                    items: vec![
                        Item {
                            behind_wall: true,
                            ..item
                        };
                        50
                    ],
                },
            ],
        };
        let spec = RoadSpec {
            from: place(472.0, 0.0, 50.0, 0.0),
            to: place(2400.0, 0.0, 50.0, 0.0),
            from_profile: &profile,
            to_profile: &profile,
            marker: image.faces[chain_a[3]],
            from_marker: last,
            to_marker: far,
            fade: false,
            ends: [None, None],
            ease: [None; 2],
            runs: Vec::new(),
            fixes: Fixes::default(),
            reach: [(6, reach)].into(),
            grades: [0.0; 2],
        };
        let made = generate(&mut image, &spec).unwrap();
        (image, made, far, last, profile)
    }

    #[test]
    fn an_object_whose_model_reaches_into_the_road_is_not_laid() {
        // The posts stand between the road and the wall, which is 6 metres from the ground: a model
        // reaching 8 metres cannot stand there without being over the road.
        let (_, made, _, _, _) = post_road(8.0);
        assert_eq!(made.objects, 0);
    }

    #[test]
    fn a_road_is_added_with_checkpoints_that_link_the_two_routes() {
        let (image, made, far, last, profile) = post_road(2.0);
        assert!(made.checkpoints.len() > 200);
        // The route now runs through the road to the far marker, without a repeated place.
        assert_eq!(dword(&image.faces[last], 0x0C) as usize, made.first);
        assert_eq!(dword(&image.faces[made.last], 0x0C) as usize, far);
        let chain = image.chain().unwrap();
        assert_eq!(chain.len(), 60 + made.checkpoints.len() + 1);
        let mut seen = std::collections::HashSet::new();
        for &c in &chain {
            assert!(
                seen.insert(image.marker_place(c)),
                "two checkpoints at one place"
            );
            if c != far && c != last {
                // Every marker names a ground face.
                let named = dword(&image.faces[c], 0x3C) as usize;
                assert!(named < image.faces.len());
            }
        }
        for &c in &made.checkpoints {
            let named = dword(&image.faces[c], 0x3C) as usize;
            assert!(crate::course::is_ground(&image.faces[named]));
            assert_eq!(image.faces[c][0x26], 0);
        }
        // Ground faces are wound as the physics wants (the cross product in the plan negative).
        let mut wound = 0;
        for f in image.faces[far + 1..]
            .iter()
            .filter(|f| crate::course::is_ground(f))
        {
            let p: Vec<_> = (0..3).map(|k| image.corner(f, k)).collect();
            let cr = i128::from(p[1][0] - p[0][0]) * i128::from(p[2][2] - p[0][2])
                - i128::from(p[1][2] - p[0][2]) * i128::from(p[2][0] - p[0][0]);
            assert!(cr < 0);
            wound += 1;
        }
        assert!(wound > 600);
        // A wall is one face, with its front to the road (the plan part of the cross product
        // points from the wall towards the centre line, z = 0 here).
        let mut walls = 0;
        for f in image.faces[far + 1..]
            .iter()
            .filter(|f| crate::course::is_geometry(f) && !is_ground_face(f))
            // The floors behind the walls lie level.
            .filter(|f| {
                let corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(f, k)).collect();
                crate::profile::steepness(&corners) < 0.4
            })
        {
            let p: [[f64; 3]; 4] =
                std::array::from_fn(|k| image.corner(f, k).map(|v| f64::from(v) / f64::from(UNIT)));
            let (_, nz) = quad_normal(p);
            assert!(nz * p[0][2] < 0.0, "a wall's back is to the road: {p:?}");
            walls += 1;
        }
        assert!(walls > 100, "{walls}");
        // About one object in 20 m of the road, all beside it on the left, on the ground and clear
        // of the road.
        assert!(
            (made.objects as f64 - made.length / 20.0).abs() < 8.0,
            "{}",
            made.objects
        );
        let objects: Vec<_> = image.faces[far + 1..]
            .iter()
            .filter(|f| f[0] == 0xFF && f[1] == 6)
            .collect();
        assert_eq!(objects.len(), made.objects);
        for o in objects {
            let p = image.corner(o, 0);
            let (x, y, z) = (
                f64::from(p[0]) / f64::from(UNIT),
                f64::from(p[1]) / f64::from(UNIT),
                f64::from(p[2]) / f64::from(UNIT),
            );
            assert!(
                z > profile.ground_half + 2.0 + crate::roadside::ROAD_MARGIN - 1e-9,
                "{z}"
            );
            // The road runs along x with the heights 50 .. 50 and a swell of a metre or so.
            assert!((y - 50.0).abs() < 8.0, "{y}");
            assert!((472.0..2400.0).contains(&x));
        }
    }

    #[test]
    fn a_made_face_is_hidden_by_no_face_under_the_car_and_takes_no_lamps_light() {
        let mut style = walled(31).road;
        style.switches = 0x01FE;
        let quad = [[0, 1], [2, 3]];
        let switches = |ground: bool| {
            let made = face(&style, ground, quad, Lit::Flat);
            u16::from_le_bytes([made[2], made[3]])
        };
        // The pairs' bits (2, 8, 16, 32) and the lamps' bit (4) are gone, the rest kept (a wall
        // is not ground).
        assert_eq!(switches(true), 0x0100);
        assert_eq!(switches(false), 0x01C0);
    }

    /// A style of the verge with the texture `texture`, in a kind that lays its picture in `order`.
    fn picture(texture: u8, order: u8) -> Style {
        let mut style = walled(31).verge;
        style.texture = texture;
        style.template[1] = texture;
        style.kind = (style.kind & !7) | order;
        style.template[0x21] = 0;
        style.template[0x22..0x26].fill(0);
        style
    }

    #[test]
    fn a_face_between_two_pictures_has_the_nearer_as_its_own_and_the_other_over_it() {
        let (before, after) = (picture(7, 0), picture(8, 0));
        // A third of the way along: the first is the face's own, the second over it, in the share
        // the rows are at (the renderer blends it across the face).
        let mix = mix_between((before, after), [0.2, 0.4], false).unwrap();
        assert_eq!(mix.style.texture, 7);
        let (over, opacity, order) = mix.over.unwrap();
        assert_eq!(over.texture, 8);
        assert_eq!(opacity, [51, 102]);
        assert_eq!(order, after.orders()[0]);
        // Further on the later is the face's own (what the wheels feel) and the first over it,
        // fading out.
        let mix = mix_between((before, after), [0.6, 0.8], true).unwrap();
        assert_eq!(mix.style.texture, 8);
        let (over, opacity, _) = mix.over.unwrap();
        assert_eq!(over.texture, 7);
        assert_eq!(opacity, [102, 51]);
        // Before the fade and after it a face has one picture.
        let none = mix_between((before, after), [-0.1, 0.0], false).unwrap();
        assert!(none.over.is_none() && none.style.texture == 7);
        let done = mix_between((before, after), [1.0, 1.1], false).unwrap();
        assert!(done.over.is_none() && done.style.texture == 8);
        // The same picture laid the same way needs no second.
        let same = mix_between((before, picture(7, 0)), [0.2, 0.4], false).unwrap();
        assert!(same.over.is_none());
    }

    #[test]
    fn a_face_whose_far_picture_has_no_texture_says_why() {
        let (before, after) = (picture(7, 0), picture(8, 0));
        let mut none = after;
        none.texture = 0;
        assert_eq!(
            mix_between((before, none), [0.2, 0.4], false).err(),
            Some(FadeWhy::NoTexture)
        );
        // A second picture that is never drawn (all its opacities are 0) is no second picture.
        let mut dead = after;
        dead.template[0x21] = 9;
        let mix = mix_between((before, dead), [0.2, 0.4], false).unwrap();
        assert_eq!(mix.own_second, None);
        assert_eq!(mix.over.unwrap().1, [51, 102]);
    }

    #[test]
    fn a_style_with_a_second_picture_of_its_own_fades_in_legs() {
        let blend = |texture: u8, second: u8| {
            let mut style = picture(texture, 0);
            style.template[0x21] = second;
            style.template[0x22..0x26].fill(200);
            style
        };
        let (before, after) = (blend(7, 17), blend(8, 18));
        // The first leg: the first style, its second picture fading out along the rows.
        let first = mix_between((before, after), [0.0, SECOND_LEG / 2.0], true).unwrap();
        assert_eq!(first.style, before);
        assert_eq!(first.over, None);
        assert_eq!(first.own_second, Some([1.0, 0.5]));
        // Between: the first pictures alone, one over the other, all the way over the leg.
        let half = SECOND_LEG + (1.0 - 2.0 * SECOND_LEG) / 2.0;
        let between = mix_between((before, after), [SECOND_LEG, half], true).unwrap();
        assert_eq!(between.style.entries(), [8, 0]);
        let (over, opacity, _) = between.over.unwrap();
        assert_eq!(over.entries(), [7, 0]);
        assert_eq!(opacity, [255, 128]);
        assert_eq!(between.own_second, None);
        // The last leg: the last style, its second picture fading in.
        let last = mix_between((before, after), [1.0 - SECOND_LEG / 2.0, 1.0], true).unwrap();
        assert_eq!(last.style, after);
        assert_eq!(last.own_second, Some([0.5, 1.0]));
        // The rows the legs share show the same from both sides: the first picture alone.
        let ends = mix_between((before, after), [SECOND_LEG / 2.0, SECOND_LEG], true).unwrap();
        assert_eq!(ends.own_second.unwrap()[1], 0.0);
        // A style without a second picture has no leg: the fade is the whole way's.
        let plain = mix_between((picture(7, 0), after), [0.0, 0.1], true).unwrap();
        assert_eq!(plain.over.unwrap().1[0], 255);
        // Two faces of one style are that style, whole.
        let same = mix_between((before, before), [0.0, 0.1], true).unwrap();
        assert_eq!(
            (same.style, same.over, same.own_second),
            (before, None, None)
        );
    }

    #[test]
    fn a_road_of_pictures_laid_in_turn_goes_on_in_turn_from_each_stages_own_face() {
        let cycled = |textures: [u8; 2], at_end: usize| {
            let mut profile = walled(31);
            profile.road = picture(textures[0], 0);
            profile.road_cycle = textures.map(|t| picture(t, 0)).to_vec();
            profile.road_cycle_end = Some(at_end);
            profile
        };
        // The first stage ends on its second picture, the second begins on its first.
        let (from, to) = (cycled([70, 71], 1), cycled([80, 81], 0));
        let (image, first) = built(&from, &to, false);
        // The road's faces in the order they lie along it (the road runs along x).
        let mut rows: Vec<(f64, u8)> = image.faces[first..]
            .iter()
            .filter(|f| is_ground_face(f) && [70, 71, 80, 81].contains(&f[1]))
            .map(|f| (f64::from(image.corner(f, 0)[0]) / f64::from(UNIT), f[1]))
            .collect();
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        let textures: Vec<u8> = rows.iter().map(|r| r.1).collect();
        // After the first stage's second picture comes its first, and so on in turn.
        assert_eq!(textures[..4], [70, 71, 70, 71]);
        // Before the second stage's first picture comes its second.
        let n = textures.len();
        assert_eq!(textures[n - 4..], [80, 81, 80, 81]);
    }

    #[test]
    fn a_stage_that_gives_a_strip_has_its_own_rows_laid_on_from_its_end() {
        use super::super::strip::{Cell, Ground, Strip};
        // Rows of a road (to 4 m each side) and land beyond it; the road's picture differs in
        // each of the three rows.
        let stripped = |road: [u8; 3], land: u8| {
            let mut profile = walled(31);
            let cell = |across, ground, texture| Cell {
                across,
                ground,
                driven: true,
                style: picture(texture, 0),
            };
            profile.strip = Strip::of_rows(
                road.iter()
                    .map(|&t| {
                        vec![
                            cell((4.0, 30.0), Ground::Land, land),
                            cell((-4.0, 4.0), Ground::Road, t),
                            cell((-30.0, -4.0), Ground::Land, land),
                        ]
                    })
                    .collect(),
            );
            profile
        };
        let (from, to) = (stripped([70, 71, 72], 75), stripped([80, 81, 82], 85));
        let (image, first) = built(&from, &to, false);
        let roads = [70, 71, 72, 80, 81, 82];
        let mut rows: Vec<(f64, u8)> = image.faces[first..]
            .iter()
            .filter(|f| is_ground_face(f) && roads.contains(&f[1]))
            .map(|f| (f64::from(image.corner(f, 0)[0]) / f64::from(UNIT), f[1]))
            .collect();
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        rows.dedup_by(|a, b| (a.0 - b.0).abs() < 1.0);
        let textures: Vec<u8> = rows.iter().map(|r| r.1).collect();
        // The first stage's rows go on from its first, the second's end on its last.
        assert_eq!(textures[..6], [70, 71, 72, 70, 71, 72]);
        let n = textures.len();
        assert_eq!(textures[n - 6..], [80, 81, 82, 80, 81, 82]);
        // Neither stage's old styles are laid on the ground, and no road picture lies beyond
        // the road's edge.
        let old = [from.road.texture, from.verge.texture];
        for f in image.faces[first..].iter().filter(|f| is_ground_face(f)) {
            let across = (0..4)
                .map(|k| (f64::from(image.corner(f, k)[2]) / f64::from(UNIT)).abs())
                .fold(f64::MAX, f64::min);
            assert!(
                !roads.contains(&f[1]) || across < 8.0,
                "{} at {across}",
                f[1]
            );
            assert!(!old.contains(&f[1]) || !(8.0..20.0).contains(&across));
        }
    }

    #[test]
    fn a_stage_that_gives_its_walls_has_them_copied_as_tall_as_they_stand() {
        use super::super::strip::{Cell, Ground, Stack, Strip, Tier};
        // Three rows of a road with land beside it and the same walls on both sides.
        let with_walls = |stacks: Vec<Stack>| {
            let mut profile = walled(31);
            let cell = |across, ground, texture| Cell {
                across,
                ground,
                driven: true,
                style: picture(texture, 0),
            };
            let row = vec![
                cell((4.0, 30.0), Ground::Land, 75),
                cell((-4.0, 4.0), Ground::Road, 70),
                cell((-30.0, -4.0), Ground::Land, 75),
            ];
            profile.strip =
                Strip::of_rows(vec![row; 3]).with_walls([vec![stacks.clone(); 3], vec![stacks; 3]]);
            profile
        };
        let tier = |texture: u8, height: f64| {
            let mut style = walled(31).wall.unwrap();
            style.texture = texture;
            style.template[1] = texture;
            Tier { height, style }
        };
        // A hedge with a cap; a low wall with a wood behind it.
        let from = with_walls(vec![Stack {
            distance: 7.0,
            tiers: vec![tier(90, 2.0), tier(91, 0.5)],
            cap: None,
        }]);
        let to = with_walls(vec![
            Stack {
                distance: 9.0,
                tiers: vec![tier(95, 1.2)],
                cap: None,
            },
            Stack {
                distance: 15.0,
                tiers: vec![tier(96, 8.0)],
                cap: None,
            },
        ]);
        let (image, first) = built(&from, &to, false);
        // How much a face rises at each of its two ends: its corners pair up by their place.
        let rises = |f: &[u8; FACE]| -> Vec<f64> {
            let c: Vec<[f64; 3]> = (0..4)
                .map(|k| image.corner(f, k).map(|v| f64::from(v) / f64::from(UNIT)))
                .collect();
            let apart = |a: usize, b: usize| maths::hypot(c[a][0] - c[b][0], c[a][2] - c[b][2]);
            let mate = (1..4)
                .min_by(|&a, &b| apart(0, a).total_cmp(&apart(0, b)))
                .unwrap();
            let rest: Vec<usize> = (1..4).filter(|&k| k != mate).collect();
            vec![
                (c[0][1] - c[mate][1]).abs(),
                (c[rest[0]][1] - c[rest[1]][1]).abs(),
            ]
        };
        let made = &image.faces[first..];
        for (texture, height) in [(90, 2.0), (91, 0.5), (95, 1.2), (96, 8.0)] {
            let faces: Vec<&[u8; FACE]> = made.iter().filter(|f| f[1] == texture).collect();
            assert!(faces.len() > 40, "{texture}: {}", faces.len());
            for f in faces {
                for rise in rises(f) {
                    assert!((rise - height).abs() < 0.01, "{texture}: {rise}");
                }
            }
        }
        // The cap stands on every face of its hedge, and no wall is made from what was measured.
        let count = |texture: u8| made.iter().filter(|f| f[1] == texture).count();
        assert_eq!(count(90), count(91));
        assert!(!made.iter().any(|f| f[1] == 31 && !is_ground_face(f)));
    }

    /// A profile whose strip has three rows of a road with land beside it (a band in
    /// `near_land` up to 14 m, `open_land` beyond) and `stacks` on both sides.
    fn stripped(stacks: Vec<Stack>, near_land: u8, open_land: u8) -> Profile {
        use super::super::strip::{Cell, Ground, Strip};
        let mut profile = walled(31);
        let cell = |across, ground, texture| Cell {
            across,
            ground,
            driven: true,
            style: picture(texture, 0),
        };
        let row = vec![
            cell((14.0, 40.0), Ground::Land, open_land),
            cell((4.0, 14.0), Ground::Land, near_land),
            cell((-4.0, 4.0), Ground::Road, 70),
            cell((-14.0, -4.0), Ground::Land, near_land),
            cell((-40.0, -14.0), Ground::Land, open_land),
        ];
        profile.strip =
            Strip::of_rows(vec![row; 3]).with_walls([vec![stacks.clone(); 3], vec![stacks; 3]]);
        profile
    }

    fn tier(texture: u8, height: f64) -> super::super::strip::Tier {
        let mut style = walled(31).wall.unwrap();
        style.texture = texture;
        style.template[1] = texture;
        super::super::strip::Tier { height, style }
    }

    /// A face's corners in metres.
    fn corners_of(image: &CourseImage, f: &[u8; FACE]) -> Vec<[f64; 3]> {
        (0..4)
            .map(|k| image.corner(f, k).map(|v| f64::from(v) / f64::from(UNIT)))
            .collect()
    }

    #[test]
    fn at_the_middle_each_stages_wall_goes_on_behind_the_others_and_sinks_into_the_ground() {
        // A line of trees 12 m tall; a low wall.
        let wall = |texture, height| {
            vec![Stack {
                distance: 8.0,
                tiers: vec![tier(texture, height)],
                cap: None,
            }]
        };
        let (from, to) = (
            stripped(wall(90, 12.0), 75, 75),
            stripped(wall(95, 1.2), 75, 75),
        );
        let (image, first) = built(&from, &to, false);
        // A wall's face that sinks: as tall at both ends, its foot more than a metre lower at
        // one end than at the other (the road's own land is nearly level along a row).
        let sinking = |texture: u8| -> Vec<Vec<[f64; 3]>> {
            image.faces[first..]
                .iter()
                .filter(|f| f[1] == texture)
                .map(|f| corners_of(&image, f))
                .filter(|c| {
                    let mut heights: Vec<f64> = c.iter().map(|p| p[1]).collect();
                    heights.sort_by(f64::total_cmp);
                    heights[1] - heights[0] > 1.0
                })
                .collect()
        };
        // Where the first stage's trees stand whole, the last of them ends at the road's middle.
        let whole = |c: &Vec<[f64; 3]>| !sinking(90).contains(c);
        let middle = image.faces[first..]
            .iter()
            .filter(|f| f[1] == 90)
            .map(|f| corners_of(&image, f))
            .filter(whole)
            .flat_map(|c| c.into_iter().map(|p| p[0]))
            .fold(f64::MIN, f64::max);
        // The trees take 36 m to sink their 12 m (a metre in three): five rows on each side of
        // the road past its middle; the low wall is under the ground within its first row
        // before it.
        let (handed, risen): (Vec<_>, Vec<_>) = sinking(90)
            .into_iter()
            .partition(|c| c.iter().all(|p| p[0] >= middle - 0.01));
        let low = sinking(95);
        assert_eq!(handed.len(), 10, "{}", handed.len());
        assert_eq!(low.len(), 2, "{}", low.len());
        assert!(low.iter().flatten().all(|p| p[0] <= middle + 0.01));
        for c in handed.iter().chain(&low).chain(&risen) {
            // Whole and upright: each end as tall as the stage's face.
            let tall = c.iter().map(|p| p[1]).fold(f64::MIN, f64::max)
                - c.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
            assert!(tall > 1.2 + 2.0, "{tall}");
        }
        // At the join, where the stage has no wall of its own, the trees rise out of the ground
        // over as many rows, and the low wall at the other end stands as it is.
        assert_eq!(risen.len(), 10, "{}", risen.len());
        let start = (risen.iter().flatten())
            .min_by(|a, b| a[0].total_cmp(&b[0]))
            .unwrap();
        let top = (risen.iter().flatten())
            .filter(|p| (p[0] - start[0]).abs() < 0.01)
            .map(|p| p[1])
            .fold(f64::MIN, f64::max);
        // (The road runs at a height of 50 m.)
        assert!((top - 50.0).abs() < 2.0, "{top}");
    }

    #[test]
    fn a_barrier_measured_short_of_the_line_is_the_wall_beside_the_last_row_near_it() {
        // The stage's wood wanders: its faces nearest the road stand 42 m out and 27 m inwards
        // of the line, and beside the last row it stands 49 m out.
        let wood = |distance: f64| Stack {
            distance,
            tiers: vec![tier(90, 14.0)],
            cap: None,
        };
        let measured = Barrier {
            distance: 42.0,
            height: 14.0,
            face: 14.0,
            foot: 0.0,
            style: tier(90, 14.0).style,
            kept: 0.0,
            short: 27.0,
        };
        let mut profile = stripped(Vec::new(), 75, 75);
        profile.strip =
            (profile.strip.clone()).with_end_walls([vec![wood(49.0)], vec![wood(55.0)]]);
        profile.meeting.sides[0].wall = Some(measured);
        profile.meeting.sides[1].wall = Some(measured);
        settle_barriers(&mut profile);
        // On the left the wall beside the last row is within reach: the barrier is that wall.
        let left = profile.meeting.sides[0].wall.unwrap();
        assert_eq!((left.distance, left.short), (49.0, 0.0));
        // On the right it stands too far behind the barrier to be the same wall.
        assert_eq!(profile.meeting.sides[1].wall, Some(measured));
    }

    #[test]
    fn a_dark_walls_rows_are_lit_as_one_from_the_foot_up() {
        // A dense layer 10 m tall, flatly dark, with a bright crown of 4 m over it: the layer
        // grows a little lighter upwards and the crown goes on from where it ends.
        let lit = stack_lights(&[(Some(40), 10.0), (Some(255), 4.0)]);
        assert_eq!(lit, [Some([40, 70]), Some([70, 82])]);
        // A wall that is not dark at its foot, or lit corner by corner, keeps its light; a
        // row lit corner by corner ends the rule.
        assert_eq!(
            stack_lights(&[(Some(155), 10.0), (Some(255), 4.0)]),
            [None, None]
        );
        assert_eq!(
            stack_lights(&[(None, 10.0), (Some(255), 4.0)]),
            [None, None]
        );
        let lit = stack_lights(&[(Some(40), 10.0), (None, 4.0), (Some(255), 4.0)]);
        assert_eq!(lit, [Some([40, 70]), None, None]);
    }

    #[test]
    fn the_land_behind_an_opaque_wall_is_laid_where_the_wall_may_be_seen_over() {
        let low = vec![Stack {
            distance: 8.0,
            tiers: vec![tier(95, 1.2)],
            cap: None,
        }];
        let (from, to) = (stripped(low.clone(), 75, 75), stripped(low, 75, 75));
        let terrain = Terrain::new(&from, &to, 1000.0, 7, [None; 2], &NO_FIXES);
        let rows = rows_of(1000.0);
        let seen: Vec<usize> = (0..rows)
            .filter(|&r| terrain.seen_over(r, true, &[]))
            .collect();
        // The road's two ends and its middle, three rows about each.
        let middle = rows / 2;
        let mut wanted: Vec<usize> = (0..3).collect();
        wanted.extend(middle - 3..middle + 3);
        wanted.extend(rows - 3..rows);
        assert_eq!(seen, wanted);
    }

    #[test]
    fn a_copied_wall_begins_on_the_end_of_the_stages_tall_wall_and_comes_to_its_own_place() {
        // The stage's rows have a wood 12 m tall 10 m from the road; beside the last of its
        // road its own wall stands 6 m tall, 14 m out: the copy would come up out of the
        // ground beside that wall's end.
        let wood = vec![Stack {
            distance: 10.0,
            tiers: vec![tier(90, 12.0)],
            cap: None,
        }];
        let own = vec![Stack {
            distance: 14.0,
            tiers: vec![tier(91, 6.0)],
            cap: None,
        }];
        let mut from = stripped(wood.clone(), 75, 75);
        from.strip = from.strip.clone().with_end_walls([own, Vec::new()]);
        let to = stripped(wood, 75, 75);
        let terrain = Terrain::new(&from, &to, 1000.0, 7, [None; 2], &NO_FIXES);
        let row_length = 1000.0 / rows_of(1000.0) as f64;
        let risen = terrain.risen(row_length);
        let sunk = (risen.iter())
            .find(|s| s.left && s.first)
            .expect("the left wall at the first stage's join");
        // It begins on that wall's end at its full height, and takes three metres along the
        // road for each metre across to its own place.
        let joined = sunk.joined.expect("the wall begins on the stage's own");
        assert!((joined.distance - 14.0).abs() < 1e-9);
        assert!(
            (joined.ease - 4.0 * JOINED_RUN).abs() < 1e-9,
            "{}",
            joined.ease
        );
        assert_eq!(sunk.deep[0], 0.0);
        assert!(sunk.rows.len() as f64 * row_length >= joined.ease);
        // The other side has no wall of the stage's at the join: its copy comes up out of
        // the ground there.
        let right = (risen.iter()).find(|s| !s.left && s.first).unwrap();
        assert!(right.joined.is_none() && right.deep[0] > 0.0);
        // Built, the wood's faces on the left stand whole from the line on, 14 m out there.
        let (image, first) = built(&from, &to, false);
        let trees: Vec<Vec<[f64; 3]>> = image.faces[first..]
            .iter()
            .filter(|f| f[1] == 90)
            .map(|f| corners_of(&image, f))
            .filter(|c| c.iter().all(|p| p[2] > 0.0))
            .collect();
        let begins = (trees.iter().flatten())
            .map(|p| p[0])
            .fold(f64::MAX, f64::min);
        let across_at = |along: f64| {
            (trees.iter().flatten())
                .filter(|p| (p[0] - begins - along).abs() < 0.01)
                .map(|p| p[2])
                .fold(f64::MIN, f64::max)
        };
        // (Within the half metre the road's ground eases across at a join.)
        assert!((across_at(0.0) - 14.0).abs() < 0.5, "{}", across_at(0.0));
        let tall_at_line = (trees.iter().flatten())
            .filter(|p| (p[0] - begins).abs() < 0.01)
            .fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p[1]), h.max(p[1])));
        assert!(tall_at_line.1 - tall_at_line.0 > 11.9, "{tall_at_line:?}");
        // From there it draws nearer the road row by row.
        let seen: Vec<f64> = (0..6)
            .map(|k| across_at(f64::from(k) * row_length))
            .collect();
        assert!(seen.windows(2).all(|w| w[1] < w[0]), "{seen:?}");
    }

    #[test]
    fn the_land_behind_a_wood_is_left_out_only_within_a_stretch_of_rows_that_hide_it() {
        // A wood 12 m tall, drawn from one side; in every third row of the stage's it is a
        // line of trees seen through instead.
        let wood = |seen_through: bool| {
            let mut face = tier(90, 12.0);
            if seen_through {
                face.style.kind |= TWO_SIDED;
            } else {
                face.style.kind &= !TWO_SIDED;
            }
            vec![Stack {
                distance: 10.0,
                tiers: vec![face],
                cap: None,
            }]
        };
        let with_rows = |rows: [bool; 3]| {
            let mut profile = stripped(wood(false), 75, 75);
            let walls: Vec<Vec<Stack>> = rows.map(wood).to_vec();
            profile.strip = (profile.strip.clone()).with_walls([walls.clone(), walls]);
            profile
        };
        let whole = with_rows([false; 3]);
        let terrain = Terrain::new(&whole, &whole, 1000.0, 7, [None; 2], &NO_FIXES);
        assert!(terrain.hides(9, true, false) && terrain.hides_about(9, true, false));
        // Where the kinds change from row to row, a row between two of the wood's faces hides
        // what is behind it, but no stretch of rows does: the land behind is laid all along.
        let mixed = with_rows([false, false, true]);
        let terrain = Terrain::new(&mixed, &mixed, 1000.0, 7, [None; 2], &NO_FIXES);
        assert!(terrain.hides(9, true, false));
        assert!(!terrain.hides(10, true, false) && !terrain.hides(11, true, false));
        for row in 6..14 {
            assert!(!terrain.hides_about(row, true, false), "row {row}");
        }
    }

    #[test]
    fn a_stages_wall_that_the_copied_rows_have_not_goes_on_to_the_roads_middle_and_sinks_there() {
        // The stage's usual rows have a low wall; beside its last row stands a wood 12 m tall,
        // 10 m from the road.
        let low = vec![Stack {
            distance: 8.0,
            tiers: vec![tier(95, 1.2)],
            cap: None,
        }];
        let wood = vec![Stack {
            distance: 10.0,
            tiers: vec![tier(90, 12.0)],
            cap: None,
        }];
        let mut from = stripped(low.clone(), 75, 75);
        from.strip = from.strip.clone().with_end_walls([wood, Vec::new()]);
        let to = stripped(low, 75, 75);
        let (image, first) = built(&from, &to, false);
        let trees: Vec<Vec<[f64; 3]>> = image.faces[first..]
            .iter()
            .filter(|f| f[1] == 90)
            .map(|f| corners_of(&image, f))
            .collect();
        // On the left alone, as far as the road's middle and five rows of 8 m more: 36 m to sink
        // 12 m, a metre in three.
        let begins = (trees.iter().flatten())
            .map(|p| p[0])
            .fold(f64::MAX, f64::min);
        let ends = (trees.iter().flatten())
            .map(|p| p[0])
            .fold(f64::MIN, f64::max);
        let whole = (trees.iter())
            .filter(|c| c.iter().all(|p| p[1] > 49.0))
            .count();
        assert_eq!(trees.len(), whole + 5, "{} {whole}", trees.len());
        assert!(whole as f64 * 8.0 > (ends - begins) - 48.0, "{whole}");
        // Where it ends its top is in the ground.
        let last_top = (trees.iter().flatten())
            .filter(|p| (p[0] - ends).abs() < 0.01)
            .map(|p| p[1])
            .fold(f64::MIN, f64::max);
        assert!(last_top < 51.0, "{last_top}");
        for c in &trees {
            let (lowest, highest) = c
                .iter()
                .fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p[1]), h.max(p[1])));
            // Whole and upright, coming down along the road.
            assert!(highest - lowest > 12.0, "{}", highest - lowest);
        }
        // At the join it stands at its full height on the land (the road runs at 50 m).
        let top = (trees.iter().flatten())
            .filter(|p| (p[0] - begins).abs() < 0.01)
            .map(|p| p[1])
            .fold(f64::MIN, f64::max);
        assert!((top - 62.0).abs() < 2.0, "{top}");
    }

    #[test]
    fn a_stages_far_wall_carried_on_comes_in_to_the_other_halfs_wall_of_trees_by_the_middle() {
        // The first stage's usual rows have a fence 8 m out; beside its last row a wood 12 m
        // tall stands 44 m out. The second stage's rows have a wall of trees or a low wall,
        // 8 m out.
        let wall = |texture, height| {
            vec![Stack {
                distance: 8.0,
                tiers: vec![tier(texture, height)],
                cap: None,
            }]
        };
        let wood = vec![Stack {
            distance: 44.0,
            tiers: vec![tier(90, 12.0)],
            cap: None,
        }];
        // How far from the road the wood's faces stand at its two ends along the road, and
        // the most it moves across over one row.
        let carried = |other: Vec<Stack>| {
            let mut from = stripped(wall(95, 1.2), 75, 75);
            from.strip = from
                .strip
                .clone()
                .with_end_walls([wood.clone(), Vec::new()]);
            let to = stripped(other, 75, 75);
            let (image, first) = built(&from, &to, false);
            let mut feet: Vec<(f64, f64)> = image.faces[first..]
                .iter()
                .filter(|f| f[1] == 90)
                .flat_map(|f| corners_of(&image, f))
                .map(|p| (p[0], p[2].abs()))
                .collect();
            feet.sort_by(|a, b| a.0.total_cmp(&b.0));
            let steepest = feet
                .windows(2)
                .filter(|w| w[1].0 - w[0].0 > 1.0)
                .map(|w| (w[1].1 - w[0].1).abs() / (w[1].0 - w[0].0))
                .fold(0.0, f64::max);
            (feet[0], feet[feet.len() - 1], steepest)
        };
        // Beside a wall of trees: it begins where the stage's wood stands, comes across a
        // metre in three along the road and ends (sunk) right behind the other's wall.
        let (begins, ends, steepest) = carried(wall(91, 11.0));
        assert!((begins.1 - 44.0).abs() < 0.01, "{begins:?}");
        assert!((ends.1 - 8.6).abs() < 0.2, "{ends:?}");
        assert!(steepest < 1.0 / JOINED_RUN + 0.01, "{steepest}");
        // Beside a low wall it stays where it stands and sinks there.
        let (begins, ends, steepest) = carried(wall(91, 1.2));
        assert!((begins.1 - 44.0).abs() < 0.01, "{begins:?}");
        assert!((ends.1 - 44.0).abs() < 0.01, "{ends:?}");
        assert!(steepest < 0.01, "{steepest}");
    }

    #[test]
    fn a_measured_wall_rises_out_of_the_ground_from_the_middle_beside_a_copied_one() {
        // The first stage gives its rows, with a low hedge; the second gives none, and its wall
        // of 8 m is made by the measured rules.
        let hedge = vec![Stack {
            distance: 8.0,
            tiers: vec![tier(90, 1.2)],
            cap: None,
        }];
        let (from, to) = (stripped(hedge, 75, 75), walled(96));
        let (image, first) = built(&from, &to, false);
        let wall: Vec<Vec<[f64; 3]>> = image.faces[first..]
            .iter()
            .filter(|f| is_geometry(f) && f[1] == 96)
            .map(|f| corners_of(&image, f))
            .collect();
        assert!(wall.len() > 50, "{}", wall.len());
        // The measured wall's first faces: their tops come out of the ground (the road runs at
        // a height of 50 m) and no face stands upright over it there.
        let begins = wall.iter().flatten().map(|p| p[0]).fold(f64::MAX, f64::min);
        let top_at = |from: f64, to: f64| {
            (wall.iter().flatten())
                .filter(|p| p[0] >= begins + from && p[0] < begins + to)
                .map(|p| p[1])
                .fold(f64::MIN, f64::max)
        };
        assert!(top_at(0.0, 1.0) < 50.0 + 3.5, "{}", top_at(0.0, 1.0));
        // It is whole 24 m on (a metre in three), and stands on the land from there.
        assert!(top_at(30.0, 60.0) > 50.0 + 7.0, "{}", top_at(30.0, 60.0));
        let lowest = (wall.iter().flatten())
            .filter(|p| p[0] >= begins + 40.0 && p[0] < begins + 200.0)
            .map(|p| p[1])
            .fold(f64::MAX, f64::min);
        assert!(lowest > 50.0 - 1.5, "{lowest}");
        // Each rising face is whole, as tall at both of its ends but for the top's raggedness
        // (squeezed between the land and its top it would grow by 2.7 m a row).
        let rising = wall
            .iter()
            .filter(|c| c.iter().all(|p| p[0] < begins + 24.5));
        for c in rising {
            let mut by_end = c.clone();
            by_end.sort_by(|a, b| a[0].total_cmp(&b[0]));
            let tall = |ends: &[[f64; 3]]| (ends[0][1] - ends[1][1]).abs();
            assert!(
                (tall(&by_end[..2]) - tall(&by_end[2..])).abs() < 1.6,
                "{c:?}"
            );
        }
    }

    #[test]
    fn a_hedges_top_is_laid_from_its_one_side_to_the_other() {
        let hedge = vec![
            Stack {
                distance: 7.0,
                tiers: vec![tier(90, 2.0)],
                cap: Some(tier(92, 0.0).style),
            },
            Stack {
                distance: 9.0,
                tiers: vec![tier(91, 2.0)],
                cap: None,
            },
        ];
        let (from, to) = (stripped(hedge.clone(), 75, 75), stripped(hedge, 75, 75));
        let (image, first) = built(&from, &to, false);
        let made = &image.faces[first..];
        let tops: Vec<Vec<[f64; 3]>> = (made.iter())
            .filter(|f| f[1] == 92)
            .map(|f| corners_of(&image, f))
            .collect();
        // A top over every row of the hedge that has both of its sides (the rows at the joins,
        // where the stage's own wall still stands, apart).
        let sides = made.iter().filter(|f| f[1] == 91).count();
        assert!(
            tops.len() > 80 && tops.len() + 8 >= sides,
            "{} {sides}",
            tops.len()
        );
        for c in &tops {
            // It lies level, two metres wide.
            let (low, high) = c
                .iter()
                .fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p[1]), h.max(p[1])));
            assert!(high - low < 0.5, "{}", high - low);
            let wide = (c.iter().map(|p| p[2]).fold(f64::MIN, f64::max)
                - c.iter().map(|p| p[2]).fold(f64::MAX, f64::min))
            .abs();
            assert!((1.5..4.5).contains(&wide), "{wide}");
        }
    }

    #[test]
    fn the_land_behind_a_wall_begins_in_the_lands_picture_before_it_and_fades_at_the_middle() {
        let wall = |texture| {
            vec![Stack {
                distance: 7.0,
                tiers: vec![tier(texture, 1.5)],
                cap: None,
            }]
        };
        // The first stage: a band of land (74) beside its road, open land (75) beyond; the
        // second's land is all one picture (76).
        let (from, to) = (stripped(wall(90), 74, 75), stripped(wall(95), 76, 76));
        let (image, first) = built(&from, &to, true);
        let land = |own: u8, over: u8| {
            image.faces[first..]
                .iter()
                .filter(|f| is_geometry(f) && !is_ground_face(f) && f[1] == own && f[0x21] == over)
                .count()
        };
        // Behind the first stage's wall the open land begins in the band's picture.
        assert!(land(75, 74) > 40, "{}", land(75, 74));
        // Over the middle the one open land lies over the other; the second stage's land is
        // plain elsewhere.
        assert!(
            land(75, 76) > 10 && land(76, 75) > 10,
            "{} {}",
            land(75, 76),
            land(76, 75)
        );
        assert!(land(76, 0) > 40, "{}", land(76, 0));
    }

    #[test]
    fn a_second_picture_is_laid_so_that_it_runs_along_the_road_as_in_its_own_stage() {
        let before = picture(7, 0);
        // The same picture laid turned: the second's order puts its corners where its stage has
        // them.
        let after = picture(7, 4);
        let mix = mix_between((before, after), [0.2, 0.4], false).unwrap();
        let (_, _, order) = mix.over.unwrap();
        let carried = Laying {
            pattern: after.pattern,
            order: after.orders()[0],
        }
        .order_on(before.pattern);
        assert_eq!(Some(order), carried);
    }

    /// A road of 1.9 km between two profiles, laid along x (a straight course to join it to).
    fn built(from: &Profile, to: &Profile, fade: bool) -> (CourseImage, usize) {
        built_by_hand(from, to, fade, [None, None], [None; 2], Vec::new()).unwrap()
    }

    fn built_by_hand(
        from: &Profile,
        to: &Profile,
        fade: bool,
        ends: [Option<EndFade>; 2],
        ease: [Option<f64>; 2],
        runs: Vec<Run>,
    ) -> Result<(CourseImage, usize), BuildError> {
        built_with(from, to, fade, ends, ease, runs, Fixes::default())
    }

    fn built_with(
        from: &Profile,
        to: &Profile,
        fade: bool,
        ends: [Option<EndFade>; 2],
        ease: [Option<f64>; 2],
        runs: Vec<Run>,
        fixes: Fixes,
    ) -> Result<(CourseImage, usize), BuildError> {
        let mut image = straight(60, 0, 0);
        let chain = image.chain().unwrap();
        let last = *chain.last().unwrap();
        let far = image.faces.len();
        let mut marker = image.faces[chain[3]];
        marker[0x26] = 0;
        let at = image.points.len();
        image.points.push([2400 * UNIT, 50 * UNIT, 0]);
        set_dword(&mut marker, 4, at as u32);
        set_dword(&mut marker, 0x0C, u32::MAX);
        image.faces.push(marker);
        let spec = RoadSpec {
            from: place(472.0, 0.0, 50.0, 0.0),
            to: place(2400.0, 0.0, 50.0, 0.0),
            from_profile: from,
            to_profile: to,
            marker: image.faces[chain[3]],
            from_marker: last,
            to_marker: far,
            fade,
            ends,
            ease,
            runs,
            fixes,
            reach: std::collections::HashMap::new(),
            grades: [0.0; 2],
        };
        generate(&mut image, &spec)?;
        Ok((image, far + 1))
    }

    /// A profile with a wall, an edge strip on each side and a land of its own pictures.
    fn walled(wall: u8) -> Profile {
        let mut p = measure(
            &straight(60, 0, 0),
            &straight(60, 0, 0).chain().unwrap(),
            End::Finish,
            &Default::default(),
        );
        let style = |texture: u8| {
            let mut s = p.terrain;
            s.texture = texture;
            s.template[1] = texture;
            s
        };
        p.edge = [style(21), style(22)];
        p.edge_half = p.road_half + 3.0;
        p.verge = style(23);
        p.wall = Some(style(wall));
        p.wall_left = p.ground_half + 8.0;
        p.wall_height = 4.0;
        p.wall_total = 8.0;
        p.walls = 2;
        p
    }

    fn a_run(at_first_end: bool, picture: Picture) -> Run {
        Run {
            at_first_end,
            left: true,
            from: 20.0,
            to: 60.0,
            height: Some(3.0),
            distance: Some(9.0),
            picture,
            stage: 1,
        }
    }

    #[test]
    fn a_run_of_the_joins_file_stands_beside_the_road_and_a_missing_barrier_is_refused() {
        let (from, to) = (walled(31), walled(32));
        let (plain, at) = built(&from, &to, false);
        let runs = vec![
            a_run(true, Picture::Texture(77)),
            a_run(false, Picture::Wall),
        ];
        let (with, _) = built_by_hand(&from, &to, false, [None, None], [None; 2], runs).unwrap();
        // 40 m in pieces of 8 m: five faces each.
        assert_eq!(with.faces.len(), plain.faces.len() + 10);
        let laid = faces_of(&with, at, 77);
        assert_eq!(laid.len(), 5);
        for corners in &laid {
            // 9 m to the left of the road (the road runs along x), 3 m tall.
            assert!(corners.iter().all(|c| (c[2] - 9.0).abs() < 1e-3));
            let (low, high) = corners
                .iter()
                .fold((f64::MAX, f64::MIN), |(l, h), c| (l.min(c[1]), h.max(c[1])));
            assert!((3.0..4.0).contains(&(high - low)), "{low} {high}");
        }
        assert!(at > 0);
        // No barrier at the join and none named: refused.
        let run = Run {
            distance: None,
            height: None,
            ..a_run(true, Picture::Barrier)
        };
        let e = built_by_hand(&from, &to, false, [None, None], [None; 2], vec![run])
            .err()
            .unwrap();
        assert!(e.0.contains("barrier"), "{e}");
    }

    #[test]
    fn the_joins_file_can_lengthen_the_easing_at_one_end() {
        let (from, to) = (walled(31), walled(32));
        let (plain, at) = built(&from, &to, false);
        let (slow, _) = built_by_hand(
            &from,
            &to,
            false,
            [None, None],
            [Some(200.0), None],
            Vec::new(),
        )
        .unwrap();
        let common = slow.points.len().min(plain.points.len());
        assert_ne!(slow.points[..common], plain.points[..common]);
        assert!(at > 0);
    }

    use crate::joins::{GroundFix, Span, StartFix, WallAction, WallFix, WallPart};

    /// A road built with `fixes`, and the plain road, as the points (metres) the road added.
    fn fixed_and_plain(fixes: Fixes) -> (Vec<[f64; 3]>, Vec<[f64; 3]>, usize, usize) {
        let (from, to) = (walled(31), walled(32));
        let stage_points = straight(60, 0, 0).points.len();
        let (plain, _) = built(&from, &to, false);
        let (fixed, _) = built_with(
            &from,
            &to,
            false,
            [None, None],
            [None; 2],
            Vec::new(),
            fixes,
        )
        .unwrap();
        let metres = |image: &CourseImage| -> Vec<[f64; 3]> {
            image.points[stage_points..]
                .iter()
                .map(|p| p.map(|v| f64::from(v) / f64::from(UNIT)))
                .collect()
        };
        (
            metres(&fixed),
            metres(&plain),
            fixed.faces.len(),
            plain.faces.len(),
        )
    }

    fn left_span(from: f64, to: f64) -> Span {
        Span {
            at_first_end: true,
            left: true,
            from,
            to,
        }
    }

    #[test]
    fn a_start_line_lifts_the_roads_end_and_eases_away() {
        let fixes = Fixes {
            starts: vec![StartFix {
                at_first_end: true,
                heading: 0.0,
                height: 2.0,
                over: 60.0,
            }],
            ..Fixes::default()
        };
        let (fixed, plain, _, _) = fixed_and_plain(fixes);
        assert_eq!(fixed.len(), plain.len());
        // The road starts at 472 m: the rows within its first metres are up by the whole lift, the
        // ones past 60 m are as they were.
        let lift = |f: &[f64; 3], p: &[f64; 3]| f[1] - p[1];
        let first = fixed
            .iter()
            .zip(&plain)
            .find(|(f, _)| f[0] > 473.0 && f[0] < 2300.0)
            .unwrap();
        assert!((lift(first.0, first.1) - 2.0).abs() < 0.2, "{first:?}");
        assert!(
            fixed
                .iter()
                .zip(&plain)
                .filter(|(f, _)| f[0] > 472.0 + 61.0)
                .all(|(f, p)| lift(f, p).abs() < 1e-4)
        );
    }

    #[test]
    fn a_start_lines_heading_turns_the_road_at_that_end() {
        let fixes = Fixes {
            starts: vec![StartFix {
                at_first_end: true,
                heading: 5f64.to_radians(),
                height: 0.0,
                over: 60.0,
            }],
            ..Fixes::default()
        };
        let (fixed, plain, _, _) = fixed_and_plain(fixes);
        // Turned toward the left (positive z) near the start, the same at the far end.
        let at = |points: &[[f64; 3]], x: f64| {
            points
                .iter()
                .filter(|p| p[2].abs() < 30.0 && (p[0] - x).abs() < 1.0)
                .map(|p| p[2])
                .fold(f64::MIN, f64::max)
        };
        assert!(at(&fixed, 600.0) > at(&plain, 600.0) + 1.0);
    }

    #[test]
    fn the_land_beside_a_stretch_is_lowered_and_nothing_outside_it_changes() {
        let fixes = Fixes {
            ground: vec![GroundFix {
                span: left_span(900.0, 1100.0),
                widen: 0.0,
                lower: 2.0,
            }],
            ..Fixes::default()
        };
        let (fixed, plain, _, _) = fixed_and_plain(fixes);
        assert_eq!(fixed.len(), plain.len());
        let low = fixed
            .iter()
            .zip(&plain)
            .filter(|(f, _)| (f[0] - (472.0 + 1000.0)).abs() < 40.0)
            .map(|(f, p)| p[1] - f[1])
            .fold(0.0, f64::max);
        assert!((low - 2.0).abs() < 0.01, "{low}");
        assert!(
            fixed
                .iter()
                .zip(&plain)
                .filter(|(f, _)| f[0] < 472.0 + 890.0 || f[0] > 472.0 + 1110.0)
                .all(|(f, p)| f == p)
        );
    }

    #[test]
    fn the_land_beside_a_stretch_is_widened() {
        let fixes = Fixes {
            ground: vec![GroundFix {
                span: left_span(900.0, 1100.0),
                widen: 10.0,
                lower: 0.0,
            }],
            ..Fixes::default()
        };
        let (fixed, plain, _, _) = fixed_and_plain(fixes);
        let widest = |points: &[[f64; 3]]| {
            points
                .iter()
                .filter(|p| (p[0] - (472.0 + 1000.0)).abs() < 5.0 && p[2] > 0.0)
                .map(|p| p[2])
                .fold(0.0, f64::max)
        };
        // The wall may stand further out; the stations between the road and the wall move out.
        let stations = |points: &[[f64; 3]]| -> Vec<i64> {
            let mut z: Vec<i64> = points
                .iter()
                .filter(|p| (p[0] - (472.0 + 1000.0)).abs() < 5.0 && p[2] > 0.0)
                .map(|p| (p[2] * 100.0).round() as i64)
                .collect();
            z.sort_unstable();
            z.dedup();
            z
        };
        assert_ne!(stations(&fixed), stations(&plain));
        assert!(widest(&fixed) >= widest(&plain));
    }

    #[test]
    fn a_tree_wall_stretch_is_dropped_in_part_or_moved() {
        let tree = |action| Fixes {
            walls: vec![WallFix {
                span: left_span(800.0, 1200.0),
                action,
            }],
            ..Fixes::default()
        };
        let (_, _, both, plain) = fixed_and_plain(tree(WallAction::Drop(WallPart::Both)));
        let (_, _, wall, _) = fixed_and_plain(tree(WallAction::Drop(WallPart::Wall)));
        let (_, _, backdrop, _) = fixed_and_plain(tree(WallAction::Drop(WallPart::Backdrop)));
        assert!(both < wall && both < backdrop && wall < plain && backdrop < plain);
        let (moved, ..) = fixed_and_plain(tree(WallAction::Move(45.0)));
        assert!(
            moved
                .iter()
                .any(|p| (p[0] - (472.0 + 1000.0)).abs() < 3.0 && (p[2] - 45.0).abs() < 0.01)
        );
    }

    /// The faces of a texture (their corners in metres).
    fn faces_of(image: &CourseImage, from: usize, texture: u8) -> Vec<[[f64; 3]; 4]> {
        image.faces[from..]
            .iter()
            .filter(|f| crate::course::is_geometry(f) && f[1] == texture)
            .map(|f| {
                std::array::from_fn(|k| image.corner(f, k).map(|v| f64::from(v) / f64::from(UNIT)))
            })
            .collect()
    }

    #[test]
    fn the_land_at_the_foot_of_a_wall_the_stages_have_there_is_shaded_as_theirs_is() {
        let mut p = walled(31);
        p.land.light = Some(crate::sides::LandLight::even(250));
        // (The land beside the road's edge strip is lit as the strip is.)
        for edge in &mut p.edge {
            edge.light = 250;
        }
        // The stages shade the foot of their walls on the left, and have none on the right.
        // (Most of the feet are dark, the rest bright: every foot of the road's gets the dark.)
        let feet: Vec<u8> = (0..80).map(|k| if k < 56 { 20 + k } else { 250 }).collect();
        p.land.foot = [crate::sides::measure_foot(&feet), None];
        let (image, from) = built(&p, &p, false);
        let (mut left, mut right, mut elsewhere) = (Vec::new(), Vec::new(), Vec::new());
        for face in image.faces[from..]
            .iter()
            .filter(|f| crate::course::is_geometry(f) && f[1] == 23)
            // The road's middle: beside the joins the stage's own light eases in.
            .filter(|f| (1000 * UNIT..1800 * UNIT).contains(&image.corner(f, 0)[0]))
        {
            // The two corners of a face of the land that are farthest from the road are the foot's.
            let mut corners: Vec<(f64, f64, u8)> = (0..4)
                .map(|k| {
                    let z = f64::from(image.corner(face, k)[2]) / f64::from(UNIT);
                    (z.abs(), z, face[0x14 + k])
                })
                .collect();
            corners.sort_by(|a, b| b.0.total_cmp(&a.0));
            // The floor behind the wall is not the land before it, nor are the faces that stop short of the wall.
            if corners[3].0 > p.wall_left - 1.0 || corners[0].0 < p.wall_left - 0.5 {
                continue;
            }
            for c in &corners[..2] {
                if c.1 > 0.0 { &mut left } else { &mut right }.push(c.2);
            }
            elsewhere.extend(corners[2..].iter().map(|c| c.2));
        }
        assert!(
            left.len() > 50 && right.len() > 50,
            "{} {}",
            left.len(),
            right.len()
        );
        assert!(
            left.iter().all(|&l| l == left[0] && l < 60),
            "{:?}",
            &left[..20]
        );
        assert!(right.iter().all(|&l| l > 200), "{:?}", &right[..20]);
        assert!(elsewhere.iter().all(|&l| l > 200), "{:?}", &elsewhere[..20]);
    }

    #[test]
    fn the_land_before_a_wall_no_taller_than_a_fence_takes_no_shade_at_its_foot() {
        // The stages shade the feet of their walls of trees; the road's wall is a low one.
        let mut p = walled(31);
        p.land.light = Some(crate::sides::LandLight::even(250));
        for edge in &mut p.edge {
            edge.light = 250;
        }
        p.wall_total = 2.0;
        p.wall_height = 2.0;
        p.crown.clear();
        p.dense = None;
        p.wander = Default::default();
        let feet: Vec<u8> = (0..80).map(|k| if k < 56 { 20 + k } else { 250 }).collect();
        p.land.foot = [crate::sides::measure_foot(&feet), None];
        let (image, from) = built(&p, &p, false);
        let lights: Vec<u8> = image.faces[from..]
            .iter()
            .filter(|f| crate::course::is_geometry(f) && f[1] == 23)
            .filter(|f| (1000 * UNIT..1800 * UNIT).contains(&image.corner(f, 0)[0]))
            // (The land before the wall on the left: the floor behind it has its own light.)
            .filter(|f| {
                (0..4).all(|k| {
                    let z = f64::from(image.corner(f, k)[2]) / f64::from(UNIT);
                    z > 0.0 && z < p.wall_left + 0.5
                })
            })
            .flat_map(|f| f[0x14..0x18].to_vec())
            .collect();
        assert!(lights.len() > 200, "{}", lights.len());
        assert!(lights.iter().all(|&l| l > 200), "{:?}", &lights[..20]);
    }

    #[test]
    fn a_walls_shade_fades_out_over_the_land_before_its_foot() {
        // At the foot the land has the foot's shade, and a hand's width before it nearly so:
        // a narrow strip of land at a wall has no bright corner.
        assert_eq!(foot_shade(30, 240, 0.0), 30);
        assert!(foot_shade(30, 240, 0.3) < 40);
        // The shade thins evenly, and the open land beyond its reach is lit as open land.
        let half = foot_shade(30, 240, FOOT_SHADE_REACH / 2.0);
        assert!((130..=140).contains(&half), "{half}");
        assert_eq!(foot_shade(30, 240, FOOT_SHADE_REACH), 240);
        assert_eq!(foot_shade(30, 240, 3.0 * FOOT_SHADE_REACH), 240);
    }

    #[test]
    fn the_roads_edge_strip_borders_the_road_with_its_own_picture_on_each_side() {
        let p = walled(31);
        let (image, from) = built(&p, &p, false);
        // The left side (z positive) has the one picture, the right the other, each between the
        // road's edge and the strip's, and the land's picture lies beyond it.
        for (texture, left) in [(21u8, true), (22, false)] {
            // Away from the joins, where the ground eases to the stage's own.
            let faces: Vec<_> = faces_of(&image, from, texture)
                .into_iter()
                .filter(|f| (800.0..2000.0).contains(&f[0][0]))
                .collect();
            assert!(faces.len() > 100, "{texture}: {}", faces.len());
            for f in faces {
                for c in f {
                    let z = if left { c[2] } else { -c[2] };
                    assert!(
                        z > p.road_half - 0.01 && z < p.edge_half + 0.01,
                        "{texture}: {z}"
                    );
                }
            }
        }
        let land: Vec<_> = faces_of(&image, from, 23)
            .into_iter()
            .filter(|f| (800.0..2000.0).contains(&f[0][0]))
            .collect();
        assert!(land.len() > 100);
        for f in land {
            assert!(f.iter().all(|c| c[2].abs() >= p.edge_half - 0.01));
        }
    }

    /// A fade of the verge at one end of a road: from the stage's verge in the texture `texture`
    /// (dark) into the road's own (bright).
    fn a_verge_fade(end: RoadEnd, texture: u8, base: &Profile) -> EndFade {
        let (mut near, mut far) = (base.verge, base.verge);
        near.texture = texture;
        near.template[1] = texture;
        near.light = 40;
        far.light = 200;
        let mut first = [None; BANDS];
        let mut last = [None; BANDS];
        first[Band::Verge as usize] = Some(near);
        last[Band::Verge as usize] = Some(far);
        EndFade {
            end,
            first,
            last,
            cycle: [Vec::new(), Vec::new()],
            edge_cycle: [Vec::new(), Vec::new()],
        }
    }

    /// The faces of the course from `from` whose own picture is `own` and whose second is `over`,
    /// as (the metres along their middle, the second's opacity, 0 up to 1).
    fn laid_over(image: &CourseImage, from: usize, own: u8, over: u8) -> Vec<(f64, f64)> {
        let mut out: Vec<(f64, f64)> = image.faces[from..]
            .iter()
            .filter(|f| crate::course::is_geometry(f) && f[1] == own && f[0x21] == over)
            .map(|f| {
                let along = (0..4)
                    .map(|k| f64::from(image.corner(f, k)[0]) / f64::from(UNIT))
                    .sum::<f64>()
                    / 4.0;
                let opacity =
                    f64::from(f[0x22..0x26].iter().map(|&b| u32::from(b)).sum::<u32>()) / 1020.0;
                (along, opacity)
            })
            .collect();
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }

    /// The opacities go one way along the road, in small steps (a face is blended across its
    /// length, so a step between two faces is what shows).
    fn assert_smooth(shares: &[(f64, f64)], rising: bool) {
        assert!(shares.len() > 5, "{}", shares.len());
        for w in shares.windows(2) {
            let step = if rising {
                w[1].1 - w[0].1
            } else {
                w[0].1 - w[1].1
            };
            assert!(step >= -0.03, "{w:?}");
            assert!(step < 0.25, "{w:?}");
        }
    }

    #[test]
    fn near_a_join_the_stages_own_ground_pictures_fade_into_the_roads_with_no_step() {
        let (from, to) = (walled(31), walled(32));
        let ends = [
            Some(a_verge_fade(RoadEnd::Start, 40, &from)),
            Some(a_verge_fade(RoadEnd::Finish, 60, &to)),
        ];
        let (image, start) = built_by_hand(&from, &to, false, ends, [None; 2], Vec::new()).unwrap();
        let along = |f: &[[f64; 3]; 4]| f.iter().map(|c| c[0]).sum::<f64>() / 4.0;
        let (first, last) = (472.0, 2400.0);
        // The stage's own pictures are held while the road eases from the stage's end's width,
        // then the road's own is the face's picture with the stage's over it, fading out.
        let hold = ROAD_EASE;
        for (stage, at_start) in [(40u8, true), (60, false)] {
            let from_join = |x: f64| if at_start { x - first } else { last - x };
            let alone: Vec<f64> = faces_of(&image, start, stage)
                .iter()
                .map(|f| from_join(along(f)))
                .collect();
            let held = alone.iter().filter(|&&d| d < hold).count();
            // (The land of each side, one face across, in the rows of the hold.)
            assert!(held >= 4, "{stage}: {held} {alone:?}");
            assert!(
                alone.iter().all(|&d| d < hold + ROW + 2.0),
                "{stage} {alone:?}"
            );
            let mut over = laid_over(&image, start, 23, stage);
            for o in &mut over {
                o.0 = from_join(o.0);
            }
            over.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert_smooth(&over, false);
            assert!(over[0].1 > 0.9 && over[over.len() - 1].1 < 0.1, "{over:?}");
            assert!(
                over.iter().all(|o| o.0 < hold + END_FADE_LENGTH + ROW),
                "{over:?}"
            );
        }
        // Beyond the stretch the verge is the profile's own.
        let count = |texture: u8, a: f64, b: f64| {
            faces_of(&image, start, texture)
                .iter()
                .filter(|f| (a..b).contains(&along(f)))
                .count()
        };
        assert!(count(23, first + hold + END_FADE_LENGTH + 10.0, first + 800.0) > 50);
        assert_eq!(count(40, first + hold + END_FADE_LENGTH + 10.0, last), 0);
    }

    #[test]
    fn over_the_middle_the_first_pictures_fade_into_the_seconds_with_no_step() {
        let (from, mut to) = (walled(31), walled(32));
        to.verge.texture = 24;
        to.verge.template[1] = 24;
        let (image, start) = built(&from, &to, true);
        let (low, high) = (472.0, 2400.0);
        let (middle, half) = ((low + high) / 2.0, FADE_LENGTH / 2.0);
        // Before the middle the first's picture is the face's own (what the wheels feel) with the
        // second over it, after it the second's with the first over it: the second's share rises
        // the whole way from none to all.
        let before = laid_over(&image, start, 23, 24);
        let after: Vec<(f64, f64)> = laid_over(&image, start, 24, 23)
            .into_iter()
            .map(|(x, o)| (x, 1.0 - o))
            .collect();
        assert!(before.iter().all(|o| o.0 < middle + ROW), "{before:?}");
        assert!(after.iter().all(|o| o.0 > middle - ROW), "{after:?}");
        let shares: Vec<(f64, f64)> = before.iter().chain(&after).copied().collect();
        assert_smooth(&shares, true);
        assert!(
            shares[0].1 < 0.1 && shares[shares.len() - 1].1 > 0.9,
            "{shares:?}"
        );
        assert!(
            (shares[0].0 - (middle - half)).abs() < 3.0 * ROW,
            "{shares:?}"
        );
        // Outside the fade each has its own picture alone, none of the other's.
        let alone = |texture: u8, other: u8| {
            image.faces[start..]
                .iter()
                .filter(|f| {
                    crate::course::is_geometry(f)
                        && f[1] == texture
                        && f[0x21] == 0
                        && f[0x22..0x26].iter().all(|&b| b == 0)
                })
                .map(|f| f64::from(image.corner(f, 0)[0]) / f64::from(UNIT))
                .filter(|&x| x < middle - half - ROW || x > middle + half + ROW)
                .count()
                + usize::from(other == 0)
        };
        assert!(alone(23, 24) > 20 && alone(24, 23) > 20);
        let early = faces_of(&image, start, 24)
            .iter()
            .filter(|f| f[0][0] < middle - half - ROW)
            .count();
        assert_eq!(early, 0);
    }

    #[test]
    fn every_face_of_a_wall_is_drawn_from_both_sides_and_lit_behind() {
        let p = walled(31);
        let (image, first) = built(&p, &p, false);
        let walls: Vec<&[u8; FACE]> = image.faces[first..]
            .iter()
            .filter(|f| crate::course::is_geometry(f) && f[1] == 31)
            .collect();
        assert!(!walls.is_empty());
        for f in walls {
            assert_ne!(f[0] & TWO_SIDED, 0);
            // A back with no light of its own is lit as the front is.
            assert!(f[0x28..0x2C].iter().any(|&light| light != 0) || f[0x14..0x18] == [0; 4]);
        }
    }

    #[test]
    fn a_wall_row_that_ends_in_a_point_has_no_face() {
        // The first stage's wall has a crown, the second's has none: the crown stands for the first
        // half of the road, and a face of it that would have no height at one end is a triangle.
        let (mut from, to) = (walled(31), walled(32));
        let mut crown = from.terrain;
        crown.texture = 77;
        crown.template[1] = 77;
        from.crown = vec![(crown, 3.0)];
        let (image, start) = built(&from, &to, false);
        let crowns = faces_of(&image, start, 77);
        assert!(crowns.len() > 20, "{}", crowns.len());
        for face in crowns {
            for a in 0..4 {
                for b in a + 1..4 {
                    let apart = (0..3).any(|k| (face[a][k] - face[b][k]).abs() > 0.01);
                    assert!(apart, "{face:?}");
                }
            }
        }
    }

    #[test]
    fn the_land_beside_a_join_goes_on_in_the_order_the_stage_lays_its_pictures() {
        let (from, to) = (walled(31), walled(32));
        let mut start = a_verge_fade(RoadEnd::Start, 40, &from);
        let pictures = |texture: u8| {
            let mut style = from.verge;
            style.texture = texture;
            style.template[1] = texture;
            style
        };
        // The stage's land has three pictures in turn on its left, the nearest to the join first.
        start.cycle = [vec![pictures(70), pictures(71), pictures(72)], Vec::new()];
        let ends = [Some(start), None];
        let (image, first) = built_by_hand(&from, &to, false, ends, [None; 2], Vec::new()).unwrap();
        let join = 472.0;
        let mut seen = std::collections::BTreeMap::new();
        for texture in [70, 71, 72] {
            for f in faces_of(&image, first, texture) {
                let along = f.iter().map(|c| c[0]).sum::<f64>() / 4.0;
                let across = f.iter().map(|c| c[2]).sum::<f64>() / 4.0;
                assert!(across.abs() > 1.0);
                let row = ((along - join) / ROW).floor() as i64;
                assert_eq!(seen.insert((row, across < 0.0), texture), None, "row {row}");
            }
        }
        // All on one side, each row of the join's first rows with the picture before the stage's
        // first, then the ones before it; and none beyond the fade.
        let sides: std::collections::BTreeSet<bool> = seen.keys().map(|k| k.1).collect();
        assert_eq!(sides.len(), 1, "{seen:?}");
        assert!(seen.len() >= 8, "{seen:?}");
        for (&(row, _), &texture) in &seen {
            let expected = 70 + (2 - row.rem_euclid(3)) as u8;
            assert_eq!(texture, expected, "row {row}");
            assert!(
                (row as f64) < (ROAD_EASE + END_FADE_LENGTH) / ROW,
                "row {row}"
            );
        }
        assert!(seen.contains_key(&(0, *sides.iter().next().unwrap())));
    }

    #[test]
    fn the_edge_strip_beside_a_join_goes_on_in_the_order_the_stage_lays_its_pictures() {
        let (from, to) = (walled(31), walled(32));
        let mut start = a_verge_fade(RoadEnd::Start, 40, &from);
        let pictures = |texture: u8| {
            let mut style = from.edge[0];
            style.texture = texture;
            style.template[1] = texture;
            style
        };
        start.edge_cycle = [vec![pictures(80), pictures(81)], Vec::new()];
        let ends = [Some(start), None];
        let (image, first) = built_by_hand(&from, &to, false, ends, [None; 2], Vec::new()).unwrap();
        let join = 472.0;
        let mut seen = std::collections::BTreeMap::new();
        for texture in [80, 81] {
            for f in faces_of(&image, first, texture) {
                let along = f.iter().map(|c| c[0]).sum::<f64>() / 4.0;
                let row = ((along - join) / ROW).floor() as i64;
                assert_eq!(seen.insert(row, texture), None, "row {row}");
            }
        }
        assert!(seen.len() >= 8, "{seen:?}");
        for (&row, &texture) in &seen {
            assert_eq!(texture, 80 + (1 - row.rem_euclid(2)) as u8, "row {row}");
        }
        assert!(seen.contains_key(&0));
    }

    #[test]
    fn the_roads_last_row_ends_where_the_stages_ground_begins_under_it() {
        fn point(x: f64, y: f64, z: f64) -> [i32; 3] {
            [x, y, z].map(|v| (v * f64::from(UNIT)) as i32)
        }
        // The quad of the road between `x0` and `x1` metres along, `y` high, as its points.
        fn quad(image: &mut CourseImage, x0: f64, x1: f64, y: f64) -> [[usize; 2]; 2] {
            let first = image.points.len();
            for (x, z) in [(x0, -4.0), (x0, 4.0), (x1, -4.0), (x1, 4.0)] {
                image.points.push(point(x, y, z));
            }
            [[first, first + 1], [first + 2, first + 3]]
        }
        let mut image = straight(60, 0, 0);
        let mut land = Land::default();
        land.add_face(&[
            point(1000.0, 5.0, -10.0),
            point(1000.0, 5.0, 10.0),
            point(1020.0, 5.0, -10.0),
            point(1020.0, 5.0, 10.0),
        ]);
        // Over it from the start: the whole face is on it.
        let on = quad(&mut image, 1004.0, 1012.0, 5.1);
        assert_eq!(stage_ground_from(&land, &image, on), Some(0.0));
        // Its end is on the ground a quarter of the way along.
        let entering = quad(&mut image, 992.0, 1008.0, 5.0);
        let from = stage_ground_from(&land, &image, entering).unwrap();
        assert!((from - 0.5).abs() < 0.03, "{from}");
        // Under the surface by more than `ON_LAND`: another level of ground.
        let under = quad(&mut image, 1004.0, 1012.0, 3.0);
        assert_eq!(stage_ground_from(&land, &image, under), None);
        // Beside it, where the stage has none.
        let beside = quad(&mut image, 1030.0, 1038.0, 5.0);
        assert_eq!(stage_ground_from(&land, &image, beside), None);
    }

    #[test]
    fn the_ground_fade_at_an_end_is_shorter_on_a_short_road_and_none_on_the_shortest() {
        assert_eq!(EndFade::length(2000.0), Some(END_FADE_LENGTH));
        // 600 m: 100 m at each end beside the middle's 400.
        assert_eq!(EndFade::length(600.0), Some(100.0));
        assert_eq!(
            EndFade::length(FADE_LENGTH + 2.0 * END_FADE_LEAST - 1.0),
            None
        );
        let own = walled(31);
        let fade = a_verge_fade(RoadEnd::Finish, 40, &own);
        // From the join at the finish the share is 0 at the join and 1 at the stretch's far end.
        let share = fade.share_at(1999.0, 2000.0).unwrap();
        assert!(share < 0.01);
        // The stage's own pictures are kept for the first metres, where the road still eases.
        let hold = ROAD_EASE;
        assert_eq!(fade.share_at(2000.0 - hold, 2000.0), Some(0.0));
        // Past the stretch the plain pictures begin.
        let far = hold + END_FADE_LENGTH;
        assert_eq!(
            fade.share_at(2000.0 - far - 0.2 * END_FADE_LENGTH, 2000.0),
            None
        );
        assert!(fade.share_at(2000.0 - far + 1.0, 2000.0).unwrap() > 0.99);
    }

    #[test]
    fn a_rung_of_an_end_fade_eases_its_light_and_keeps_the_roads_switches() {
        let own = walled(31);
        let fade = a_verge_fade(RoadEnd::Start, 40, &own);
        let band = Band::Verge as usize;
        let mut plain = own.verge;
        plain.switches = 0x12;
        let (stage, road) = (
            fade.rung(&plain, band, 0, 0.5),
            fade.rung(&plain, band, 1, 0.5),
        );
        assert_eq!((stage.light, road.light), (120, 120));
        assert_eq!((stage.texture, road.texture), (40, own.verge.texture));
        assert_eq!((stage.switches, road.switches), (0x12, 0x12));
        assert_eq!(fade.rung(&plain, band, 0, 0.0).light, 40);
        // A band the stage has none for keeps the road's.
        assert_eq!(
            fade.rung(&plain, Band::Road as usize, 0, 0.5).texture,
            plain.texture
        );
    }

    #[test]
    fn a_backdrop_wall_stands_behind_the_wall_and_rises_over_it() {
        let p = walled(31);
        let (image, from) = built(&p, &p, false);
        let walls = faces_of(&image, from, 31);
        let tops = |near: bool| {
            walls
                .iter()
                .filter(|f| {
                    f.iter()
                        .all(|c| (c[2] > 0.0) && ((c[2] < p.wall_left + 1.0) == near))
                })
                .flat_map(|f| f.iter().map(|c| c[1]))
                .fold(f64::MIN, f64::max)
        };
        let (front, back) = (tops(true), tops(false));
        assert!(front > 50.0 + 6.0, "the wall itself: {front}");
        assert!(
            back > front + 4.0,
            "the backdrop rises over it: {back} over {front}"
        );
        // It is behind the wall, a gap away, and no face spans the gap.
        for f in &walls {
            let near = f.iter().any(|c| c[2] < p.wall_left + 1.0);
            let far = f.iter().any(|c| c[2] > p.wall_left + BACK_GAP - 1.0);
            assert!(!(near && far), "a face across the gap: {f:?}");
        }
    }

    #[test]
    fn the_backdrops_stand_as_tall_as_the_wall_from_the_first_row_of_a_join() {
        let p = walled(31);
        let terrain = Terrain::new(&p, &p, 1000.0, 7, [None; 2], &NO_FIXES);
        // The top of the wall's rows and of the backdrop's at the road's first row.
        let stations = terrain.side(&widths(), 0.0, 0, true);
        let top = |band: Band| {
            stations
                .iter()
                .filter(|s| s.inward == band && s.covered)
                .map(|s| s.up)
                .fold(f64::MIN, f64::max)
        };
        let (wall, backdrop) = (top(Band::Wall), top(Band::Back));
        assert!(wall > 2.0, "the wall at the join: {wall}");
        assert!(
            backdrop >= wall - 1.0,
            "the backdrop at the join is as tall as the wall: {backdrop} against {wall}"
        );
    }

    /// The height of a band's stack (its rows together) on the left, at `along` metres.
    fn stack_tall(terrain: &Terrain, along: f64, band: Band) -> f64 {
        let stations = terrain.side(&widths(), along, 0, true);
        let tops: Vec<f64> = stations
            .iter()
            .filter(|s| s.inward == band && s.covered)
            .map(|s| s.up)
            .collect();
        let Some(first) = stations.iter().position(|s| s.inward == band && s.covered) else {
            return 0.0;
        };
        tops.iter().copied().fold(f64::MIN, f64::max) - stations[first - 1].up
    }

    #[test]
    fn a_see_through_wall_counted_as_one_has_its_dense_layer_behind_it() {
        let mut opaque = walled(31);
        opaque.walls = 1;
        opaque.dense = Some(Dense {
            style: opaque.terrain,
            alternates: Vec::new(),
            height: 10.0,
            crown: Vec::new(),
        });
        let mut see_through = opaque.clone();
        see_through.wall = see_through.wall.map(|w| Style {
            kind: w.kind | TWO_SIDED,
            ..w
        });
        // The first end's wall is see-through, the second's is not: the backdrop stands for the
        // first's half of the road, from its first metre, and not after.
        let terrain = Terrain::new(&see_through, &opaque, 1000.0, 7, [None; 2], &NO_FIXES);
        assert!(
            stack_tall(&terrain, 0.0, Band::Back) > 0.0,
            "from the first metre"
        );
        for along in [100.0, 490.0] {
            let tall = stack_tall(&terrain, along, Band::Back);
            assert!(tall >= 8.0 - 1e-6, "at {along} m: {tall}");
        }
        for along in [510.0, 900.0, 1000.0] {
            assert_eq!(stack_tall(&terrain, along, Band::Back), 0.0, "at {along} m");
        }
    }

    #[test]
    fn a_wood_behind_the_fence_of_a_stage_of_hedges_goes_on_as_itself() {
        // The stage's usual wall is a hedge 2 m tall; where it ends a wood stands 30 m out
        // behind its fence, 14 m tall in faces of 10 m (a crown over them).
        let mut hedged = shaped(2.0);
        hedged.walls = 1;
        hedged.meeting.sides[0].wall = Some(Barrier {
            distance: 7.0,
            height: 1.5,
            face: 1.5,
            foot: 0.0,
            style: hedged.terrain,
            kept: 0.0,
            short: 0.0,
        });
        let mut wood = hedged.terrain;
        wood.texture = 99;
        hedged.meeting.sides[0].far = Some(Barrier {
            distance: 30.0,
            height: 14.0,
            face: 10.0,
            foot: 0.0,
            style: wood,
            kept: 0.0,
            short: 0.0,
        });
        let terrain = Terrain::new(&hedged, &hedged, 2000.0, 7, [None; 2], &NO_FIXES);
        let back = |along: f64| -> Vec<Station> {
            (terrain.side(&widths(), along, 0, true).into_iter())
                .filter(|s| s.inward == Band::Back)
                .collect()
        };
        // Behind the fence the wood stands in its own picture, one face of its own height:
        // not the hedge's picture as tall as the wood.
        for along in [0.0, 8.0] {
            let rows = back(along);
            assert!(
                rows.iter()
                    .all(|s| s.fence.is_some_and(|f| f.texture == 99))
            );
            assert!(
                (stack_tall(&terrain, along, Band::Back) - 10.0).abs() < 1e-6,
                "at {along} m: {}",
                stack_tall(&terrain, along, Band::Back)
            );
        }
        // Once the fence has closed nothing stands behind the hedge.
        assert_eq!(stack_tall(&terrain, 300.0, Band::Back), 0.0);
        // The other side has no fence and no wood: no backdrop stands at the join, where one
        // in the hedge's picture would be a sheet behind the hedge.
        let right = |along: f64| -> f64 {
            let side = terrain.side(&widths(), along, 0, false);
            let foot = (side.iter().find(|s| s.inward == Band::Gap)).map_or(0.0, |s| s.up);
            (side.iter().filter(|s| s.inward == Band::Back))
                .map(|s| s.up - foot)
                .fold(0.0, f64::max)
        };
        for along in [0.0, 8.0, 40.0] {
            assert!(right(along).abs() < 1e-6, "at {along} m: {}", right(along));
        }
    }

    #[test]
    fn the_one_tree_wall_behind_a_stages_fence_runs_on_to_where_the_fence_closes() {
        // The stage ends in a fence 7 m out with its one tree wall 30 m out.
        let mut fenced = shaped(8.0);
        fenced.walls = 1;
        fenced.meeting.sides[0].wall = Some(Barrier {
            distance: 7.0,
            height: 1.5,
            face: 1.5,
            foot: 0.0,
            style: fenced.terrain,
            kept: 0.0,
            short: 0.0,
        });
        fenced.meeting.sides[0].far = Some(Barrier {
            distance: 30.0,
            height: 14.0,
            face: 14.0,
            foot: 0.0,
            style: fenced.terrain,
            kept: 0.0,
            short: 0.0,
        });
        let terrain = Terrain::new(&fenced, &fenced, 2000.0, 7, [None; 2], &NO_FIXES);
        let place = |along: f64, band: Band| {
            terrain
                .side(&widths(), along, 0, true)
                .iter()
                .find(|s| s.inward == band && s.covered)
                .map(|s| s.left)
                .unwrap()
        };
        // At the join the tree wall stands where the stage's does, at its height.
        assert!((place(0.0, Band::Back) - 30.0).abs() < 1e-6);
        assert!((stack_tall(&terrain, 0.0, Band::Back) - 14.0).abs() < 1e-6);
        // While the fence runs the tree wall stands behind it, and comes in as the fence goes
        // out: where the fence closes the two are together, and the road's wall goes on.
        let mut closing = None;
        for metre in 0..200 {
            let along = f64::from(metre);
            let (fence, back) = (place(along, Band::Wall), place(along, Band::Back));
            if stack_tall(&terrain, along, Band::Back) == 0.0 {
                closing = Some(metre);
                break;
            }
            assert!(back >= fence + 1.0 - 1e-6, "at {along} m: {fence} {back}");
            assert!(
                back <= 30.0 + 1e-6,
                "never farther than the stage's: {back}"
            );
        }
        let closing = closing.expect("the fence closes within 200 m");
        assert!(closing >= FUNNEL_LEAST as i32, "{closing}");
        let before = f64::from(closing) - 0.01;
        let gap = place(before, Band::Back) - place(before, Band::Wall);
        assert!(
            gap < 1.5,
            "the tree wall has come in to the fence's end: {gap}"
        );
        // From there on the road's own wall stands, and no second one (the end has one wall).
        let after = f64::from(closing) + 20.0;
        assert!(stack_tall(&terrain, after, Band::Wall) > 3.0);
        assert_eq!(stack_tall(&terrain, after, Band::Back), 0.0);
    }

    #[test]
    fn a_crowned_dense_layer_stands_no_taller_than_the_wall_before_it() {
        // The wall is 8 m tall; the stage's dense layer is 12 m with a crown of 4 m.
        let p = walled(31);
        let crown = p.terrain;
        let layer = |crown: Vec<(Style, f64)>| Dense {
            style: p.terrain,
            alternates: Vec::new(),
            height: 12.0,
            crown,
        };
        let mut crowned = p.clone();
        crowned.dense = Some(layer(vec![(crown, 4.0)]));
        let terrain = Terrain::new(&crowned, &crowned, 1000.0, 7, [None; 2], &NO_FIXES);
        let rows = |terrain: &Terrain| -> Vec<f64> {
            let stations = terrain.side(&widths(), 500.0, 0, true);
            let first = stations
                .iter()
                .position(|s| s.inward == Band::Back && s.covered)
                .unwrap();
            stations[first - 1..]
                .windows(2)
                .take_while(|w| w[1].inward == Band::Back && w[1].covered)
                .map(|w| w[1].up - w[0].up)
                .collect()
        };
        let wall = stack_tall(&terrain, 500.0, Band::Wall);
        let back = rows(&terrain);
        assert!(
            (back[0] - wall).abs() < 1e-6,
            "the layer is as tall as the wall's first row: {back:?}"
        );
        assert!(
            (back[1] - 4.0).abs() < 1e-6,
            "the crown keeps its height: {back:?}"
        );
        // A layer with no crown over it is a line of trees of its own: it keeps its height.
        let mut bare = p.clone();
        bare.dense = Some(layer(Vec::new()));
        let terrain = Terrain::new(&bare, &bare, 1000.0, 7, [None; 2], &NO_FIXES);
        assert!(
            (rows(&terrain)[0] - 12.0).abs() < 1e-6,
            "{:?}",
            rows(&terrain)
        );
    }

    #[test]
    fn the_backdrop_begins_right_behind_the_wall_at_a_join_and_opens_to_its_distance() {
        let p = walled(31);
        let terrain = Terrain::new(&p, &p, 1000.0, 7, [None; 2], &NO_FIXES);
        let behind = |along: f64| {
            let stations = terrain.side(&widths(), along, 0, true);
            let at = |band: Band| {
                stations
                    .iter()
                    .find(|s| s.inward == band && s.covered)
                    .map(|s| s.left)
                    .unwrap()
            };
            at(Band::Back) - at(Band::Wall)
        };
        for end in [0.0, 1000.0] {
            assert!(
                (behind(end) - BACK_MEET).abs() < 1e-6,
                "at the join the two stand together: {}",
                behind(end)
            );
        }
        assert!((behind(500.0) - BACK_GAP).abs() < 1e-6, "{}", behind(500.0));
        let opening = behind(BACK_OPENS / 2.0);
        assert!(BACK_MEET < opening && opening < BACK_GAP, "{opening}");
    }

    #[test]
    fn the_ground_behind_the_wall_is_floored_to_each_backdrop() {
        let p = walled(31);
        let (image, from) = built(&p, &p, false);
        // Nearly level faces of the land's picture, lying beside the road, outside the wall's foot,
        // at a mid-road row.
        let floors: Vec<[[f64; 3]; 4]> = faces_of(&image, from, p.verge.texture)
            .into_iter()
            .filter(|f| {
                let mid = (f[0][0] + f[3][0]) / 2.0;
                (1200.0..1300.0).contains(&mid)
                    && f.iter().all(|c| (c[1] - f[0][1]).abs() < 2.0)
                    && f.iter().all(|c| c[2].abs() > p.wall_left - 0.5)
            })
            .collect();
        // Each side has one floor from the wall's foot to the first backdrop and one from it to the
        // second.
        for side in [1.0, -1.0] {
            for k in 0..2 {
                let (near, far) = (
                    p.wall_left + BACK_GAP * f64::from(k),
                    p.wall_left + BACK_GAP * f64::from(k + 1),
                );
                assert!(
                    floors.iter().any(|f| {
                        let across: Vec<f64> = f.iter().map(|c| side * c[2]).collect();
                        let (low, high) = across
                            .iter()
                            .fold((f64::MAX, f64::MIN), |(l, h), &v| (l.min(v), h.max(v)));
                        (low - near).abs() < 1.0 && (high - far).abs() < 1.0
                    }),
                    "a floor from {near} to {far} on the side {side}: {floors:?}"
                );
            }
        }
    }

    #[test]
    fn the_floor_keeps_the_width_of_the_stages_faces_as_the_backdrop_closes_on_the_wall() {
        // The stage ends in a fence 7 m out with its tree wall 30 m out: the floor between them
        // is three faces wide; the other end has no fence and its backdrop stands 6 m behind
        // the wall.
        let mut fenced = shaped(8.0);
        fenced.meeting.sides[0].wall = Some(Barrier {
            distance: 7.0,
            height: 1.5,
            face: 1.5,
            foot: 0.0,
            style: fenced.terrain,
            kept: 0.0,
            short: 0.0,
        });
        fenced.meeting.sides[0].far = Some(Barrier {
            distance: 30.0,
            height: 14.0,
            face: 14.0,
            foot: 0.0,
            style: fenced.terrain,
            kept: 0.0,
            short: 0.0,
        });
        let other = shaped(8.0);
        let terrain = Terrain::new(&fenced, &other, 2000.0, 7, [None; 2], &NO_FIXES);
        let floor_widths = |along: f64| -> Vec<f64> {
            let stations = terrain.side(&widths(), along, 0, true);
            let first = stations
                .iter()
                .position(|s| s.inward == Band::Floor || s.inward == Band::Gap)
                .unwrap();
            // From the wall's foot (the station before the wall's rows) over the floors to the
            // backdrop's foot.
            let foot = stations[..first]
                .iter()
                .rposition(|s| s.inward == Band::Verge)
                .unwrap();
            let gap = stations.iter().position(|s| s.inward == Band::Gap).unwrap();
            let mut at: Vec<f64> = vec![stations[foot].left];
            at.extend(
                stations[first..=gap]
                    .iter()
                    .filter(|s| s.inward == Band::Floor || s.inward == Band::Gap)
                    .map(|s| s.left),
            );
            at.windows(2).map(|w| w[1] - w[0]).collect()
        };
        // At the join the three faces are as wide as the stage's.
        let join = floor_widths(0.0);
        assert_eq!(join.len(), 3, "{join:?}");
        assert!(
            join.iter().all(|w| (w - 23.0 / 3.0).abs() < 1e-6),
            "{join:?}"
        );
        // Where the backdrop has closed to 6 m the floor is one face of that width, the stations
        // beyond it meet at the backdrop's foot: none is a streak of the picture.
        let closed = floor_widths(1900.0);
        let faces: Vec<f64> = closed.iter().copied().filter(|w| *w > LAND_LEAST).collect();
        assert_eq!(faces.len(), 1, "{closed:?}");
        assert!((faces[0] - 6.0).abs() < 0.5, "{closed:?}");
    }

    #[test]
    fn the_floor_before_a_backdrop_lies_behind_the_stages_tree_wall_from_the_first_row() {
        let mut p = walled(31);
        let tall = p.terrain;
        for side in &mut p.meeting.sides {
            side.up = vec![Some(0.0); 161];
            side.wall = Some(Barrier {
                distance: p.wall_left,
                height: 14.0,
                face: 14.0,
                foot: 0.0,
                style: tall,
                kept: 20.0,
                short: 0.0,
            });
        }
        let (image, at) = built(&p, &p, false);
        // Nearly level faces of the land's picture beyond the wall's foot in the road's first row
        // (the stage's tree wall stands there, the road's backdrop behind it): the floor between.
        let floors: Vec<[[f64; 3]; 4]> = faces_of(&image, at, p.verge.texture)
            .into_iter()
            .filter(|f| {
                f.iter()
                    .all(|c| c[0] < 481.0 && c[2].abs() > p.wall_left - 0.5)
                    && f.iter().all(|c| (c[1] - f[0][1]).abs() < 2.0)
            })
            .collect();
        for side in [1.0, -1.0] {
            assert!(
                floors.iter().any(|f| f.iter().all(|c| c[2] * side > 0.0)),
                "no floor behind the tree wall on the side {side}"
            );
        }
    }

    #[test]
    fn a_backdrop_of_a_dense_layer_is_laid_in_its_pictures_and_has_no_land_beyond() {
        let mut p = walled(31);
        let mut dense = p.terrain;
        dense.texture = 77;
        dense.template[1] = 77;
        p.dense = Some(Dense {
            style: dense,
            alternates: Vec::new(),
            height: 12.0,
            crown: Vec::new(),
        });
        let (image, from) = built(&p, &p, false);
        // Away from the joins the faces beyond the wall's gap are the dense layer's pictures...
        let away = |f: &[[f64; 3]; 4]| (1200.0..1300.0).contains(&f[0][0]);
        let back = |f: &[[f64; 3]; 4]| f.iter().all(|c| c[2].abs() > p.wall_left + BACK_GAP - 1.0);
        let standing = faces_of(&image, from, 77);
        assert!(
            standing.iter().filter(|f| away(f) && back(f)).count() > 0,
            "the backdrop is the dense layer's"
        );
        let plain = faces_of(&image, from, 31);
        assert!(
            plain.iter().all(|f| !(away(f) && back(f))),
            "no backdrop of the wall's pictures"
        );
        // ... and no land lies beyond them: the ground ends at the backdrop's foot.
        let beyond: Vec<_> = faces_of(&image, from, p.verge.texture)
            .into_iter()
            .filter(|f| away(f) && f.iter().all(|c| c[2].abs() > p.wall_left + BACK_GAP + 1.0))
            .collect();
        assert!(beyond.is_empty(), "{beyond:?}");
    }

    #[test]
    fn a_backdrop_has_the_crown_rows_its_stage_stacks_over_the_dense_layer_and_no_others() {
        let p = walled(31);
        let style = |texture: u8| {
            let mut s = p.terrain;
            s.texture = texture;
            s.template[1] = texture;
            s
        };
        let crowned = |crown: Vec<(Style, f64)>| {
            let mut q = p.clone();
            q.dense = Some(Dense {
                style: style(77),
                alternates: Vec::new(),
                height: 9.0,
                crown,
            });
            q
        };
        let away = |f: &[[f64; 3]; 4]| (1200.0..1300.0).contains(&f[0][0]);
        let back = |f: &[[f64; 3]; 4]| f.iter().all(|c| c[2].abs() > p.wall_left + BACK_GAP - 1.0);
        let count = |q: &Profile, texture: u8| {
            let (image, from) = built(q, q, false);
            faces_of(&image, from, texture)
                .iter()
                .filter(|f| away(f) && back(f))
                .count()
        };
        let two = crowned(vec![(style(78), 4.5)]);
        let one = crowned(Vec::new());
        assert!(count(&two, 78) > 0, "the crown row is laid over the layer");
        assert_eq!(count(&one, 78), 0, "an end with one row has no second");
        assert!(count(&one, 77) > 0);
    }

    #[test]
    fn a_backdrop_with_no_dense_layer_keeps_the_walls_pictures_and_the_land_beyond() {
        let p = walled(31);
        assert!(p.dense.is_none());
        let (image, from) = built(&p, &p, false);
        let beyond = faces_of(&image, from, p.verge.texture)
            .iter()
            .filter(|f| (1200.0..1300.0).contains(&f[0][0]))
            .filter(|f| f.iter().all(|c| c[2].abs() > p.wall_left + BACK_GAP + 1.0))
            .count();
        assert!(beyond > 0, "the land runs on beyond the backdrop");
    }

    #[test]
    fn a_low_wall_has_no_backdrop_and_the_land_rises_beyond_it() {
        let mut p = walled(31);
        p.wall_height = 2.0;
        p.wall_total = 3.0;
        assert!(!p.tree_wall());
        let (image, from) = built(&p, &p, false);
        // Away from the joins: nothing stands up behind the wall (the faces of the wall's
        // pictures are all at the wall's own distance)...
        let walls = faces_of(&image, from, 31);
        let behind: Vec<_> = walls
            .iter()
            .filter(|f| (1200.0..1300.0).contains(&f[0][0]))
            .filter(|f| f.iter().all(|c| c[2].abs() > p.wall_left + BACK_GAP - 1.0))
            .collect();
        assert!(behind.is_empty(), "{behind:?}");
        // ... and the land beyond it rises.
        let highest = faces_of(&image, from, p.verge.texture)
            .iter()
            .filter(|f| (1200.0..1300.0).contains(&f[0][0]))
            .flat_map(|f| f.iter().map(|c| c[1]))
            .fold(f64::MIN, f64::max);
        assert!(highest > 50.0 + HILL_SLOPE * HILL_STEP, "{highest}");
    }

    #[test]
    fn the_road_is_as_wide_as_the_stages_where_it_starts_and_eases_to_its_own() {
        let mut p = walled(31);
        p.road_half = 4.0;
        p.join_road_half = 2.0;
        let (image, from) = built(&p, &p, false);
        // The widest the road reaches across at its corners along a stretch (the faces across
        // the centre line).
        let half = |x0: f64, x1: f64| {
            faces_of(&image, from, p.road.texture)
                .iter()
                .filter(|f| f.iter().any(|c| c[2] < 0.0) && f.iter().any(|c| c[2] > 0.0))
                .flat_map(|f| f.iter())
                .filter(|c| (x0..x1).contains(&c[0]))
                .map(|c| c[2].abs())
                .fold(0.0, f64::max)
        };
        // At the stages' own ends (the road runs from 472 to 2400) it is as wide as theirs.
        assert!(
            (half(471.5, 472.5) - 2.0).abs() < 0.1,
            "{}",
            half(471.5, 472.5)
        );
        assert!(
            (half(1400.0, 1450.0) - 4.0).abs() < 0.1,
            "{}",
            half(1400.0, 1450.0)
        );
        assert!(
            (half(2399.5, 2400.5) - 2.0).abs() < 0.1,
            "{}",
            half(2399.5, 2400.5)
        );
    }

    #[test]
    fn over_the_fade_one_kind_of_wall_stands_at_any_place_the_nearer_stages() {
        let (from, to) = (walled(31), walled(32));
        let (image, start) = built(&from, &to, true);
        let along = |f: &[[f64; 3]; 4]| f.iter().map(|c| c[0]).sum::<f64>() / 4.0;
        let (first, second) = (faces_of(&image, start, 31), faces_of(&image, start, 32));
        let (low, high) = (472.0, 2400.0);
        let mid = (low + high) / 2.0;
        // Away from the joins, the first stage's wall stands up to the middle of the road and
        // only the second's after it, the fade or not: never both over one stretch.
        let count = |faces: &[[[f64; 3]; 4]], a: f64, b: f64| {
            faces
                .iter()
                .filter(|f| (a..b).contains(&along(f)) && f[0][2] > 0.0)
                .count()
        };
        assert!(count(&first, low, mid - 20.0) > 50);
        assert_eq!(count(&second, low, mid - 20.0), 0);
        assert!(count(&second, mid + 20.0, high) > 50);
        assert_eq!(count(&first, mid + 20.0, high), 0);
    }
}
