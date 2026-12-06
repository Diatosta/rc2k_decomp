//! A connected rally: a rally's stages built into one course, joined by generated road, so that
//! the six stages are one continuous drive. The builder takes the stages' own course, preferences
//! and map files (as the loader reads them), the joins file's text and the reach of each object
//! kind's model, and gives the one course, its preferences, its one table of textures and the
//! rally's map, with a report of what it built. It reads and writes no file and calls nothing of
//! the game: a program that owns the files wraps it.
//!
//! The stages are laid out (each later one turned by whole quarter turns and moved by whole
//! cells: `layout`), their object kinds put in one table of slots and every picture they need
//! loaded at once (`prefs`), and between each two a road is generated (`road`) from what the two
//! stages' own ends look like (`profile`). The stages' own texture tables are the builder's banks
//! while it works (`entries`); the course has one table of at most 1024 textures. The route is one
//! chain of checkpoints from the first stage's start to the last stage's finish.

pub mod blend;
pub mod bow_tie;
pub mod cache;
pub mod calls;
pub mod camera;
pub mod closure;
pub mod course;
pub mod cut;
pub mod doc_entries;
pub mod editor_mode;
pub mod entries;
pub mod fade;
pub mod floating;
pub mod foot;
pub mod game;
pub mod inspect;
pub mod join_doc;
pub mod join_edit;
pub mod join_frame;
pub mod joins;
pub mod land;
pub mod layout;
pub mod locate;
pub mod map_raster;
pub mod over_stage;
pub mod portable;
pub mod prefs;
pub mod profile;
pub mod program;
pub mod rally_map;
pub mod reference;
pub mod resample;
pub mod road;
pub mod road_map;
pub mod roadside;
pub mod selection;
pub mod shade;
pub mod sides;
pub mod stage_map;
pub mod stitch;
pub mod view;
pub mod wall_ends;
pub mod wear;
pub mod weather;

use course::{CHAIN, CourseImage, Packed, UNIT, dword, set_dword};
use layout::{Placement, Shape};
use profile::{End, Profile, Style};
use std::collections::HashMap;

/// The plan's maths, the same on every machine (`math::portable`): the road's and the layout's
/// numbers do not depend on the platform's maths library.
pub(crate) mod maths {
    pub(crate) use crate::portable::{atan2, cos, sin};

    /// The length of the vector (a, b).
    pub(crate) fn hypot(a: f64, b: f64) -> f64 {
        (a * a + b * b).sqrt()
    }
}

/// A rally that could not be built, with the reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildError(pub String);

impl BuildError {
    pub fn new(reason: impl Into<String>) -> Self {
        BuildError(reason.into())
    }
}

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// The least metres from the middle of a road to either end of it: the road's floor is twice this
/// (and a little more). The stages draw up to 12 cells of 32 m round the camera (the widest of the
/// six rallies; most 9 or 10), and the road bends away from the stage it leaves, so the roads'
/// middles are out of sight of both stages' own faces.
pub const MIDDLE_CLEAR: f64 = 500.0;

/// The most timed places a route can have: the engine's list of the places (the splits' checkpoint
/// list, and the stage's numbers the arcade's clock reads) holds 0x100.
pub const MOST_PLACES: usize = 0x100;

/// The metres from the route within which a stage's own objects are taken away in the part of it
/// the road runs through.
const ROUTE_CLEAR: f64 = 14.0;

/// The metres of a road at each end where a stage's own objects are taken away: the road runs over
/// what lies beyond the stage's route there.
const ROAD_OVERLAP: f64 = 120.0;

/// How many stages a rally has (a rally's stages are numbered by its tens digit: Wales' are 41 to 46).
pub const STAGES_IN_RALLY: usize = 6;

/// The way a rally is driven: the stages' own forwards routes, or each stage's backwards route
/// (the one the stage screen's arcade set runs), from its finish to its start. The stages come in
/// the same order either way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Direction {
    #[default]
    Forward,
    Backward,
}

impl Direction {
    /// The direction of stage screen set `group` (0 the simulation's, 1 the arcade's), as the
    /// game's stage direction is.
    pub fn of_set(group: u32) -> Self {
        if group & 1 == 0 {
            Self::Forward
        } else {
            Self::Backward
        }
    }

    /// 0 for forwards, 1 for backwards.
    pub fn number(self) -> usize {
        usize::from(self == Self::Backward)
    }
}

/// How far the model of each object kind reaches from its place, in metres, by kind.
pub type ModelReaches = HashMap<u32, f64>;

/// A stage's files as the loader reads them.
#[derive(Clone, Debug)]
pub struct StageFiles {
    /// The stage's number (41 for Wales' first), for the report.
    pub number: u32,
    /// The course file, unpacked.
    pub course: Vec<u8>,
    /// The preferences file, `stage_files::PREFS_SIZE` bytes.
    pub prefs: Vec<u8>,
    /// The stage's map picture, the packed map file (`stage_map`); empty where the player has
    /// none. The rally's map is made only when every stage has one.
    pub map: Vec<u8>,
}

/// What a timed place is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The route's first checkpoint (the chain's start mark).
    Mark,
    /// A stage's start line.
    Start,
    /// A stage's own split.
    Split,
    /// A stage's finish line.
    Finish,
}

/// A place the stage times, kept from the stage's own route.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimedPlace {
    /// The stage's number.
    pub stage: u32,
    pub role: Role,
    /// The checkpoint's number along the whole route.
    pub checkpoint: usize,
}

/// What a stage's place in the rally is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StageReport {
    pub number: u32,
    pub placement: Placement,
    /// The route's first and last checkpoint numbers along the whole route.
    pub first_checkpoint: usize,
    pub last_checkpoint: usize,
}

/// A generated road.
#[derive(Clone, Debug, PartialEq)]
pub struct RoadReport {
    /// Between these stages' numbers.
    pub from: u32,
    pub to: u32,
    pub length: f64,
    pub checkpoints: usize,
    pub faces: usize,
    pub objects: usize,
    /// What the ends the road leaves and arrives at look like.
    pub from_look: String,
    pub to_look: String,
    /// The texture entries the road names (the stages' pictures it copies, and its own).
    pub entries: usize,
    /// The pairs of textures that fade over the road's middle, and the entries of their steps
    /// (counted in `entries`).
    pub fade_pairs: usize,
    pub fade_entries: usize,
    /// The sheets (pictures) of the road's fade, and the steps it has (`blend::STEP_CHOICES`).
    pub fade_sheets: usize,
    pub fade_steps: usize,
    /// What the fades of the ground at the road's start and finish (the stage's own pictures
    /// into the road's) took.
    pub ends: [EndReport; 2],
}

/// What the fade of the ground at one end of a road is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EndReport {
    /// The steps of the fade; none where there is no fade (`why` says).
    pub steps: usize,
    /// The pairs of textures that fade in it (they may be shared with the other fades).
    pub pairs: usize,
    /// Why the end has no fade: the join is a clean line then.
    pub why: Option<String>,
}

/// What building a rally made.
#[derive(Clone, Debug, Default)]
pub struct Report {
    /// The way the rally was built.
    pub direction: Direction,
    pub stages: Vec<StageReport>,
    pub roads: Vec<RoadReport>,
    pub merge: prefs::MergeReport,
    pub timed: Vec<TimedPlace>,
    pub checkpoints: usize,
    pub faces: usize,
    pub points: usize,
    pub records: usize,
    /// The textures of the course's one table (its empty first entry included).
    pub textures: usize,
    /// The solid walls (faces between which a car stops) taken from the turned stages.
    pub walls_cleared: usize,
    /// The co-driver's finish calls taken out of the stages that a road leads on from
    /// (`calls::drop_finish_call`).
    pub finish_calls_dropped: usize,
    /// The marks of the stages that are no place the route times: the engine times every flagged
    /// checkpoint but the first and the last, so a mark inside the route (a stage's own end
    /// mark, after its finish line) is cleared (`clear_inner_marks`).
    pub marks_cleared: usize,
    /// The faces of the roads' land and walls that have one of their stages' other pictures
    /// (`road::Swap`), of those that drew one.
    pub swapped_faces: usize,
    /// The pictures the roads' texture fades are made of (`blend::Sheet`).
    pub fade_sheets: usize,
    /// Why the rally has no map of its own, when its stages have maps that cannot be joined.
    pub map_refused: Option<String>,
    /// The joins file's edits of faces applied to the finished course (`join_edit`).
    pub edits: usize,
    /// The points of the builder's given up for another point of the course a hair from them
    /// (`stitch::weld_near_points`).
    pub welded_points: usize,
    /// The replay cameras laid along the roads and taken from the stages (`camera::lay`).
    pub cameras: camera::Report,
    /// The stages' walls beyond a joined end that stood over no land and were taken away
    /// (`floating::drop_unsupported`).
    pub floating_walls: usize,
    /// The edits that did not apply and were left out, as lines for the report (the line of the
    /// edit in the joins text and the reason), and how the others found their faces.
    pub edit_notes: Vec<String>,
}

impl Report {
    /// The report in lines, for the log.
    pub fn lines(&self) -> Vec<String> {
        let mut out = vec![format!(
            "connected rally ({}): {} stages, {} roads, {} checkpoints, {} faces, {} points, {} cells",
            match self.direction {
                Direction::Forward => "forwards",
                Direction::Backward => "each stage backwards",
            },
            self.stages.len(),
            self.roads.len(),
            self.checkpoints,
            self.faces,
            self.points,
            self.records
        )];
        out.push(format!(
            "  {} finish calls of the co-driver taken out (the last stage keeps its own)",
            self.finish_calls_dropped
        ));
        if self.edits > 0 {
            out.push(format!(
                "  {} edits of faces from the joins file applied to the finished course",
                self.edits
            ));
        }
        out.extend(self.edit_notes.iter().map(|n| format!("    {n}")));
        if self.welded_points > 0 {
            out.push(format!(
                "  {} points of the builder's a hair from another point of the course taken for it",
                self.welded_points
            ));
        }
        if self.floating_walls > 0 {
            out.push(format!(
                "  {} faces of the stages' walls beyond the joined ends, over no land, taken away",
                self.floating_walls
            ));
        }
        for s in &self.stages {
            out.push(format!(
                "  stage {}: turned {}, moved ({}, {}) cells, up {}, checkpoints {} ..= {}",
                s.number,
                s.placement.turns,
                s.placement.cells_x,
                s.placement.cells_z,
                s.placement.up,
                s.first_checkpoint,
                s.last_checkpoint
            ));
        }
        for r in &self.roads {
            out.push(format!(
                "  road {} to {}: {:.0} m, {} checkpoints, {} faces, {} objects",
                r.from, r.to, r.length, r.checkpoints, r.faces, r.objects
            ));
            out.push(format!("    leaves: {}", r.from_look));
            out.push(format!("    arrives: {}", r.to_look));
        }
        out.push(format!(
            "  {} solid wall faces of the turned stages are not solid",
            self.walls_cleared
        ));
        out.push(format!(
            "  pictures: {} of the first stage's lists and {} more, all loaded at once; object kinds {} ({} in slots beyond the stage table's)",
            self.merge.pictures_held,
            self.merge.pictures_extra,
            self.merge.kinds,
            self.merge.slots_beyond
        ));
        if self.merge.kinds_left_out > 0 {
            out.push(format!(
                "  left out: {} object kinds found no slot (all {} slots are taken; the kinds named by the fewest markers go), their {} markers are taken away",
                self.merge.kinds_left_out,
                self.merge.kinds + self.merge.kinds_left_out,
                self.merge.markers_left_out
            ));
            let kinds: Vec<String> = self
                .merge
                .left_out
                .iter()
                .map(|(kind, markers)| format!("{kind} ({markers})"))
                .collect();
            out.push(format!(
                "    left out, kind (markers): {}",
                kinds.join(", ")
            ));
        }
        out.push(format!(
            "  texture fades: {} sheet pictures (numbers {} ..) beside the {} extra pictures, {} of {} extra kinds in all",
            self.fade_sheets,
            blend::SHEET_FIRST,
            self.merge.pictures_extra,
            self.merge.pictures_extra + self.fade_sheets,
            prefs::EXTRA_KINDS
        ));
        let used: Vec<String> = self
            .merge
            .textures_used
            .iter()
            .map(|(stage, n)| format!("{stage}: {n}"))
            .collect();
        out.push(format!(
            "  texture entries used by each stage's faces: {} ({} textures in the one table)",
            used.join(", "),
            self.textures
        ));
        for r in &self.roads {
            out.push(format!(
                "  road {} to {}: {} texture entries ({} of them the fade's, {} textures fading in {} steps over {:.0} m, {} sheet pictures)",
                r.from,
                r.to,
                r.entries,
                r.fade_entries,
                r.fade_pairs,
                r.fade_steps,
                blend::FADE_LENGTH,
                r.fade_sheets
            ));
            for (name, end) in ["start", "finish"].into_iter().zip(&r.ends) {
                out.push(match &end.why {
                    None => format!(
                        "    ground fade at the {name} of road {} to {}: {} textures in {} steps over {:.0} m at most",
                        r.from,
                        r.to,
                        end.pairs,
                        end.steps,
                        road::END_FADE_LENGTH
                    ),
                    Some(why) => format!(
                        "    no ground fade at the {name} of road {} to {} (a clean line at the join): {why}",
                        r.from, r.to
                    ),
                });
            }
        }
        if let Some(why) = &self.map_refused {
            out.push(format!("  no map of its own: {why}"));
        }
        if self.marks_cleared > 0 {
            out.push(format!(
                "  {} end marks of stages inside the route are no timed place",
                self.marks_cleared
            ));
        }
        out.push(format!(
            "  {} faces of the roads' land and walls have another of their stages' pictures",
            self.swapped_faces
        ));
        let cameras = self.cameras.totals();
        out.push(format!(
            "  replay cameras: {} laid along the roads, {} of the stages' taken away, {} checkpoints left without one that sees them, {} of no use given up for the game's list",
            cameras.added, cameras.removed, cameras.unseen, self.cameras.trimmed
        ));
        out.push(format!("  timed places: {}", self.timed.len()));
        out
    }
}

