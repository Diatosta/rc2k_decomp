//! The ready-made road looks read from the game's own stages (the player's install, never the
//! program): every stage's road along its route cut into the runs its pictures make (a pattern of
//! two to `MOST_RUN` pieces going round, or one picture over a long stretch), the same run in
//! several stages kept once with the stages it is in, each named by its stage and its surface and
//! grouped by the game's rallies.
//!
//! The reading of the files and the stage names (the game's text) are the caller's; this is the
//! rule from the faces' pictures in route order (`road_scan::route_steps`) to the list, and the list
//! as the cache file keeps it.

use super::EditError;
use super::describe::surface_name;
use super::road_preset::RoadPreset;
use super::road_scan::{Step, find_runs};
use super::road_sections::MOST_RUN;
use super::wall_pattern::ORDERS;
use super::wall_preset::{MOST_NAME, Picture};
use crate::mods::rally::{COURSES, track_of_course};
use serde::{Deserialize, Serialize};

/// How many times a pattern goes round before it is a look of the road.
pub const LEAST_ROUNDS: usize = 3;
/// How many faces one after another of one picture make a look of the road of that picture alone.
pub const LEAST_PLAIN_FACES: usize = 24;
/// The surface kind of water (`describe::SURFACE_NAMES`).
const WATER: u8 = 5;
/// The share (per mille) of a picture's pixels that are see-through (the game's colour key) for the
/// picture to be one the ground shows through: a road's own picture has none.
const SEE_THROUGH_PER_MILLE: usize = 10;

/// The share (per cent) of a look's surfaces a second one must have to be named beside the first.
const SECOND_SURFACE_PER_CENT: usize = 25;

/// The route of one stage of the game: its course number and the drawn faces along it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageRoute {
    pub course: u32,
    pub steps: Vec<Step>,
}

/// A look of the game's roads: one round of its pictures, the stages it is in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameLook {
    /// The pictures (texture kinds) of one round, starting at the round's smallest turn of them.
    pub kinds: Vec<u32>,
    /// The order (0 to 7) the most of its faces lie in along the road, when any is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<u8>,
    /// The stages it is in, in the order of the game's stage table.
    pub courses: Vec<u32>,
    /// How many faces of the routes it covers, in all.
    pub faces: usize,
    /// The surface kinds its pictures' cells have, the most first (`describe::SURFACE_NAMES`), with
    /// how many of its pictures have each.
    pub surfaces: Vec<(u8, usize)>,
    /// A run that is no road to lay: one of its pictures is see-through (what lies under the
    /// face shows through it) or is water (a ford, a splash). The list leaves it out.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub not_a_road: bool,
}

/// Whether a picture's part is one the ground shows through: at least `SEE_THROUGH_PER_MILLE`
/// of its pixels see-through (alpha 0, the game's colour key). `pixels` are 0xAARRGGBB.
pub fn see_through(pixels: impl Iterator<Item = u32>) -> bool {
    let (mut all, mut clear) = (0usize, 0usize);
    for pixel in pixels {
        all += 1;
        if pixel >> 24 == 0 {
            clear += 1;
        }
    }
    all > 0 && clear * 1000 >= all * SEE_THROUGH_PER_MILLE
}

/// The lexically smallest turn of `kinds`: the same round however it is met.
pub fn first_turn(kinds: &[u32]) -> Vec<u32> {
    (0..kinds.len().max(1))
        .map(|s| {
            (0..kinds.len())
                .map(|k| kinds[(s + k) % kinds.len()])
                .collect::<Vec<u32>>()
        })
        .min()
        .unwrap_or_default()
}

/// One stretch of a route that is a look: its round, its length in faces and its faces' turn.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Stretch {
    kinds: Vec<u32>,
    faces: usize,
    orders: Vec<Option<u8>>,
}

