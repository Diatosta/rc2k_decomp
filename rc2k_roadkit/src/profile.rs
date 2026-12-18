//! What the ground beside a stage's route looks like on an ordinary stretch of it, measured from
//! the stage's own faces: the road's and the ground's widths, the textures of the road, the verge,
//! the hedge walls and the terrain, how high the walls stand, and the objects (trees, signs)
//! standing beside the route (`roadside`). The stretch lies inside the stage, past its start and
//! finish areas, a given distance from the end the road joins. The generated road is built from
//! these so that it looks like the stage it joins.

use super::BuildError;
use super::course::{CourseImage, FACE, UNIT, dword, is_geometry, is_ground, is_object, switches};
use super::land::{LAND_FACE, Land, land_spread};
use super::maths;
use super::roadside::{self, Roadside, Seen};
use super::sides::{
    HILL_OFFSETS, Hills, LandFace, LandLook, STRETCH, WallSlice, Wander, measure_foot, measure_land,
};
use crate::cheap::Map as HashMap;
use std::collections::{BTreeMap, HashSet};

/// How many metres of the route are measured, from `SKIP` metres in from the end.
pub const WINDOW: f64 = 1500.0;
/// The metres at the route's end left unmeasured: a stage's start and finish areas (stands, boards,
/// gantries and containers stand within 300 m of the timed lines, which are 60 m in) are not what
/// the rest of it looks like.
pub const SKIP: f64 = 600.0;
/// The pictures at the route's very end (its last `RIM_WINDOW` metres) are measured too: the road
/// begins in them, then turns into what the rest of the stage looks like.
pub const RIM_WINDOW: f64 = 150.0;
/// The road's width at the route's very end is measured over its last `JOIN_WINDOW` metres.
const JOIN_WINDOW: f64 = 30.0;
/// The metres beside the route the faces measured lie in.
const REACH: f64 = 150.0;
/// The share of a style's faces, brightest last, whose light the generated faces take.
const LIGHT_PERCENTILE: usize = 75;
/// The metres from the route beyond which an object is not taken as beside it.
const OBJECT_REACH: f64 = 80.0;
/// A wall is a face this steep or steeper (its normal's vertical share): the stages' walls
/// stand upright or lean a little; a slope that leans more is a hillside, the land itself.
const WALL_STEEPNESS: f64 = 0.25;
/// The least a wall's face runs along the route, in metres.
const WALL_FACE_LEAST: f64 = 6.0;
/// A ground face that comes this near the road's edge (metres) borders the road: it is its edge
/// strip.
const EDGE_NEAR: f64 = 1.0;
/// The edge strip's width is at least and at most this many metres.
const EDGE_LEAST: f64 = 0.5;
const EDGE_MOST: f64 = 12.0;
/// Terrain is a face this level or more.
const TERRAIN_LEVEL: f64 = 0.6;
/// The roads and verges are looked for this near the route, in metres.
const GROUND_REACH: f64 = 25.0;
/// Walls are looked for this near the route, in metres.
const WALL_REACH: f64 = 30.0;

/// The wall heights, in metres, from which a wall counts as woods: none below the first, all of it
/// at the second; and how many objects a kilometre beside the route make it all woods; and the
/// share the wall has in how wooded the scenery is (the objects have the rest).
/// The least height (metres, the wall's faces stacked) of a wall of trees: the hedges and the
/// low walls of the stages are all lower, the tree walls all taller.
pub const TREE_WALL_LEAST: f64 = 7.0;
const WOODLAND_WALL: (f64, f64) = (2.0, 6.0);
const WOODLAND_OBJECTS_PER_KM: f64 = 50.0;
const WOODLAND_WALL_SHARE: f64 = 0.6;

/// The metres beside the ground's edge at which the land's rise is measured (for a route without a
/// wall, out to the last of them).
const SHOULDER_OFFSETS: [f64; 11] = [1.0, 2.0, 3.0, 4.5, 6.0, 8.0, 10.0, 13.0, 16.0, 20.0, 24.0];
/// The metres beside the ground's edge the land's rise is followed to where there is no wall.
pub const SHOULDER_SPAN: f64 = 24.0;
/// The least share of the samples that must find land at a place for its height to be taken.
const SHOULDER_COVER: f64 = 0.35;
/// The steepest the land's rise is made to run (metres up per metre out).
const SHOULDER_SLOPE: f64 = 0.8;
/// The metres of route between two samples of the land.
const SAMPLE_EVERY: f64 = 24.0;
/// The metres beside the route the join's land is sampled to, at every metre.
pub const MEET_REACH: usize = 160;
/// A standing face's corner this many metres or more over its lowest is one of its top's
/// (`meet`: a level face along a wall's top is its cap).
const CAP_OVER: f64 = 0.5;
/// The most the land of every kind at a join may step up or down from one metre across to
/// the next, in metres, to be the same land going on (`SideLand::beyond`): a hedge's top, a
/// wood's crown lying over the land is a taller step and is passed by.
const MEET_STEP: f64 = 1.0;
/// How much more it may differ for each further metre across that had no such land.
const MEET_SLOPE: f64 = 0.5;
/// The metres inwards of a route's end at which the join's land is sampled.
const MEET_ROWS: [f64; 3] = [0.0, 4.0, 8.0];
/// The stage's ground lights at a join are taken from this many metres of the stage's last rows.
const MEET_LIGHT_ROWS: f64 = 12.0;
/// The faces of a wall near a join are looked for within this many metres inwards of the end and
/// this many beyond it.
const MEET_WALL: (f64, f64) = (45.0, 10.0);
/// How far from a join's wall (metres) a face is still part of it.
const MEET_WALL_BAND: f64 = 3.0;
/// How tall a wall of faces stacked may be, in metres.
const WALL_MOST: f64 = 16.0;

/// How one band of the ground is made: the face's kind and switches, its texture and its baked
/// light, and a face of the stage that has them, whose other bytes the generated faces carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    pub kind: u8,
    pub texture: u8,
    pub switches: u16,
    pub light: u8,
    pub template: [u8; FACE],
    /// How the face's four corners lie on the route's two axes (`corner_pattern`): a face's picture
    /// is laid on its corners in their order, so a face must have its corners in the order that the
    /// stage's faces of the style have for the picture to run the same way along the road.
    pub pattern: u8,
}

impl Style {
    /// The texture entries of the style's two triangles (0 for none).
    pub fn entries(&self) -> [u8; 2] {
        [self.texture, self.template[0x21]]
    }

    /// The orders of the style's two textures' pictures: the low three bits of the face's kind
    /// and of its second kind, which pick the record corner each face corner takes its picture
    /// position from (the pictures' turn on the face). A face without a second texture has the
    /// first's.
    pub fn orders(&self) -> [u8; 2] {
        let first = self.kind & 7;
        [
            first,
            if self.template[0x21] == 0 {
                first
            } else {
                self.template[0x20] & 7
            },
        ]
    }
}

/// Another picture a stage lays over a kind of face besides the commonest: its texture (and its
/// second triangle's, 0 for none) and the share of those faces that have it. They are the stage's
/// own entries, not yet the road's (`road::Swap`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Alternate {
    pub texture: u8,
    pub second: u8,
    pub share: f64,
}

/// The other pictures of the land beside the ground and of each row of the wall's stack.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Alternates {
    /// The pictures the stage's road alternates between (its plain road's variants): those of
    /// the faces under the checkpoints that at least `ROAD_ALTERNATE_LEAST` of them have, besides
    /// the road's own. A picture the road has only in places (a patch of snow, a bridge) is not
    /// one, and the road's faces are not laid in one picture alone: its pictures lie side by side
    /// and one repeated shows where it begins and ends.
    pub road: Vec<Alternate>,
    pub verge: Vec<Alternate>,
    /// For each row of the wall's stack (0 the lowest), the pictures besides the row's style.
    pub wall: Vec<Vec<Alternate>>,
}

/// The dense layer of a stage's tree wall: the opaque faces behind its see-through ones, which a
/// road's backdrop is laid in (what stands behind it is not seen through it), with the crown the
/// stage stacks over it, as that end of the stage has it.
#[derive(Clone, Debug, PartialEq)]
pub struct Dense {
    /// The layer's commonest picture.
    pub style: Style,
    /// The layer's other pictures, which its columns take in turn.
    pub alternates: Vec<Alternate>,
    /// How tall the layer's faces are (metres, their median): the first row of the road's backdrop.
    pub height: f64,
    /// The rows the stage stacks over the layer, lowest first, each with its picture and height:
    /// the crown of a tree wall that has one at this end (many ends of a stage have none).
    pub crown: Vec<(Style, f64)>,
}

/// A picture of the road is one of its variants when this share of the faces under its
/// checkpoints have it.
const ROAD_ALTERNATE_LEAST: f64 = 0.25;

/// An alternate picture is kept when this share of the faces of its kind have it, and no more of
/// them than `ALTERNATES_MOST` are kept for a kind.
const ALTERNATE_LEAST: f64 = 0.05;
const ALTERNATES_MOST: usize = 4;

/// The other pictures of the faces in `list` besides the style's: those of the same kind, switches
/// and corner order (the faces then lay a picture the same way) that at least `ALTERNATE_LEAST` of
/// the faces have, the commonest first; a picture with a second triangle only where the style has
/// one (the faces are then of the same shape).
fn alternates_of(list: &[Sample], style: &Style) -> Vec<Alternate> {
    let mut counts: HashMap<u8, (usize, u8)> = HashMap::default();
    for sample in list {
        let (kind, texture, switches, _, face, pattern) = *sample;
        if (kind, switches) != (style.kind, style.switches)
            || texture == style.texture
            || pattern.is_some_and(|p| p != style.pattern)
            || (face[0x21] == 0) != (style.template[0x21] == 0)
        {
            continue;
        }
        counts.entry(texture).or_insert((0, face[0x21])).0 += 1;
    }
    let mut found: Vec<Alternate> = counts
        .into_iter()
        .map(|(texture, (n, second))| Alternate {
            texture,
            second,
            share: n as f64 / list.len().max(1) as f64,
        })
        .filter(|a| a.share >= ALTERNATE_LEAST)
        .collect();
    found.sort_by(|a, b| b.share.total_cmp(&a.share).then(a.texture.cmp(&b.texture)));
    found.truncate(ALTERNATES_MOST);
    found
}

/// The variants of the road's picture: the other pictures of the faces under the checkpoints
/// (`named`) of the same kind and with a second picture as the road's has, that at least
/// `ROAD_ALTERNATE_LEAST` of the faces have, the commonest first. Their switches may differ: the
/// road's faces take the style's.
fn road_alternates(named: &[&[u8; FACE]], style: &Style) -> Vec<Alternate> {
    let mut counts: HashMap<u8, (usize, u8)> = HashMap::default();
    for face in named {
        if face[0] != style.kind || (face[0x21] == 0) != (style.template[0x21] == 0) {
            continue;
        }
        counts.entry(face[1]).or_insert((0, face[0x21])).0 += 1;
    }
    let mut found: Vec<(u8, (usize, u8))> = counts
        .into_iter()
        .filter(|&(texture, (n, _))| {
            texture != style.texture && n as f64 >= ROAD_ALTERNATE_LEAST * named.len() as f64
        })
        .collect();
    found.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(a.0.cmp(&b.0)));
    found.truncate(ALTERNATES_MOST);
    // The shares are of the faces that have the road's picture or a variant of it: the road's
    // patches (the pictures that are not variants) are not what its faces are laid in.
    let own = named.iter().filter(|f| f[1] == style.texture).count();
    let all = own + found.iter().map(|f| f.1.0).sum::<usize>();
    found
        .into_iter()
        .map(|(texture, (n, second))| Alternate {
            texture,
            second,
            share: n as f64 / all.max(1) as f64,
        })
        .collect()
}

/// The corner pattern the road's faces have when the stage gives none: the first edge across the
/// road (or up the wall), the second along it.
pub const ACROSS_FIRST: u8 = 0b11_01_10_00;

/// A face seen near the route: kind, texture, switches, light, the face, its corner pattern.
type Sample = (u8, u8, u16, u8, [u8; FACE], Option<u8>);

/// How the corners of a face lie on two axes: for each corner (bits 2k and 2k+1) whether it is
/// on the high side of the face's middle along the route and on the high side of `across` (metres
/// left of the route for ground, height for a wall). None for a face that is not a quad whose four
/// corners take the four places.
pub fn corner_pattern(along: [f64; 4], across: [f64; 4]) -> Option<u8> {
    let middle = |v: [f64; 4]| v.iter().sum::<f64>() / 4.0;
    let (ma, mc) = (middle(along), middle(across));
    let mut seen = 0u8;
    let mut pattern = 0u8;
    for k in 0..4 {
        let place = u8::from(along[k] > ma) | (u8::from(across[k] > mc) << 1);
        if (along[k] - ma).abs() < 1e-6 || (across[k] - mc).abs() < 1e-6 {
            return None;
        }
        seen |= 1 << place;
        pattern |= place << (2 * k);
    }
    (seen == 0b1111).then_some(pattern)
}

/// The place (along high, across high) corner `k` has in a pattern.
pub fn pattern_place(pattern: u8, k: usize) -> (usize, usize) {
    let place = (pattern >> (2 * k)) & 3;
    (usize::from(place & 1), usize::from(place >> 1))
}

/// The style most of `list`'s faces have (`fallback` for none): their commonest kind, texture and
/// switches, the light of the brighter ones and a face that has the commonest corner order.
fn style_of(list: &[Sample], fallback: Style) -> Style {
    match mode(list.iter().map(|&(k, t, s, _, _, _)| (k, t, s))) {
        Some((kind, texture, switches)) => {
            let same: Vec<&Sample> = list
                .iter()
                .filter(|&&(k, t, s, _, _, _)| (k, t, s) == (kind, texture, switches))
                .collect();
            // The light of the brighter faces: the shaded ones (under trees) are not the
            // road's look in the open.
            let light = percentile(
                same.iter().map(|v| f64::from(v.3)).collect(),
                LIGHT_PERCENTILE,
            )
            .unwrap_or(f64::from(fallback.light)) as u8;
            // The corner order most of these faces have, and a face that has it.
            let pattern = mode(same.iter().filter_map(|v| v.5)).unwrap_or(ACROSS_FIRST);
            let template = same
                .iter()
                .filter(|v| v.5.is_none_or(|p| p == pattern))
                .min_by_key(|v| v.3.abs_diff(light))
                .map_or(fallback.template, |v| v.4);
            Style {
                kind,
                texture,
                switches,
                light,
                template,
                pattern,
            }
        }
        None => fallback,
    }
}

/// The most the opacity of a face's second picture may differ between its corners for the picture
/// to lie evenly over the face (`without_blend_across`).
const EVEN_OPACITY: u8 = 24;

/// `style` as the land is laid in it, face beside face: with its own picture alone where its
/// second picture is a blend across the face (clear at some corners, opaque at others: a strip
/// fading into the road or into the land beside it), which laid on every face of the land would
/// show each face's edge. A second picture that lies evenly over the face is kept.
fn without_blend_across(mut style: Style) -> Style {
    let opacity = &style.template[0x22..0x26];
    let (least, most) = opacity
        .iter()
        .fold((u8::MAX, u8::MIN), |(l, m), &o| (l.min(o), m.max(o)));
    if style.template[0x21] != 0 && most - least > EVEN_OPACITY {
        style.template[0x20..0x26].fill(0);
    }
    style
}

/// The share of a window's checkpoints that stand on a picture for it to be one of the road's.
const ROAD_PICTURE_SHARE: f64 = 0.15;
/// A face in one of the road's other pictures is the road's when it comes this near the route
/// (metres): the same picture further out is the land's.
const ROAD_NEAR: f64 = 1.0;
/// The least share of the faces after a road picture that have the picture it is followed by most
/// for the two to be laid in turn (`road_cycle`).
const ROAD_FOLLOW_SHARE: f64 = 0.4;

/// What tells one picture of a road from another: the face's kind (the picture's turn) and its
/// texture.
type RoadKey = (u8, u8);

fn road_key(sample: &Sample) -> RoadKey {
    (sample.0, sample.1)
}

/// For each road picture, how often each picture follows it.
type RoadFollows = BTreeMap<RoadKey, BTreeMap<RoadKey, usize>>;

/// How often each road picture is followed by each along `seen` (the faces under a route's
/// checkpoints in the order they are driven).
fn road_follows(seen: &[Sample]) -> RoadFollows {
    let mut follows = RoadFollows::new();
    for pair in seen.windows(2) {
        *follows
            .entry(road_key(&pair[0]))
            .or_default()
            .entry(road_key(&pair[1]))
            .or_default() += 1;
    }
    follows
}

/// The picture that follows `key` most along a road, where `ROAD_FOLLOW_SHARE` of the faces after
/// it have it (the first of those that follow it as often).
fn road_next(follows: &RoadFollows, key: RoadKey) -> Option<RoadKey> {
    let after = follows.get(&key)?;
    let all: usize = after.values().sum();
    let (&next, &count) = after.iter().rev().max_by_key(|&(_, &count)| count)?;
    (count as f64 >= all as f64 * ROAD_FOLLOW_SHARE).then_some(next)
}

/// Whether the road picture `style` is followed by itself along `seen`: a road of that picture
/// alone looks as the stage's does.
fn follows_itself(seen: &[Sample], style: &Style) -> bool {
    let key = (style.kind, style.texture);
    road_next(&road_follows(seen), key).is_none_or(|next| next == key)
}

/// The pictures a stage lays its road in, in turn (a track's ruts drawn over two or more pictures
/// that only join one another): from `road`'s, each followed by the picture that follows it most
/// along `seen`, back to `road`'s. None where `road`'s picture follows itself, or where the
/// pictures do not come round to it within `CYCLE_MOST`. Each picture's style is that of the
/// road faces `styles` that have it.
fn road_cycle(seen: &[Sample], styles: &[Sample], road: Style) -> Vec<Style> {
    let follows = road_follows(seen);
    let first = (road.kind, road.texture);
    let mut keys = vec![first];
    loop {
        let Some(next) = road_next(&follows, keys[keys.len() - 1]) else {
            return Vec::new();
        };
        if next == first {
            break;
        }
        if keys.contains(&next) || keys.len() == CYCLE_MOST {
            return Vec::new();
        }
        keys.push(next);
    }
    if keys.len() < 2 {
        return Vec::new();
    }
    keys.into_iter()
        .map(|key| {
            let same: Vec<Sample> = styles
                .iter()
                .chain(seen)
                .filter(|s| road_key(s) == key)
                .copied()
                .collect();
            style_of(&same, road)
        })
        .collect()
}

/// How many faces in from a route's end one of the road's cycle is looked for.
const CYCLE_SEARCH: usize = 8;