/// One stage's look: its own preferences (the light, the fog, the sky, the lamps: the weather
/// mixes them along the route, `weather::overlay`) and the slot its sky's object is in.
#[derive(Clone, Debug)]
pub struct Section {
    pub prefs: Vec<u8>,
    pub sky_slot: u32,
}

/// The rally built.
#[derive(Clone, Debug)]
pub struct Built {
    /// The course, packed for the loader.
    pub course: Packed,
    /// The preferences the race loads: the first stage's, with the object slots of all stages and
    /// the first 256 entries of `textures` as its texture table.
    pub prefs: Vec<u8>,
    /// The course's one texture table: entry 0 is the empty one, and the faces name the others by
    /// number (`course::texture_of`, `course::second_texture_of`). At most `course::MOST_TEXTURES`;
    /// those from 256 on are the course file's extra textures (the RC2X container).
    pub textures: Vec<entries::TextureEntry>,
    /// The stages' looks, a stage's each, in order.
    pub sections: Vec<Section>,
    /// Each stage's first and last checkpoint along the route (`weather::mix_at`).
    pub stage_ranges: Vec<(u32, u32)>,
    /// The kinds of the object slots beyond the stage table's: (slot, kind).
    pub extra_slots: Vec<(u32, u32)>,
    /// The pictures loaded beyond the first stage's lists, kinds `prefs::EXTRA_FIRST_KIND` on: the
    /// stages' own, then the fades' sheets (`sheets`, in order).
    pub extra_pictures: Vec<prefs::ExtraPicture>,
    /// The roads' fade pictures, made when the race loads (`blend::render`); their numbers are
    /// among `extra_pictures`.
    pub sheets: Vec<blend::Sheet>,
    /// The course info's records of the sheets' textures: (texture number, record), to be laid in
    /// the info at the number times `stage_files::KIND_RECORD`.
    pub info_records: Vec<(u32, [u8; crate::game::KIND_RECORD])>,
    /// The rally's map (`rally_map`), with the checkpoints' places in the course, when every
    /// stage has its map.
    pub map: Option<rally_map::RallyMap>,
    pub report: Report,
}

/// A stage's route direction at its end, from the course's own places.
fn heading_at(image: &CourseImage, chain: &[usize], from: usize, to: usize) -> f64 {
    let (a, b) = (
        image.marker_place(chain[from]),
        image.marker_place(chain[to]),
    );
    maths::atan2(f64::from(b[2] - a[2]), f64::from(b[0] - a[0]))
}

/// How steeply the route climbs at its end (`at_end`) or its start, in metres up per metre of the
/// way it runs, over its last or first `GRADE_SPAN` checkpoints.
fn grade_of(image: &CourseImage, chain: &[usize], at_end: bool) -> f64 {
    let span = GRADE_SPAN.min(chain.len().saturating_sub(1));
    if span == 0 {
        return 0.0;
    }
    let (a, b) = if at_end {
        (chain[chain.len() - 1 - span], chain[chain.len() - 1])
    } else {
        (chain[0], chain[span])
    };
    let (p, q) = (image.marker_place(a), image.marker_place(b));
    let unit = f64::from(course::UNIT);
    let run = maths::hypot(f64::from(q[0] - p[0]), f64::from(q[2] - p[2])) / unit;
    if run < 1.0 {
        0.0
    } else {
        f64::from(q[1] - p[1]) / unit / run
    }
}

/// The checkpoints at a route's end over which its grade is measured.
const GRADE_SPAN: usize = 4;

fn place_of(image: &CourseImage, marker: usize, heading: f64) -> road::Place {
    let p = image.marker_place(marker);
    let unit = f64::from(course::UNIT);
    road::Place {
        x: f64::from(p[0]) / unit,
        z: f64::from(p[2]) / unit,
        y: f64::from(p[1]) / unit,
        heading,
    }
}

/// A point of a road's centre line in the plan with the metres of ground it has each side there.
type RoadPoint = (f64, f64, f64);

/// How far the models of the objects reach, by object slot: asked of `model` for the slot's kind
/// once, as the rules need it.
struct Reaches<'a> {
    plan: &'a prefs::Plan,
    model: &'a ModelReaches,
    known: std::cell::RefCell<HashMap<u8, f64>>,
}

impl Reaches<'_> {
    fn of(&self, slot: u8) -> Result<f64, BuildError> {
        if let Some(&reach) = self.known.borrow().get(&slot) {
            return Ok(reach);
        }
        let kind = self
            .plan
            .kind_of(slot)
            .ok_or_else(|| BuildError::new(format!("an object of slot {slot} holds no kind")))?;
        let reach = *self.model.get(&kind).ok_or_else(|| {
            BuildError::new(format!(
                "the model of object kind {kind}: no reach was given"
            ))
        })?;
        self.known.borrow_mut().insert(slot, reach);
        Ok(reach)
    }
}

/// The centre line of the road from the end of `before`'s route to the start of `after`'s.
fn road_line(
    before: &CourseImage,
    before_chain: &[usize],
    after: &CourseImage,
    after_chain: &[usize],
) -> Result<Vec<road::CentrePoint>, BuildError> {
    let end = before_chain.len() - 1;
    let from = place_of(
        before,
        before_chain[end],
        heading_at(before, before_chain, end - 8, end),
    );
    let to = place_of(after, after_chain[0], heading_at(after, after_chain, 0, 8));
    road::centre_line(from, to, road::ROW / 2.0)
}

/// The metres of a stage's ground beyond its route's end (or behind its start) that the road's
/// ground replaces: from this far beyond the end, to `CUT_TO` (more where the ground runs on: see
/// `cut::reach`), and this far to each side.
const CUT_FROM: f64 = 12.0;
const CUT_TO: f64 = 400.0;
const CUT_WIDTH: f64 = 150.0;