/// The stretches of a route that are looks: the patterns that go round `LEAST_ROUNDS` times, and,
/// apart from those, the stretches of one picture at least `LEAST_PLAIN_FACES` long.
fn stretches(steps: &[Step]) -> Vec<Stretch> {
    let mut out = Vec::new();
    let mut covered = vec![false; steps.len()];
    for found in find_runs(steps, LEAST_ROUNDS) {
        covered[found.at..found.at + found.faces].fill(true);
        out.push(Stretch {
            kinds: found.kinds,
            faces: found.faces,
            orders: steps[found.at..found.at + found.faces]
                .iter()
                .map(|s| s.order)
                .collect(),
        });
    }
    let mut at = 0;
    while at < steps.len() {
        let kind = steps[at].kind;
        let mut end = at;
        while end < steps.len() && steps[end].kind == kind && !covered[end] {
            end += 1;
        }
        if end == at {
            at += 1;
            continue;
        }
        if kind != 0 && end - at >= LEAST_PLAIN_FACES {
            out.push(Stretch {
                kinds: vec![kind],
                faces: end - at,
                orders: steps[at..end].iter().map(|s| s.order).collect(),
            });
        }
        at = end;
    }
    out
}

/// The order most of `orders` are, the smaller on a tie; none when no face's is known.
fn most_order(orders: &[Option<u8>]) -> Option<u8> {
    let mut counts = [0usize; 8];
    for o in orders.iter().flatten() {
        counts[usize::from(*o & 7)] += 1;
    }
    let best = (0..8u8).max_by_key(|&o| (counts[usize::from(o)], std::cmp::Reverse(o)))?;
    (counts[usize::from(best)] > 0).then_some(best)
}

/// The looks of the game's roads, from the stages' routes: each round once, with every stage it is
/// in, in the order of the game's stage table (`COURSES`), within a stage the longest first.
/// `surfaces` gives the surface kinds a texture kind's four cells have, each once; `clear` whether
/// a texture kind's picture is see-through (`see_through`).
pub fn gather(
    routes: &[StageRoute],
    surfaces: &dyn Fn(u32) -> Vec<u8>,
    clear: &dyn Fn(u32) -> bool,
) -> Vec<GameLook> {
    struct Gathered {
        look: GameLook,
        orders: Vec<Option<u8>>,
        /// The place of the first stage it is in, and its faces there.
        first_place: usize,
        first_faces: usize,
    }
    let mut routes: Vec<&StageRoute> = routes.iter().collect();
    routes.sort_by_key(|r| track_of_course(r.course).unwrap_or(u32::MAX));
    let mut all: Vec<Gathered> = Vec::new();
    for (place, route) in routes.iter().enumerate() {
        for stretch in stretches(&route.steps) {
            let kinds = first_turn(&stretch.kinds);
            match all.iter_mut().find(|g| g.look.kinds == kinds) {
                Some(g) => {
                    if !g.look.courses.contains(&route.course) {
                        g.look.courses.push(route.course);
                    }
                    g.look.faces += stretch.faces;
                    g.orders.extend(stretch.orders);
                    if g.first_place == place {
                        g.first_faces += stretch.faces;
                    }
                }
                None => all.push(Gathered {
                    look: GameLook {
                        kinds,
                        order: None,
                        courses: vec![route.course],
                        faces: stretch.faces,
                        surfaces: Vec::new(),
                        not_a_road: false,
                    },
                    orders: stretch.orders,
                    first_place: place,
                    first_faces: stretch.faces,
                }),
            }
        }
    }
    all.sort_by_key(|g| (g.first_place, std::cmp::Reverse(g.first_faces)));
    all.into_iter()
        .map(|g| {
            let mut look = g.look;
            look.order = most_order(&g.orders);
            look.surfaces = surface_counts(&look.kinds, surfaces);
            look.not_a_road = look
                .kinds
                .iter()
                .any(|&k| clear(k) || surfaces(k).contains(&WATER));
            look
        })
        .collect()
}

/// The surface kinds of `kinds`' pictures (`surfaces`: each picture's, once each) with how many
/// pictures have each, the most first (the smaller kind on a tie).
fn surface_counts(kinds: &[u32], surfaces: &dyn Fn(u32) -> Vec<u8>) -> Vec<(u8, usize)> {
    let mut counts = [0usize; 16];
    for &kind in kinds {
        for s in surfaces(kind) {
            counts[usize::from(s & 0xF)] += 1;
        }
    }
    let mut out: Vec<(u8, usize)> = (0..16u8)
        .map(|s| (s, counts[usize::from(s)]))
        .filter(|&(_, n)| n > 0)
        .collect();
    out.sort_by_key(|&(s, n)| (std::cmp::Reverse(n), s));
    out
}