/// Which picture of `cycle` (a stage's `road_cycle`) the road's face at the route's `end` has:
/// from the first face in from the end that has one of them, counted back to the end as the
/// stage lays them in turn. None where the cycle is none or no face near the end has one of its
/// pictures.
fn cycle_place_at_end(
    image: &CourseImage,
    chain: &[usize],
    end: End,
    cycle: &[Style],
) -> Option<usize> {
    if cycle.is_empty() {
        return None;
    }
    let inward: Vec<usize> = match end {
        End::Start => chain.to_vec(),
        End::Finish => chain.iter().rev().copied().collect(),
    };
    let mut faces: Vec<usize> = Vec::new();
    for marker in inward {
        let n = dword(&image.faces[marker], 0x3C) as usize;
        if faces.last() == Some(&n) || !image.faces.get(n).is_some_and(is_geometry) {
            continue;
        }
        faces.push(n);
        if faces.len() == CYCLE_SEARCH {
            break;
        }
    }
    let n = cycle.len();
    faces.iter().enumerate().find_map(|(steps, &face)| {
        let face = &image.faces[face];
        let place = cycle
            .iter()
            .position(|s| (s.kind, s.texture) == (face[0], face[1]))?;
        // Going in from the start is the way the route is driven; from the finish, against it.
        Some(match end {
            End::Start => (place + n - steps % n) % n,
            End::Finish => (place + steps) % n,
        })
    })
}

/// The style of a wall's faces (`style_of`), from those with no second picture over them where
/// there are any: an upright face with one is where the stage turns one kind of wall into another
/// along the face, and a wall laid of copies of it would show the other picture all along.
fn upright_style_of(list: &[Sample], fallback: Style) -> Style {
    let plain: Vec<Sample> = list.iter().filter(|v| v.4[0x21] == 0).copied().collect();
    style_of(if plain.is_empty() { list } else { &plain }, fallback)
}

/// How many times its own faces' height a wall of one picture may be: over more the picture is
/// stretched out of all likeness (a fence of 1.6 m over the 13 m of the wood behind it).
const ONE_PICTURE_MOST: f64 = 1.5;

/// A face of the land beside the edge strip, seen near a route's end.
#[derive(Clone, Copy)]
struct LandSeen {
    /// The metres from the route's end to the face's middle, along the route.
    from_join: f64,
    /// How near the route the face comes, in metres.
    inner: f64,
    sample: Sample,
}

/// The metres along the route within which faces are one place of the stage's land.
const SLOT_GAP: f64 = 3.0;
/// The metres of route a land cycle is looked for in, and how many places of it are compared.
const CYCLE_SLOTS: usize = 16;
/// How far (metres) from the first places' distance to the route a place of a cycle may lie: the
/// stage's land beyond the cycle's strip (another picture, further out) is not part of it.
const CYCLE_BAND: f64 = 4.0;
/// The most pictures a cycle has.
pub const CYCLE_MOST: usize = 6;

/// How the stage lays the land beside its edge strip near the route's end, where it lays its
/// pictures one after the other along the route (the places of one picture, a face each): the
/// pictures in the order they follow from the end into the stage (the one nearest the end first),
/// one for each place of the cycle. None where the land is not laid so: its nearest faces do not
/// repeat a run of two to `CYCLE_MOST` pictures over at least two rounds.
fn land_cycle(seen: &[LandSeen], fallback: Style) -> Vec<Style> {
    let mut by_place: Vec<&LandSeen> = seen.iter().collect();
    by_place.sort_by(|a, b| a.from_join.total_cmp(&b.from_join));
    // One face for each place along the route: the nearest to the route.
    let mut places: Vec<&LandSeen> = Vec::new();
    let mut first = f64::MIN;
    for face in by_place {
        if places.is_empty() || face.from_join - first > SLOT_GAP {
            places.push(face);
            first = face.from_join;
        } else if let Some(last) = places.last_mut()
            && face.inner < last.inner
        {
            *last = face;
        }
    }
    places.truncate(CYCLE_SLOTS);
    // The strip the first places lie in: the later places that lie farther out are another land.
    let Some(band) = median(places.iter().take(4).map(|p| p.inner).collect()) else {
        return Vec::new();
    };
    let strip = places
        .iter()
        .take_while(|p| (p.inner - band).abs() <= CYCLE_BAND)
        .count();
    let places = &places[..strip];
    let key = |p: &LandSeen| (p.sample.0, p.sample.1);
    let Some(period) = (2..=CYCLE_MOST).find(|&period| {
        places.len() >= 2 * period
            && (0..places.len() - period).all(|k| key(places[k]) == key(places[k + period]))
            && (1..period).any(|k| key(places[k]) != key(places[0]))
    }) else {
        return Vec::new();
    };
    (0..period)
        .map(|phase| {
            let faces: Vec<Sample> = places
                .iter()
                .skip(phase)
                .step_by(period)
                .map(|p| p.sample)
                .collect();
            style_of(&faces, fallback)
        })
        .collect()
}

/// What is measured near a route's end.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    /// The road's half width, in metres.
    pub road_half: f64,
    /// The ground's half width (the road and its verge), in metres.
    pub ground_half: f64,
    /// The road's face.
    pub road: Style,
    /// The verge's face: the land beside the road's edge (the road's again where there is none).
    pub verge: Style,
    /// The road's edge strip on the left and on the right side (`[left, right]`, as `Meeting::sides`
    /// is): the faces that border the road with a picture of their own, grass fading into the
    /// road. Each side has its own, the kinds and corner orders being mirrored.
    pub edge: [Style; 2],
    /// The edge strip's outer half width, in metres (the road's where the stage has none).
    pub edge_half: f64,
    /// The road's half width at the route's very end, in metres: the width of the faces the
    /// route's checkpoints stand on there. The generated road begins as wide as that and eases to
    /// `road_half`.
    pub join_road_half: f64,
    /// The half width of the faces the checkpoints stand on over the stretch measured (none where
    /// no checkpoint stands on a face): `join_road_half` for the stretch at the end.
    centre_half: Option<f64>,
    /// Whether the road's picture follows itself over the stretch measured (`follows_itself`).
    road_tiles: bool,
    /// The styles of the ground's four bands (`styles`) at the route's very end, where the road
    /// meets the stage: none for a band the end has none of.
    pub rim: [Option<Style>; BANDS],
    /// The stage's land beside the edge strip at the route's very end, where it lays its pictures
    /// face by face in a cycle (`land_cycle`): for each side (`[left, right]`) the pictures in the
    /// order they follow from the end into the stage, none where the land has no cycle.
    pub rim_cycle: [Vec<Style>; 2],
    /// The same for the edge strip itself (the faces that border the road): for each side the
    /// pictures it lays in turn at the join, the nearest first, none where it lays no cycle.
    pub edge_cycle: [Vec<Style>; 2],
    /// The pictures the stage lays its road in, in turn along the route, where it has no one
    /// picture that follows itself (`road_cycle`): in the order the route is driven, `road`'s
    /// first. None where the road is one picture.
    pub road_cycle: Vec<Style>,
    /// Which of `road_cycle` the stage's road has at the route's very end, where it is one of them.
    pub road_cycle_end: Option<usize>,
    /// The stage's own ground row by row near the end (`strip::measure`): where it has rows, the
    /// road laid on from the stage takes its faces' styles from them, not from the styles above.
    pub strip: super::strip::Strip,
    /// The terrain's face (what the walls' styles fall back on; the road has no terrain).
    pub terrain: Style,
    /// The hedge wall's face, where there are walls.
    pub wall: Option<Style>,
    /// A wall's face height (the pictures are laid over faces of this size), its whole height (the
    /// faces stacked) and its metres from the route.
    pub wall_height: f64,
    pub wall_total: f64,
    /// The faces stacked above the wall's first (its crown): each one's style and height.
    pub crown: Vec<(Style, f64)>,
    pub wall_left: f64,
    /// The opaque layer the stage's tree wall has at and behind the wall, where it has one.
    pub dense: Option<Dense>,
    /// How many tree walls stand one behind another beside the road at this end of the stage
    /// (`tree_walls`): 0 where it has none, 1 or 2.
    pub walls: u8,
    /// How the land rises beside the ground's edge, before the wall: (metres from the edge, metres
    /// above the road), the middle of what both sides show, nearest first.
    pub shoulder: Vec<(f64, f64)>,
    /// How much the land's height varies along the route beside the ground, in metres (the
    /// standard deviation).
    pub ripple: f64,
    /// The stage's other pictures of its land and wall, with their shares.
    pub alternates: Alternates,
    /// How lumpy the land beside the ground is and how it is lit (`sides`).
    pub land: LandLook,
    /// How tall the land's hills beside the ground are, by distance from its edge: what is left
    /// to make once the ripple and the lumps are there.
    pub hills: Hills,
    /// How the wall's distance and height wander along the route, and how ragged its top is.
    pub wander: Wander,
    /// The land where the route ends (for a start: begins), to meet.
    pub meeting: Meeting,
    /// The objects beside the route.
    pub roadside: Roadside,
}

impl Profile {
    /// The profile in words, for the report.
    pub fn describe(&self) -> String {
        let style = |s: &Style| {
            format!(
                "texture {} (kind {:#x}, switches {:#x}, light {:#x}, corners {:#010b})",
                s.texture, s.kind, s.switches, s.light, s.pattern
            )
        };
        let wall = self.wall.map_or("no wall".to_string(), |w| {
            format!(
                "wall {} {:.1} m faces, {:.1} m stacked, at {:.1} m",
                style(&w),
                self.wall_height,
                self.wall_total,
                self.wall_left
            )
        });
        let dense = match (&self.dense, self.tree_wall()) {
            (Some(d), _) => format!(
                "{} tree wall(s){}, dense layer {} {:.1} m, other pictures [{}], crown rows [{}]",
                self.walls,
                if self.back_wall() && self.walls < 2 {
                    " (see-through: the dense layer stands behind as a second)"
                } else {
                    ""
                },
                style(&d.style),
                d.height,
                d.alternates
                    .iter()
                    .map(|a| format!("{}:{:.0}%", a.texture, a.share * 100.0))
                    .collect::<Vec<_>>()
                    .join(","),
                d.crown
                    .iter()
                    .map(|(c, height)| format!("{} {height:.1} m", c.texture))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            (None, true) => {
                "no dense layer found (a backdrop keeps the wall's pictures, and the land beyond it)"
                    .to_string()
            }
            (None, false) => "no dense layer (no wall of trees)".to_string(),
        };
        let wall = format!("{wall}, {dense}");
        let rise: Vec<String> = self
            .shoulder
            .iter()
            .map(|(o, up)| format!("{o:.1}:{up:.2}"))
            .collect();
        let lumps = self.land.roughness.map_or("smooth".to_string(), |r| {
            format!(
                "lumps {r:.2} m{}",
                if self.land.light.is_some() {
                    ", lit by shape"
                } else {
                    ""
                }
            )
        });
        let wander = format!(
            "wall wander -{:.1}/+{:.1} m over {:.0} m in distance, -{:.1}/+{:.1} m over {:.0} m in height, top ragged {:.2} m",
            self.wander.distance.down,
            self.wander.distance.up,
            self.wander.distance_scale,
            self.wander.height.down,
            self.wander.height.up,
            self.wander.height_scale,
            self.wander.jitter
        );
        let alts = |list: &[Alternate]| -> String {
            list.iter()
                .map(|a| format!("{}:{:.0}%", a.texture, a.share * 100.0))
                .collect::<Vec<_>>()
                .join(",")
        };
        let others = format!(
            "other pictures: road [{}], verge [{}], wall rows [{}]",
            alts(&self.alternates.road),
            alts(&self.alternates.verge),
            self.alternates
                .wall
                .iter()
                .map(|l| alts(l))
                .collect::<Vec<_>>()
                .join(" | ")
        );
        let hills: Vec<String> = HILL_OFFSETS
            .iter()
            .map(|&o| format!("{o:.0}:{:.2}", self.hills.at(o)))
            .collect();
        let cycle = |side: &[Style]| -> String {
            side.iter()
                .map(|s| s.texture.to_string())
                .collect::<Vec<_>>()
                .join(",")
        };
        let lumps = format!(
            "{lumps}, hills {} m, {others}, land cycle left [{}] right [{}], edge cycle left [{}] right [{}], road cycle [{}]",
            hills.join(" "),
            cycle(&self.rim_cycle[0]),
            cycle(&self.rim_cycle[1]),
            cycle(&self.edge_cycle[0]),
            cycle(&self.edge_cycle[1]),
            cycle(&self.road_cycle)
        );
        let lumps = format!("{lumps}, {}", self.strip.describe());
        format!(
            "road {} to {:.1} m, edge {} / {} to {:.1} m, verge {} to {:.1} m, terrain {}, {}, land rising {} (ripple {:.2} m, {}), {}, {} objects in {:.0} m",
            style(&self.road),
            self.road_half,
            style(&self.edge[0]),
            style(&self.edge[1]),
            self.edge_half,
            style(&self.verge),
            self.ground_half,
            style(&self.terrain),
            wall,
            rise.join(" "),
            self.ripple,
            lumps,
            wander,
            self.roadside.count(),
            self.roadside.length
        )
    }

    /// Whether the stage's wall beside the ground is a wall of trees (as tall as the stages' tree
    /// walls are), which a backdrop of the same pictures can stand behind; a hedge or a low wall
    /// is not: its picture stretched tall would not look like what the stage has beyond it.
    pub fn tree_wall(&self) -> bool {
        self.wall.is_some() && self.wall_total >= TREE_WALL_LEAST
    }

    /// Whether a second tree wall stands behind the first at this end of the stage: where two were
    /// counted (`walls`), and where the one counted is see-through faces with the dense layer
    /// right behind them (the two stand too close to count as two, and the see-through wall alone
    /// would show what lies beyond it).
    pub fn back_wall(&self) -> bool {
        self.walls >= 2
            || (self.dense.is_some() && self.wall.is_some_and(|w| w.kind & TWO_SIDED != 0))
    }

    /// How wooded the scenery is, 0 (fields and hedges) to 1 (woods): from how tall and how
    /// present the wall beside the ground is, and how many objects stand beside the route.
    pub fn woodland(&self) -> f64 {
        let wall = if self.wall.is_some() {
            ((self.wall_height - WOODLAND_WALL.0) / (WOODLAND_WALL.1 - WOODLAND_WALL.0))
                .clamp(0.0, 1.0)
        } else {
            0.0
        };
        let per_km = if self.roadside.length > 0.0 {
            self.roadside.count() as f64 * 1000.0 / self.roadside.length
        } else {
            0.0
        };
        let objects = (per_km / WOODLAND_OBJECTS_PER_KM).clamp(0.0, 1.0);
        WOODLAND_WALL_SHARE * wall + (1.0 - WOODLAND_WALL_SHARE) * objects
    }

    /// The land's rise, in metres above the road, `offset` metres beyond the ground's edge: the
    /// measured shoulder, from nothing at the edge, held beyond its last place.
    pub fn rise_at(&self, offset: f64) -> f64 {
        let mut before = (0.0, 0.0);
        for &(o, up) in &self.shoulder {
            if offset <= o {
                let span = (o - before.0).max(1e-9);
                return before.1 + (up - before.1) * (offset - before.0) / span;
            }
            before = (o, up);
        }
        before.1
    }

    /// The profile's styles that fade, in the order of `road::Band`: road, verge, the edge's left
    /// and right strip (the wall's pieces are mixed, not faded).
    pub fn styles(&self) -> [Option<&Style>; BANDS] {
        [
            Some(&self.road),
            Some(&self.verge),
            Some(&self.edge[0]),
            Some(&self.edge[1]),
        ]
    }

    /// Every texture the profile names (its styles' and the second triangles of their faces)
    /// replaced by what `map` gives for it.
    pub fn map_textures<E>(&mut self, mut map: impl FnMut(u8) -> Result<u8, E>) -> Result<(), E> {
        let mut styles = vec![&mut self.road, &mut self.verge, &mut self.terrain];
        styles.extend(self.edge.iter_mut());
        styles.extend(self.rim.iter_mut().flatten());
        styles.extend(self.rim_cycle.iter_mut().flatten());
        styles.extend(self.edge_cycle.iter_mut().flatten());
        styles.extend(self.road_cycle.iter_mut());
        styles.extend(self.strip.styles_mut());
        styles.extend(self.wall.as_mut());
        styles.extend(self.crown.iter_mut().map(|c| &mut c.0));
        if let Some(dense) = &mut self.dense {
            styles.push(&mut dense.style);
            styles.extend(dense.crown.iter_mut().map(|c| &mut c.0));
        }
        // The barriers the join's sides have (a fence, the tree wall behind it): their pictures
        // are the stage's own, in its table, like the rest.
        for side in &mut self.meeting.sides {
            styles.extend(side.wall.iter_mut().map(|b| &mut b.style));
            styles.extend(side.far.iter_mut().map(|b| &mut b.style));
        }
        for style in styles {
            style.texture = map(style.texture)?;
            style.template[1] = style.texture;
            style.template[0x21] = map(style.template[0x21])?;
        }
        Ok(())
    }

    /// The profile of a plain road with neither verge nor walls, for a route that gives too few
    /// faces to measure; the textures are given.
    pub fn plain(texture: u8) -> Self {
        let mut template = [0u8; FACE];
        template[1] = texture;
        let style = Style {
            kind: 0,
            texture,
            switches: 0,
            light: 0x80,
            template,
            pattern: ACROSS_FIRST,
        };
        Self {
            road_half: 4.0,
            ground_half: 6.0,
            road: style,
            verge: style,
            edge: [style; 2],
            edge_half: 4.0,
            join_road_half: 4.0,
            centre_half: None,
            rim: [None; BANDS],
            rim_cycle: [Vec::new(), Vec::new()],
            edge_cycle: [Vec::new(), Vec::new()],
            road_cycle: Vec::new(),
            road_cycle_end: None,
            strip: Default::default(),
            road_tiles: true,
            terrain: Style {
                switches: 0xC0,
                ..style
            },
            wall: None,
            wall_height: 0.0,
            wall_total: 0.0,
            crown: Vec::new(),
            wall_left: 0.0,
            dense: None,
            walls: 0,
            shoulder: vec![(1.0, 0.3)],
            ripple: 0.3,
            alternates: Alternates::default(),
            land: LandLook::default(),
            hills: Hills::default(),
            wander: Wander::NONE,
            meeting: Meeting::default(),
            roadside: Roadside::default(),
        }
    }
}

/// Which end of a route is measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Start,
    Finish,
}

pub(crate) fn plan(p: [i32; 3]) -> (f64, f64) {
    (
        f64::from(p[0]) / f64::from(UNIT),
        f64::from(p[2]) / f64::from(UNIT),
    )
}

fn height(p: [i32; 3]) -> f64 {
    f64::from(p[1]) / f64::from(UNIT)
}

/// The most common value of a list (the least of those as common), with how many there are.
fn mode<T: Ord + Copy + std::hash::Hash>(items: impl IntoIterator<Item = T>) -> Option<T> {
    let mut counts: HashMap<T, usize> = HashMap::default();
    for item in items {
        *counts.entry(item).or_insert(0) += 1;
    }
    counts
        .into_iter()
        .max_by_key(|&(item, n)| (n, std::cmp::Reverse(item)))
        .map(|(item, _)| item)
}