/// Takes from each stage what the roads between the stages run through: its objects standing
/// where its route is outside its timed part (before its start line, after its finish line) or
/// where a road overlaps it, the fences and gates that close its route at a joined end
/// (`closure`), and its ground and scenery beyond the end of its route (and behind
/// its start), which the road's own would lie over. The routes are found again after.
fn clear_for_roads(
    images: &mut [CourseImage],
    chains: &mut [Vec<usize>],
    bulky: &std::collections::HashSet<u8>,
    by_hand: &joins::Plan,
    furniture: &std::collections::HashSet<u8>,
    reaches: &Reaches,
) -> Result<std::collections::HashSet<(u32, u32)>, BuildError> {
    let mut gone: Vec<Vec<bool>> = images.iter().map(|i| vec![false; i.faces.len()]).collect();
    // The roads' whole lines, for the bulky objects' wider reach.
    let mut wide: Vec<(usize, Vec<(f64, f64)>)> = Vec::new();
    // The roads' lines beyond the overlap, with the ground half width at each point.
    let mut in_road: Vec<(usize, Vec<RoadPoint>)> = Vec::new();
    // The joined ends of the stages: the route's end and a point a few checkpoints in.
    let mut clips: Vec<(usize, profile::RoutePoint, profile::RoutePoint, cut::Behind)> = Vec::new();
    for i in 0..images.len() {
        let flagged: Vec<usize> = (0..chains[i].len())
            .filter(|&k| images[i].faces[chains[i][k]][0x26] == 2)
            .collect();
        let route = profile::route(&images[i], &chains[i]);
        let places = |range: std::ops::Range<usize>| -> Vec<(f64, f64)> {
            route[range].iter().map(|p| p.place).collect()
        };
        // Before its start line and after its finish line: what the road drives through.
        let mut cleared: Vec<(usize, Vec<(f64, f64)>)> = Vec::new();
        if i > 0 {
            cleared.push((i, places(0..flagged.first().copied().unwrap_or(0))));
        }
        if i + 1 < images.len() {
            let last = flagged.last().map_or(chains[i].len(), |&k| k + 1);
            cleared.push((i, places(last..chains[i].len())));
        }
        // The road's ends, as far as it overlaps the stage.
        if i > 0 {
            let line = road_line(&images[i - 1], &chains[i - 1], &images[i], &chains[i])?;
            let total = line.last().map_or(0.0, |p| p.along);
            let ends = |keep: &dyn Fn(f64) -> bool| -> Vec<(f64, f64)> {
                line.iter()
                    .filter(|p| keep(p.along))
                    .map(|p| (p.x, p.z))
                    .collect()
            };
            cleared.push((i, ends(&|a| a > total - ROAD_OVERLAP)));
            cleared.push((i - 1, ends(&|a| a < ROAD_OVERLAP)));
            wide.push((i, ends(&|_| true)));
            wide.push((i - 1, ends(&|_| true)));
            // Where the road leaves what the stages overlap, the stages' objects whose models
            // reach into the road's ground are taken away.
            let measured = [
                profile::measure(&images[i - 1], &chains[i - 1], End::Finish, furniture),
                profile::measure(&images[i], &chains[i], End::Start, furniture),
            ];
            let ground = [measured[0].ground_half, measured[1].ground_half];
            let free: Vec<RoadPoint> = line
                .iter()
                .filter(|p| (ROAD_OVERLAP..=total - ROAD_OVERLAP).contains(&p.along))
                .map(|p| {
                    let t = p.along / total;
                    (p.x, p.z, ground[0] * (1.0 - t) + ground[1] * t)
                })
                .collect();
            in_road.push((i, free.clone()));
            in_road.push((i - 1, free));
            // Beyond the earlier stage's end and behind the later stage's start.
            let before = profile::route(&images[i - 1], &chains[i - 1]);
            let (end, behind) = (&before[before.len() - 1], &before[before.len() - 9]);
            let to = cut::reach(&images[i - 1], &before, end, behind);
            // The ground behind a barrier stays as far as the barrier's own faces do. Looking
            // away from the route, the finish's left is the route's, the start's is its right.
            let barrier = |profile: &Profile, flip: bool| {
                let sides = &profile.meeting.sides;
                let distance = |k: usize| sides[k].wall.map(|b| b.distance);
                cut::Behind(if flip {
                    [distance(1), distance(0)]
                } else {
                    [distance(0), distance(1)]
                })
            };
            let held = [barrier(&measured[0], false), barrier(&measured[1], true)];
            cut::beyond(&images[i - 1], end, behind, to, held[0], &mut gone[i - 1]);
            clips.push((i - 1, *end, *behind, held[0]));
            let to = cut::reach(&images[i], &route, &route[0], &route[8]);
            cut::beyond(&images[i], &route[0], &route[8], to, held[1], &mut gone[i]);
            clips.push((i, route[0], route[8], held[1]));
        }
        // What closes the route where a road joins: the fences and gates across it.
        if let (Some(&first), Some(&last)) = (flagged.first(), flagged.last()) {
            if i > 0 {
                for n in closure::closing_faces(&images[i], &route, End::Start, first) {
                    gone[i][n] = true;
                }
            }
            if i + 1 < images.len() {
                for n in closure::closing_faces(&images[i], &route, End::Finish, last) {
                    gone[i][n] = true;
                }
            }
        }
        for (stage, near) in cleared {
            for n in profile::objects_near(&images[stage], &near, ROUTE_CLEAR) {
                gone[stage][n] = true;
            }
        }
    }
    for (stage, near) in wide {
        for n in profile::objects_near(&images[stage], &near, roadside::BULKY_CLEAR) {
            if bulky.contains(&images[stage].faces[n][1]) {
                gone[stage][n] = true;
            }
        }
    }
    for (stage, road) in &in_road {
        for n in profile::objects_in_road(&images[*stage], road, &mut |slot| reaches.of(slot))? {
            gone[*stage][n] = true;
        }
    }
    // The joins file's own say comes after every rule.
    for &(stage, face) in &by_hand.cut {
        gone[stage][face] = true;
    }
    for &(stage, face) in &by_hand.keep {
        gone[stage][face] = false;
    }
    for i in 0..images.len() {
        if gone[i].iter().any(|&g| g) {
            images[i].retain_faces(|n, _| !gone[i][n]);
            chains[i] = images[i].chain()?;
        }
    }
    // What the cut leaves across a joined end is shortened to it.
    for (stage, end, inward, behind) in &clips {
        cut::clip_across(&mut images[*stage], end, inward, *behind);
        // What the stage's walls have no ground behind where its walls close in at the end.
        cut::backfill(&mut images[*stage], end, inward);
        // What its walls hang above the ground at the gate get a skirt down to it.
        cut::skirt_walls(&mut images[*stage], end, inward);
        // And the holes between what its ground and walls leave open near the end are filled.
        cut::fill_voids(&mut images[*stage], end, inward);
    }
    // The walls that stay beyond the ends (their stage's number and face), for `floating`: the
    // ones the roads' land does not reach are taken once the roads are laid.
    let mut beyond = std::collections::HashSet::new();
    for (stage, end, inward, _) in &clips {
        for n in cut::standing_beyond(&images[*stage], end, inward) {
            if let Some(origin) = images[*stage].origin.get(n).copied().flatten() {
                beyond.insert((origin.stage, origin.face));
            }
        }
    }
    Ok(beyond)
}

/// Appends `stage` to `into` (faces and points numbered on from `into`'s), returns where its route
/// went in the combined face numbers.
fn append(into: &mut CourseImage, stage: &CourseImage, chain: &[usize]) -> Vec<usize> {
    let (np, nf) = (into.points.len() as u32, into.faces.len() as u32);
    let count = stage.faces.len() as u32;
    into.origin.resize(into.faces.len(), None);
    into.origin.extend_from_slice(&stage.origin);
    into.origin
        .resize(into.faces.len() + stage.faces.len(), None);
    into.points.extend_from_slice(&stage.points);
    for face in &stage.faces {
        let mut f = *face;
        if f[0] < 0x10 {
            for at in [4, 8, 12, 16] {
                let p = dword(&f, at);
                if (p as usize) < stage.points.len() {
                    set_dword(&mut f, at, p + np);
                }
            }
        } else {
            let p = dword(&f, 4) + np;
            set_dword(&mut f, 4, p);
            if f[0] == course::MARKER {
                let (next, named) = (dword(&f, 0x0C), dword(&f, 0x3C));
                if f[1] == CHAIN || f[1] == course::CHAIN_BACK {
                    if next < count {
                        set_dword(&mut f, 0x0C, next + nf);
                    }
                    // A map place is a place on its own stage's map picture, which the one course
                    // has only for the first stage.
                    f[0x2C..0x30].fill(0);
                }
                if named < count {
                    set_dword(&mut f, 0x3C, named + nf);
                }
            }
        }
        into.faces.push(f);
    }
    chain.iter().map(|&c| c + nf as usize).collect()
}

/// Clears the marks (check byte 1) of the route's checkpoints but the first and the last: the
/// engine lists every flagged checkpoint between the two as a place it times, so a stage's end
/// mark that a road leads on from (it lies after the stage's finish line) would time a place the
/// route does not have. Returns how many were cleared.
fn clear_inner_marks(image: &mut CourseImage, whole: &[usize]) -> usize {
    let mut cleared = 0;
    for &face in whole.iter().skip(1).take(whole.len().saturating_sub(2)) {
        if image.faces[face][0x26] == 1 {
            image.faces[face][0x26] = 0;
            cleared += 1;
        }
    }
    cleared
}

/// The route's timed places: the first stage's start mark, and each stage's start line, splits and
/// finish, in order along the route. All of them keep their check byte, so the engine times every
/// one as it times a stage's own. Refused: more than `MOST_PLACES`.
fn timed_places(
    image: &CourseImage,
    whole: &[usize],
    stages: &[(u32, std::ops::Range<usize>)],
) -> Result<Vec<TimedPlace>, BuildError> {
    let mut places: Vec<TimedPlace> = Vec::new();
    for (number, range) in stages {
        let flagged: Vec<usize> = range
            .clone()
            .filter(|&k| image.faces[whole[k]][0x26] != 0)
            .collect();
        let timed: Vec<usize> = flagged
            .iter()
            .copied()
            .filter(|&k| image.faces[whole[k]][0x26] == 2)
            .collect();
        for &k in &flagged {
            let role = if image.faces[whole[k]][0x26] == 1 {
                Role::Mark
            } else if Some(&k) == timed.first() {
                Role::Start
            } else if Some(&k) == timed.last() {
                Role::Finish
            } else {
                Role::Split
            };
            places.push(TimedPlace {
                stage: *number,
                role,
                checkpoint: k,
            });
        }
    }
    if places.len() > MOST_PLACES {
        return Err(BuildError::new(format!(
            "the route has {} timed places, the engine times {MOST_PLACES} at most",
            places.len()
        )));
    }
    places.sort_by_key(|p| p.checkpoint);
    Ok(places)
}

/// The fades at the ends of road `road` (between stages `road` and `road + 1`) from the stage's own
/// pictures at the join to its look further in: the start's in the first stage (its `finish`'s
/// profile), the finish's in the second (its `start`'s, the other way round).
fn end_looks<'a>(finish: &'a Profile, start: &'a Profile, road: usize) -> [fade::EndLook<'a>; 2] {
    let rim = |profile: &'a Profile| profile.rim.each_ref().map(Option::as_ref);
    [
        fade::EndLook {
            steps: 0,
            stage: road,
            first: rim(finish),
            last: finish.styles(),
        },
        fade::EndLook {
            steps: 0,
            stage: road + 1,
            first: rim(start),
            last: start.styles(),
        },
    ]
}

/// The fades at a road's two ends.
type Ends<'a> = [Option<fade::EndLook<'a>>; 2];

/// The fades of road `road` (`fade::plan`) planned in `state` (the banks' planner and the sheet
/// numbers).
fn plan_fades(
    state: &mut (entries::Planner, fade::SheetNumbers),
    road: usize,
    (finish, start): (&Profile, &Profile),
    ends: &Ends,
    (prefs, texture_info): (&[Vec<u8>], &[u8]),
    steps: usize,
) -> Result<fade::Planned, BuildError> {
    fade::plan(
        &mut state.0,
        road,
        (finish, start),
        [ends[0].as_ref(), ends[1].as_ref()],
        (prefs, texture_info),
        steps,
        &mut state.1,
    )
}

/// How many steps each road's fade has (`blend::STEP_CHOICES`): all the most, or, where the sheets
/// of all the roads would not fit the `room` there is (picture numbers and extra kinds), the
/// roads whose steps cost the most sheets take fewer, one choice at a time. Refused: not even the
/// fewest steps fit. Also the sheets each road's fades are reckoned to take (the ends' too).
fn fade_steps(
    entries: &entries::Planner,
    prefs: &[Vec<u8>],
    texture_info: &[u8],
    (finishes, starts): (&[Profile], &[Profile]),
    room: usize,
) -> Result<(Vec<usize>, Vec<usize>), BuildError> {
    // The sheets of every road at the fewest steps (each step has as many), counted on a copy of
    // the planner and the numbers so that nothing is used.
    let fewest = blend::STEP_CHOICES[blend::STEP_CHOICES.len() - 1];
    let mut dry = entries.clone();
    let mut numbers = fade::SheetNumbers::new(&std::collections::HashSet::new());
    let mut per_step = Vec::new();
    for road in 0..finishes.len().saturating_sub(1) {
        // The sheets the middle's fade and the ends' take together (the ends' fades share the
        // middle's sheets and add some), where the banks' entries hold the ends' at all.
        let looks = end_looks(&finishes[road], &starts[road + 1], road);
        let with_ends = [0, 1].map(|k| {
            Some(fade::EndLook {
                steps: fewest,
                ..looks[k]
            })
        });
        let mut tried = (dry.clone(), numbers.clone());
        let planned = match plan_fades(
            &mut tried,
            road,
            (&finishes[road], &starts[road + 1]),
            &with_ends,
            (prefs, texture_info),
            fewest,
        ) {
            Ok(planned) => {
                (dry, numbers) = tried;
                planned
            }
            Err(_) => {
                let mut state = (dry, numbers);
                let planned = plan_fades(
                    &mut state,
                    road,
                    (&finishes[road], &starts[road + 1]),
                    &[None, None],
                    (prefs, texture_info),
                    fewest,
                )
                .map_err(|e| {
                    BuildError::new(format!("the texture fade of road {}: {e}", road + 1))
                })?;
                (dry, numbers) = state;
                planned
            }
        };
        per_step.push(planned.blends.iter().map(|b| b.sheets.len()).sum::<usize>() / fewest);
    }
    let cost =
        |choice: &[usize]| -> usize { choice.iter().zip(&per_step).map(|(s, p)| s * p).sum() };
    // The choice of each road, as an index into the choices (0 the most steps).
    let mut chosen = vec![0usize; per_step.len()];
    loop {
        let steps: Vec<usize> = chosen.iter().map(|&c| blend::STEP_CHOICES[c]).collect();
        if cost(&steps) <= room {
            let costs = steps.iter().zip(&per_step).map(|(s, p)| s * p).collect();
            return Ok((steps, costs));
        }
        // The road with the most steps, of those the costliest per step, takes the next fewer.
        let next = (0..chosen.len())
            .filter(|&r| chosen[r] + 1 < blend::STEP_CHOICES.len() && per_step[r] > 0)
            .min_by_key(|&r| (chosen[r], std::cmp::Reverse(per_step[r]), r));
        match next {
            Some(r) => chosen[r] += 1,
            None => {
                return Err(BuildError::new(format!(
                    "the roads' texture fades need {} sheet pictures at {fewest} steps: room for {room}",
                    cost(&steps)
                )));
            }
        }
    }
}