/// The surface of a look in words: the surface the most of its pictures have, and a second one
/// when it has a good share ("gravel", "gravel and grass"); "unknown" when the textures' records say none.
pub fn surface_words(surfaces: &[(u8, usize)]) -> String {
    let named: Vec<(u8, usize)> = surfaces
        .iter()
        .copied()
        .filter(|&(s, _)| surface_name(s) != "none")
        .collect();
    let total: usize = named.iter().map(|&(_, n)| n).sum();
    match named.as_slice() {
        [] => "unknown".to_owned(),
        [(first, _), (second, n), ..] if n * 100 >= total * SECOND_SURFACE_PER_CENT => {
            format!("{} and {}", surface_name(*first), surface_name(*second))
        }
        [(first, _), ..] => surface_name(*first).to_owned(),
    }
}

/// The region each of the game's rallies is run in (by the tens of its stages' course numbers), in
/// the order of the game's stage table.
pub const REGIONS: [(u32, &str); 6] = [
    (4, "Wales"),
    (6, "England"),
    (3, "Scotland"),
    (7, "Scottish Borders"),
    (5, "Northern Ireland"),
    (2, "Isle of Man"),
];

/// The region of a game stage, by its rally; none for a number that is no stage's.
pub fn region_of(course: u32) -> Option<&'static str> {
    REGIONS
        .iter()
        .find(|(rally, _)| *rally == course / 10)
        .map(|&(_, name)| name)
        .filter(|_| COURSES.contains(&course))
}

/// A ready-made look as the list shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub preset: RoadPreset,
    /// The stages it is in, by number and by name.
    pub courses: Vec<u32>,
    pub stages: Vec<String>,
    pub faces: usize,
}

impl Listed {
    /// What the list says of the look beside its name: where the game lays it.
    pub fn describe(&self) -> String {
        format!(
            "{}, {} faces in the game's stage{}: {}",
            self.preset.describe(),
            self.faces,
            if self.courses.len() == 1 { "" } else { "s" },
            self.stages.join(", ")
        )
    }
}

/// The looks of a region.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub region: &'static str,
    pub looks: Vec<Listed>,
    /// How many of the region's runs were left out as no road (`GameLook::not_a_road`).
    pub left_out: usize,
}

/// The looks named and grouped: each by the first stage it is in (`stage_name`), its surface and,
/// for a pattern, its pieces ("Clocaenog Mid, gravel", "Hafren, snow gravel, 3 pieces"; a second
/// look of the same words has a number after them), in the
/// region of that stage. A look that is one of `kept` (the same round of pictures) is left out: the
/// list has it already.
pub fn grouped(
    looks: &[GameLook],
    stage_name: &dyn Fn(u32) -> String,
    kept: &[RoadPreset],
) -> Vec<Group> {
    let kept_rounds: Vec<Vec<u32>> = kept
        .iter()
        .filter_map(|p| {
            p.pictures
                .iter()
                .map(Picture::kind)
                .collect::<Option<Vec<u32>>>()
        })
        .map(|kinds| first_turn(&kinds))
        .collect();
    let mut groups: Vec<Group> = REGIONS
        .iter()
        .map(|&(_, region)| Group {
            region,
            looks: Vec::new(),
            left_out: 0,
        })
        .collect();
    let mut names: Vec<String> = Vec::new();
    for look in looks {
        // A look the list has, or one no road run can be (the cache is checked for that).
        if kept_rounds.contains(&look.kinds)
            || look.kinds.is_empty()
            || look.kinds.len() > MOST_RUN
            || look.kinds.contains(&0)
        {
            continue;
        }
        let Some(&first) = look.courses.first() else {
            continue;
        };
        let Some(region) = region_of(first) else {
            continue;
        };
        if look.not_a_road {
            if let Some(group) = groups.iter_mut().find(|g| g.region == region) {
                group.left_out += 1;
            }
            continue;
        }
        let pieces = match look.kinds.len() {
            1 => String::new(),
            n => format!(", {n} pieces"),
        };
        let words = format!(
            "{}, {}{pieces}",
            stage_name(first),
            surface_words(&look.surfaces)
        );
        let mut name = fit_name(&words, 1);
        let mut n = 1;
        while names.contains(&name) {
            n += 1;
            name = fit_name(&words, n);
        }
        names.push(name.clone());
        let preset = RoadPreset {
            name,
            order: look.order,
            pictures: look.kinds.iter().map(|&k| Picture::game(k)).collect(),
        };
        if let Some(group) = groups.iter_mut().find(|g| g.region == region) {
            group.looks.push(Listed {
                preset,
                courses: look.courses.clone(),
                stages: look.courses.iter().map(|&c| stage_name(c)).collect(),
                faces: look.faces,
            });
        }
    }
    groups.retain(|g| !g.looks.is_empty() || g.left_out > 0);
    groups
}