fn median(values: Vec<f64>) -> Option<f64> {
    percentile(values, 50)
}

/// The value `percent` per cent of the way up a list's order.
fn percentile(mut values: Vec<f64>, percent: usize) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    Some(values[(values.len() * percent / 100).min(values.len() - 1)])
}

/// A route's point, with the direction the route runs there.
#[derive(Clone, Copy)]
pub struct RoutePoint {
    pub place: (f64, f64),
    pub height: f64,
    /// The unit direction in the plan.
    pub tangent: (f64, f64),
}

/// The route's points (the chain's) with their directions, from `chain` (face numbers).
pub fn route(image: &CourseImage, chain: &[usize]) -> Vec<RoutePoint> {
    let places: Vec<([i32; 3], (f64, f64))> = chain
        .iter()
        .map(|&c| {
            let p = image.marker_place(c);
            (p, plan(p))
        })
        .collect();
    (0..places.len())
        .map(|i| {
            let a = places[i.saturating_sub(1)].1;
            let b = places[(i + 1).min(places.len() - 1)].1;
            let (dx, dz) = (b.0 - a.0, b.1 - a.1);
            let n = maths::hypot(dx, dz).max(1e-9);
            RoutePoint {
                place: places[i].1,
                height: height(places[i].0),
                tangent: (dx / n, dz / n),
            }
        })
        .collect()
}

/// The object markers within `reach` metres of any of `places` (in the plan, in metres): their
/// face numbers.
pub fn objects_near(image: &CourseImage, places: &[(f64, f64)], reach: f64) -> Vec<usize> {
    if places.is_empty() {
        return Vec::new();
    }
    image
        .faces
        .iter()
        .enumerate()
        .filter(|(_, f)| is_object(f))
        .filter(|(_, f)| {
            let p = plan(image.corner(f, 0));
            places
                .iter()
                .any(|q| maths::hypot(q.0 - p.0, q.1 - p.1) < reach)
        })
        .map(|(n, _)| n)
        .collect()
}

/// The metres from a road beyond which no object's model is taken to reach it (the largest object's
/// reach, with room): objects farther are not asked about.
const MOST_REACH: f64 = 60.0;

/// The object markers whose models reach into a road: `road` is its centre line's points (plan
/// place, and the metres of ground it has each side there), and `reach_of` says how far the model
/// of an object slot reaches from its place. An object is in the road when its place is nearer
/// the line than the ground's half width, the model's reach and `roadside::ROAD_MARGIN`.
pub fn objects_in_road(
    image: &CourseImage,
    road: &[crate::RoadPoint],
    reach_of: &mut dyn FnMut(u8) -> Result<f64, BuildError>,
) -> Result<Vec<usize>, BuildError> {
    let mut found = Vec::new();
    if road.is_empty() {
        return Ok(found);
    }
    for (n, face) in image.faces.iter().enumerate().filter(|(_, f)| is_object(f)) {
        let p = plan(image.corner(face, 0));
        let room = road
            .iter()
            .map(|q| maths::hypot(q.0 - p.0, q.1 - p.1) - q.2)
            .fold(f64::MAX, f64::min);
        if room < MOST_REACH && room < reach_of(face[1])? + roadside::ROAD_MARGIN {
            found.push(n);
        }
    }
    Ok(found)
}

/// Measures the ground near `end` of the route `chain` of `image`: the stage's look, from `SKIP`
/// metres in, and its pictures at the very end (`Profile::rim`).
pub fn measure(image: &CourseImage, chain: &[usize], end: End, furniture: &HashSet<u8>) -> Profile {
    let Some(mut profile) = measure_between(image, chain, end, furniture, (SKIP, WINDOW)) else {
        return Profile::plain(1);
    };
    profile.walls = tree_walls(image, chain, end).count();
    if let Some(rim) = measure_between(image, chain, end, furniture, (0.0, RIM_WINDOW)) {
        let styles = rim.styles();
        profile.rim = std::array::from_fn(|band| styles[band].copied());
        // A road picture that does not follow itself there (one of several the stage lays in
        // turn) is no picture to begin the road in: the road keeps its own from the join.
        if !rim.road_tiles {
            profile.rim[0] = None;
        }
        profile.rim_cycle = rim.rim_cycle;
        profile.edge_cycle = rim.edge_cycle;
    }
    profile.road_cycle_end = cycle_place_at_end(image, chain, end, &profile.road_cycle);
    if let Some(half) = measure_between(image, chain, end, furniture, (0.0, JOIN_WINDOW))
        .and_then(|at| at.centre_half)
    {
        profile.join_road_half = half;
    }
    profile
}

/// Measures the ground of the route's `window.1` metres that begin `window.0` metres in from `end`;
/// none when no face names the road's texture there.
fn measure_between(
    image: &CourseImage,
    chain: &[usize],
    end: End,
    furniture: &HashSet<u8>,
    window: (f64, f64),
) -> Option<Profile> {
    let all = route(image, chain);
    let cum = distances(&all);
    let length = cum.last().copied().unwrap_or(0.0);
    // The metres of route between a point and the end measured from.
    let from_end = |i: usize| match end {
        End::Start => cum[i],
        End::Finish => length - cum[i],
    };
    // A short route is measured from nearer its end.
    let skip = window.0.min(length * 0.3);
    let window: Vec<usize> = (0..all.len())
        .filter(|&i| (skip..=skip + window.1).contains(&from_end(i)))
        .collect();
    let nearby = Nearby::new(&all, window.iter().copied(), REACH);
    // The road's texture and style: what the window's markers name.
    let named: Vec<&[u8; FACE]> = window
        .iter()
        .map(|&i| dword(&image.faces[chain[i]], 0x3C) as usize)
        .filter(|&n| n < image.faces.len() && is_geometry(&image.faces[n]))
        .map(|n| &image.faces[n])
        .collect();
    let road_texture = mode(named.iter().map(|f| f[1]))?;
    // A stage may lay its road in several pictures in turn: every picture a fair share of the
    // window's checkpoints stand on is the road's.
    let road_textures: HashSet<u8> = {
        let mut counts: BTreeMap<u8, usize> = BTreeMap::new();
        for face in &named {
            *counts.entry(face[1]).or_default() += 1;
        }
        let least = (named.len() as f64 * ROAD_PICTURE_SHARE).ceil() as usize;
        counts
            .into_iter()
            .filter(|&(texture, count)| texture == road_texture || count >= least)
            .map(|(texture, _)| texture)
            .collect()
    };
    // The faces under the window's checkpoints in the order the route is driven, each once.
    let mut road_seen: Vec<Sample> = Vec::new();
    let mut last_seen = usize::MAX;
    for &i in &window {
        let n = dword(&image.faces[chain[i]], 0x3C) as usize;
        if n == last_seen {
            continue;
        }
        if let Some(face) = image.faces.get(n).filter(|f| is_geometry(f)) {
            last_seen = n;
            let light = (face[0x14..0x18].iter().map(|&b| u32::from(b)).sum::<u32>() / 4) as u8;
            road_seen.push((face[0], face[1], switches(face), light, *face, None));
        }
    }
    // The faces the checkpoints stand on are the route's own road: how wide they are across the
    // route, half of it.
    let centre_half = median(
        window
            .iter()
            .filter_map(|&i| {
                let n = dword(&image.faces[chain[i]], 0x3C) as usize;
                let face = image.faces.get(n).filter(|f| is_geometry(f))?;
                let r = &all[i];
                let lefts: Vec<f64> = (0..4)
                    .map(|k| {
                        let q = plan(image.corner(face, k));
                        -(q.0 - r.place.0) * r.tangent.1 + (q.1 - r.place.1) * r.tangent.0
                    })
                    .collect();
                let (low, high) = lefts
                    .iter()
                    .fold((f64::MAX, f64::MIN), |(l, h), &v| (l.min(v), h.max(v)));
                // A face the checkpoint does not stand on (the name of one whose own face a cut
                // took) is not the road there.
                (low <= 0.0 && high >= 0.0).then_some((high - low) / 2.0)
            })
            .collect(),
    );
    // Faces near the window, each with its nearest window point.
    let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
    for &i in &window {
        let p = all[i].place;
        lo = (lo.0.min(p.0), lo.1.min(p.1));
        hi = (hi.0.max(p.0), hi.1.max(p.1));
    }
    let (lo, hi) = ((lo.0 - REACH, lo.1 - REACH), (hi.0 + REACH, hi.1 + REACH));
    // The road-textured faces: how near each comes to the route and how far it reaches.
    let mut road_faces: Vec<(f64, f64)> = Vec::new();
    let mut ground_extent = Vec::new();
    let mut road_styles = Vec::new();
    // The ground that is not road: each face with how near it comes to the route, how far it
    // reaches (its two outer corners' mean), and the side it lies on.
    let mut other_ground: Vec<(Sample, f64, f64, bool)> = Vec::new();
    // The same faces by side (the left's first): how far from the end each lies, how near the
    // route it comes, and what it is (`land_cycle` finds the order the stage lays them in).
    let mut land_seen: [Vec<LandSeen>; 2] = [Vec::new(), Vec::new()];
    let mut terrain_styles = Vec::new();
    let mut wall_styles = Vec::new();
    let mut wall_heights = Vec::new();
    let mut wall_lefts = Vec::new();
    let mut wall_faces: Vec<WallFace> = Vec::new();
    // The tall faces of one side only (not two-sided, so not the see-through foliage) standing
    // beside the route, with their metres from it: where a stage's tree wall has its opaque layer.
    let mut dense_seen: Vec<Upright> = Vec::new();
    // The see-through faces of the same wall pieces, where a crown over the dense layer is found.
    let mut crown_seen: Vec<Upright> = Vec::new();
    // The places on the plan at the foot of the walls (the two lowest corners of each wall face):
    // the land's corners there carry the stage's baked shade. By side, the left's first.
    let mut foot_places: [HashSet<(i32, i32)>; 2] = [HashSet::new(), HashSet::new()];
    let mut land = Land::default();
    // The ground faces' points and corner lights, with how near and how far from the route they
    // lie and whether they are the road's.
    let mut ground_faces: Vec<(LandFace, f64, (f64, bool), bool)> = Vec::new();
    for face in image.faces.iter().filter(|f| is_geometry(f)) {
        let c0 = plan(image.corner(face, 0));
        if c0.0 < lo.0 || c0.0 > hi.0 || c0.1 < lo.1 || c0.1 > hi.1 {
            continue;
        }
        let Some((i, _)) = nearby.nearest(c0, REACH) else {
            continue;
        };
        let r = &all[i];
        let corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
        // Only ground counts as land: a stage's hedge tops and tree pictures lie level too, at
        // the height of its wall, and are not what the road's ground can follow.
        if is_ground(face) {
            land.add_face(&corners);
        }
        let left = |p: [i32; 3]| {
            let q = plan(p);
            -(q.0 - r.place.0) * r.tangent.1 + (q.1 - r.place.1) * r.tangent.0
        };
        let lefts: Vec<f64> = corners.iter().map(|&p| left(p)).collect();
        let extent = lefts.iter().fold(0.0f64, |m, l| m.max(l.abs()));
        let lowest = corners.iter().map(|&p| height(p)).fold(f64::MAX, f64::min);
        let highest = corners.iter().map(|&p| height(p)).fold(f64::MIN, f64::max);
        let light = (face[0x14..0x18].iter().map(|&b| u32::from(b)).sum::<u32>() / 4) as u8;
        let along: Vec<f64> = corners
            .iter()
            .map(|&p| {
                let q = plan(p);
                (q.0 - r.place.0) * r.tangent.0 + (q.1 - r.place.1) * r.tangent.1
            })
            .collect();
        let quad = |v: &[f64]| -> [f64; 4] { [v[0], v[1], v[2], v[3]] };
        let heights: Vec<f64> = corners.iter().map(|&p| height(p)).collect();
        let across =
            |wall: bool| corner_pattern(quad(&along), quad(if wall { &heights } else { &lefts }));
        // Ground is wound as the car's physics wants it, or its pattern is not the road's.
        let wound = {
            let p: Vec<(f64, f64)> = corners.iter().take(3).map(|&c| plan(c)).collect();
            (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[1].1 - p[0].1) * (p[2].0 - p[0].0) < 0.0
        };
        let mut sample: Sample = (face[0], face[1], switches(face), light, *face, None);
        // A face in another of the road's pictures that lies on the route is the road's.
        let other_road = face[1] != road_texture
            && road_textures.contains(&face[1])
            && lefts.iter().fold(f64::MAX, |m, l| m.min(l.abs())) < ROAD_NEAR;
        if is_ground(face) {
            sample.5 = across(false).filter(|_| wound);
            {
                let crosses = lefts.iter().any(|&l| l < 0.0) && lefts.iter().any(|&l| l > 0.0);
                let inner = if crosses {
                    f64::MAX
                } else {
                    lefts.iter().fold(f64::MAX, |m, l| m.min(l.abs()))
                };
                let points = std::array::from_fn(|k| dword(face, 4 + 4 * k) as usize);
                let lights = std::array::from_fn(|k| face[0x14 + k]);
                // A face is about as large as the stages' land faces when its edges' mean is
                // within a factor of two of theirs.
                let edge = |a: usize, b: usize| {
                    let (p, q) = (corners[a], corners[b]);
                    maths::hypot(
                        f64::from(p[0] - q[0]) / f64::from(UNIT),
                        f64::from(p[2] - q[2]) / f64::from(UNIT),
                    )
                };
                let size = (edge(0, 1) + edge(0, 2) + edge(3, 1) + edge(3, 2)) / 4.0;
                let sized = (LAND_FACE / 2.0..=LAND_FACE * 2.0).contains(&size);
                ground_faces.push((
                    (points, lights),
                    inner,
                    (extent, sized),
                    face[1] == road_texture || other_road,
                ));
            }
            if extent > GROUND_REACH {
                continue;
            }
            ground_extent.push(extent);
            if other_road {
                // The road's, in another of its pictures: not the land's look, and the road's
                // width and style are measured on the faces of its commonest picture.
                continue;
            }
            if face[1] == road_texture {
                let crosses = lefts.iter().any(|&l| l < 0.0) && lefts.iter().any(|&l| l > 0.0);
                let near = if crosses {
                    0.0
                } else {
                    lefts.iter().fold(f64::MAX, |m, l| m.min(l.abs()))
                };
                road_faces.push((near, extent));
                road_styles.push(sample);
            } else if steepness(&corners) < WALL_STEEPNESS {
                // A driven face that stands upright (a bank's lip under a hedge) is no land: laid
                // flat as the verge its picture would be streaks.
                continue;
            } else {
                let mut sides: Vec<f64> = lefts.iter().map(|l| l.abs()).collect();
                sides.sort_by(f64::total_cmp);
                let crosses = lefts.iter().any(|&l| l < 0.0) && lefts.iter().any(|&l| l > 0.0);
                let left = lefts.iter().sum::<f64>() > 0.0;
                // A face across the route is never the road's edge.
                let inner = if crosses { f64::MAX } else { sides[0] };
                let along_mid = along.iter().sum::<f64>() / 4.0;
                land_seen[usize::from(!left)].push(LandSeen {
                    from_join: match end {
                        End::Start => cum[i] + along_mid,
                        End::Finish => length - cum[i] - along_mid,
                    },
                    inner,
                    sample,
                });
                other_ground.push((sample, inner, (sides[2] + sides[3]) / 2.0, left));
            }
        } else {
            let verticality = steepness(&corners);
            // A wall face is as long as the wall's faces are (a stage's tree pictures stand in
            // front of its wall as narrow faces, with sky between them: not the wall).
            let span = along.iter().fold(f64::MIN, |m, &a| m.max(a))
                - along.iter().fold(f64::MAX, |m, &a| m.min(a));
            if verticality < WALL_STEEPNESS
                && extent <= WALL_REACH
                && highest - lowest > 0.8
                && span >= WALL_FACE_LEAST
            {
                sample.5 = across(true);
                let upright = Upright {
                    sample,
                    extent,
                    height: highest - lowest,
                    foot: lowest - r.height,
                    along: cum[i] + along.iter().sum::<f64>() / 4.0,
                    left: lefts.iter().sum::<f64>() > 0.0,
                };
                if face[0] & TWO_SIDED != 0 {
                    crown_seen.push(upright);
                } else if highest - lowest >= TREE_WALL_LEAST {
                    dense_seen.push(upright);
                }
                wall_styles.push(sample);
                wall_heights.push(highest - lowest);
                wall_lefts.push(extent);
                let mut lowest_two: Vec<usize> = (0..4).collect();
                lowest_two.sort_by(|&a, &b| heights[a].total_cmp(&heights[b]));
                let side = usize::from(lefts.iter().sum::<f64>() <= 0.0);
                foot_places[side].extend(
                    lowest_two
                        .iter()
                        .take(2)
                        .map(|&k| (corners[k][0], corners[k][2])),
                );
                let middle = lefts.iter().sum::<f64>() / 4.0;
                let along_mid = along.iter().sum::<f64>() / 4.0;
                wall_faces.push(WallFace {
                    stretch: ((cum[i] + along_mid) / WALL_STRETCH).floor() as i64,
                    left: middle > 0.0,
                    extent,
                    lowest,
                    highest,
                    top: highest - r.height,
                    texture: face[1],
                });
            } else if verticality >= TERRAIN_LEVEL && extent > 5.0 && extent < 120.0 {
                sample.5 = across(false);
                terrain_styles.push(sample);
            }
        }
    }
    let road = style_of(
        &road_styles,
        Style {
            kind: 0,
            texture: road_texture,
            switches: 0,
            light: 0x80,
            template: {
                let mut t = [0u8; FACE];
                t[1] = road_texture;
                t
            },
            pattern: ACROSS_FIRST,
        },
    );
    let road_cycle = road_cycle(&road_seen, &road_styles, road);
    let road_tiles = follows_itself(&road_seen, &road);
    let road_half = median(connected_reach(road_faces))
        .unwrap_or(4.0)
        .clamp(2.0, 12.0);
    // The faces bordering the road are its edge strip; the rest of the ground is the land.
    let is_edge = |inner: f64| inner <= road_half + EDGE_NEAR;
    let land_styles: Vec<Sample> = other_ground
        .iter()
        .filter(|g| !is_edge(g.1))
        .map(|g| g.0)
        .collect();
    let edge_of = |left: Option<bool>| -> Vec<Sample> {
        other_ground
            .iter()
            .filter(|g| is_edge(g.1) && left.is_none_or(|l| g.3 == l))
            .map(|g| g.0)
            .collect()
    };
    // The pictures the stage's road has: under the route's checkpoints anywhere along it, and on
    // the road's faces here.
    let road_pictures: HashSet<u8> = chain
        .iter()
        .map(|&c| dword(&image.faces[c], 0x3C) as usize)
        .filter(|&n| n < image.faces.len() && is_geometry(&image.faces[n]))
        .map(|n| image.faces[n][1])
        .chain(road_styles.iter().map(|s| s.1))
        .collect();
    // A stage without land beside the edge strip has the strip's look all the way, one without a
    // strip on a side has the other side's.
    let any_edge = style_of(&edge_of(None), road);
    let verge = without_blend_across(style_of(&land_styles, any_edge));
    let rim_cycle = land_seen.clone().map(|seen| {
        let land: Vec<LandSeen> = seen.into_iter().filter(|s| !is_edge(s.inner)).collect();
        land_cycle(&land, verge)
    });
    let edge_cycle = land_seen.map(|seen| {
        let strip: Vec<LandSeen> = seen.into_iter().filter(|s| is_edge(s.inner)).collect();
        land_cycle(&strip, any_edge)
    });
    let edge = [Some(true), Some(false)].map(|left| style_of(&edge_of(left), any_edge));
    let edge_half = median(
        other_ground
            .iter()
            .filter(|g| is_edge(g.1))
            .map(|g| g.2)
            .collect(),
    )
    .map_or(road_half, |outer| {
        outer.clamp(road_half + EDGE_LEAST, road_half + EDGE_MOST)
    });
    let terrain = style_of(
        &terrain_styles,
        Style {
            switches: 0xC0,
            ..verge
        },
    );
    let wall_place = median(wall_lefts.clone());
    // A stage stacks its wall of faces of different pictures (a whole picture below, a crown with
    // a ragged edge above): the road's wall is stacked of the same pictures, in the stack most
    // walls have.
    let (rank_of, depth) =
        wall_place.map_or((Vec::new(), 0), |place| wall_ranks(&wall_faces, place));
    let rank = |k: usize| -> (Vec<Sample>, Vec<f64>) {
        let list = wall_styles.iter().zip(&rank_of).zip(&wall_faces);
        let kept = list.filter(|((_, r), _)| **r == Some(k));
        let samples = kept.clone().map(|((s, _), _)| *s).collect();
        let heights = kept.map(|(_, f)| f.highest - f.lowest).collect();
        (samples, heights)
    };
    let mut foot_heights = Vec::new();
    let mut crown = Vec::new();
    let mut wall_alternates: Vec<Vec<Alternate>> = Vec::new();
    let wall = (wall_styles.len() >= 20).then(|| {
        let (samples, heights) = rank(0);
        let foot = if depth >= 2 && samples.len() >= 5 {
            foot_heights = heights;
            wall_alternates.push(alternates_of(
                &samples,
                &upright_style_of(&samples, terrain),
            ));
            upright_style_of(&samples, terrain)
        } else {
            wall_alternates.push(alternates_of(
                &wall_styles,
                &upright_style_of(&wall_styles, terrain),
            ));
            upright_style_of(&wall_styles, terrain)
        };
        if !foot_heights.is_empty() {
            for k in 1..depth.min(WALL_ROWS) {
                let (samples, heights) = rank(k);
                if samples.len() < 5 {
                    break;
                }
                let height = median(heights).unwrap_or(2.0).clamp(0.5, WALL_MOST);
                let style = upright_style_of(&samples, terrain);
                wall_alternates.push(alternates_of(&samples, &style));
                crown.push((style, height));
            }
        }
        foot
    });
    let dense = wall.and_then(|_| dense_layer(&dense_seen, &crown_seen, wall_place, &terrain));
    // The wall wanders as the faces in its own pictures do: another wall the stage has elsewhere
    // along the route (a wood where its hedge stops) is not this one grown tall or stepped back.
    let own_pictures: HashSet<u8> = (wall.iter().map(|style| style.texture))
        .chain(crown.iter().map(|(style, _)| style.texture))
        .chain(wall_alternates.iter().flatten().map(|a| a.texture))
        .collect();
    let own_wall_faces = faces_in(&wall_faces, &own_pictures);
    let ground_half = median(ground_extent)
        .unwrap_or(road_half + 2.0)
        .clamp(road_half + 1.0, GROUND_REACH);
    let wall_left = if wall.is_some() {
        wall_place
            .unwrap_or(ground_half + 1.0)
            .max(ground_half + 0.5)
    } else {
        ground_half + SHOULDER_SPAN
    };
    let (wall_height, wall_total) = match wall {
        Some(style) => {
            // A face of the wall's own picture sets the size the picture is laid over; the whole
            // wall is the faces stacked where it stands.
            let own: Vec<f64> = if foot_heights.is_empty() {
                wall_faces
                    .iter()
                    .filter(|f| f.texture == style.texture)
                    .map(|f| f.highest - f.lowest)
                    .collect()
            } else {
                foot_heights
            };
            let face = median(if own.is_empty() { wall_heights } else { own })
                .unwrap_or(2.0)
                .clamp(0.5, 8.0);
            let stack = face + crown.iter().map(|c| c.1).sum::<f64>();
            let measured = stacked_height(&wall_faces, wall_left);
            // With no rows of its own above it the wall's one picture is laid over all of it:
            // faces of other pictures that stand there too (a wood behind a fence) do not make
            // it taller than its picture can be laid.
            let total = if crown.is_empty() {
                measured.min(face * ONE_PICTURE_MOST)
            } else {
                stack
            };
            (face, total.clamp(face, WALL_MOST))
        }
        None => (0.0, 0.0),
    };
    let (shoulder, ripple) = measure_shoulder(
        &land,
        &all,
        &window,
        ground_half,
        if wall.is_some() {
            (wall_left - ground_half - 0.5).max(0.0)
        } else {
            SHOULDER_SPAN
        },
    );
    let wall_at = wall.map(|_| wall_left);
    let hills_limit = if wall.is_some() {
        (wall_left - ground_half - 0.5).max(0.0)
    } else {
        SHOULDER_SPAN
    };
    let mut profile = Profile {
        road_half,
        ground_half,
        road,
        verge,
        edge,
        edge_half,
        join_road_half: road_half,
        centre_half,
        rim: [None; BANDS],
        rim_cycle,
        edge_cycle,
        road_cycle,
        road_cycle_end: None,
        strip: Default::default(),
        road_tiles,
        terrain,
        wall,
        wall_height,
        wall_total,
        crown,
        wall_left,
        dense,
        walls: 0,
        shoulder,
        ripple,
        alternates: Alternates {
            road: road_alternates(&named, &road),
            verge: {
                // A picture the stage lays on its road (a side track, a road's variant) is no
                // picture of the land: on the road's banks it would lie as strips of road.
                let mut found = alternates_of(&land_styles, &verge);
                found.retain(|a| !road_pictures.contains(&a.texture));
                found
            },
            wall: wall_alternates,
        },
        land: {
            // The land beside the edge strip, of faces about as large as the stages' own, without
            // the road's own faces.
            let faces: Vec<LandFace> = ground_faces
                .iter()
                .filter(|g| !g.3 && g.1 > road_half + EDGE_NEAR && g.2.1)
                .map(|g| g.0)
                .collect();
            // The light at the land's corners at the foot of each side's walls.
            let foot: [Vec<u8>; 2] = std::array::from_fn(|side| {
                faces
                    .iter()
                    .flat_map(|(points, lights)| {
                        (0..4)
                            .filter(|&k| {
                                let at = image.points[points[k]];
                                foot_places[side].contains(&(at[0], at[2]))
                            })
                            .map(|k| lights[k])
                    })
                    .collect()
            });
            LandLook {
                foot: foot.map(|lights| measure_foot(&lights)),
                ..measure_land(&faces, |p| {
                    image.points[p].map(|v| f64::from(v) / f64::from(UNIT))
                })
            }
        },
        wander: Wander::measure(&wall_slices(&own_wall_faces)).unwrap_or(Wander::NONE),
        meeting: meet(image, &all, end),
        roadside: roadside_of(
            image,
            (&all, &cum),
            &window,
            end,
            (ground_half, wall_at),
            furniture,
        ),
        hills: Hills::default(),
    };
    // The hills the road lacks: the land's measured spread beside the route, less what the
    // ripple and the lumps give at that distance.
    let measured = measure_hills(&land, &all, &window, ground_half, hills_limit);
    let (ripple, lumps) = (profile.ripple, profile.land.roughness.unwrap_or(0.0));
    profile.hills = measured.beyond(|offset| land_spread(ripple, lumps, offset));
    // Only a wall of trees has a backdrop to lay in it; behind a hedge or a low wall the tall
    // faces are something else (a building, a rock face).
    if !profile.tree_wall() {
        profile.dense = None;
    }
    Some(profile)
}