/// A road's fade planned with `most` steps, or with each fewer of `blend::STEP_CHOICES` in turn
/// where the planner refuses (the banks' free texture entries are the limit then): `state` (the
/// banks' planner and the sheet numbers) keeps what the first plan that fits took, nothing of the
/// refused ones. Refused: the fewest steps' refusal.
fn fade_within_entries<S: Clone, T>(
    state: &mut S,
    most: usize,
    mut plan: impl FnMut(&mut S, usize) -> Result<T, BuildError>,
) -> Result<T, BuildError> {
    let mut refused = None;
    for &steps in blend::STEP_CHOICES.iter().filter(|&&s| s <= most) {
        let mut tried = state.clone();
        match plan(&mut tried, steps) {
            Ok(planned) => {
                *state = tried;
                return Ok(planned);
            }
            Err(e) => refused = Some(e),
        }
    }
    Err(refused.unwrap_or_else(|| BuildError::new(format!("no fade of {most} steps or fewer"))))
}

/// Builds the rally from its stages' files. Refused, with the reason: a file that is not a course,
/// stages that cannot be laid out, a road that cannot be made.
///
/// A backwards rally (`Direction::Backward`) is the same build of the stages' backwards routes in
/// the same order: the first stage first, each run from its finish to its start. Everything
/// after the courses are turned (ends, roads, textures, map, timed places) is the one build.
///
/// `model_reaches` says how far the model of each object kind reaches from its place, in metres
/// (`roadside::model_reach` of its file; `prefs::object_kinds` lists the kinds the stages name):
/// the roads keep the objects they lay off the road by it. A kind the roads need that it does not
/// hold is refused.
pub fn build_rally(
    files: &[StageFiles],
    texture_info: &[u8],
    direction: Direction,
    joins: &str,
    model_reaches: &ModelReaches,
) -> Result<Built, BuildError> {
    if files.len() < 2 {
        return Err(BuildError::new("a rally of fewer than two stages"));
    }
    let mut images = files
        .iter()
        .map(|f| {
            let mut image = CourseImage::parse(&f.course)?;
            image.tag_origin(f.number);
            Ok(image)
        })
        .collect::<Result<Vec<_>, BuildError>>()?;
    if direction == Direction::Backward {
        for image in &mut images {
            image.reverse_direction();
        }
    }
    let prefs: Vec<Vec<u8>> = files.iter().map(|f| f.prefs.clone()).collect();
    let numbers: Vec<u32> = files.iter().map(|f| f.number).collect();
    let plan = prefs::plan(&mut images, &prefs, &numbers)?;
    let chains = images
        .iter()
        .zip(&numbers)
        .map(|(image, number)| {
            image
                .chain()
                .map_err(|e| BuildError::new(format!("stage {number}: {e}")))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let shapes = images
        .iter()
        .zip(&chains)
        .zip(&numbers)
        .map(|((i, c), number)| {
            Shape::of(i, c).map_err(|e| BuildError::new(format!("stage {number}: {e}")))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let placements = layout::place_stages(&shapes)?;
    let mut report = Report {
        direction,
        merge: plan.report.clone(),
        ..Report::default()
    };
    let mut entries = entries::Planner::new(&prefs, plan.used.clone());
    let mut sheet_numbers = fade::SheetNumbers::new(&plan.pictures);
    let (mut sheets, mut info_records) = (Vec::new(), Vec::new());
    for (image, p) in images.iter_mut().zip(&placements) {
        image.transform(p.turns, p.cells_x, p.cells_z, p.up);
        if p.turns % 4 != 0 {
            report.walls_cleared += image.clear_walls();
        }
    }
    // The co-driver calls the finish only at the drive's end.
    for (image, chain) in images.iter_mut().zip(&chains).take(files.len() - 1) {
        report.finish_calls_dropped += calls::drop_finish_call(image, chain);
    }
    // The road runs through each later stage's lead-in and the earlier stage's run-out, and
    // arrives at the start of the next stage through the ground behind it: what the stages have
    // there is taken away.
    let mut chains = chains;
    let bulky = plan.slots_of(roadside::is_bulky_kind);
    let by_hand = joins::plan(joins, &images, &numbers, direction)?;
    // What no road's side has: start and finish furniture, bulky buildings and spectators.
    let furniture = plan.slots_of(|kind| {
        roadside::is_furniture_kind(kind)
            || roadside::is_bulky_kind(kind)
            || roadside::is_spectator_kind(kind)
    });
    let reaches = Reaches {
        plan: &plan,
        model: model_reaches,
        known: std::cell::RefCell::default(),
    };
    let standing_beyond = clear_for_roads(
        &mut images,
        &mut chains,
        &bulky,
        &by_hand,
        &furniture,
        &reaches,
    )?;
    // The stages' own map places of their checkpoints, kept before the stages are joined.
    let anchors: Vec<StageAnchors> = images
        .iter()
        .zip(&chains)
        .map(|(image, chain)| stage_anchors(image, chain))
        .collect();
    // The ends' own look, measured in the placed stages.
    let starts: Vec<Profile> = images
        .iter()
        .zip(&chains)
        .map(|(i, c)| profile::measure(i, c, End::Start, &furniture))
        .collect();
    let finishes: Vec<Profile> = images
        .iter()
        .zip(&chains)
        .map(|(i, c)| profile::measure(i, c, End::Finish, &furniture))
        .collect();
    let room = sheet_numbers
        .left()
        .min(prefs::EXTRA_KINDS.saturating_sub(plan.extra_pictures.len()));
    let (steps, costs) = fade_steps(&entries, &prefs, texture_info, (&finishes, &starts), room)?;
    // The one course: the first stage, then each road and stage.
    let mut combined = images[0].clone();
    // Whose faces each part of the course is, for the one table of textures: a stage's faces name
    // entries of its own table, a road's those that both of its stages' tables hold alike.
    let mut owners = vec![entries::Owner {
        bank: 0,
        faces: 0..combined.faces.len(),
    }];
    let mut whole: Vec<usize> = chains[0].clone();
    let mut ranges: Vec<(u32, std::ops::Range<usize>)> = vec![(numbers[0], 0..whole.len())];
    // Each road's places in the plan for its map: its stage's last checkpoint, its own, the next
    // stage's first.
    let mut road_inputs: Vec<rally_map::RoadInput> = Vec::new();
    let mut swaps_pending: Vec<(usize, Vec<road::Swap>)> = Vec::new();
    for i in 1..images.len() {
        let before_end = *whole
            .last()
            .ok_or_else(|| BuildError::new("an empty route"))?;
        let before_chain = &whole[ranges[i - 1].1.clone()];
        // A plain stretch of the last stage's route to copy a checkpoint from.
        let model = combined.faces[before_chain[before_chain.len().saturating_sub(60)]];
        let from_heading = heading_at(
            &combined,
            before_chain,
            before_chain.len() - 9,
            before_chain.len() - 1,
        );
        // The next stage's route starts one chain; its start mark is cleared.
        let mut next = images[i].clone();
        let start = chains[i][0];
        next.faces[start][0x26] = 0;
        let stage_start = combined.faces.len();
        let next_chain = append(&mut combined, &next, &chains[i]);
        owners.push(entries::Owner {
            bank: i,
            faces: stage_start..combined.faces.len(),
        });
        let to_heading = heading_at(&combined, &next_chain, 0, 8);
        // The road's textures are entries both its stages' banks hold alike.
        let (mut from_profile, mut to_profile) = (finishes[i - 1].clone(), starts[i].clone());
        from_profile.map_textures(|t| entries.entry(i - 1, i - 1, t))?;
        to_profile.map_textures(|t| entries.entry(i - 1, i, t))?;
        // The textures fade over the road's middle: the stages' own textures of its two ends.
        // The steps chosen for the sheets' room, or fewer where the banks' texture entries left by
        // the road's own pictures (its ends' and the joins') do not hold that many.
        // The middle's fade as the steps chosen and the banks' entries allow.
        let looks = end_looks(&finishes[i - 1], &starts[i], i - 1);
        let plan_with = |state: &mut (entries::Planner, fade::SheetNumbers), steps, ends: &Ends| {
            plan_fades(
                state,
                i - 1,
                (&finishes[i - 1], &starts[i]),
                ends,
                (&prefs, texture_info),
                steps,
            )
        };
        let mut state = (entries, sheet_numbers);
        let middle = fade_within_entries(&mut state.clone(), steps[i - 1], |state, steps| {
            plan_with(state, steps, &[None, None])
        });
        let middle = middle.map_err(|e| {
            BuildError::new(format!(
                "the texture fade of the road from stage {} to {}: {e}",
                numbers[i - 1],
                numbers[i]
            ))
        })?;
        // The ground's fades at the road's ends (the stage's own pictures there into the road's)
        // share the middle's sheets, with the same steps: the ends that the banks' entries or the
        // sheet pictures left do not hold have none (the pictures change at the join), and the
        // report says why.
        let steps_here = middle.fade.steps.len();
        // The candidates, the best first: both ends, then one, each at the middle's steps or
        // fewer (the ends with as many steps as the middle's share its sheets).
        let levels: Vec<usize> = blend::STEP_CHOICES
            .iter()
            .copied()
            .filter(|&s| s <= steps_here)
            .collect();
        let mut candidates: Vec<[Option<usize>; 2]> = Vec::new();
        for start in std::iter::once(None).chain(levels.iter().map(|&l| Some(l))) {
            for finish in std::iter::once(None).chain(levels.iter().map(|&l| Some(l))) {
                if start.is_some() || finish.is_some() {
                    candidates.push([start, finish]);
                }
            }
        }
        let rank = |c: &[Option<usize>; 2]| {
            let ends = c.iter().flatten().count();
            let least = c.iter().flatten().copied().min().unwrap_or(0);
            let total: usize = c.iter().flatten().sum();
            std::cmp::Reverse((ends, least, total))
        };
        candidates.sort_by_key(rank);
        // The sheets the fades of this road may take: what the room has left after those made and
        // those the roads after it are reckoned to need.
        let spare_sheets = room.saturating_sub(sheets.len() + costs[i..].iter().sum::<usize>());
        let mut why: [Option<BuildError>; 2] = [None, None];
        let mut chosen = None;
        for candidate in candidates {
            let ends =
                [0, 1].map(|k| candidate[k].map(|steps| fade::EndLook { steps, ..looks[k] }));
            let mut tried = state.clone();
            let outcome = plan_with(&mut tried, steps_here, &ends).and_then(|planned| {
                let all: usize = planned.blends.iter().map(|b| b.sheets.len()).sum();
                if all > spare_sheets {
                    Err(BuildError::new(format!(
                        "{all} sheet pictures wanted for the road's fades, {spare_sheets} left"
                    )))
                } else {
                    Ok(planned)
                }
            });
            match outcome {
                Ok(planned) => {
                    state = tried;
                    chosen = Some(planned);
                    break;
                }
                Err(e) => {
                    // What an end's fade ran short of, as far as it has been tried alone.
                    for k in 0..2 {
                        if candidate[k].is_some()
                            && (candidate[1 - k].is_none() || why[k].is_none())
                        {
                            why[k] = Some(e.clone());
                        }
                    }
                }
            }
        }
        let fading = match chosen {
            Some(planned) => planned,
            None => {
                // The same plan as the dry one: it fits.
                plan_with(&mut state, steps_here, &[None, None]).map_err(|e| {
                    BuildError::new(format!(
                        "the texture fade of the road from stage {} to {}: {e}",
                        numbers[i - 1],
                        numbers[i]
                    ))
                })?
            }
        };
        (entries, sheet_numbers) = state;
        let end_reports: [EndReport; 2] = std::array::from_fn(|k| match &fading.ends[k] {
            Some(end) => EndReport {
                steps: end.fade.steps.len(),
                pairs: end.pairs,
                why: None,
            },
            None => EndReport {
                why: Some(why[k].as_ref().map_or_else(
                    || "no fade wanted".to_string(),
                    |e| {
                        format!("the banks' entries or the sheet pictures left do not hold it: {e}")
                    },
                )),
                ..EndReport::default()
            },
        });
        let end_fade = |end,
                        look: &fade::EndLook,
                        cycles: [&[Vec<Style>; 2]; 2],
                        planned: Option<fade::EndPlanned>| {
            planned.map(|planned| road::EndFade {
                end,
                fade: planned.fade,
                first: look.first.map(<Option<&Style>>::copied),
                last: look.last.map(<Option<&Style>>::copied),
                cycle: cycles[0].clone(),
                edge_cycle: cycles[1].clone(),
            })
        };
        let [planned_start, planned_finish] = fading.ends;
        let ends = [
            end_fade(
                road::RoadEnd::Start,
                &looks[0],
                [&from_profile.rim_cycle, &from_profile.edge_cycle],
                planned_start,
            ),
            end_fade(
                road::RoadEnd::Finish,
                &looks[1],
                [&to_profile.rim_cycle, &to_profile.edge_cycle],
                planned_finish,
            ),
        ];
        let fade_sheets = fading.blends.iter().map(|b| b.sheets.len()).sum();
        for blend in fading.blends {
            sheets.extend(blend.sheets);
            info_records.extend(blend.records);
        }
        let mut runs = by_hand.roads[i - 1].runs.clone();
        for run in &mut runs {
            if let joins::Picture::Texture(t) = run.picture {
                let stage = if run.at_first_end { i - 1 } else { i };
                run.picture = joins::Picture::Texture(entries.entry(i - 1, stage, t)?);
            }
        }
        // How far the models of the roadside's objects reach, so that none stands in the road.
        let mut reach = HashMap::new();
        for cell in from_profile
            .roadside
            .cells
            .iter()
            .chain(&to_profile.roadside.cells)
        {
            for item in &cell.items {
                let slot = item.marker[1];
                if let std::collections::hash_map::Entry::Vacant(entry) = reach.entry(slot) {
                    entry.insert(reaches.of(slot)?);
                }
            }
        }
        let spec = road::RoadSpec {
            from: place_of(&combined, before_end, from_heading),
            to: place_of(&combined, next_chain[0], to_heading),
            from_profile: &from_profile,
            to_profile: &to_profile,
            marker: model,
            from_marker: before_end,
            to_marker: next_chain[0],
            fade: Some(fading.fade),
            ends,
            ease: by_hand.roads[i - 1].ease,
            runs,
            fixes: by_hand.roads[i - 1].fixes.clone(),
            reach,
            grades: [
                grade_of(&combined, before_chain, true),
                grade_of(&combined, &next_chain, false),
            ],
        };
        let road_start = combined.faces.len();
        let made = road::generate(&mut combined, &spec).map_err(|e| {
            BuildError::new(format!(
                "the road from stage {} to {}: {e}",
                numbers[i - 1],
                numbers[i]
            ))
        })?;
        owners.push(entries::Owner {
            bank: i - 1,
            faces: road_start..combined.faces.len(),
        });
        swaps_pending.push((i - 1, made.swaps.clone()));
        report.roads.push(RoadReport {
            from: numbers[i - 1],
            to: numbers[i],
            length: made.length,
            checkpoints: made.checkpoints.len(),
            faces: made.faces,
            objects: made.objects,
            from_look: finishes[i - 1].describe(),
            to_look: starts[i].describe(),
            entries: entries.entries(i - 1),
            fade_pairs: fading.pairs,
            fade_entries: fading.entries,
            fade_sheets,
            fade_steps: steps[i - 1],
            ends: end_reports,
        });
        let place = |face: usize| {
            let p = combined.marker_place(face);
            (
                f64::from(p[0]) / f64::from(UNIT),
                f64::from(p[2]) / f64::from(UNIT),
            )
        };
        road_inputs.push(rally_map::RoadInput {
            path: std::iter::once(before_end)
                .chain(made.checkpoints.iter().copied())
                .chain(std::iter::once(next_chain[0]))
                .map(place)
                .collect(),
            first_checkpoint: whole.len(),
            treed: (finishes[i - 1].woodland(), starts[i].woodland()),
        });
        whole.extend(&made.checkpoints);
        let first = whole.len();
        whole.extend(&next_chain);
        ranges.push((numbers[i], first..whole.len()));
    }
    // The other pictures the stages have for their land and walls go on the faces that drew them
    // where the banks' entries are still free once every road's own are planned: a picture the
    // entries do not hold stays the style's own.
    // By road, which stage's, and the stage's entries: the road's entries, where they were held.
    type SwapKey = (usize, bool, u8, u8);
    let mut resolved: HashMap<SwapKey, Option<(u8, u8)>> = HashMap::new();
    for (road, swaps) in &swaps_pending {
        for swap in swaps {
            let stage = if swap.first { *road } else { *road + 1 };
            let key = (*road, swap.first, swap.texture, swap.second);
            let entry = *resolved.entry(key).or_insert_with(|| {
                let mut trial = entries.clone();
                let texture = trial.entry(*road, stage, swap.texture).ok()?;
                let second = trial.entry(*road, stage, swap.second).ok()?;
                entries = trial;
                Some((texture, second))
            });
            if let Some((texture, second)) = entry {
                let face = &mut combined.faces[swap.face];
                if let Some(weights) = swap.over {
                    // The picture as the face's second, laid as the first is.
                    face[0x20] = face[0] & 7;
                    face[0x21] = texture;
                    course::set_second_opacity(face, weights);
                } else {
                    face[1] = texture;
                    if swap.second != 0 {
                        face[0x21] = second;
                    }
                }
            }
        }
        report.roads[*road].entries = entries.entries(*road);
    }
    report.swapped_faces = swaps_pending
        .iter()
        .flat_map(|(road, swaps)| swaps.iter().map(move |s| (*road, s)))
        .filter(|(road, s)| {
            resolved
                .get(&(*road, s.first, s.texture, s.second))
                .is_some_and(Option::is_some)
        })
        .count();
    for ((number, range), placement) in ranges.iter().zip(&placements) {
        report.stages.push(StageReport {
            number: *number,
            placement: *placement,
            first_checkpoint: range.start,
            last_checkpoint: range.end - 1,
        });
    }
    report.marks_cleared = clear_inner_marks(&mut combined, &whole);
    report.timed = timed_places(&combined, &whole, &ranges)?;
    // The chain must still be one chain from the start to the last checkpoint.
    let chain = combined.chain()?;
    if chain != whole {
        return Err(BuildError::new(
            "the joined route is not the one chain built",
        ));
    }
    let mut seen = std::collections::HashSet::new();
    for &c in &chain {
        if !seen.insert(combined.marker_place(c)) {
            return Err(BuildError::new("two checkpoints at one place"));
        }
    }
    // A rally whose maps cannot be joined has no map of its own (the reason is in the report);
    // its checkpoints then have no places on a map.
    let map = match build_map(
        files,
        &mut combined,
        &whole,
        &ranges,
        &placements,
        &anchors,
        &road_inputs,
    ) {
        Ok(map) => map,
        Err(why) => {
            for &face in &whole {
                combined.faces[face][0x2C..0x30].fill(0);
            }
            report.map_refused = Some(why.0);
            None
        }
    };
    // The one table of textures: each entry the faces read once, the faces naming the table's.
    let banks = entries.banks();
    let textures = entries::unify(&banks, &owners, &mut combined.faces)?;
    // The builder's land is laid on the feet of the walls it stands against: a corner a little off
    // a wall's foot leaves a strip the sky shows through.
    let made: Vec<bool> = (0..combined.faces.len())
        .map(|n| combined.origin.get(n).copied().flatten().is_none())
        .collect();
    // The ends of its walls are moved onto the ends of the stages' walls they continue.
    wall_ends::close_wall_ends(&mut combined, |face| made[face]);
    // The ends of its walls that still stand apart from a stage's wall are cut at it, laid on it or
    // drawn out to it.
    let route: Vec<[f64; 2]> = whole
        .iter()
        .map(|&c| {
            let p = combined.marker_place(c);
            [
                f64::from(p[0]) / f64::from(UNIT),
                f64::from(p[2]) / f64::from(UNIT),
            ]
        })
        .collect();
    wall_ends::join_walls(&mut combined, |face| made[face], &route);
    // The stages' walls that stand beyond a joined end over no land, where the road turned away,
    // are taken away.
    report.floating_walls = floating::drop_unsupported(&mut combined, &standing_beyond);
    let made: Vec<bool> = (0..combined.faces.len())
        .map(|n| combined.origin.get(n).copied().flatten().is_none())
        .collect();
    // The shade a stage's cut-off wall left on its land, now with no wall beside it, is lightened.
    shade::lighten_orphans(&mut combined, |face| made[face]);
    foot::lay_on_feet(&mut combined, |face| made[face]);
    // Its land ends on the edge of the stage's own land it runs under, and its edges are laid on
    // the edges of the stage's land they end against.
    stitch::trim_under_land(&mut combined, |face| made[face]);
    let made: Vec<bool> = (0..combined.faces.len())
        .map(|n| combined.origin.get(n).copied().flatten().is_none())
        .collect();
    stitch::lay_under_land(&mut combined, |face| made[face]);
    stitch::lay_on_land(&mut combined, |face| made[face]);
    // Walls of its own that stand on land a stage keeps are taken away.
    let made: Vec<bool> = (0..combined.faces.len())
        .map(|n| combined.origin.get(n).copied().flatten().is_none())
        .collect();
    over_stage::drop_on_stage_land(&mut combined, &made);
    let made: Vec<bool> = (0..combined.faces.len())
        .map(|n| combined.origin.get(n).copied().flatten().is_none())
        .collect();
    over_stage::drop_slabs(&mut combined, &made);
    // Points of the builder's a hair from another point of the course are that point: the editor
    // shows the places the points make, and two a few millimetres apart are two.
    let made: Vec<bool> = (0..combined.faces.len())
        .map(|n| combined.origin.get(n).copied().flatten().is_none())
        .collect();
    report.welded_points = stitch::weld_near_points(&mut combined, |face| made[face]);
    // No face of the builder's is half undrawn (a quad whose two triangles face opposite ways).
    bow_tie::unfold(&mut combined, |face| made[face]);
    // The replay cameras: both sets along each road, a stage's whose view a road changed taken
    // away. The checkpoints' face numbers are no good after it.
    {
        let made: Vec<bool> = (0..combined.faces.len())
            .map(|n| combined.origin.get(n).copied().flatten().is_none())
            .collect();
        let roads: Vec<std::ops::Range<usize>> = ranges
            .windows(2)
            .map(|pair| pair[0].1.end..pair[1].1.start)
            .collect();
        let route = combined.chain()?;
        report.cameras = camera::lay(&mut combined, &route, &roads, &made)?;
    }
    // The faces the builder made are numbered as they stand, which names them to the join editor.
    combined.tag_made();
    // The joins file's edits of the finished course's faces come last of all, applied to the course
    // as it is packed for the loader (the faces in their cells' order): what the editor's second
    // phase is given, so that a build with the edits and a build followed by them are one course.
    if !by_hand.edits.is_empty() {
        let first = combined.pack();
        combined = CourseImage::parse(&first.file())?;
        combined.origin = first.origins;
        let route = combined
            .chain()?
            .iter()
            .map(|&c| {
                let p = combined.marker_place(c);
                (
                    f64::from(p[0]) / f64::from(UNIT),
                    f64::from(p[2]) / f64::from(UNIT),
                )
            })
            .collect();
        let spans = ranges
            .iter()
            .map(|(number, range)| join_frame::StageSpan {
                number: *number,
                first: range.start,
                last: range.end - 1,
            })
            .collect();
        let frame = join_frame::RouteFrame::new(route, spans).map_err(BuildError::new)?;
        let kinds: Vec<u32> = textures.iter().map(|t| t.number).collect();
        let done = join_edit::apply(&mut combined, &by_hand.edits, &frame, &kinds);
        report.edits = done.applied;
        report.edit_notes = done.notes_lines();
        // An edit may move a corner of a face of the builder's across the others.
        let origin = &combined.origin;
        let made: Vec<bool> = (0..combined.faces.len())
            .map(|n| origin.get(n).copied().flatten().is_none())
            .collect();
        bow_tie::unfold(&mut combined, |face| made[face]);
    }
    let packed = combined.pack();
    report.checkpoints = chain.len();
    report.faces = combined.faces.len();
    report.points = combined.points.len();
    report.records = packed.records.len() / course::RECORD;
    report.textures = textures.len();
    let sections = prefs
        .iter()
        .zip(&plan.sky_slots)
        .map(|(prefs, &sky_slot)| Section {
            prefs: prefs.clone(),
            sky_slot,
        })
        .collect();
    let mut base = plan.base;
    entries::write_table(&mut base, &textures)?;
    report.fade_sheets = sheets.len();
    let mut extra_pictures = plan.extra_pictures;
    extra_pictures.extend(sheets.iter().map(|sheet| prefs::ExtraPicture {
        picture: sheet.picture,
        list: prefs::PictureList::Faces,
    }));
    if extra_pictures.len() > prefs::EXTRA_KINDS {
        return Err(BuildError::new(format!(
            "{} pictures beyond the first stage's lists ({} of them the roads' texture fades): room for {}",
            extra_pictures.len(),
            sheets.len(),
            prefs::EXTRA_KINDS
        )));
    }
    Ok(Built {
        course: packed,
        prefs: base,
        textures,
        sections,
        stage_ranges: report
            .stages
            .iter()
            .map(|s| (s.first_checkpoint as u32, s.last_checkpoint as u32))
            .collect(),
        extra_slots: plan.extra_slots,
        extra_pictures,
        sheets,
        info_records,
        map,
        report,
    })
}

/// A stage's checkpoints that its map places, and where its route's first and last checkpoints
/// lie on the ground (for the end its map does not place).
type StageAnchors = (Vec<rally_map::Anchor>, [(f64, f64); 2]);

/// The stage's checkpoints that its map places, along its route, with where they lie in the plan
/// (the stage as it is placed in the rally).
fn stage_anchors(image: &CourseImage, chain: &[usize]) -> StageAnchors {
    let ground = |face: Option<&usize>| {
        face.map_or((0.0, 0.0), |&f| {
            let p = image.marker_place(f);
            (
                f64::from(p[0]) / f64::from(UNIT),
                f64::from(p[2]) / f64::from(UNIT),
            )
        })
    };
    let ends = [ground(chain.first()), ground(chain.last())];
    let anchors = chain
        .iter()
        .enumerate()
        .filter_map(|(local, &face)| {
            let f = &image.faces[face];
            let (x, y) = (
                u16::from_le_bytes([f[0x2C], f[0x2D]]),
                u16::from_le_bytes([f[0x2E], f[0x2F]]),
            );
            (x != 0 || y != 0).then(|| {
                let p = image.marker_place(face);
                rally_map::Anchor {
                    local,
                    map: (f64::from(x) / 4.0, f64::from(y) / 4.0),
                    world: (
                        f64::from(p[0]) / f64::from(UNIT),
                        f64::from(p[2]) / f64::from(UNIT),
                    ),
                }
            })
        })
        .collect();
    (anchors, ends)
}

/// The rally's map, and the checkpoints' places in the course made to match it: every checkpoint
/// of the route loses the place its stage's map gave it, and those the map places get theirs.
/// None when a stage has no map file.
fn build_map(
    files: &[StageFiles],
    combined: &mut CourseImage,
    whole: &[usize],
    ranges: &[(u32, std::ops::Range<usize>)],
    placements: &[Placement],
    anchors: &[StageAnchors],
    roads: &[rally_map::RoadInput],
) -> Result<Option<rally_map::RallyMap>, BuildError> {
    if files.iter().any(|f| f.map.is_empty()) {
        return Ok(None);
    }
    let maps = files
        .iter()
        .map(|f| {
            stage_map::TileMap::parse(&f.map)
                .map_err(|e| BuildError::new(format!("the map of stage {}: {e}", f.number)))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let stages: Vec<rally_map::StageInput> = maps
        .iter()
        .enumerate()
        .map(|(i, map)| rally_map::StageInput {
            map,
            turns: placements[i].turns,
            anchors: anchors[i].0.clone(),
            first_checkpoint: ranges[i].1.start,
            checkpoints: ranges[i].1.len(),
            ends: anchors[i].1,
        })
        .collect();
    let built = rally_map::build(&stages, roads)?;
    for &face in whole {
        combined.faces[face][0x2C..0x30].fill(0);
    }
    for &(checkpoint, [x, y]) in &built.places {
        let f = &mut combined.faces[whole[checkpoint]];
        f[0x2C..0x2E].copy_from_slice(&x.to_le_bytes());
        f[0x2E..0x30].copy_from_slice(&y.to_le_bytes());
    }
    Ok(Some(built))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::course::is_marker;
    use super::*;

    /// A fade the planner refuses at its steps is planned with fewer, and keeps only what the
    /// plan that fits took; refused at every choice, the fewest steps' refusal is given.
    #[test]
    fn a_fade_takes_fewer_steps_where_the_entries_do_not_hold_them() {
        let most = blend::STEP_CHOICES[0];
        let fits = blend::STEP_CHOICES[1];
        let mut taken: Vec<usize> = vec![];
        let planned = fade_within_entries(&mut taken, most, |taken, steps| {
            taken.push(steps);
            if steps > fits {
                Err(BuildError::new("no free texture entry for a road"))
            } else {
                Ok(steps)
            }
        });
        assert_eq!(planned.map_err(|e| e.to_string()), Ok(fits));
        assert_eq!(taken, vec![fits]);
        let mut none: Vec<usize> = vec![];
        let refused = fade_within_entries(&mut none, most, |_, steps| {
            Err::<(), _>(BuildError::new(format!("refused at {steps}")))
        });
        let fewest = blend::STEP_CHOICES[blend::STEP_CHOICES.len() - 1];
        assert!(
            refused
                .unwrap_err()
                .to_string()
                .contains(&format!("refused at {fewest}"))
        );
        assert!(none.is_empty());
    }
    use crate::game::PREFS_SIZE;

    /// A stage that is a straight route along x, with preferences naming texture 3 and object
    /// kind `kind` in slot 5.
    fn stage(number: u32, kind: u32, x0: i32) -> StageFiles {
        let image = course::tests::straight(300, x0, 0);
        let mut prefs = vec![0u8; PREFS_SIZE];
        set_dword(&mut prefs, 0x100 + 4 * 3, 0x1230 + number);
        set_dword(&mut prefs, 0x500 + 4 * 5, kind);
        StageFiles {
            number,
            course: image.pack().file(),
            prefs,
            map: Vec::new(),
        }
    }

    /// Like `stage`, with a fence of three pieces across the route 4 m behind its start and 4 m
    /// beyond its end.
    fn fenced_stage(number: u32, kind: u32, x0: i32) -> StageFiles {
        let mut image = course::tests::straight(300, x0, 0);
        let unit = f64::from(UNIT);
        for x in [f64::from(x0) - 4.0, f64::from(x0) + 8.0 * 299.0 + 4.0] {
            for (z0, z1) in [(-8.0, -2.0), (-2.0, 2.0), (2.0, 8.0)] {
                let base = image.points.len() as u32;
                for (y, z) in [(50.0, z0), (50.0, z1), (51.5, z0), (51.5, z1)] {
                    image
                        .points
                        .push([(x * unit) as i32, (y * unit) as i32, (z * unit) as i32]);
                }
                let mut face = [0u8; course::FACE];
                face[1] = 3;
                face[2..4].copy_from_slice(&0x80u16.to_le_bytes());
                for k in 0..4 {
                    set_dword(&mut face, 4 + 4 * k, base + k as u32);
                }
                image.faces.push(face);
            }
        }
        let plain = stage(number, kind, x0);
        StageFiles {
            course: image.pack().file(),
            ..plain
        }
    }

    #[test]
    fn the_fences_closing_the_routes_are_taken_away_where_a_road_joins() {
        let files = [
            fenced_stage(41, 6, -1200),
            fenced_stage(42, 7, -1100),
            fenced_stage(43, 6, -1300),
        ];
        let built = build_rally(&files, &info(), Direction::Forward, "", &flat(&files)).unwrap();
        let image = CourseImage::parse(&built.course.file()).unwrap();
        // The stages' own fence faces (they name entry 3 in their stage's table).
        let fences = image
            .faces
            .iter()
            .zip(&built.course.origins)
            .filter(|(f, origin)| {
                course::is_geometry(f)
                    && origin.is_some_and(|o| o.stage != course::MADE_STAGE && o.kind == 3)
                    && course::switches(f) & 0x80 != 0
            })
            .count();
        // The first stage's start and the last stage's finish are not joined to a road.
        assert_eq!(fences, 6);
    }

    /// Like `stage`, with the stage's backwards route too: markers of the other kind over the same
    /// places from the last to the first, the first one the route's start, a timed place at the
    /// third and at the last, and a face meant for the backwards run only.
    fn two_way_stage(number: u32, kind: u32, x0: i32) -> StageFiles {
        let mut image = course::tests::straight(300, x0, 0);
        let places: Vec<u32> = image
            .chain()
            .unwrap()
            .iter()
            .map(|&f| course::dword(&image.faces[f], 4))
            .collect();
        let first = image.faces.len();
        for (i, &at) in places.iter().rev().enumerate() {
            let mut marker = [0u8; course::FACE];
            marker[0] = course::MARKER;
            marker[1] = course::CHAIN_BACK;
            set_dword(&mut marker, 4, at);
            set_dword(&mut marker, 0x0C, (first + i + 1) as u32);
            if i == 0 {
                marker[0x26] = 1;
            }
            if i == 4 || i + 1 == places.len() {
                marker[0x26] = 2;
            }
            image.faces.push(marker);
        }
        // The first ground quad is for the stage's forwards run only.
        image.faces[0][0x25] = 0x02;
        StageFiles {
            course: image.pack().file(),
            ..stage(number, kind, x0)
        }
    }

    #[test]
    fn a_rally_built_backwards_runs_the_stages_in_order_along_their_backwards_routes() {
        let files = [
            two_way_stage(41, 6, -1200),
            two_way_stage(42, 7, -1100),
            two_way_stage(43, 6, -1300),
        ];
        let forward = build_rally(&files, &info(), Direction::Forward, "", &flat(&files)).unwrap();
        let built = build_rally(&files, &info(), Direction::Backward, "", &flat(&files)).unwrap();
        let numbers: Vec<u32> = built.report.stages.iter().map(|s| s.number).collect();
        assert_eq!(numbers, [41, 42, 43]);
        assert_eq!(built.report.direction, Direction::Backward);
        // The same stages and roads, a road between each (the roads' lengths differ with the way
        // the stages meet).
        assert_eq!(built.report.roads.len(), forward.report.roads.len());
        assert_eq!(built.report.roads.len(), 2);
        assert_eq!(built.report.roads[0].from, 41);
        let image = CourseImage::parse(&built.course.file()).unwrap();
        let chain = image.chain().unwrap();
        assert_eq!(chain.len(), built.report.checkpoints);
        // The route starts where stage 41 ends (its last checkpoint, at x = -1200 + 8 * 299) and
        // runs back along it.
        let start = image.marker_place(chain[0]);
        assert_eq!(start[0], (-1200 + 8 * 299) * UNIT);
        let next = image.marker_place(chain[1]);
        assert!(next[0] < start[0]);
        // Each stage has its own timed places: the start line, the one split and the finish.
        let roles: Vec<Role> = built.report.timed.iter().map(|t| t.role).collect();
        assert_eq!(roles.iter().filter(|&&r| r == Role::Start).count(), 3);
        assert_eq!(roles.iter().filter(|&&r| r == Role::Finish).count(), 3);
        // The faces of the forwards run are for the other direction now.
        assert!(
            image
                .faces
                .iter()
                .any(|f| course::is_geometry(f) && f[0x25] & course::WAY_BITS == 0x04)
        );
        assert!(
            !image
                .faces
                .iter()
                .any(|f| course::is_geometry(f) && f[0x25] & course::WAY_BITS == 0x02)
        );
        // A forwards build is as it was: the first stage first.
        assert_eq!(forward.report.stages[0].number, 41);
    }

    #[test]
    fn the_directions_of_the_stage_sets() {
        assert_eq!(Direction::of_set(0), Direction::Forward);
        assert_eq!(Direction::of_set(1), Direction::Backward);
        assert_eq!(Direction::of_set(2), Direction::Forward);
        assert_eq!(Direction::Forward.number(), 0);
        assert_eq!(Direction::Backward.number(), 1);
    }

    #[test]
    fn only_the_last_stage_keeps_its_finish_call() {
        let called = |number, kind, x0| {
            let mut image = course::tests::straight(300, x0, 0);
            let chain = image.chain().unwrap();
            let finish = *chain
                .iter()
                .rev()
                .find(|&&f| image.faces[f][0x26] == 2)
                .expect("the straight route has a timed finish");
            image.faces[finish][0x28] = calls::FINISH_CALL;
            StageFiles {
                course: image.pack().file(),
                ..stage(number, kind, x0)
            }
        };
        let files = [
            called(41, 6, -1200),
            called(42, 7, -1100),
            called(43, 6, -1300),
        ];
        let built = build_rally(&files, &info(), Direction::Forward, "", &flat(&files)).unwrap();
        assert_eq!(built.report.finish_calls_dropped, 2);
        let image = CourseImage::parse(&built.course.file()).unwrap();
        let calls_left: Vec<usize> = image
            .chain()
            .unwrap()
            .into_iter()
            .filter(|&f| image.faces[f][0x28] == calls::FINISH_CALL)
            .collect();
        assert_eq!(calls_left.len(), 1);
        assert_eq!(image.faces[calls_left[0]][0x26], 2);
    }

    /// Three stages' files and the course info a rally of them is built from.
    pub(crate) fn sample_rally() -> (Vec<StageFiles>, Vec<u8>) {
        (
            vec![
                fenced_stage(41, 6, -1200),
                fenced_stage(42, 7, -1100),
                fenced_stage(43, 6, -1300),
            ],
            info(),
        )
    }

    /// Every object kind the files name reaching 2 m.
    pub(crate) fn flat(files: &[StageFiles]) -> ModelReaches {
        prefs::object_kinds(files)
            .into_iter()
            .map(|k| (k, 2.0))
            .collect()
    }

    /// A course info with a record for each of the stages' textures.
    fn info() -> Vec<u8> {
        let records: Vec<(u32, [u8; crate::game::KIND_RECORD])> = (41..=43)
            .map(|n| (0x1230 + n, blend::tests::rect(0, 0, 0x7FFF, 0x7FFF)))
            .collect();
        blend::tests::info(&records)
    }

    #[test]
    fn a_place_is_found_in_the_stages_own_files() {
        let files = [
            stage(41, 6, -1200),
            stage(42, 7, -1100),
            stage(43, 6, -1300),
        ];
        let built = build_rally(&files, &info(), Direction::Forward, "", &flat(&files)).unwrap();
        let locator = locate::Locator::new(&built).unwrap();
        // The end of stage 41: the faces there are its own, and the join is the one to stage 42.
        let end = locator.route_place(built.report.stages[0].last_checkpoint);
        let spot = locator.spot_at(end).unwrap();
        assert_eq!(spot.stages, [41, 42]);
        assert!(
            spot.metres[0].abs() < 1.0 && spot.metres[1] > 100.0,
            "{spot:?}"
        );
        let found = locator.near(end, 5);
        assert!(!found.is_empty());
        let image = CourseImage::parse(&files[0].course).unwrap();
        for f in found.iter().filter(|f| f.stage == 41) {
            // The number is the face's in the stage's file, and its type byte the file's.
            assert_eq!(image.faces[f.face as usize][1], f.kind);
        }
        let first = found.iter().find(|f| f.stage == 41).unwrap();
        let entry = locator.face_entry(first, false);
        assert!(
            entry.starts_with("[[join]]\nstages = [41, 42]\n[[join.cut]]\nstage = 41\nface = ")
        );
        // What it writes is a file the builder takes: the face is then cut.
        let again =
            build_rally(&files, &info(), Direction::Forward, &entry, &flat(&files)).unwrap();
        assert_ne!(again.course.file(), built.course.file());
        let run = locator.run_entry(&spot);
        assert!(
            run.contains("[[join.run]]\nstage = 41\n") && run.contains("from = 0.0\nto = 20.0\n"),
            "{run}"
        );
        assert!(joins::plan(&run, &[], &[], Direction::Forward).is_ok());
    }

    #[test]
    fn a_rally_is_built_as_one_route() {
        let files = [
            stage(41, 6, -1200),
            stage(42, 7, -1100),
            stage(43, 6, -1300),
        ];
        let built = build_rally(&files, &info(), Direction::Forward, "", &flat(&files)).unwrap();
        let report = &built.report;
        assert_eq!(report.stages.len(), 3);
        assert_eq!(report.roads.len(), 2);
        // The route: the stages' own checkpoints and the roads'.
        let road_checkpoints: usize = report.roads.iter().map(|r| r.checkpoints).sum();
        assert_eq!(report.checkpoints, 3 * 300 + road_checkpoints);
        // Reading the file back gives one chain of that length.
        let image = CourseImage::parse(&built.course.file()).unwrap();
        let chain = image.chain().unwrap();
        assert_eq!(chain.len(), report.checkpoints);
        // The route never doubles back on itself by more than a road's bend.
        for pair in chain.windows(2) {
            let (a, b) = (image.marker_place(pair[0]), image.marker_place(pair[1]));
            let d = maths::hypot(f64::from(b[0] - a[0]), f64::from(b[2] - a[2]))
                / f64::from(course::UNIT);
            assert!(d > 0.5 && d < 12.0, "{d}");
        }
        // The kinds of the stages are in the table (6 and 7), and each stage has its look.
        assert_eq!(report.merge.kinds, 2);
        assert_eq!(built.sections.len(), 3);
        for (n, section) in built.sections.iter().enumerate() {
            assert_eq!(dword(&section.prefs, 0x100 + 4 * 3), 0x1230 + 41 + n as u32);
        }
        // The one table has each stage's texture once, and the preferences the race loads hold it.
        for n in 0..3u32 {
            assert_eq!(
                built
                    .textures
                    .iter()
                    .filter(|t| t.number == 0x1230 + 41 + n)
                    .count(),
                1
            );
        }
        assert_eq!(report.textures, built.textures.len());
        for (t, entry) in built.textures.iter().enumerate() {
            assert_eq!(dword(&built.prefs, 0x100 + 4 * t), entry.number);
        }
        // The timed places: the first stage's mark, three starts and three finishes.
        assert_eq!(report.timed.len(), 7);
        assert_eq!(
            image
                .faces
                .iter()
                .filter(|f| is_marker(f, CHAIN) && f[0x26] != 0)
                .count(),
            7
        );
        assert_eq!(report.timed[0].role, Role::Mark);
        assert_eq!(report.timed.last().unwrap().role, Role::Finish);
    }

    #[test]
    fn the_roads_textures_are_the_stages_in_the_one_table_or_the_fades_own() {
        let files = [
            stage(41, 6, -1200),
            stage(42, 7, -1100),
            stage(43, 6, -1300),
        ];
        let built = build_rally(&files, &info(), Direction::Forward, "", &flat(&files)).unwrap();
        let image = CourseImage::parse(&built.course.file()).unwrap();
        // Every entry a face names is in the table, once, and is a stage's own texture or a
        // picture of the fade's sheets.
        let mut named = std::collections::BTreeSet::new();
        for face in image.faces.iter().filter(|f| course::is_geometry(f)) {
            for t in [course::texture_of(face), course::second_texture_of(face)] {
                if t != 0 {
                    named.insert(usize::from(t));
                }
            }
        }
        assert!(named.len() > 3);
        for &t in &named {
            let number = built.textures[t].number;
            assert!(
                (0x1230 + 41..=0x1230 + 43).contains(&number) || number >> 4 >= blend::SHEET_FIRST,
                "entry {t}: {number:#x}"
            );
        }
        let mut seen = std::collections::HashSet::new();
        for t in built.textures.iter().skip(1) {
            assert!(seen.insert(*t), "{t:?} twice");
        }
    }

    #[test]
    fn the_roads_textures_fade_through_sheets_the_info_has_records_for() {
        let files = [
            stage(41, 6, -1200),
            stage(42, 7, -1100),
            stage(43, 6, -1300),
        ];
        let built = build_rally(&files, &info(), Direction::Forward, "", &flat(&files)).unwrap();
        // The stages' textures differ, so each road fades them: eight sheets a road, each a picture
        // of the extra kinds, in the numbers past the texture info files'.
        assert_eq!(built.sheets.len(), 2 * blend::STEPS);
        for sheet in &built.sheets {
            assert!((blend::SHEET_FIRST..blend::SHEETS_END).contains(&sheet.picture));
            assert!(
                built
                    .extra_pictures
                    .iter()
                    .any(|e| e.picture == sheet.picture)
            );
        }
        assert_eq!(built.report.fade_sheets, built.sheets.len());
        for (number, record) in &built.info_records {
            assert!(built.sheets.iter().any(|s| s.picture == number >> 4));
            assert!(blend::Frame::of(record).is_ok());
        }
        // The road's faces name the fade's entries over its middle and the stages' own entries
        // (copies of them) before and after; the stages' own faces name entry 3.
        let image = CourseImage::parse(&built.course.file()).unwrap();
        let faded = |t: u16| built.textures[usize::from(t)].number >> 4 >= blend::SHEET_FIRST;
        let faces = image.faces.iter().filter(|f| course::is_geometry(f));
        let faded_faces = faces.filter(|f| faded(course::texture_of(f))).count();
        assert!(faded_faces > 0);
        let stage_faces = image
            .faces
            .iter()
            .filter(|f| {
                course::is_geometry(f)
                    && (0x1230 + 41..=0x1230 + 43)
                        .contains(&built.textures[usize::from(course::texture_of(f))].number)
            })
            .count();
        assert!(stage_faces > 0);
    }

    #[test]
    fn every_timed_place_keeps_its_check_byte_and_is_in_order() {
        let mut image = course::tests::straight(300, 0, 0);
        let chain = image.chain().unwrap();
        for (n, &c) in chain.iter().enumerate() {
            if n % 10 == 4 && n > 2 {
                image.faces[c][0x26] = 2;
            }
        }
        let range = 0..chain.len();
        let timed = timed_places(&image, &chain, &[(41, range)]).unwrap();
        // Every flagged face is a place: the last timed one is the finish, the first the start
        // line (or the start mark before it) and the ones between splits.
        let flagged = chain.iter().filter(|&&c| image.faces[c][0x26] != 0).count();
        assert_eq!(timed.len(), flagged);
        assert_eq!(timed.last().unwrap().role, Role::Finish);
        assert_eq!(timed.iter().filter(|t| t.role == Role::Start).count(), 1);
        assert!(timed.len() > 29);
        assert!(timed.windows(2).all(|w| w[0].checkpoint < w[1].checkpoint));
        for t in &timed {
            assert_ne!(image.faces[chain[t.checkpoint]][0x26], 0);
        }
    }

    #[test]
    fn a_mark_inside_the_route_is_no_timed_place() {
        let mut image = course::tests::straight(300, 0, 0);
        let chain = image.chain().unwrap();
        let (first, last) = (chain[0], chain[chain.len() - 1]);
        // The start mark stays; an end mark of a stage that a road leads on from does not.
        let end_mark = chain[chain.len() / 2];
        image.faces[end_mark][0x26] = 1;
        image.faces[last][0x26] = 1;
        let cleared = clear_inner_marks(&mut image, &chain);
        assert_eq!(cleared, 1);
        assert_eq!(image.faces[end_mark][0x26], 0);
        assert_eq!(image.faces[first][0x26], 1);
        assert_eq!(image.faces[last][0x26], 1);
        // A second pass finds nothing more.
        assert_eq!(clear_inner_marks(&mut image, &chain), 0);
    }

    #[test]
    fn a_route_with_more_places_than_the_engine_times_is_refused() {
        let mut image = course::tests::straight(2000, 0, 0);
        let chain = image.chain().unwrap();
        for (n, &c) in chain.iter().enumerate() {
            if n % 4 == 0 && n > 2 {
                image.faces[c][0x26] = 2;
            }
        }
        let range = 0..chain.len();
        assert!(timed_places(&image, &chain, &[(41, range)]).is_err());
    }

    #[test]
    fn a_rally_needs_two_stages() {
        assert!(
            build_rally(
                &[stage(41, 6, -1200)],
                &info(),
                Direction::Forward,
                "",
                &ModelReaches::new()
            )
            .is_err()
        );
    }
}

/// A check on the real stages, for hand runs. `RC2K_JOINED_STAGES` names a folder with the
/// unpacked courses `cdat_41.bin` .. , `RC2K_JOINED_GAME` the game's folder (its `files`), and
/// `RC2K_JOINED_RALLY` the rally's tens digit (4, Wales, when it is not set). The rally is built
/// forwards and backwards; where `RC2K_JOINED_REFERENCE` names a folder (with `fwd` and `back`
/// inside, and the `joins.toml` they were built with: the files branch `connected`'s builder wrote
/// for the same stages) each course is
/// compared with the reference: the same points, cells and faces but for the faces' texture
/// numbers, which name the one table here and a stage's own table there.
#[cfg(test)]
mod real {
    use super::*;
    use crate::game::{INFO_SIZE, PREFS_SIZE, TEXTURE_INFO_A, TEXTURE_INFO_B};

    fn read(path: String) -> Vec<u8> {
        std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
    }

    /// The course info as the game lays it from the texture info files.
    fn course_info(game: &str) -> Vec<u8> {
        let mut info = vec![0u8; INFO_SIZE];
        for (part, name) in [(TEXTURE_INFO_A, "a"), (TEXTURE_INFO_B, "b")] {
            let file = read(format!("{game}/files/{name}/TEXTINFO"));
            let n = file.len().min(part.1);
            info[part.0..part.0 + n].copy_from_slice(&file[..n]);
        }
        // The finish the game gives the info (the quirks of its data files): three line feeds,
        // then a block copied up.
        info[0x5_BD21..0x5_BD24].fill(0x0A);
        info.copy_within(0x17_E800..0x17_E800 + 0x800, 0x17_F000);
        info
    }

    /// How far each kind's model reaches, read from the game's object files.
    fn reaches(game: &str, files: &[StageFiles]) -> ModelReaches {
        prefs::object_kinds(files)
            .into_iter()
            .filter_map(|kind| {
                let folder = match kind {
                    0..0x190 => "a",
                    _ => "b",
                };
                let name: String = [kind / 1000, kind % 1000 / 100, kind % 100 / 10, kind % 10]
                    .map(|d| char::from(b'0' + d as u8))
                    .iter()
                    .collect();
                let file = std::fs::read(format!("{game}/files/{folder}/OBJ{name}.RO3")).ok()?;
                Some((kind, roadside::model_reach(&file).ok()?))
            })
            .collect()
    }

    /// FNV-1a over a face's bytes, the texture bytes of a geometry face left out.
    fn untextured_hash(faces: &[course::FaceBytes]) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for face in faces {
            let mut face = *face;
            if course::is_geometry(&face) {
                face[1] = 0;
                face[0x21] = 0;
                face[course::HIGH_TEXTURES_AT] = 0;
            }
            for b in face {
                hash = (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
            }
        }
        hash
    }

    fn built_course(
        game: &str,
        stages: &str,
        rally: u32,
        direction: Direction,
        joins: &str,
    ) -> (Built, Vec<StageFiles>) {
        let files: Vec<StageFiles> = (rally * 10 + 1..=rally * 10 + 6)
            .map(|n| StageFiles {
                number: n,
                course: read(format!("{stages}/cdat_{n}.bin")),
                map: read(format!("{game}/files/maps/MAP{n}.SQ")),
                prefs: {
                    let mut p = read(format!("{game}/files/levels/LEVEL{n}/LOCALDAT"));
                    p.resize(PREFS_SIZE, 0);
                    p
                },
            })
            .collect();
        let started = std::time::Instant::now();
        let built = build_rally(
            &files,
            &course_info(game),
            direction,
            joins,
            &reaches(game, &files),
        )
        .unwrap();
        eprintln!("built in {:?}", started.elapsed());
        (built, files)
    }

    /// The reference's numbers of the textures a face can name by a byte: one table in each bank.
    fn reference_numbers(dir: &str) -> Vec<Vec<u32>> {
        (0..6)
            .map(|k| {
                let bank = read(format!("{dir}/bank{k}.bin"));
                (0..prefs::TEXTURES)
                    .map(|t| dword(&bank, prefs::TEXTURES_AT + 4 * t))
                    .collect()
            })
            .collect()
    }

    #[test]
    #[ignore = "reads the game's files"]
    fn a_rally_is_built_from_the_real_files_as_branch_connected_builds_it() {
        let (Ok(stages), Ok(game)) = (
            std::env::var("RC2K_JOINED_STAGES"),
            std::env::var("RC2K_JOINED_GAME"),
        ) else {
            return;
        };
        let rally: u32 = std::env::var("RC2K_JOINED_RALLY")
            .map_or(4, |v| v.parse().expect("RC2K_JOINED_RALLY: a tens digit"));
        let reference = std::env::var("RC2K_JOINED_REFERENCE").ok();
        // The joins the reference was built with, where it has them.
        let joins = reference
            .as_ref()
            .and_then(|r| std::fs::read_to_string(format!("{r}/joins.toml")).ok())
            .unwrap_or_else(|| joins::NO_JOINS.to_owned());
        for (direction, name) in [(Direction::Forward, "fwd"), (Direction::Backward, "back")] {
            let (built, _) = built_course(&game, &stages, rally, direction, &joins);
            for line in built.report.lines() {
                eprintln!("{name}: {line}");
            }
            eprintln!(
                "{name}: {} textures in the one table (the most is {})",
                built.textures.len(),
                course::MOST_TEXTURES
            );
            let Some(dir) = reference.as_deref().map(|r| format!("{r}/{name}")) else {
                continue;
            };
            let ours = CourseImage::parse(&built.course.file()).unwrap();
            let theirs = CourseImage::parse(&read(format!("{dir}/cdat.bin"))).unwrap();
            assert_eq!(ours.faces.len(), theirs.faces.len(), "{name}: faces");
            assert_eq!(ours.points, theirs.points, "{name}: points");
            assert_eq!(
                ours.chain().unwrap(),
                theirs.chain().unwrap(),
                "{name}: route"
            );
            assert_eq!(
                untextured_hash(&ours.faces),
                untextured_hash(&theirs.faces),
                "{name}: faces but for their textures"
            );
            assert_eq!(
                built.course.records,
                CourseImage::parse(&read(format!("{dir}/cdat.bin")))
                    .unwrap()
                    .pack()
                    .records,
                "{name}: cells"
            );
            // A face's texture is the same picture: the number the one table gives it is the one
            // the face's byte gives in a bank of the reference (the road's faces read alike in
            // both banks they are in, a stage's in its own).
            let numbers = reference_numbers(&dir);
            let mut bad = 0;
            for (a, b) in ours.faces.iter().zip(&theirs.faces) {
                if !course::is_geometry(a) {
                    continue;
                }
                for (id, byte) in [
                    (course::texture_of(a), b[1]),
                    (course::second_texture_of(a), b[0x21]),
                ] {
                    let number = built.textures[usize::from(id)].number;
                    if (byte == 0) != (id == 0)
                        || (byte != 0 && !numbers.iter().any(|t| t[usize::from(byte)] == number))
                    {
                        bad += 1;
                    }
                }
            }
            assert_eq!(bad, 0, "{name}: textures that are another picture");
            // A stage's own face has exactly the picture its stage's table gave it.
            let (mut stage_faces, mut kept) = (0, 0);
            for (n, a) in ours.faces.iter().enumerate() {
                let Some(origin) =
                    built.course.origins[n].filter(|o| o.stage != course::MADE_STAGE)
                else {
                    continue;
                };
                if !course::is_geometry(a) {
                    continue;
                }
                stage_faces += 1;
                let bank = &numbers[(origin.stage - rally * 10 - 1) as usize];
                let own = built.textures[usize::from(course::texture_of(a))].number;
                if own == bank[usize::from(origin.kind)] {
                    kept += 1;
                }
            }
            eprintln!("{name}: {kept} of {stage_faces} stage faces keep their picture");
            assert_eq!(
                kept, stage_faces,
                "{name}: stage faces with another picture"
            );
            // The preferences are the reference's but for the texture table.
            let table = |mut p: Vec<u8>| {
                for (from, to) in [
                    (prefs::TEXTURES_AT, prefs::TEXTURES_AT + 4 * prefs::TEXTURES),
                    (
                        prefs::FRAMES_AT,
                        prefs::FRAMES_AT + prefs::FRAMES * prefs::TEXTURES,
                    ),
                    (prefs::SPEEDS_AT, prefs::SPEEDS_AT + prefs::TEXTURES),
                    (prefs::TINTS_AT, prefs::TINTS_AT + 4 * prefs::TEXTURES),
                ] {
                    p[from..to].fill(0);
                }
                p
            };
            assert!(
                table(built.prefs.clone()) == table(read(format!("{dir}/localdat.bin"))),
                "{name}: preferences"
            );
        }
    }
}