/// The `n`th look named `words` (a number after the words from the second on), cut to the most a
/// preset's name may be.
fn fit_name(words: &str, n: usize) -> String {
    let after = if n > 1 {
        format!(" {n}")
    } else {
        String::new()
    };
    let room = MOST_NAME.saturating_sub(after.chars().count());
    let cut: String = words.chars().take(room).collect();
    format!("{}{after}", cut.trim_end())
}

/// The cache file's format.
pub const FORMAT: u32 = 2;
/// The most bytes the cache file may be.
pub const MOST_BYTES: usize = 1 << 20;
/// The most looks the cache file may hold.
pub const MOST_LOOKS: usize = 4096;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CacheText {
    format: u32,
    /// What the game's files were when the looks were read from them (`install_key`).
    install: String,
    #[serde(default)]
    look: Vec<GameLook>,
}

/// The cache file's text: the looks read from the files whose key is `install`.
pub fn cache_text(install: u64, looks: &[GameLook]) -> Result<String, EditError> {
    let text = CacheText {
        format: FORMAT,
        install: format!("{install:016x}"),
        look: looks.to_vec(),
    };
    let body = toml::to_string(&text)
        .map_err(|e| EditError::new(format!("the looks cannot be written as text: {e}")))?;
    Ok(format!(
        "# The ready-made road looks the stage editor read from the game's stages (made again when \
         the game's files change; deleting it is harmless).\n{body}"
    ))
}

/// The looks a cache file's text keeps, when they were read from the files whose key is `install`;
/// none when the files have changed since. Refused when the text is not one this program writes.
pub fn read_cache(text: &str, install: u64) -> Result<Option<Vec<GameLook>>, EditError> {
    if text.len() > MOST_BYTES {
        return Err(EditError::new("the looks' cache file is too large"));
    }
    let file: CacheText = toml::from_str(text).map_err(|e| {
        EditError::new(format!(
            "the looks' cache file: {}",
            crate::mods::toml_error::located(&e, text)
        ))
    })?;
    if file.format != FORMAT {
        return Ok(None);
    }
    if file.install != format!("{install:016x}") {
        return Ok(None);
    }
    if file.look.len() > MOST_LOOKS {
        return Err(EditError::new(format!(
            "the looks' cache file has more than {MOST_LOOKS} looks"
        )));
    }
    for look in &file.look {
        if look.kinds.is_empty()
            || look.kinds.len() > MOST_RUN
            || look.kinds.contains(&0)
            || look.order.is_some_and(|o| o >= ORDERS)
            || look.courses.is_empty()
        {
            return Err(EditError::new(
                "the looks' cache file has a look that is not one",
            ));
        }
    }
    Ok(Some(file.look))
}

/// The key of the game's files as they are: each file's path, length and time of change, in order
/// (a file that is not there counts as one with no length).
pub fn install_key(files: &[(String, Option<(u64, u64)>)]) -> u64 {
    let mut hash = crate::checksum::FNV1A_START;
    hash = crate::checksum::fnv1a_continue(hash, &FORMAT.to_le_bytes());
    for (path, facts) in files {
        hash = crate::checksum::fnv1a_continue(hash, path.as_bytes());
        hash = crate::checksum::fnv1a_continue(hash, &[0]);
        let (length, time) = facts.unwrap_or((u64::MAX, u64::MAX));
        hash = crate::checksum::fnv1a_continue(hash, &length.to_le_bytes());
        hash = crate::checksum::fnv1a_continue(hash, &time.to_le_bytes());
    }
    hash
}

#[cfg(test)]
mod tests;