/// The kind bit of a face drawn from both sides: the see-through pictures of foliage.
pub const TWO_SIDED: u8 = 0x08;

/// The least faces of a stage's dense layer that make it one.
const DENSE_FACES_LEAST: usize = 5;

/// How far (metres) the foot of a crown row may lie under the top of the dense layer under it, and
/// over it: a see-through face standing against the layer's face is not stacked on it.
const CROWN_UNDER: f64 = 1.0;
const CROWN_OVER: f64 = 8.0;

/// The metres of foot within which see-through faces are one row of the crown.
const CROWN_ROW: f64 = 2.0;

/// How far along the route (metres) a crown's face may stand from the layer's face under it.
const CROWN_ALONG: f64 = 8.0;

/// The least faces of one crown row.
const CROWN_FACES_LEAST: usize = 5;

/// How far (of 255) the light of a picture of a dense layer may lie from the light of the layer's
/// commonest picture: one lit otherwise belongs to another kind of wall of the stage.
const DENSE_LIGHT_NEAR: f64 = 48.0;

/// An upright face of a wall seen beside the route.
#[derive(Clone, Copy)]
struct Upright {
    sample: Sample,
    /// Its metres from the route.
    extent: f64,
    height: f64,
    /// Its foot over the route's height there.
    foot: f64,
    /// Where it stands: the metres of route from the route's start to its middle, and its side.
    along: f64,
    left: bool,
}

/// The dense layer of a tree wall: the opaque (one-sided) tall faces seen at the wall's place
/// (`wall_place`, metres from the route) or behind it, with the crown over them: the see-through
/// faces that stand stacked on the layer's faces (their foot at the top of the layer's face
/// beside them). None where there are too few dense faces, as where the stage's tree wall has only
/// see-through faces.
fn dense_layer(
    seen: &[Upright],
    crowns: &[Upright],
    wall_place: Option<f64>,
    terrain: &Style,
) -> Option<Dense> {
    let place = wall_place?;
    let behind: Vec<&Upright> = seen
        .iter()
        .filter(|d| d.extent >= place - MEET_WALL_BAND)
        .collect();
    if behind.len() < DENSE_FACES_LEAST {
        return None;
    }
    let samples: Vec<Sample> = behind.iter().map(|d| d.sample).collect();
    let style = upright_style_of(&samples, *terrain);
    // The layer is the faces of the pictures lit as its commonest is: a stage has more than one
    // kind of opaque tree wall along a route (the dark depth of a wood seen between the trunks
    // before it, and a bright line of trees standing by itself), and a picture of the other kind
    // laid as this one's variant, with this one's light, is a wall of another place.
    let mut lights: HashMap<u8, Vec<f64>> = HashMap::default();
    for sample in &samples {
        lights
            .entry(sample.1)
            .or_default()
            .push(f64::from(sample.3));
    }
    let lit_alike: HashSet<u8> = lights
        .into_iter()
        .filter(|(_, of)| {
            percentile(of.clone(), LIGHT_PERCENTILE)
                .is_some_and(|light| (light - f64::from(style.light)).abs() <= DENSE_LIGHT_NEAR)
        })
        .map(|(texture, _)| texture)
        .collect();
    let behind: Vec<&Upright> = behind
        .into_iter()
        .filter(|d| lit_alike.contains(&d.sample.1))
        .collect();
    let samples: Vec<Sample> = behind.iter().map(|d| d.sample).collect();
    let height = median(behind.iter().map(|d| d.height).collect()).unwrap_or(TREE_WALL_LEAST);
    // The see-through faces stacked on the layer, in rows by how far the foot of each lies over
    // the top of the layer's face it stands on (the one beside it along the route): the land
    // rises and falls along a route, and feet measured from the route alone would make several
    // rows of one.
    let mut over: Vec<(f64, &Upright)> = crowns
        .iter()
        .filter_map(|c| {
            let under = behind
                .iter()
                .filter(|d| {
                    d.left == c.left
                        && (d.along - c.along).abs() <= CROWN_ALONG
                        && (d.extent - c.extent).abs() <= 2.0 * MEET_WALL_BAND
                })
                .min_by(|a, b| {
                    (a.along - c.along)
                        .abs()
                        .total_cmp(&(b.along - c.along).abs())
                })?;
            let over = c.foot - (under.foot + under.height);
            (-CROWN_UNDER..=CROWN_OVER)
                .contains(&over)
                .then_some((over, c))
        })
        .collect();
    over.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut crown: Vec<(Style, f64)> = Vec::new();
    let mut start = 0;
    while start < over.len() && crown.len() + 1 < WALL_ROWS {
        let first = over[start].0;
        let end = over[start..]
            .iter()
            .position(|c| c.0 - first > CROWN_ROW)
            .map_or(over.len(), |n| start + n);
        let row: Vec<&Upright> = over[start..end].iter().map(|c| c.1).collect();
        if row.len() >= CROWN_FACES_LEAST {
            let samples: Vec<Sample> = row.iter().map(|c| c.sample).collect();
            let height = median(row.iter().map(|c| c.height).collect()).unwrap_or(0.0);
            crown.push((
                upright_style_of(&samples, *terrain),
                height.clamp(0.5, WALL_MOST),
            ));
        }
        start = end;
    }
    Some(Dense {
        style,
        alternates: alternates_of(&samples, &style),
        height: height.clamp(TREE_WALL_LEAST, WALL_MOST),
        crown,
    })
}

/// A face of a wall seen beside the route.
#[derive(Clone, Copy)]
struct WallFace {
    /// The stretch of route (`WALL_STRETCH` metres) it stands beside, from the route's start.
    stretch: i64,
    left: bool,
    /// Its metres from the route, its lowest and its highest.
    extent: f64,
    lowest: f64,
    highest: f64,
    /// Its highest point over the route's height there.
    top: f64,
    texture: u8,
}

/// Those of a stage's wall faces that are in the pictures `pictures`.
fn faces_in(faces: &[WallFace], pictures: &HashSet<u8>) -> Vec<WallFace> {
    (faces.iter())
        .filter(|f| pictures.contains(&f.texture))
        .copied()
        .collect()
}

/// The bands whose textures fade (`Band`): road, verge (the land from the edge strip to the wall)
/// and the edge strip of each side. The wall's pieces are mixed, not faded.
pub const BANDS: usize = 4;

/// The metres of route a wall's stack of faces is taken over (a face is this long).
const WALL_STRETCH: f64 = super::sides::STRETCH;

/// The wall by stretch of route and side: the distance of its nearest face, the height of the
/// faces standing within a few metres of it, and the highest point of any face.
fn wall_slices(faces: &[WallFace]) -> Vec<WallSlice> {
    let mut stacks: HashMap<(i64, bool), Vec<&WallFace>> = HashMap::default();
    for f in faces {
        stacks.entry((f.stretch, f.left)).or_default().push(f);
    }
    stacks
        .into_iter()
        .map(|((stretch, left), stack)| {
            let near = stack.iter().map(|f| f.extent).fold(f64::MAX, f64::min);
            let wall: Vec<&&WallFace> = stack
                .iter()
                .filter(|f| f.extent <= near + MEET_WALL_BAND)
                .collect();
            let low = wall.iter().map(|f| f.lowest).fold(f64::MAX, f64::min);
            let high = wall.iter().map(|f| f.highest).fold(f64::MIN, f64::max);
            WallSlice {
                stretch,
                left,
                distance: near,
                height: high - low,
                top: stack.iter().map(|f| f.top).fold(f64::MIN, f64::max),
            }
        })
        .collect()
}

/// The wall's faces by stretch and side, those within a few metres of the wall's place.
fn wall_stacks(faces: &[WallFace], wall_left: f64) -> HashMap<(i64, bool), Vec<&WallFace>> {
    let mut stacks: HashMap<(i64, bool), Vec<&WallFace>> = HashMap::default();
    for f in faces
        .iter()
        .filter(|f| (f.extent - wall_left).abs() <= MEET_WALL_BAND)
    {
        stacks.entry((f.stretch, f.left)).or_default().push(f);
    }
    stacks
}

/// The height of a wall's faces stacked: for each stretch of route and side, from the lowest foot
/// to the highest top; the middle of those.
fn stacked_height(faces: &[WallFace], wall_left: f64) -> f64 {
    let heights = wall_stacks(faces, wall_left)
        .values()
        .map(|stack| {
            let low = stack.iter().map(|f| f.lowest).fold(f64::MAX, f64::min);
            let high = stack.iter().map(|f| f.highest).fold(f64::MIN, f64::max);
            high - low
        })
        .collect();
    median(heights).unwrap_or(0.0)
}

/// How the faces of a wall are stacked: the rank of each face (0 for the lowest of its stack) in
/// the stacks that are as deep as most are, and that depth. Faces of a stack at one height (a face
/// seen from both sides) are one rank.
fn wall_ranks(faces: &[WallFace], wall_left: f64) -> (Vec<Option<usize>>, usize) {
    let mut groups: HashMap<(i64, bool), Vec<usize>> = HashMap::default();
    for (n, f) in faces.iter().enumerate() {
        if (f.extent - wall_left).abs() <= MEET_WALL_BAND {
            groups.entry((f.stretch, f.left)).or_default().push(n);
        }
    }
    let mut ranked: Vec<Vec<(usize, usize)>> = Vec::new();
    for mut group in groups.into_values() {
        group.sort_by(|&a, &b| faces[a].lowest.total_cmp(&faces[b].lowest));
        let mut ranks = Vec::with_capacity(group.len());
        let (mut rank, mut base) = (0, faces[group[0]].lowest);
        for &n in &group {
            if faces[n].lowest > base + RANK_APART {
                rank += 1;
                base = faces[n].lowest;
            }
            ranks.push((n, rank));
        }
        ranked.push(ranks);
    }
    let depths: Vec<usize> = ranked
        .iter()
        .map(|r| r.last().map_or(0, |l| l.1 + 1))
        .collect();
    let depth = stack_depth(&depths);
    let mut out = vec![None; faces.len()];
    for ranks in ranked
        .iter()
        .filter(|r| r.last().is_some_and(|l| l.1 + 1 == depth))
    {
        for &(n, rank) in ranks {
            out[n] = Some(rank);
        }
    }
    (out, depth)
}

/// A wall's depth from the depths of its stacks: the deepest that at least `DEEP_STACK_SHARE` of
/// the stacks reach. A face seen from one side only, or at a stretch's end, makes a stack of one
/// that must not outvote the stages' real stacks of two.
fn stack_depth(depths: &[usize]) -> usize {
    let most = depths.iter().copied().max().unwrap_or(0);
    (1..=most)
        .rev()
        .find(|&d| {
            let reaching = depths.iter().filter(|&&n| n >= d).count();
            reaching as f64 >= depths.len() as f64 * DEEP_STACK_SHARE
        })
        .unwrap_or(0)
}

/// The share of a wall's stacks that must be as deep as the wall's depth.
const DEEP_STACK_SHARE: f64 = 0.25;

/// Faces of a wall whose feet are this many metres apart are in different rows of its stack.
const RANK_APART: f64 = 0.3;
/// The most faces a wall is stacked of.
pub const WALL_ROWS: usize = 6;

/// The unit left-hand side of a route point's direction in the plan.
fn normal_of(tangent: (f64, f64)) -> (f64, f64) {
    (-tangent.1, tangent.0)
}

/// The metres beyond the wall's distance the hills are still measured to: the road's wall wanders
/// farther out than the stage's does at places.
const HILL_BEYOND: f64 = 8.0;

/// The land's height above the road at each of `HILL_OFFSETS` up to `limit`+`HILL_BEYOND` (metres from the
/// ground's edge), a sample every `STRETCH` metres along the window, on both sides: the hills'
/// spread by distance.
fn measure_hills(
    land: &Land,
    all: &[RoutePoint],
    window: &[usize],
    ground_half: f64,
    limit: f64,
) -> Hills {
    let mut spots = Vec::new();
    let mut walked = f64::MAX;
    let mut last: Option<(f64, f64)> = None;
    for &i in window {
        let p = all[i].place;
        if let Some(q) = last {
            walked += maths::hypot(p.0 - q.0, p.1 - q.1);
        }
        last = Some(p);
        if walked >= STRETCH {
            walked = 0.0;
            spots.push(i);
        }
    }
    let series: Vec<(f64, Vec<Vec<Option<f64>>>)> = HILL_OFFSETS
        .iter()
        .filter(|&&o| o <= limit + HILL_BEYOND || o == HILL_OFFSETS[0])
        .map(|&offset| {
            let sides = [1.0, -1.0]
                .map(|side| {
                    spots
                        .iter()
                        .map(|&i| {
                            let r = &all[i];
                            let n = normal_of(r.tangent);
                            let s = side * (ground_half + offset);
                            land.top(r.place.0 + n.0 * s, r.place.1 + n.1 * s)
                                .map(|y| y - r.height)
                        })
                        .collect()
                })
                .to_vec();
            (offset, sides)
        })
        .collect();
    Hills::measure(&series)
}

/// How the land rises beside the ground's edge, from the window's points every few metres: for
/// each of `SHOULDER_OFFSETS` up to `limit` (metres from the edge), the middle height above the
/// road over both sides, while enough of the places have land; and how much the heights vary
/// along the route.
fn measure_shoulder(
    land: &Land,
    all: &[RoutePoint],
    window: &[usize],
    ground_half: f64,
    limit: f64,
) -> (Vec<(f64, f64)>, f64) {
    let mut spots = Vec::new();
    let mut walked = f64::MAX;
    let mut last: Option<(f64, f64)> = None;
    for &i in window {
        let p = all[i].place;
        if let Some(q) = last {
            walked += maths::hypot(p.0 - q.0, p.1 - q.1);
        }
        last = Some(p);
        if walked >= SAMPLE_EVERY {
            walked = 0.0;
            spots.push(i);
        }
    }
    let mut shoulder: Vec<(f64, f64)> = Vec::new();
    let mut spreads = Vec::new();
    for &offset in SHOULDER_OFFSETS.iter().filter(|&&o| o <= limit) {
        let mut heights = Vec::new();
        for &i in &spots {
            let r = &all[i];
            let n = normal_of(r.tangent);
            for side in [1.0, -1.0] {
                let s = side * (ground_half + offset);
                if let Some(y) = land.top(r.place.0 + n.0 * s, r.place.1 + n.1 * s) {
                    heights.push(y - r.height);
                }
            }
        }
        if (heights.len() as f64) < SHOULDER_COVER * (2 * spots.len()) as f64 || heights.len() < 8 {
            break;
        }
        let spread = percentile(heights.clone(), 75).unwrap_or(0.0)
            - percentile(heights.clone(), 25).unwrap_or(0.0);
        if (4.0..=10.0).contains(&offset) {
            spreads.push(spread / 1.35);
        }
        let up = median(heights).unwrap_or(0.0).clamp(-2.0, 8.0);
        // No steeper than the land is made to run, and a ditch no deeper than a verge's slope.
        let (before_o, before_up) = shoulder.last().copied().unwrap_or((0.0, 0.0));
        let reach = SHOULDER_SLOPE * (offset - before_o);
        shoulder.push((offset, up.clamp(before_up - reach, before_up + reach)));
    }
    if shoulder.is_empty() {
        shoulder.push((1.0, 0.3));
    }
    let ripple = median(spreads).map_or(0.3, |v| v.clamp(0.15, 0.9));
    (shoulder, ripple)
}

/// The land at a join: how it lies in a stage beside the end of its route.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meeting {
    /// The left and the right side.
    pub sides: [SideLand; 2],
}

/// One side of the land at a join.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SideLand {
    /// The land's height above the route's end at each metre from the route (none where there is
    /// no land).
    pub up: Vec<Option<f64>>,
    /// The light of the land's vertices at each metre from the route (none where there is no
    /// land): the stage's own shading at its end, which the road's land carries on from.
    pub light: Vec<Option<u8>>,
    /// The height above the route's end of the stage's land of every kind at each metre from
    /// the route, driven on or not (the field behind a fence, a hillside; none where there is
    /// no land): what the road's land behind its wall begins as (`land_across`).
    pub beyond: Vec<Option<f64>>,
    /// The barrier that bounds the land there.
    pub wall: Option<Barrier>,
    /// The tall wall that stands behind that barrier where the barrier is a fence (a stage's
    /// tree wall beyond its fence), as a barrier of its own.
    pub far: Option<Barrier>,
}

/// What bounds the land at a join: a wall, or a fence a car cannot drive through, as the stage has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Barrier {
    /// Its metres from the route.
    pub distance: f64,
    /// Its whole height from its foot, the faces stacked.
    pub height: f64,
    /// How tall its lowest faces are: the height its picture is laid over.
    pub face: f64,
    /// Its foot's height above the route's end.
    pub foot: f64,
    /// The style of its lowest faces.
    pub style: Style,
    /// The metres beyond the route's end up to which the stage's own faces of it stay once the road
    /// is joined: the road's own faces take over from there. A measured barrier's is 0, since a
    /// joined stage is cut at its end.
    pub kept: f64,
    /// How far inwards of the route's end the nearest of the stage's own faces of it begins
    /// that stands beside the stage's road (0 where the wall stands at the end; infinite where
    /// its faces stand only beyond the end, which the road's ground replaces).
    pub short: f64,
}

impl SideLand {
    /// The metres from the route to which the land stays within `rise` metres of the route's own
    /// height, up to where it ends.
    pub fn level_to(&self, rise: f64) -> f64 {
        self.up
            .iter()
            .take_while(|u| u.is_some_and(|u| u.abs() <= rise))
            .count() as f64
    }

    /// The height of the farthest land at or before `metres` from the route (the land's edge where
    /// it ends sooner).
    pub fn edge_up(&self, metres: f64) -> Option<f64> {
        let k = (metres.max(0.0).floor() as usize).min(self.up.len().checked_sub(1)?);
        self.up[..=k].iter().rev().find_map(|u| *u)
    }

    /// The land's light `metres` from the route, between the two nearest metres that have one.
    pub fn light_at(&self, metres: f64) -> Option<f64> {
        let k = metres.max(0.0).floor() as usize;
        let a = self.light.get(k).copied().flatten();
        let b = self.light.get(k + 1).copied().flatten();
        let f = metres.max(0.0) - k as f64;
        match (a, b) {
            (Some(a), Some(b)) => Some(f64::from(a) + (f64::from(b) - f64::from(a)) * f),
            (Some(l), None) | (None, Some(l)) => Some(f64::from(l)),
            (None, None) => None,
        }
    }

    /// The land's height `metres` from the route, between two places that have land.
    pub fn up_at(&self, metres: f64) -> Option<f64> {
        let k = metres.max(0.0).floor() as usize;
        let a = (*self.up.get(k)?)?;
        let b = self.up.get(k + 1).copied().flatten().unwrap_or(a);
        let f = metres.max(0.0) - k as f64;
        Some(a + (b - a) * f)
    }

    /// The height of the stage's land of any kind at metre `k` from the route: the ground the
    /// car drives on, else what lies there besides (`beyond`).
    fn any_land(&self, k: usize) -> Option<f64> {
        (self.up.get(k).copied().flatten()).or_else(|| self.beyond.get(k).copied().flatten())
    }

    /// `up_across` over the stage's land of every kind (`beyond`), driven on or not: the
    /// land behind a road's wall and beyond it begins at a join as all the stage's land lies
    /// there. None beyond the farthest land.
    pub fn land_across(&self, metres: f64) -> Option<f64> {
        let at = metres.max(0.0);
        let k = at.floor() as usize;
        let reach = self.up.len().max(self.beyond.len());
        let after = (k + 1..reach).find_map(|m| Some((m, self.any_land(m)?)))?;
        let before = (0..=k.min(reach))
            .rev()
            .find_map(|m| Some((m, self.any_land(m)?)));
        let Some(before) = before else {
            return Some(after.1);
        };
        let share = (at - before.0 as f64) / (after.0 - before.0) as f64;
        Some(before.1 + (after.1 - before.1) * share)
    }

    /// The height of the stage's farthest land of any kind: the land laid on from the stage's
    /// edge near a joined line lies at that height (`outland`), and the road's land beyond the
    /// stage's begins at it.
    pub fn outermost(&self) -> Option<f64> {
        let reach = self.up.len().max(self.beyond.len());
        (0..reach).rev().find_map(|m| self.any_land(m))
    }

    /// The land's height `metres` from the route where the stage has land that far out or
    /// farther: between the nearest metres that have land on either side of the place (what
    /// lies between two stretches of measured land, a fence's foot and a bank behind it, is
    /// taken to run from the one to the other). None beyond the farthest land.
    pub fn up_across(&self, metres: f64) -> Option<f64> {
        let at = metres.max(0.0);
        let k = at.floor() as usize;
        let after = (self.up.iter().enumerate().skip(k + 1)).find_map(|(m, u)| Some((m, (*u)?)))?;
        let before =
            (self.up.iter().enumerate().take(k + 1).rev()).find_map(|(m, u)| Some((m, (*u)?)));
        let Some(before) = before else {
            return Some(after.1);
        };
        let share = (at - before.0 as f64) / (after.0 - before.0) as f64;
        Some(before.1 + (after.1 - before.1) * share)
    }
}

/// The land beside the end of the route `all` (its last point for a finish, its first for a
/// start): the heights at the end row, taken as the middle of a few rows inwards of it, and
/// the wall near it.
fn meet(image: &CourseImage, all: &[RoutePoint], end: End) -> Meeting {
    let Some(r) = (match end {
        End::Start => all.first(),
        End::Finish => all.last(),
    }) else {
        return Meeting::default();
    };
    let inward = match end {
        End::Start => (r.tangent.0, r.tangent.1),
        End::Finish => (-r.tangent.0, -r.tangent.1),
    };
    let n = normal_of(r.tangent);
    let mut land = Land::default();
    let mut every_land = Land::default();
    // The places of the standing faces' upper corners near the end: a level face that lies
    // along a wall's top is its cap (a hedge's top, a wood's crown), no land.
    let near_end = |c: [i32; 3]| {
        let q = plan(c);
        (q.0 - r.place.0).abs() <= MEET_REACH as f64 + 40.0
            && (q.1 - r.place.1).abs() <= MEET_REACH as f64 + 40.0
    };
    let mut tops: std::collections::HashSet<[i32; 3]> = std::collections::HashSet::new();
    for face in image.faces.iter().filter(|f| is_geometry(f)) {
        let corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
        if !near_end(corners[0]) || steepness(&corners) >= WALL_STEEPNESS {
            continue;
        }
        let lowest = corners.iter().map(|&p| height(p)).fold(f64::MAX, f64::min);
        tops.extend((corners.iter()).filter(|&&p| height(p) > lowest + CAP_OVER));
    }
    // The lights of the ground's corners in the stage's last rows, by side and metre from the route.
    let mut lights: [Vec<Vec<u8>>; 2] = [
        vec![Vec::new(); MEET_REACH + 1],
        vec![Vec::new(); MEET_REACH + 1],
    ];
    // Wall faces by side.
    let mut walls: [Vec<Piece>; 2] = [Vec::new(), Vec::new()];
    // How far from the route the stage's gate walls stand where the stage ends, by side.
    // (Each gate face: its metres from the route at the end, and how tall it is.)
    let mut gates: [Vec<(f64, f64)>; 2] = [Vec::new(), Vec::new()];
    for face in image.faces.iter().filter(|f| is_geometry(f)) {
        let c0 = plan(image.corner(face, 0));
        let (dx, dz) = (c0.0 - r.place.0, c0.1 - r.place.1);
        if dx.abs() > MEET_REACH as f64 + 40.0 || dz.abs() > MEET_REACH as f64 + 40.0 {
            continue;
        }
        let corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
        // Only ground counts as land: a stage's hedge tops and tree pictures lie level too, at
        // the height of its wall, and are not what the road's ground can follow.
        // (Every level face drawn from one side is land of some kind: a canopy over the road,
        // which lies level too, is drawn from both.)
        if face[0] & TWO_SIDED == 0
            && steepness(&corners) >= WALL_STEEPNESS
            && corners.iter().filter(|c| tops.contains(*c)).count() < 2
        {
            every_land.add_face(&corners);
        }
        if is_ground(face) {
            land.add_face(&corners);
            for (k, &corner) in corners.iter().enumerate() {
                let q = plan(corner);
                let (ax, az) = (q.0 - r.place.0, q.1 - r.place.1);
                let inwards = ax * inward.0 + az * inward.1;
                let across = ax * n.0 + az * n.1;
                let metre = across.abs().round() as usize;
                if (0.0..=MEET_LIGHT_ROWS).contains(&inwards) && metre <= MEET_REACH {
                    lights[usize::from(across < 0.0)][metre].push(face[0x14 + k]);
                }
            }
        }
        if steepness(&corners) >= WALL_STEEPNESS {
            continue;
        }
        let (lowest, highest) = corners.iter().fold((f64::MAX, f64::MIN), |(lo, hi), &p| {
            (lo.min(height(p)), hi.max(height(p)))
        });
        if highest - lowest <= 0.8 {
            continue;
        }
        let q: Vec<(f64, f64)> = corners.iter().map(|&p| plan(p)).collect();
        let mid = (
            q.iter().map(|c| c.0).sum::<f64>() / 4.0 - r.place.0,
            q.iter().map(|c| c.1).sum::<f64>() / 4.0 - r.place.1,
        );
        let along = mid.0 * inward.0 + mid.1 * inward.1;
        let runs: Vec<f64> = q
            .iter()
            .map(|c| (c.0 - r.place.0) * inward.0 + (c.1 - r.place.1) * inward.1)
            .collect();
        // How long the face is (its longest edge in the plan, whichever way it lies: the walls at
        // a stage's gate slant in).
        let length = [(0, 1), (0, 2), (1, 3), (2, 3)]
            .iter()
            .map(|&(a, b)| maths::hypot(q[a].0 - q[b].0, q[a].1 - q[b].1))
            .fold(0.0, f64::max);
        if length < WALL_FACE_LEAST {
            continue;
        }
        let middle = mid.0 * n.0 + mid.1 * n.1;
        let extent = q
            .iter()
            .map(|c| ((c.0 - r.place.0) * n.0 + (c.1 - r.place.1) * n.1).abs())
            .fold(0.0, f64::max);
        if !(-MEET_WALL.1..=MEET_WALL.0).contains(&along) || extent > FAR_REACH {
            continue;
        }
        let heights: Vec<f64> = corners.iter().map(|&p| height(p)).collect();
        let light = (face[0x14..0x18].iter().map(|&b| u32::from(b)).sum::<u32>() / 4) as u8;
        let sample: Sample = (
            face[0],
            face[1],
            switches(face),
            light,
            *face,
            corner_pattern(
                [runs[0], runs[1], runs[2], runs[3]],
                [heights[0], heights[1], heights[2], heights[3]],
            ),
        );
        let across: Vec<f64> = q
            .iter()
            .map(|c| ((c.0 - r.place.0) * n.0 + (c.1 - r.place.1) * n.1).abs())
            .collect();
        let spread = across.iter().copied().fold(0.0, f64::max)
            - across.iter().copied().fold(f64::MAX, f64::min);
        // A face that slants across the route is a branch's or a side road's, not the route's own
        // side (the walls of a road that leaves where the stage ends).
        if spread > MEET_ALONG_SPREAD {
            // A tall face that slants in to its lowest metre at the end is the stage's gate: it
            // closes in on the route as the stage ends.
            if highest - lowest > FENCE_HEIGHT
                && runs.iter().copied().fold(f64::MAX, f64::min) <= GATE_REACH
            {
                let at_end = (0..4)
                    .min_by(|&a, &b| runs[a].total_cmp(&runs[b]))
                    .map(|k| ((q[k].0 - r.place.0) * n.0 + (q[k].1 - r.place.1) * n.1).abs());
                gates[usize::from(middle <= 0.0)].extend(at_end.map(|at| (at, highest - lowest)));
            }
            continue;
        }
        let first = runs.iter().copied().fold(f64::MAX, f64::min);
        walls[usize::from(middle <= 0.0)].push(Piece {
            first,
            last: runs.iter().copied().fold(f64::MIN, f64::max),
            extent,
            spread,
            lowest: lowest - r.height,
            highest: highest - r.height,
            sample,
        });
    }
    let mut meeting = Meeting::default();
    for (k, side) in [1.0, -1.0].into_iter().enumerate() {
        let mut up = Vec::with_capacity(MEET_REACH + 1);
        for m in 0..=MEET_REACH {
            let s = side * m as f64;
            let mut seen = Vec::new();
            for row in MEET_ROWS {
                let (x, z) = (
                    r.place.0 + inward.0 * row + n.0 * s,
                    r.place.1 + inward.1 * row + n.1 * s,
                );
                if let Some(y) = land.top(x, z) {
                    let up = y - r.height;
                    if (-8.0..=30.0).contains(&up) {
                        seen.push(up);
                    }
                }
            }
            up.push(median(seen));
        }
        // The land of every kind: followed outwards from the route in each row, each metre
        // taking the land nearest the height of the last (a hedge's top, a roof, a ledge over
        // the land is a step up and is passed by: `MEET_STEP`, `MEET_SLOPE`).
        let mut rows: Vec<Vec<Option<f64>>> = Vec::with_capacity(MEET_ROWS.len());
        for row in MEET_ROWS {
            let (mut last, mut last_at) = (0.0, 0);
            let mut heights = Vec::with_capacity(MEET_REACH + 1);
            for m in 0..=MEET_REACH {
                let s = side * m as f64;
                let (x, z) = (
                    r.place.0 + inward.0 * row + n.0 * s,
                    r.place.1 + inward.1 * row + n.1 * s,
                );
                let found = every_land
                    .nearest(x, z, r.height + last)
                    .map(|y| y - r.height)
                    .filter(|up| {
                        let gap = (m - last_at).max(1) as f64;
                        (up - last).abs() <= MEET_STEP + MEET_SLOPE * (gap - 1.0)
                    });
                if let Some(up) = found {
                    (last, last_at) = (up, m);
                }
                heights.push(found);
            }
            rows.push(heights);
        }
        let beyond = (0..=MEET_REACH)
            .map(|m| median(rows.iter().filter_map(|row| row[m]).collect()))
            .collect();
        // A wall wanders along the route: the barrier is where the road meets it, the faces within
        // `NEAR_END` metres of the end, and the wall as it stands further in only where those
        // make none.
        let near: Vec<Piece> = walls[k]
            .iter()
            .filter(|p| p.first <= NEAR_END)
            .copied()
            .collect();
        let mut wall = barrier(&near).or_else(|| barrier(&walls[k]));
        // A stage whose walls close in at its end (a gate) has the wall there where the road starts:
        // the road's wall begins at the gate and goes out from it, so that no gap is left between
        // the gate and the wall further out.
        if let Some(w) = wall.as_mut()
            && let Some((gate, tall)) =
                (gates[k].iter().copied()).min_by(|a, b| a.0.total_cmp(&b.0))
            && gate + MEET_WALL_BAND < w.distance
        {
            w.distance = gate;
            // (The wall itself stands further out: at the gate only the gate's face does, and
            // one much lower than the wall is no wall for the road's to go on from.)
            if tall + FENCE_HEIGHT < w.height {
                w.short = f64::INFINITY;
            }
        }
        let far = wall.and_then(|near_wall| {
            let behind = |pieces: &[Piece]| -> Option<Barrier> {
                let tall: Vec<Piece> = pieces
                    .iter()
                    .filter(|p| {
                        p.extent > near_wall.distance + MEET_WALL_BAND
                            && p.highest - p.lowest > FENCE_HEIGHT
                    })
                    .copied()
                    .collect();
                barrier(&tall)
            };
            behind(&near).or_else(|| behind(&walls[k]))
        });
        let light = lights[k]
            .iter()
            .map(|l| median(l.iter().map(|&v| f64::from(v)).collect()).map(|v| v.round() as u8))
            .collect();
        meeting.sides[k] = SideLand {
            up,
            beyond,
            light,
            wall,
            far,
        };
    }
    meeting
}

/// A wall face seen near a join: its metres from the route, lowest and highest (above the route's
/// end) and what it is made of.
#[derive(Clone, Copy)]
struct Piece {
    /// The face's nearest metre to the end, inwards of it (negative beyond it).
    first: f64,
    /// The face's farthest metre from the end, inwards of it (negative beyond it).
    last: f64,
    extent: f64,
    /// How far across the route the face reaches (a face along the route has little; the walls that
    /// slant in at a stage's gate have much).
    spread: f64,
    lowest: f64,
    highest: f64,
    sample: Sample,
}

/// A barrier at a join this low or lower (metres) is a fence, not a wall of trees.
pub const FENCE_HEIGHT: f64 = 3.5;
/// Wall faces of a join are looked for out to this many metres from the route: a stage's tree wall
/// stands well behind its fence.
const FAR_REACH: f64 = 60.0;
/// A face reaching across the route no more than this (metres) runs along it.
const ALONG_SPREAD: f64 = 2.0;
/// A wall face at a join that reaches across the route more than this (metres) slants across it: a
/// bend of the route gives a face this long a few metres at the most, a branch a good deal more.
const MEET_ALONG_SPREAD: f64 = 3.5;
/// A tall wall face whose nearest corner to the end is within this many metres of it is part of the
/// stage's gate.
const GATE_REACH: f64 = 3.0;
/// The least wall faces standing together that make a barrier at a join (a wall of two rows is two).
const BARRIER_FACES: usize = 2;
/// How far above a barrier's lowest face another may start and still be at its foot, in metres.
const FOOT_REACH: f64 = 1.5;
/// The most that may be between a wall's faces, in metres, for the upper one to stand on the lower.
const STACK_GAP: f64 = 1.5;
/// A barrier is looked for among the faces within this many metres inwards of the route's end first:
/// a wall that wanders is measured where the road meets it.
const NEAR_END: f64 = 12.0;

/// The barrier beside a join's land: the wall faces that stand nearest to the route, their height
/// from the lowest foot up as far as they stand on one another (a roof or a wire high above is no
/// part of the wall), and the style of the faces at the foot. None where no few faces stand
/// together.
fn barrier(pieces: &[Piece]) -> Option<Barrier> {
    // The nearest place where a few faces stand together, within a band of the same distance.
    let mut by_distance: Vec<&Piece> = pieces.iter().collect();
    by_distance.sort_by(|a, b| a.extent.total_cmp(&b.extent));
    let mut group: Vec<&Piece> = by_distance
        .iter()
        .map(|near| {
            by_distance
                .iter()
                .copied()
                .filter(|p| p.extent >= near.extent && p.extent <= near.extent + MEET_WALL_BAND)
                .collect::<Vec<_>>()
        })
        .find(|group| group.len() >= BARRIER_FACES)?;
    let short = (group.iter())
        .filter(|p| p.last > 0.0)
        .map(|p| p.first.max(0.0))
        .fold(f64::INFINITY, f64::min);
    group.sort_by(|a, b| a.lowest.total_cmp(&b.lowest));
    let foot = group[0].lowest;
    let mut top = foot;
    for piece in &group {
        if piece.lowest <= top + STACK_GAP {
            top = top.max(piece.highest);
        }
    }
    let at_foot: Vec<&Piece> = group
        .iter()
        .copied()
        .filter(|p| p.lowest <= foot + FOOT_REACH)
        .collect();
    let distance = median(at_foot.iter().map(|p| p.extent).collect())?;
    // The style is the wall's or the fence's own, the faces that run along the route; the pieces
    // that slant in at a gate (a stage's tree picture low across the way) are not it.
    let along: Vec<&Piece> = at_foot
        .iter()
        .copied()
        .filter(|p| p.spread <= ALONG_SPREAD)
        .collect();
    let samples: Vec<Sample> = if along.is_empty() { &at_foot } else { &along }
        .iter()
        .map(|p| p.sample)
        .collect();
    let template = samples[0];
    let fallback = Style {
        kind: template.0,
        texture: template.1,
        switches: template.2,
        light: template.3,
        template: template.4,
        pattern: ACROSS_FIRST,
    };
    let style = style_of(&samples, fallback);
    // The barrier's one picture is laid over all of it: faces of other pictures stacked on a
    // fence's own (a wood's above it) do not make the fence taller than its picture can be laid.
    // (A tall wall under a crown of another picture stays one wall, as tall as the stack.)
    let own = median(
        at_foot
            .iter()
            .filter(|p| p.sample.1 == style.texture)
            .map(|p| p.highest - p.lowest)
            .collect(),
    );
    let stacked = top - foot;
    let height = match own {
        Some(own) if own <= FENCE_HEIGHT => stacked.min(own * ONE_PICTURE_MOST),
        _ => stacked,
    };
    let height = height.clamp(0.5, WALL_MOST);
    Some(Barrier {
        distance,
        height,
        face: own.map_or(height, |own| own.min(height)),
        foot,
        style,
        // The cut ends every face at the route's end.
        kept: 0.0,
        short,
    })
}

/// The metres from the stage's end where its tree walls are counted: past the very end, where the
/// stages' roads open and close, to well inside it.
const STANDS_WINDOW: (f64, f64) = (80.0, 500.0);

/// How far from the route (metres) a face may stand to be part of a tree wall.
const STANDS_REACH: f64 = 80.0;

/// The least height (metres over the route) of a face of a tree wall.
const STANDS_HEIGHT_LEAST: f64 = 3.5;

/// The metres of route that make one stretch the walls are counted in.
const STANDS_STRETCH: f64 = 20.0;

/// The most (metres) that the distances of one wall's faces lie apart where the next face of the
/// same wall is: a larger gap between two faces is the space between two walls.
const STANDS_GAP: f64 = 6.0;

/// The fewest faces a wall has in a stretch.
const STANDS_FACES_LEAST: usize = 3;

/// The share of the stretches with a wall that have two (or more) of them, from which a side of
/// the road counts as having two tree walls.
const STANDS_TWO_SHARE: f64 = 0.35;

/// The share of the stretches that must have a wall for a side of the road to count as having one.
const STANDS_ANY_SHARE: f64 = 0.5;

/// One tree wall of a stretch: its median distance from the route and the foot and the top of its
/// faces over the route.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub distance: f64,
    pub foot: f64,
    pub top: f64,
}

/// The tree walls one side of the road has at an end of a stage, counted by stretches of road.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SideStands {
    /// How many stretches had none, one, two, three or more walls.
    pub stretches: [usize; 4],
    /// The nearest wall of each stretch that had one, and the second nearest of each that had two.
    pub near: Vec<Stand>,
    pub far: Vec<Stand>,
}

impl SideStands {
    /// How many walls this side has: 0 when most stretches have none, 2 when enough of those that
    /// have a wall have two, else 1.
    pub fn count(&self) -> u8 {
        let walled: usize = self.stretches[1..].iter().sum();
        let total = walled + self.stretches[0];
        if total == 0 || (walled as f64) < STANDS_ANY_SHARE * total as f64 {
            return 0;
        }
        let two: usize = self.stretches[2..].iter().sum();
        if two as f64 >= STANDS_TWO_SHARE * walled as f64 {
            2
        } else {
            1
        }
    }
}

/// The tree walls at an end of a stage, by side (the left's first).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stands {
    pub sides: [SideStands; 2],
}

impl Stands {
    /// How many tree walls stand one behind another at this end: the greater of the sides' counts.
    pub fn count(&self) -> u8 {
        self.sides.iter().map(SideStands::count).max().unwrap_or(0)
    }
}

/// Counts the tree walls beside the route near `end`: in each stretch of the route and on each
/// side the tall upright faces (as tall as a wall of trees is) are grouped by their distance from
/// the route, a group being faces no more than a few metres from the next, and each group of
/// enough faces is a wall.
pub fn tree_walls(image: &CourseImage, chain: &[usize], end: End) -> Stands {
    let all = route(image, chain);
    let cum = distances(&all);
    let length = cum.last().copied().unwrap_or(0.0);
    let from_end = |i: usize| match end {
        End::Start => cum[i],
        End::Finish => length - cum[i],
    };
    let skip = STANDS_WINDOW.0.min(length * 0.3);
    let span = (STANDS_WINDOW.1 - STANDS_WINDOW.0).min(length - skip);
    let window: Vec<usize> = (0..all.len())
        .filter(|&i| (skip..=skip + span).contains(&from_end(i)))
        .collect();
    let stretches = (span / STANDS_STRETCH) as usize;
    if stretches == 0 || window.is_empty() {
        return Stands::default();
    }
    let nearby = Nearby::new(&all, window.iter().copied(), STANDS_REACH);
    // Per side and stretch: each face's distance, foot and top.
    let mut seen: [Vec<Vec<(f64, f64, f64)>>; 2] =
        [vec![Vec::new(); stretches], vec![Vec::new(); stretches]];
    for face in image
        .faces
        .iter()
        .filter(|f| is_geometry(f) && !is_ground(f))
    {
        let corners: Vec<[i32; 3]> = (0..4).map(|k| image.corner(face, k)).collect();
        if steepness(&corners) >= WALL_STEEPNESS {
            continue;
        }
        let middle = (
            corners.iter().map(|&c| plan(c).0).sum::<f64>() / 4.0,
            corners.iter().map(|&c| plan(c).1).sum::<f64>() / 4.0,
        );
        let Some((i, _)) = nearby.nearest(middle, STANDS_REACH) else {
            continue;
        };
        let r = &all[i];
        let distance = maths::hypot(middle.0 - r.place.0, middle.1 - r.place.1);
        if distance > STANDS_REACH {
            continue;
        }
        let foot = corners.iter().map(|&c| height(c)).fold(f64::MAX, f64::min) - r.height;
        let top = corners.iter().map(|&c| height(c)).fold(f64::MIN, f64::max) - r.height;
        if top - foot < STANDS_HEIGHT_LEAST {
            continue;
        }
        let stretch = ((from_end(i) - skip) / STANDS_STRETCH) as usize;
        if stretch >= stretches {
            continue;
        }
        let left =
            -(middle.0 - r.place.0) * r.tangent.1 + (middle.1 - r.place.1) * r.tangent.0 > 0.0;
        seen[usize::from(!left)][stretch].push((distance, foot, top));
    }
    let mut out = Stands::default();
    for (side, per_stretch) in seen.iter_mut().enumerate() {
        for faces in per_stretch.iter_mut() {
            faces.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut groups: Vec<Vec<(f64, f64, f64)>> = Vec::new();
            for &f in faces.iter() {
                match groups.last_mut() {
                    Some(g) if f.0 - g.last().map_or(f.0, |l| l.0) <= STANDS_GAP => g.push(f),
                    _ => groups.push(vec![f]),
                }
            }
            groups.retain(|g| g.len() >= STANDS_FACES_LEAST);
            out.sides[side].stretches[groups.len().min(3)] += 1;
            for (n, g) in groups.iter().enumerate().take(2) {
                let stand = Stand {
                    distance: median(g.iter().map(|f| f.0).collect()).unwrap_or(0.0),
                    foot: median(g.iter().map(|f| f.1).collect()).unwrap_or(0.0),
                    top: median(g.iter().map(|f| f.2).collect()).unwrap_or(0.0),
                };
                if n == 0 {
                    out.sides[side].near.push(stand);
                } else {
                    out.sides[side].far.push(stand);
                }
            }
        }
    }
    out
}

/// How level a quad lies (the vertical share of its normal, 0 for a wall, 1 for flat ground).
pub fn steepness(corners: &[[i32; 3]]) -> f64 {
    let p: Vec<(f64, f64, f64)> = corners
        .iter()
        .map(|c| {
            (
                f64::from(c[0]) / f64::from(UNIT),
                f64::from(c[1]) / f64::from(UNIT),
                f64::from(c[2]) / f64::from(UNIT),
            )
        })
        .collect();
    let (a, b) = (
        (p[1].0 - p[0].0, p[1].1 - p[0].1, p[1].2 - p[0].2),
        (p[2].0 - p[0].0, p[2].1 - p[0].1, p[2].2 - p[0].2),
    );
    let n = (
        a.1 * b.2 - a.2 * b.1,
        a.2 * b.0 - a.0 * b.2,
        a.0 * b.1 - a.1 * b.0,
    );
    let length = (n.0 * n.0 + n.1 * n.1 + n.2 * n.2).sqrt();
    if length < 1e-9 {
        1.0
    } else {
        (n.1 / length).abs()
    }
}

/// How far from the road's reach so far (metres) a face of its texture may start and still be part
/// of the same road.
const ROAD_CONTIGUOUS: f64 = 0.6;

/// The far reaches (metres) of the faces that make up the route's own road, from the faces'
/// `(nearest, farthest)` distances from the route: those that lie against the route, and those that
/// lie against one of those (a road beside the route, with ground between, is a side road).
fn connected_reach(mut faces: Vec<(f64, f64)>) -> Vec<f64> {
    faces.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut reach = 0.0f64;
    let mut out = Vec::with_capacity(faces.len());
    for (near, far) in faces {
        if near > reach + ROAD_CONTIGUOUS {
            break;
        }
        reach = reach.max(far);
        out.push(far);
    }
    out
}

/// The metres of route from its start to each point.
pub(crate) fn distances(all: &[RoutePoint]) -> Vec<f64> {
    let mut out = Vec::with_capacity(all.len());
    let mut walked = 0.0;
    for (i, p) in all.iter().enumerate() {
        if i > 0 {
            let q = all[i - 1].place;
            walked += maths::hypot(p.place.0 - q.0, p.place.1 - q.1);
        }
        out.push(walked);
    }
    out
}

/// Route points in squares of the plan, to find the nearest of them to a place quickly.
pub(crate) struct Nearby<'a> {
    all: &'a [RoutePoint],
    size: f64,
    squares: HashMap<(i32, i32), Vec<usize>>,
}

impl<'a> Nearby<'a> {
    /// The points `which` of `all`, in squares `size` metres wide.
    pub(crate) fn new(
        all: &'a [RoutePoint],
        which: impl Iterator<Item = usize>,
        size: f64,
    ) -> Self {
        let mut squares: HashMap<(i32, i32), Vec<usize>> = HashMap::default();
        for i in which {
            squares
                .entry(Self::square(all[i].place, size))
                .or_default()
                .push(i);
        }
        Self { all, size, squares }
    }

    fn square(p: (f64, f64), size: f64) -> (i32, i32) {
        ((p.0 / size).floor() as i32, (p.1 / size).floor() as i32)
    }

    /// The nearest point to `p` within `reach` metres (at most the squares' size), with its
    /// squared distance.
    pub(crate) fn nearest(&self, p: (f64, f64), reach: f64) -> Option<(usize, f64)> {
        let (sx, sz) = Self::square(p, self.size);
        let mut best: Option<(usize, f64)> = None;
        for dx in -1..=1 {
            for dz in -1..=1 {
                for &i in self.squares.get(&(sx + dx, sz + dz)).into_iter().flatten() {
                    let q = self.all[i].place;
                    let d2 = (q.0 - p.0).powi(2) + (q.1 - p.1).powi(2);
                    if d2 <= reach * reach && best.is_none_or(|(_, b)| d2 < b) {
                        best = Some((i, d2));
                    }
                }
            }
        }
        best
    }
}

/// The objects beside the window: their kinds, places and rhythm along it (`Roadside`), less the
/// kinds that stand thick at the stage's ends only (start and finish furniture). `wall_at` is
/// the metres from the route the stage's wall stands at. The route's points are given with the
/// metres from its start to each, and the ground's half width with the wall's place.
fn roadside_of(
    image: &CourseImage,
    (all, cum): (&[RoutePoint], &[f64]),
    window: &[usize],
    end: End,
    (ground_half, wall_at): (f64, Option<f64>),
    furniture: &HashSet<u8>,
) -> Roadside {
    let (Some(&first), Some(&last)) = (window.first(), window.last()) else {
        return Roadside::default();
    };
    let length = cum.last().copied().unwrap_or(0.0);
    let from_end = |i: usize| match end {
        End::Start => cum[i],
        End::Finish => length - cum[i],
    };
    // The stretch runs inwards from its first point (the nearer the end); the route's own direction
    // is inwards at the start and outwards at the finish.
    let (origin, stretch) = (
        from_end(first).min(from_end(last)),
        (from_end(first) - from_end(last)).abs(),
    );
    let inwards = match end {
        End::Start => 1.0,
        End::Finish => -1.0,
    };
    let whole = Nearby::new(all, 0..all.len(), OBJECT_REACH + 20.0);
    let beside = Nearby::new(all, window.iter().copied(), OBJECT_REACH + 20.0);
    let mut kinds_at = Vec::new();
    let mut seen = Vec::new();
    for face in image.faces.iter().filter(|f| is_object(f)) {
        let p = plan(image.corner(face, 0));
        if let Some((i, _)) = whole.nearest(p, OBJECT_REACH) {
            kinds_at.push((face[1], cum[i]));
        }
        let Some((i, _)) = beside.nearest(p, OBJECT_REACH) else {
            continue;
        };
        let r = &all[i];
        let left = -(p.0 - r.place.0) * r.tangent.1 + (p.1 - r.place.1) * r.tangent.0;
        let along_here = (p.0 - r.place.0) * r.tangent.0 + (p.1 - r.place.1) * r.tangent.1;
        let route_yaw =
            (maths::atan2(r.tangent.1, r.tangent.0) * 256.0 / std::f64::consts::TAU).round();
        seen.push(Seen {
            marker: *face,
            along: from_end(i) - origin + inwards * along_here,
            left,
            yaw_from_route: (f64::from(face[8]) - route_yaw).rem_euclid(256.0) as u8,
        });
    }
    let skip: HashSet<u8> = roadside::furniture(&kinds_at, length)
        .union(furniture)
        .copied()
        .collect();
    Roadside::measure(&seen, stretch, ground_half, wall_at, &skip)
}

#[cfg(test)]
pub(crate) mod tests {
    #[test]
    fn the_land_across_a_stretch_with_none_runs_between_the_land_on_either_side() {
        let side = SideLand {
            up: vec![Some(0.0), Some(1.0), None, None, Some(4.0), Some(4.0), None],
            ..SideLand::default()
        };
        assert_eq!(side.up_across(0.5), Some(0.5));
        assert_eq!(side.up_across(2.5), Some(2.5));
        assert_eq!(side.up_across(4.5), Some(4.0));
        assert_eq!(side.up_across(5.0), None);
        assert_eq!(side.up_across(9.0), None);
    }

    #[test]
    fn the_land_of_every_kind_goes_on_where_the_driven_ground_ends() {
        // Ground the car drives on to 2 m, a field behind a fence from 4 m to 6 m.
        let side = SideLand {
            up: vec![
                Some(0.0),
                Some(0.0),
                Some(1.0),
                None,
                None,
                None,
                None,
                None,
            ],
            beyond: vec![
                Some(0.5),
                Some(0.5),
                Some(0.5),
                None,
                Some(3.0),
                Some(4.0),
                Some(5.0),
            ],
            ..SideLand::default()
        };
        assert_eq!(side.up_across(3.0), None);
        // (The driven ground where there is some, the field beyond it.)
        assert_eq!(side.land_across(1.5), Some(0.5));
        assert_eq!(side.land_across(3.0), Some(2.0));
        assert_eq!(side.land_across(5.5), Some(4.5));
        assert_eq!(side.land_across(6.0), None);
        assert_eq!(side.outermost(), Some(5.0));
    }

    #[test]
    fn the_land_light_is_read_between_metres_that_have_one() {
        let side = SideLand {
            light: vec![Some(100), None, Some(200), None],
            ..SideLand::default()
        };
        assert_eq!(side.light_at(0.0), Some(100.0));
        assert_eq!(side.light_at(1.5), Some(200.0));
        assert_eq!(side.light_at(9.0), None);
    }

    use super::*;
    use crate::course::{MARKER, set_dword};

    /// A road face's sample: its kind (the picture's turn) and its texture.
    fn road_sample(kind: u8, texture: u8) -> Sample {
        let mut face = [0u8; FACE];
        face[0] = kind;
        face[1] = texture;
        (kind, texture, 0, 0x80, face, None)
    }

    fn road_style(kind: u8, texture: u8) -> Style {
        style_of(&[road_sample(kind, texture)], Profile::plain(1).road)
    }

    #[test]
    fn the_lands_style_has_no_second_picture_that_blends_across_the_face() {
        let mut style = road_style(4, 6);
        style.template[0x21] = 9;
        style.template[0x22..0x26].copy_from_slice(&[0, 255, 0, 153]);
        let alone = without_blend_across(style);
        assert_eq!(alone.entries(), [6, 0]);
        assert_eq!(alone.template[0x22..0x26], [0; 4]);
        // A second picture that lies evenly over the face is the land's look.
        style.template[0x22..0x26].copy_from_slice(&[200, 200, 200, 194]);
        assert_eq!(without_blend_across(style), style);
    }

    #[test]
    fn a_road_laid_in_pictures_in_turn_has_them_as_its_cycle() {
        let (a, b, c) = (road_sample(4, 6), road_sample(4, 9), road_sample(6, 9));
        // Two pictures in turn, with a stray one: from the road's own, round to it.
        let seen = [a, b, a, b, a, c, a, b, a, b];
        let cycle = road_cycle(&seen, &seen, road_style(4, 6));
        let keys: Vec<(u8, u8)> = cycle.iter().map(|s| (s.kind, s.texture)).collect();
        assert_eq!(keys, [(4, 6), (4, 9)]);
        assert!(!follows_itself(&seen, &road_style(4, 6)));
        // The same picture turned is another picture of the cycle.
        let seen = [a, b, c, a, b, c, a, b, c];
        assert_eq!(road_cycle(&seen, &seen, road_style(4, 6)).len(), 3);
        // A picture that follows itself is the road's alone, whatever lies between at places.
        let seen = [a, a, a, b, a, a, a, a, c, a, a];
        assert!(road_cycle(&seen, &seen, road_style(4, 6)).is_empty());
        assert!(follows_itself(&seen, &road_style(4, 6)));
        // A picture between two others (a track narrowing) does not follow itself.
        assert!(!follows_itself(&seen, &road_style(4, 9)));
        // Pictures that never come round to the road's are no cycle.
        let seen = [a, b, c, b, c, b, c];
        assert!(road_cycle(&seen, &seen, road_style(4, 6)).is_empty());
    }

    #[test]
    fn the_cycles_place_at_a_routes_end_is_counted_back_from_the_first_face_that_has_one() {
        let mut image = lined(12);
        let chain = image.chain().unwrap();
        // The road faces under the checkpoints in turn: textures 3, 4, 3, 4, ...; the faces at the
        // two ends have a picture of their own.
        let under: Vec<usize> = chain
            .iter()
            .map(|&c| dword(&image.faces[c], 0x3C) as usize)
            .collect();
        for (k, &face) in under.iter().enumerate() {
            image.faces[face][1] = if k % 2 == 0 { 3 } else { 4 };
        }
        image.faces[under[0]][1] = 30;
        image.faces[*under.last().unwrap()][1] = 30;
        let cycle = [road_style(0, 3), road_style(0, 4)];
        // The second face has the cycle's second picture, so the first is at the first's place.
        assert_eq!(
            cycle_place_at_end(&image, &chain, End::Start, &cycle),
            Some(0)
        );
        let last = under.len() - 1;
        let before_last = usize::from((last - 1) % 2 == 1);
        assert_eq!(
            cycle_place_at_end(&image, &chain, End::Finish, &cycle),
            Some((before_last + 1) % 2)
        );
        assert_eq!(cycle_place_at_end(&image, &chain, End::Start, &[]), None);
    }

    /// A straight route along x with a road, a verge, a hedge wall and terrain each side, and
    /// trees.
    pub fn lined(n: usize) -> CourseImage {
        let mut image = CourseImage {
            header: [0; 0x100],
            points: Vec::new(),
            faces: Vec::new(),
            origin: Vec::new(),
            pictures: Default::default(),
        };
        let quad = |image: &mut CourseImage, corners: [[f64; 3]; 4], tex: u8, sw: u16| {
            let base = image.points.len() as u32;
            for c in corners {
                image.points.push([
                    (c[0] * f64::from(UNIT)) as i32,
                    (c[1] * f64::from(UNIT)) as i32,
                    (c[2] * f64::from(UNIT)) as i32,
                ]);
            }
            let mut f = [0u8; FACE];
            f[1] = tex;
            f[2..4].copy_from_slice(&sw.to_le_bytes());
            f[0x14..0x18].fill(0x60);
            for k in 0..4 {
                set_dword(&mut f, 4 + 4 * k, base + k as u32);
            }
            image.faces.push(f);
        };
        for i in 0..n {
            let x = 8.0 * i as f64;
            // The road (texture 3), +-4 m; the verge (texture 5), to +-7 m; the wall (texture 7) at
            // +-8 m, 2 m high; the terrain (texture 9), +-8 .. +-40 m.
            quad(
                &mut image,
                [
                    [x, 0.0, 4.0],
                    [x + 8.0, 0.0, 4.0],
                    [x, 0.0, -4.0],
                    [x + 8.0, 0.0, -4.0],
                ],
                3,
                0,
            );
            quad(
                &mut image,
                [
                    [x, 0.0, 7.0],
                    [x + 8.0, 0.0, 7.0],
                    [x, 0.0, 4.0],
                    [x + 8.0, 0.0, 4.0],
                ],
                5,
                0,
            );
            quad(
                &mut image,
                [
                    [x, 0.0, -4.0],
                    [x + 8.0, 0.0, -4.0],
                    [x, 0.0, -7.0],
                    [x + 8.0, 0.0, -7.0],
                ],
                5,
                0,
            );
            quad(
                &mut image,
                [
                    [x, 0.0, 8.0],
                    [x + 8.0, 0.0, 8.0],
                    [x, 2.0, 8.0],
                    [x + 8.0, 2.0, 8.0],
                ],
                7,
                0xC0,
            );
            quad(
                &mut image,
                [
                    [x, 2.0, 8.0],
                    [x + 8.0, 2.0, 8.0],
                    [x, 2.0, 40.0],
                    [x + 8.0, 2.0, 40.0],
                ],
                9,
                0xC0,
            );
        }
        for i in 0..n {
            let mut marker = [0u8; FACE];
            marker[0] = MARKER;
            marker[1] = 0x3E;
            let at = image.points.len() as u32;
            image.points.push([(8 * i as i32 + 4) * UNIT, 0, 0]);
            set_dword(&mut marker, 4, at);
            set_dword(&mut marker, 0x0C, (5 * n + i + 1) as u32);
            set_dword(&mut marker, 0x3C, (5 * i) as u32);
            if i == 0 {
                marker[0x26] = 1;
            }
            image.faces.push(marker);
        }
        for i in 0..n / 2 {
            let mut tree = [0u8; FACE];
            tree[0] = MARKER;
            tree[1] = 6;
            tree[8] = 100;
            let at = image.points.len() as u32;
            image.points.push([
                (16 * i as i32) * UNIT,
                0,
                (if i % 2 == 0 { 20 } else { -20 }) * UNIT,
            ]);
            set_dword(&mut tree, 4, at);
            image.faces.push(tree);
        }
        image
    }

    #[test]
    fn an_object_whose_model_reaches_into_the_roads_ground_is_found() {
        // The trees (slot 6) stand 20 m either side of the route's line along x.
        let image = lined(8);
        let road: Vec<(f64, f64, f64)> = (0..40).map(|i| (4.0 * f64::from(i), 0.0, 6.0)).collect();
        let found = |reach: f64| objects_in_road(&image, &road, &mut |_| Ok(reach)).unwrap();
        // Reaching 12 metres from 20, over a ground of 6 metres each side: 20 - 6 = 14 clear.
        assert!(found(12.0).is_empty());
        // Reaching 14 metres and a margin: the trees at the road's ends of the line are in it.
        assert!(!found(14.0).is_empty());
        // A model that cannot be measured refuses the build.
        assert!(objects_in_road(&image, &road, &mut |_| Err(BuildError::new("no model"))).is_err());
        // Without a road nothing is in it.
        assert!(
            objects_in_road(&image, &[], &mut |_| Ok(100.0))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_wall_wanders_as_the_faces_in_its_own_pictures_do() {
        // A hedge 2 m tall beside most of the route, and a wood 14 m tall where it stops.
        let face = |stretch: i64, texture: u8, tall: f64| WallFace {
            stretch,
            left: true,
            extent: 8.0,
            lowest: 0.0,
            highest: tall,
            top: tall,
            texture,
        };
        let faces: Vec<WallFace> = (0..60)
            .map(|k| face(k, 7, 2.0))
            .chain((60..80).map(|k| face(k, 9, 14.0)))
            .collect();
        // Measured over every face, the hedge would grow as tall as the wood in places.
        let all = Wander::measure(&wall_slices(&faces)).unwrap();
        assert!(all.height.up > 10.0, "{}", all.height.up);
        let own = faces_in(&faces, &HashSet::from([7]));
        assert_eq!(own.len(), 60);
        let hedge = Wander::measure(&wall_slices(&own)).unwrap();
        assert!(hedge.height.up < 0.01 && hedge.height.down < 0.01);
    }

    #[test]
    fn a_walls_faces_are_ranked_by_height_in_the_stacks_most_walls_have() {
        let face = |stretch: i64, lowest: f64, highest: f64, texture: u8| WallFace {
            stretch,
            left: true,
            extent: 10.0,
            lowest,
            highest,
            top: highest,
            texture,
        };
        let mut faces = Vec::new();
        for stretch in 0..6 {
            // Two rows; the lower seen twice (from both sides).
            faces.push(face(stretch, 0.0, 5.0, 80));
            faces.push(face(stretch, 0.1, 5.0, 80));
            faces.push(face(stretch, 5.0, 9.0, 64));
        }
        // A stretch with one row only, and one far from the wall.
        faces.push(face(7, 0.0, 9.0, 33));
        let mut far = face(0, 0.0, 3.0, 1);
        far.extent = 30.0;
        faces.push(far);
        let (ranks, depth) = wall_ranks(&faces, 10.0);
        assert_eq!(depth, 2);
        assert_eq!(&ranks[..3], &[Some(0), Some(0), Some(1)]);
        assert_eq!(ranks[ranks.len() - 2..], [None, None]);
        assert!((stacked_height(&faces, 10.0) - 9.0).abs() < 1e-9);
    }

    /// A wall piece `extent` metres out, `lowest` to `highest` above the route's end, of picture `tex`.
    fn piece(extent: f64, lowest: f64, highest: f64, tex: u8) -> Piece {
        let mut face = [0u8; FACE];
        face[1] = tex;
        Piece {
            first: 0.0,
            last: 8.0,
            spread: 0.0,
            extent,
            lowest,
            highest,
            sample: (8, tex, 0x80, 0x60, face, None),
        }
    }

    #[test]
    fn a_barrier_is_the_nearest_wall_stood_up_from_its_foot() {
        // A fence 5 m out, a roof high above it that reaches out a little further, and the tree
        // wall far behind.
        let pieces = [
            piece(4.8, 0.7, 2.7, 66),
            piece(5.0, 0.8, 2.6, 66),
            piece(5.2, 0.7, 2.4, 66),
            piece(6.5, 12.5, 14.6, 0),
            piece(6.6, 13.1, 14.6, 0),
            piece(14.0, 3.0, 13.0, 21),
            piece(14.1, 3.0, 13.0, 21),
        ];
        let b = barrier(&pieces).expect("a fence stands there");
        assert!((b.distance - 5.0).abs() < 0.3, "{}", b.distance);
        assert!(
            (b.height - 2.0).abs() < 0.3,
            "the roof is not the fence's: {}",
            b.height
        );
        assert_eq!(b.style.texture, 66);
        // Two faces side by side are not enough, and a lone one is no barrier.
        assert!(barrier(&pieces[..1]).is_none());
        assert!(barrier(&[piece(5.0, 0.0, 2.0, 66), piece(30.0, 0.0, 2.0, 66)]).is_none());
        // Faces stacked on one another are one wall, as tall as the stack.
        let wall = [piece(9.0, 2.0, 8.0, 21), piece(9.1, 7.5, 12.0, 5)];
        let b = barrier(&wall).unwrap();
        assert!((b.height - 10.0).abs() < 1e-9 && b.style.texture == 21);
        // A wood's faces stacked on a fence's do not stretch the fence's picture over them.
        let fence = [
            piece(9.0, 0.0, 1.6, 66),
            piece(9.1, 0.0, 1.6, 66),
            piece(9.2, 1.5, 13.0, 21),
        ];
        let b = barrier(&fence).unwrap();
        assert!(
            (b.height - 2.4).abs() < 1e-9 && b.style.texture == 66,
            "{}",
            b.height
        );
    }

    #[test]
    fn a_barrier_is_measured_where_the_road_meets_it() {
        // A tree wall that stands 30 m out far inside the stage and 20 m out at its end; pieces
        // reach 5 m and 15 m beyond the end, where the cut ends them.
        let at = |extent: f64, first: f64| Piece {
            first,
            last: first + 8.0,
            ..piece(extent, 1.0, 12.0, 80)
        };
        let pieces = [
            at(30.0, 30.0),
            at(30.1, 30.0),
            at(20.0, 2.0),
            at(20.1, -5.0),
            at(20.2, -15.0),
        ];
        let b = barrier(&pieces).unwrap();
        assert_eq!(b.short, 0.0);
        assert!((b.distance - 20.0).abs() < 0.5, "{}", b.distance);
        assert_eq!(b.kept, 0.0);
        assert!((b.foot - 1.0).abs() < 1e-9);
    }

    #[test]
    fn narrow_faces_in_front_of_a_wall_are_not_the_wall() {
        // A stage's tree pictures stand in front of its wall as faces a few metres wide with sky
        // between them; the wall behind is made of faces as long as the wall's are.
        let mut image = lined(150);
        let tall = |image: &mut CourseImage, x: f64, z: f64, tex: u8| {
            let base = image.points.len() as u32;
            for c in [
                [x, 0.0, z],
                [x + 3.0, 0.0, z],
                [x, 10.0, z],
                [x + 3.0, 10.0, z],
            ] {
                image.points.push(c.map(|v| (v * f64::from(UNIT)) as i32));
            }
            let mut f = [0u8; FACE];
            f[1] = tex;
            f[2..4].copy_from_slice(&0x80u16.to_le_bytes());
            for k in 0..4 {
                set_dword(&mut f, 4 + 4 * k, base + k as u32);
            }
            image.faces.push(f);
        };
        let chain = image.chain().unwrap();
        for i in 0..400 {
            let x = 4.0 * f64::from(i % 200) + 0.5;
            tall(&mut image, x, if i < 200 { 6.0 } else { -6.0 }, 11);
        }
        let p = measure(&image, &chain, End::Start, &HashSet::new());
        assert_eq!(p.wall.unwrap().texture, 7);
        assert!((p.wall_left - 8.0).abs() < 1.0, "{}", p.wall_left);
    }

    #[test]
    fn the_strip_beside_the_road_is_its_edge_per_side_and_the_land_beyond_is_the_verge() {
        let mut image = lined(150);
        // Land beyond the strip, to 14 m on both sides (texture 13); the strips' kinds are the
        // sides' own, as the stages' are.
        let first = image.faces.len();
        for i in 0..150 {
            let x = 8.0 * f64::from(i);
            for z in [-14.0, 7.0] {
                let base = image.points.len() as u32;
                // Laid as `lined`'s quads are, from the high z down: the winding the car's physics
                // wants.
                for c in [
                    [x, 0.0, z + 7.0],
                    [x + 8.0, 0.0, z + 7.0],
                    [x, 0.0, z],
                    [x + 8.0, 0.0, z],
                ] {
                    image.points.push(c.map(|v| (v * f64::from(UNIT)) as i32));
                }
                let mut f = [0u8; FACE];
                f[1] = 13;
                f[0x14..0x18].fill(0x60);
                for k in 0..4 {
                    set_dword(&mut f, 4 + 4 * k, base + k as u32);
                }
                image.faces.push(f);
            }
        }
        for f in &mut image.faces[..first] {
            if f[0] < 0x10 && f[1] == 5 {
                let z = image.points[dword(f, 4) as usize][2];
                f[0] = if z > 0 { 5 } else { 6 };
            }
        }
        let chain = image.chain().unwrap();
        let p = measure(&image, &chain, End::Start, &HashSet::new());
        assert_eq!((p.edge[0].texture, p.edge[0].kind), (5, 5));
        assert_eq!((p.edge[1].texture, p.edge[1].kind), (5, 6));
        assert!((p.edge_half - 7.0).abs() < 1.0, "{}", p.edge_half);
        assert_eq!(p.verge.texture, 13);
    }

    #[test]
    fn a_lined_road_is_measured() {
        let image = lined(150);
        let chain = image.chain().unwrap();
        for end in [End::Start, End::Finish] {
            let p = measure(&image, &chain, end, &HashSet::new());
            assert_eq!(p.road.texture, 3);
            // The strip beside the road is its edge, on both sides; with no land beyond it the
            // verge has its look.
            assert_eq!(p.edge[0].texture, 5);
            assert_eq!(p.edge[1].texture, 5);
            assert!((p.edge_half - 7.0).abs() < 1.0, "{}", p.edge_half);
            assert_eq!(p.verge.texture, 5);
            assert_eq!(p.terrain.texture, 9);
            assert_eq!(p.wall.unwrap().texture, 7);
            assert!((p.road_half - 4.0).abs() < 1.0, "{}", p.road_half);
            // The faces the checkpoints stand on are the road's: 8 m across.
            assert!((p.join_road_half - 4.0).abs() < 0.1, "{}", p.join_road_half);
            assert!((p.ground_half - 7.0).abs() < 1.0, "{}", p.ground_half);
            assert!((p.wall_height - 2.0).abs() < 0.5, "{}", p.wall_height);
            // A flat stage has a flat shoulder and no ripple to speak of, one wall row, and its
            // land at the end is level with the route's, its wall 2 m tall about 8 m out.
            assert!(
                p.shoulder.iter().all(|s| s.1.abs() < 0.5),
                "{:?}",
                p.shoulder
            );
            assert!(p.ripple <= 0.3, "{}", p.ripple);
            assert!(p.crown.is_empty());
            assert!((p.wall_total - 2.0).abs() < 0.5, "{}", p.wall_total);
            for side in &p.meeting.sides {
                assert!(side.up_at(2.0).is_some_and(|up| up.abs() < 0.1));
            }
            // The wall stands on the left only.
            let wall = p.meeting.sides[0].wall.expect("a wall by the end");
            assert!((wall.distance - 8.0).abs() < 1.5 && (wall.height - 2.0).abs() < 0.5);
            assert!(p.meeting.sides[1].wall.is_none());
            // The trees stand 13 m beyond the ground's edge, 32 m apart on a side, one side's
            // between the other's, over a stretch that is 840 m of the route.
            assert!(
                (p.roadside.length - 840.0).abs() < 20.0,
                "{}",
                p.roadside.length
            );
            assert_eq!(p.roadside.cells.len(), 2);
            for cell in &p.roadside.cells {
                assert_eq!(cell.band, 2);
                assert!(
                    (24..=27).contains(&cell.items.len()),
                    "{}",
                    cell.items.len()
                );
                for item in &cell.items {
                    assert_eq!(item.marker[1], 6);
                    assert!((item.offset - 13.0).abs() < 1.5, "{}", item.offset);
                    assert!(item.gap > 0.0 && item.behind_wall);
                }
            }
            assert_eq!(p.road.light, 0x60);
            // The corners come as the stage's faces have them: the ground's first edge along
            // the route (from the left), the wall's and the terrain's the other way round.
            assert_eq!(p.road.pattern, 0b01_00_11_10);
            assert_eq!(p.verge.pattern, 0b01_00_11_10);
            assert_eq!(p.wall.unwrap().pattern, 0b11_10_01_00);
            assert_eq!(p.terrain.pattern, 0b11_10_01_00);
        }
    }

    #[test]
    fn a_wall_that_slants_across_the_route_at_its_end_is_no_barrier_of_its_own() {
        // A side road's wall: two stacked faces running across the route 20 m from the end, on
        // the side that has no wall.
        let mut image = lined(150);
        let chain = image.chain().unwrap();
        let base = image.faces.len();
        for (low, high) in [(0.0, 2.0), (2.0, 4.0)] {
            let at = image.points.len() as u32;
            for (x, y, z) in [
                (1180.0, low, -8.0),
                (1186.0, low, -14.0),
                (1180.0, high, -8.0),
                (1186.0, high, -14.0),
            ] {
                image.points.push([
                    (x * f64::from(UNIT)) as i32,
                    (y * f64::from(UNIT)) as i32,
                    (z * f64::from(UNIT)) as i32,
                ]);
            }
            let mut f = [0u8; FACE];
            f[1] = 7;
            f[2..4].copy_from_slice(&0xC0u16.to_le_bytes());
            for k in 0..4 {
                set_dword(&mut f, 4 + 4 * k, at + k as u32);
            }
            image.faces.push(f);
        }
        assert_eq!(image.faces.len(), base + 2);
        let p = measure(&image, &chain, End::Finish, &HashSet::new());
        assert!(
            p.meeting.sides[1].wall.is_none(),
            "{:?}",
            p.meeting.sides[1]
        );
        // The wall that runs along the route is still the left side's.
        assert!(p.meeting.sides[0].wall.is_some());
    }

    #[test]
    fn a_wall_that_closes_in_at_the_end_is_where_the_road_starts() {
        // A wall running along the route 20 m out (two stacked faces), and the stage's gate: a tall
        // face closing in from 20 m to 14 m over the last metres before the end.
        let mut image = lined(150);
        let chain = image.chain().unwrap();
        let add = |image: &mut CourseImage, corners: [(f64, f64, f64); 4]| {
            let at = image.points.len() as u32;
            for (x, y, z) in corners {
                image.points.push([
                    (x * f64::from(UNIT)) as i32,
                    (y * f64::from(UNIT)) as i32,
                    (z * f64::from(UNIT)) as i32,
                ]);
            }
            let mut f = [0u8; FACE];
            f[1] = 7;
            f[2..4].copy_from_slice(&0xC0u16.to_le_bytes());
            for k in 0..4 {
                set_dword(&mut f, 4 + 4 * k, at + k as u32);
            }
            image.faces.push(f);
        };
        for (low, high) in [(0.0, 3.0), (3.0, 6.0)] {
            add(
                &mut image,
                [
                    (1100.0, low, 20.0),
                    (1108.0, low, 20.0),
                    (1100.0, high, 20.0),
                    (1108.0, high, 20.0),
                ],
            );
        }
        add(
            &mut image,
            [
                (1184.0, 0.0, 20.0),
                (1189.0, 0.0, 14.0),
                (1184.0, 6.0, 20.0),
                (1189.0, 6.0, 14.0),
            ],
        );
        let p = measure(&image, &chain, End::Finish, &HashSet::new());
        let wall = p.meeting.sides[0].wall.expect("a wall stands there");
        assert!(wall.distance < 16.0, "{wall:?}");
    }

    #[test]
    fn a_road_beside_the_route_with_ground_between_is_a_side_road() {
        let faces = vec![(0.0, 2.0), (0.0, 2.2), (1.9, 4.0), (9.0, 11.0), (9.5, 12.0)];
        let mut reaches = connected_reach(faces);
        reaches.sort_by(f64::total_cmp);
        assert_eq!(reaches, vec![2.0, 2.2, 4.0]);
        assert!(connected_reach(Vec::new()).is_empty());
    }

    #[test]
    fn a_course_without_faces_under_its_route_has_a_plain_road() {
        let mut image = lined(30);
        let chain = image.chain().unwrap();
        for c in &chain {
            set_dword(&mut image.faces[*c], 0x3C, u32::MAX);
        }
        let p = measure(&image, &chain, End::Start, &HashSet::new());
        assert_eq!(p, Profile::plain(1));
    }
}

#[cfg(test)]
mod pattern_tests {
    use super::*;

    fn upright(kind: u8, texture: u8, extent: f64, foot: f64, height: f64) -> Upright {
        Upright {
            sample: (kind, texture, 0, 0, [0; FACE], None),
            extent,
            height,
            foot,
            along: 0.0,
            left: true,
        }
    }

    #[test]
    fn a_dense_layer_has_the_crown_the_stage_stacks_over_it_and_none_where_the_end_has_none() {
        let terrain = Style {
            kind: 0,
            texture: 0,
            switches: 0,
            light: 0,
            template: [0; FACE],
            pattern: 0,
        };
        let layer: Vec<Upright> = (0..8).map(|_| upright(0, 10, 12.0, 0.0, 9.0)).collect();
        let crown: Vec<Upright> = (0..8).map(|_| upright(8, 20, 12.0, 9.0, 4.5)).collect();
        // A wall of one row: no see-through faces stand on the layer.
        let one = dense_layer(&layer, &[], Some(12.0), &terrain).unwrap();
        assert!(one.crown.is_empty());
        assert!((one.height - 9.0).abs() < 1e-9);
        // A wall of two: the see-through row at the layer's top is its crown.
        let two = dense_layer(&layer, &crown, Some(12.0), &terrain).unwrap();
        assert_eq!(two.crown.len(), 1);
        assert_eq!(two.crown[0].0.texture, 20);
        assert!((two.crown[0].1 - 4.5).abs() < 1e-9);
        // See-through faces beside the layer, or floating well above it, are not its crown.
        let beside: Vec<Upright> = (0..8).map(|_| upright(8, 20, 40.0, 9.0, 4.5)).collect();
        let high: Vec<Upright> = (0..8).map(|_| upright(8, 20, 12.0, 30.0, 4.5)).collect();
        assert!(
            dense_layer(&layer, &beside, Some(12.0), &terrain)
                .unwrap()
                .crown
                .is_empty()
        );
        assert!(
            dense_layer(&layer, &high, Some(12.0), &terrain)
                .unwrap()
                .crown
                .is_empty()
        );
    }

    #[test]
    fn a_crown_over_a_dense_layer_is_one_row_where_the_land_rises_along_the_route() {
        let terrain = Profile::plain(1).terrain;
        // The wall climbs 10 m over 160 m of route: every face of the layer has its crown on it.
        let at = |kind: u8, texture: u8, n: usize, foot: f64, height: f64| Upright {
            along: 8.0 * n as f64,
            foot: foot + 0.5 * n as f64,
            ..upright(kind, texture, 12.0, 0.0, height)
        };
        let layer: Vec<Upright> = (0..20).map(|n| at(0, 10, n, 0.0, 9.0)).collect();
        let crown: Vec<Upright> = (0..20)
            .map(|n| at(8, 20 + (n % 2) as u8, n, 9.0, 4.5))
            .collect();
        let found = dense_layer(&layer, &crown, Some(12.0), &terrain).unwrap();
        assert_eq!(found.crown.len(), 1, "{:?}", found.crown);
        // A crown on the other side of the road stands on no face of this layer.
        let across: Vec<Upright> = crown
            .iter()
            .map(|c| Upright { left: false, ..*c })
            .collect();
        let found = dense_layer(&layer, &across, Some(12.0), &terrain).unwrap();
        assert!(found.crown.is_empty());
    }

    #[test]
    fn a_dense_layer_takes_only_the_pictures_lit_as_its_commonest_is() {
        let terrain = Style {
            kind: 0,
            texture: 0,
            switches: 0,
            light: 0,
            template: [0; FACE],
            pattern: 0,
        };
        let lit = |texture: u8, light: u8, height: f64| Upright {
            sample: (0, texture, 0, light, [0; FACE], None),
            extent: 12.0,
            height,
            foot: 0.0,
            along: 0.0,
            left: true,
        };
        // The dark depth of a wood in two pictures, and a bright line of trees of another place of
        // the stage in a third, taller.
        let mut seen: Vec<Upright> = (0..12).map(|_| lit(10, 40, 9.0)).collect();
        seen.extend((0..6).map(|_| lit(11, 44, 9.0)));
        seen.extend((0..6).map(|_| lit(30, 170, 14.0)));
        let layer = dense_layer(&seen, &[], Some(12.0), &terrain).unwrap();
        assert_eq!(layer.style.texture, 10);
        let others: Vec<u8> = layer.alternates.iter().map(|a| a.texture).collect();
        assert_eq!(
            others,
            [11],
            "the bright picture is no variant of the dark layer"
        );
        assert!((layer.height - 9.0).abs() < 1e-9);
    }

    #[test]
    fn a_walls_style_is_a_face_with_no_second_picture_where_there_is_one() {
        let fallback = Profile::plain(1).terrain;
        let sample = |second: u8, light: u8| -> Sample {
            let mut face = [0u8; FACE];
            face[0x21] = second;
            (8, 20, 0, light, face, None)
        };
        // Most faces have a second picture, and the one lit nearest the style's has too.
        let mut list: Vec<Sample> = (0..6).map(|_| sample(84, 200)).collect();
        list.push(sample(0, 180));
        assert_eq!(upright_style_of(&list, fallback).template[0x21], 0);
        assert_eq!(style_of(&list, fallback).template[0x21], 84);
        // Only such faces: theirs.
        assert_eq!(upright_style_of(&list[..6], fallback).template[0x21], 84);
    }

    #[test]
    fn a_see_through_wall_with_a_dense_layer_has_a_wall_behind_it() {
        let mut p = Profile::plain(1);
        let wall = |kind: u8| Style { kind, ..p.terrain };
        let dense = Dense {
            style: wall(0),
            alternates: Vec::new(),
            height: 10.0,
            crown: Vec::new(),
        };
        p.walls = 1;
        p.wall = Some(wall(0));
        p.dense = Some(dense.clone());
        assert!(!p.back_wall(), "an opaque wall stands alone");
        p.wall = Some(wall(TWO_SIDED));
        assert!(
            p.back_wall(),
            "a see-through wall has its dense layer behind"
        );
        p.dense = None;
        assert!(
            !p.back_wall(),
            "no dense layer was found: nothing to stand behind"
        );
        p.wall = Some(wall(0));
        p.walls = 2;
        assert!(p.back_wall(), "two walls counted");
    }

    #[test]
    fn corners_are_told_by_where_they_lie() {
        // Along the route first, from the high side across.
        let along = [0.0, 8.0, 0.0, 8.0];
        let across = [4.0, 4.0, -4.0, -4.0];
        let p = corner_pattern(along, across).unwrap();
        assert_eq!(p, 0b01_00_11_10);
        assert_eq!(
            (0..4).map(|k| pattern_place(p, k)).collect::<Vec<_>>(),
            [(0, 1), (1, 1), (0, 0), (1, 0)]
        );
        assert_eq!(
            corner_pattern([0.0, 0.0, 8.0, 8.0], [-4.0, 4.0, -4.0, 4.0]),
            Some(ACROSS_FIRST)
        );
        // A triangle (two corners alike) or a face on one line has no pattern.
        assert_eq!(
            corner_pattern(along, [4.0, 4.0, -4.0, -4.0].map(|_| 0.0)),
            None
        );
        assert_eq!(
            corner_pattern([0.0, 8.0, 8.0, 8.0], [4.0, 4.0, -4.0, -4.0]),
            None
        );
    }

    #[test]
    fn a_walls_depth_is_what_a_good_share_of_its_stacks_reach() {
        assert_eq!(stack_depth(&[]), 0);
        assert_eq!(stack_depth(&[1; 10]), 1);
        // Stacks of one (a face seen from one side) do not outvote the stacks of two.
        let mut depths = vec![1; 92];
        depths.extend([2; 38]);
        assert_eq!(stack_depth(&depths), 2);
        // A few deeper stacks are noise.
        let mut depths = vec![2; 120];
        depths.extend([4; 4]);
        assert_eq!(stack_depth(&depths), 2);
        let mut depths = vec![1; 126];
        depths.push(2);
        assert_eq!(stack_depth(&depths), 1);
    }
}

#[cfg(test)]
mod cycle_tests {
    use super::*;

    fn style(texture: u8) -> Style {
        let mut template = [0u8; FACE];
        template[1] = texture;
        Style {
            kind: 7,
            texture,
            switches: 0,
            light: 0x80,
            template,
            pattern: ACROSS_FIRST,
        }
    }

    fn seen(from_join: f64, inner: f64, texture: u8) -> LandSeen {
        let style = style(texture);
        LandSeen {
            from_join,
            inner,
            sample: (style.kind, texture, 0, style.light, style.template, None),
        }
    }

    /// Faces 8 m apart along the route, a texture each.
    fn strip(textures: &[u8]) -> Vec<LandSeen> {
        textures
            .iter()
            .enumerate()
            .map(|(k, &t)| seen(1.0 + 8.0 * k as f64, 4.5, t))
            .collect()
    }

    fn textures(cycle: &[Style]) -> Vec<u8> {
        cycle.iter().map(|s| s.texture).collect()
    }

    #[test]
    fn land_laid_in_turn_is_a_cycle_in_the_order_from_the_end() {
        let cycle = land_cycle(&strip(&[57, 58, 59, 56, 57, 58, 59, 56, 57, 58]), style(1));
        assert_eq!(textures(&cycle), vec![57, 58, 59, 56]);
    }

    #[test]
    fn land_in_one_picture_or_at_random_is_no_cycle() {
        assert!(land_cycle(&strip(&[5; 12]), style(1)).is_empty());
        assert!(land_cycle(&strip(&[5, 6, 7, 5, 8, 6, 5, 7, 6, 5]), style(1)).is_empty());
        // Not two rounds of a cycle yet.
        assert!(land_cycle(&strip(&[5, 6, 7, 5, 6]), style(1)).is_empty());
        assert!(land_cycle(&[], style(1)).is_empty());
    }

    #[test]
    fn the_nearest_face_of_a_place_is_the_cycles_and_land_farther_out_is_not() {
        let mut faces = strip(&[3, 4, 3, 4, 3, 4, 3, 4]);
        // Another picture further out beside each place does not break the cycle...
        faces.extend((0..8).map(|k| seen(1.5 + 8.0 * k as f64, 15.0, 99)));
        assert_eq!(textures(&land_cycle(&faces, style(1))), vec![3, 4]);
        // ...and the cycle ends where its strip does.
        let mut faces = strip(&[3, 4, 3, 4, 3, 4]);
        faces.extend((6..12).map(|k| seen(1.0 + 8.0 * k as f64, 15.0, 99 + k as u8)));
        assert_eq!(textures(&land_cycle(&faces, style(1))), vec![3, 4]);
    }
}
