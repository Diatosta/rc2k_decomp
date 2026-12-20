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

pub mod build_preview;
pub mod calls;
pub mod closure;
pub mod course_joins;
pub mod doc_entries;
pub mod editor_mode;
pub mod entries;
pub mod face_runs;
pub mod floating;
pub mod game;
pub mod ground_under;
pub mod join_doc;
pub mod join_edit;
pub mod join_frame;
pub mod joins;
pub mod lamp_fade;
pub mod land_pictures;
pub mod laying;
pub mod layout;
pub mod over_stage;
pub mod prefs;
pub mod program;
pub mod put_objects;
pub mod rally_map;
pub mod road;
pub mod road_map;
pub mod sculpt_edit;
pub mod set_down;
pub mod stage_move;
pub mod stage_names;

pub(crate) use rc2k_roadkit::RoadPoint;
pub(crate) use rc2k_roadkit::maths;
pub use rc2k_roadkit::{
    BuildError, barrier_line, bow_tie, camera, course, cut, foot, inspect, land, map_raster,
    outland, portable, profile, resample, roadside, seam, shade, sides, stage_map, stitch, strip,
    twins, wall_ends,
};

use course::{CHAIN, CourseImage, Packed, UNIT, dword, set_dword};
use layout::{Placement, Shape};
use profile::{End, Profile, Style};
use std::collections::HashMap;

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
/// A stage's ground within this many metres behind its joined end's line is its own, whatever of
/// the builder's lies under it (`over_stage::drop_slabs`): the builder's land runs a row past
/// the line, under the stage's.
const OWN_BEHIND_LINE: f64 = 16.0;
/// How far into the stages at a built road's two ends (metres) the line of walls beside it is
/// looked at for gaps (`barrier_line::close`): a road's wall may begin off the stage's barrier.
const LINE_MARGIN: f64 = 16.0;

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
    /// A mod stage's pace notes file, placed on its routes before it is joined
    /// (`calls::put_pace_file`); none for a stage whose course's own calls are said.
    pub pace_notes: Option<calls::PaceText>,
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
    /// The faces of the road's texture fades (over its middle and at its two ends) that could not
    /// show both pictures and change at once from one to the other (`road::FadeMiss`).
    pub fade_misses: Vec<road::FadeMiss>,
    /// The ground faces in the road's texture fades, those that could not show both included.
    pub fade_faces: usize,
}

/// What building a rally made.
#[derive(Clone, Debug, Default)]
pub struct Report {
    /// The way the rally was built: the first stage's (the way of all, for a rally whose stages
    /// all go one way).
    pub direction: Direction,
    /// The way each stage was driven.
    pub ways: Vec<Direction>,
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
    /// (`calls::drop_finish_call`; every one of their routes).
    pub finish_calls_dropped: usize,
    /// The co-driver's calls along the drive (`calls`).
    pub calls: CallsReport,
    /// The marks of the stages that are no place the route times: the engine times every flagged
    /// checkpoint but the first and the last, so a mark inside the route (a stage's own end
    /// mark, after its finish line) is cleared (`clear_inner_marks`).
    pub marks_cleared: usize,
    /// The faces of the roads' land and walls that have one of their stages' other pictures
    /// (`road::Swap`), of those that drew one.
    pub swapped_faces: usize,
    /// Why the rally has no map of its own, when its stages have maps that cannot be joined.
    pub map_refused: Option<String>,
    /// The faces of the land beyond the roads' walls whose pictures repeat at the size of the
    /// stages' land, and those that kept their picture stretched over the face
    /// (`land_pictures`).
    pub land_repeated: usize,
    pub land_kept: usize,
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
    /// The gaps between one wall's end and the next that a car could drive through, closed with
    /// the builder's wall laid across (`barrier_line::close`).
    pub wall_gaps: usize,
    /// The upright faces laid between a stage's land at a joined line and the builder's land
    /// there (`seam::close`), and the builder's points behind a line laid into the stage's land
    /// (`seam::sink_behind`).
    pub seam_skirts: usize,
    pub seam_sunk: usize,
    /// The faces of land laid on beyond the open edges of the stages' land near the joined
    /// lines (`outland::extend`).
    pub land_laid_on: usize,
    /// The stages' objects beyond the joined ends moved up or down onto the land that lies
    /// under them now (`set_down::set_down`).
    pub objects_set_down: usize,
    /// The land corners at the feet of tree walls darkened as the stages' are, and those left for
    /// want of any dark foot in the course to read the dark from (`shade::shade_feet`).
    pub foot_shade: shade::Shaded,
    /// The builder's faces given the lamp light of a stage's lamp-lit end (`lamp_fade::carry`).
    pub lamp_lit: usize,
    /// The edits that did not apply and were left out, as lines for the report (the line of the
    /// edit in the joins text and the reason), and how the others found their faces.
    pub edit_notes: Vec<String>,
}

/// Whether the roads between the stages have calls of their own (the joins file's `road_calls`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RoadCallsChoice {
    /// The calls the road kit's finder suggests from each road's shape (`calls::road_calls`).
    #[default]
    Shape,
    /// None: the co-driver is silent from a stage's finish to the next stage's start.
    None,
}

/// What the builder did with the co-driver's calls.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CallsReport {
    /// The stages of mods whose pace notes files were placed: the stage's number, and the notes
    /// placed in each direction the file lists.
    pub files: Vec<(u32, Vec<(rc2k_roadkit::pace_file::Direction, usize)>)>,
    /// The codes cleared from the stages' start lines and the checkpoints after them
    /// (`calls::clear_before_walk`).
    pub cleared: usize,
    /// The notes of stages a road leads on from that ended beyond the finish line, ended where
    /// the road begins (`calls::end_open_note`).
    pub ended_at_finish: usize,
    /// The notes of the stages along the joined route.
    pub stage_notes: usize,
    /// The roads' calls, a road's each (empty when `choice` is `None`).
    pub roads: Vec<calls::RoadCalls>,
    pub choice: RoadCallsChoice,
    /// The notes along the whole route, and the bytes of the game's text they can take.
    pub total: calls::Count,
}

impl CallsReport {
    /// The report's lines of the calls.
    pub fn lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (stage, placed) in &self.files {
            let each: Vec<String> = placed
                .iter()
                .map(|(direction, n)| format!("{n} {}", direction.key()))
                .collect();
            out.push(format!(
                "  stage {stage}: its pace notes file placed ({} notes)",
                each.join(", ")
            ));
        }
        if self.cleared > 0 {
            out.push(format!(
                "  {} codes cleared from the stages' start lines and the checkpoints after them (a stage's own calls begin two checkpoints after its start line)",
                self.cleared
            ));
        }
        if self.ended_at_finish > 0 {
            out.push(format!(
                "  {} notes of stages that ended after the finish line ended where the road begins",
                self.ended_at_finish
            ));
        }
        let laid: usize = self.roads.iter().map(|r| r.laid.len()).sum();
        out.push(format!(
            "  co-driver: {} notes along the route ({} of the stages', {laid} on the roads), {} bytes of words at most; the game's tables hold {} notes and {} bytes",
            self.total.notes,
            self.stage_notes,
            self.total.text,
            rc2k_roadkit::pace_file::MOST_NOTES,
            rc2k_roadkit::pace_file::TEXT_ROOM
        ));
        match self.choice {
            RoadCallsChoice::None => out.push(
                "  the roads have no calls of their own (`road_calls = \"none\"` in the joins file)".to_owned(),
            ),
            RoadCallsChoice::Shape => {
                for (n, road) in self.roads.iter().enumerate() {
                    out.push(format!(
                        "  road {}: {} calls from its shape, {} left out",
                        n + 1,
                        road.laid.len(),
                        road.left_out.len()
                    ));
                    out.extend(road.laid.iter().map(|l| format!("    {l}")));
                    out.extend(road.left_out.iter().map(|l| format!("    left out: {l}")));
                }
            }
        }
        out
    }
}

impl Report {
    /// The report in lines, for the log.
    pub fn lines(&self) -> Vec<String> {
        let mut out = vec![format!(
            "connected rally ({}): {} stages, {} roads, {} checkpoints, {} faces, {} points, {} cells",
            if self.ways.iter().all(|&w| w == Direction::Forward) {
                "forwards"
            } else if self.ways.iter().all(|&w| w == Direction::Backward) {
                "each stage backwards"
            } else {
                "each stage in its own way"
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
        // The edits' line is the third (a second phase's build puts its own count there).
        if self.edits > 0 {
            out.push(format!(
                "  {} edits of faces from the joins file applied to the finished course",
                self.edits
            ));
        }
        out.extend(self.edit_notes.iter().map(|n| format!("    {n}")));
        out.extend(self.calls.lines());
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
        if self.wall_gaps > 0 {
            out.push(format!(
                "  {} gaps between a wall's end and the next closed with the wall laid across",
                self.wall_gaps
            ));
        }
        if self.seam_skirts > 0 || self.seam_sunk > 0 {
            out.push(format!(
                "  {} upright faces between the stages' land at their lines and the roads' land, {} points of the roads' land behind a line laid into the stage's",
                self.seam_skirts, self.seam_sunk
            ));
        }
        if self.land_laid_on > 0 {
            out.push(format!(
                "  {} faces of land laid on beyond the edges of the stages' land near their lines",
                self.land_laid_on
            ));
        }
        if self.objects_set_down > 0 {
            out.push(format!(
                "  {} objects of the stages' beyond their joined ends set down on the land there",
                self.objects_set_down
            ));
        }
        if self.foot_shade.corners > 0 || self.foot_shade.unmeasured > 0 {
            out.push(format!(
                "  {} land corners at tree walls' feet darkened as the stages' are ({} left: the course has no shade at its feet to read), {} faces cut along them",
                self.foot_shade.corners, self.foot_shade.unmeasured, self.foot_shade.split_faces
            ));
        }
        if self.lamp_lit > 0 {
            out.push(format!(
                "  {} faces at lamp-lit ends of stages given the stages' lamp light, fading along the roads",
                self.lamp_lit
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
        let used: Vec<String> = self
            .merge
            .textures_used
            .iter()
            .map(|(stage, n)| format!("{stage}: {n}"))
            .collect();
        out.push(format!(
            "  land beyond the walls: {} faces repeat their pictures at the stages' size, {} keep theirs",
            self.land_repeated, self.land_kept
        ));
        out.push(format!(
            "  texture entries used by each stage's faces: {} ({} textures in the one table)",
            used.join(", "),
            self.textures
        ));
        for r in &self.roads {
            out.push(format!(
                "  road {} to {}: {} texture entries, textures fading over {:.0} m (the ground's also up to {:.0} m from each join), {} of {} faces in the fades could not show both pictures",
                r.from,
                r.to,
                r.entries,
                road::FADE_LENGTH,
                road::END_FADE_LENGTH,
                r.fade_misses.len(),
                r.fade_faces
            ));
            // Why, by the part of the fade the faces are in.
            let mut why: std::collections::BTreeMap<(bool, &str), usize> = Default::default();
            for miss in &r.fade_misses {
                *why.entry((!miss.middle, miss.why.words())).or_default() += 1;
            }
            for ((end, words), n) in why {
                out.push(format!(
                    "    {n} faces {} that change at once: {words}",
                    if end {
                        "at the road's ends"
                    } else {
                        "over its middle"
                    }
                ));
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
            "  replay cameras: {} laid along the roads, {} of the stages' taken away, {} checkpoints left without one that sees them",
            cameras.added, cameras.removed, cameras.unseen
        ));
        out.push(format!("  timed places: {}", self.timed.len()));
        out
    }
}

/// One stage's look: its own preferences (the light, the fog, the sky, the lamps: the game
/// mixes them along the route as the course's sections) and the slot its sky's object is in.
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
    /// The own records of table entries past the first 256 (the entry and its record): pictures laid
    /// another way by entries of the document.
    pub texture_records: Vec<(u32, Box<[u8; join_edit::RECORD_BYTES]>)>,
    /// The stages' looks, a stage's each, in order.
    pub sections: Vec<Section>,
    /// Each stage's first and last checkpoint along the route (the sections the game mixes the looks between).
    pub stage_ranges: Vec<(u32, u32)>,
    /// The kinds of the object slots beyond the stage table's: (slot, kind).
    pub extra_slots: Vec<(u32, u32)>,
    /// The pictures loaded beyond the first stage's lists, kinds `prefs::EXTRA_FIRST_KIND` on.
    pub extra_pictures: Vec<prefs::ExtraPicture>,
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

/// Takes from each stage what the roads between the stages run through: its objects standing
/// where its route is outside its timed part (before its start line, after its finish line) or
/// where a road overlaps it, the fences and gates that close its route at a joined end
/// (`closure`), and its ground and scenery beyond the end of its route (and behind
/// its start), which the road's own would lie over. The routes are found again after.
/// What `clear_for_roads` leaves for the steps after the roads are laid.
struct Cleared {
    /// The stages' walls that stay beyond the joined ends (their stage's number and face).
    standing_beyond: std::collections::HashSet<(u32, u32)>,
    /// The joined ends' lines: each route's end and its point a few checkpoints in.
    lines: Vec<(profile::RoutePoint, profile::RoutePoint)>,
    /// The stages' objects beyond the joined ends that stood on their stage's land there
    /// (`set_down::standing`).
    stood: Vec<set_down::Stood>,
}

fn clear_for_roads(
    images: &mut [CourseImage],
    chains: &mut [Vec<usize>],
    bulky: &std::collections::HashSet<u8>,
    by_hand: &joins::Plan,
    furniture: &std::collections::HashSet<u8>,
    reaches: &Reaches,
) -> Result<Cleared, BuildError> {
    let mut gone: Vec<Vec<bool>> = images.iter().map(|i| vec![false; i.faces.len()]).collect();
    // The roads' whole lines, for the bulky objects' wider reach.
    let mut wide: Vec<(usize, Vec<(f64, f64)>)> = Vec::new();
    // The roads' lines beyond the overlap, with the ground half width at each point.
    let mut in_road: Vec<(usize, Vec<RoadPoint>)> = Vec::new();
    // The joined ends of the stages: the route's end and a point a few checkpoints in.
    let mut clips: Vec<(usize, profile::RoutePoint, profile::RoutePoint)> = Vec::new();
    // The stages' objects beyond those ends, with their heights over the land they stand on.
    let mut stood: Vec<set_down::Stood> = Vec::new();
    for i in 0..images.len() {
        let flagged: Vec<usize> = (0..chains[i].len())
            .filter(|&k| images[i].faces[chains[i][k]][0x26] == 2)
            .collect();
        let route = profile::route(&images[i], &chains[i]);
        // What the road drives through where it overlaps the stage (the stage's own route
        // outside its lines was taken out with what stood along it).
        let mut cleared: Vec<(usize, Vec<(f64, f64)>)> = Vec::new();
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
            cut::beyond(&images[i - 1], end, behind, to, &mut gone[i - 1]);
            stood.extend(set_down::standing(&images[i - 1], end, behind, to));
            clips.push((i - 1, *end, *behind));
            let to = cut::reach(&images[i], &route, &route[0], &route[8]);
            cut::beyond(&images[i], &route[0], &route[8], to, &mut gone[i]);
            stood.extend(set_down::standing(&images[i], &route[0], &route[8], to));
            clips.push((i, route[0], route[8]));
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
    for (stage, end, inward) in &clips {
        cut::clip_across(&mut images[*stage], end, inward);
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
    for (stage, end, inward) in &clips {
        for n in cut::standing_beyond(&images[*stage], end, inward) {
            if let Some(origin) = images[*stage].origin.get(n).copied().flatten() {
                beyond.insert((origin.stage, origin.face));
            }
        }
    }
    Ok(Cleared {
        standing_beyond: beyond,
        lines: clips
            .iter()
            .map(|(_, end, inward)| (*end, *inward))
            .collect(),
        stood,
    })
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

/// The checkpoints of a stage's route that a joined course keeps: from its start line where a
/// road leads to it (`joined_start`), to its finish line where one leads on (`joined_finish`);
/// the first and the last of its timed lines. A stage with fewer than two timed lines is kept
/// whole.
fn timed_part(
    image: &CourseImage,
    chain: &[usize],
    joined_start: bool,
    joined_finish: bool,
) -> std::ops::Range<usize> {
    let mut timed = (0..chain.len()).filter(|&k| image.faces[chain[k]][0x26] == course::TIMED_LINE);
    let (Some(first), Some(last)) = (timed.next(), timed.next_back()) else {
        return 0..chain.len();
    };
    let from = if joined_start { first } else { 0 };
    let to = if joined_finish { last + 1 } else { chain.len() };
    from..to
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
/// hold is refused. `kinds` holds the game's records of the texture kinds: the land beyond the
/// roads' walls repeats its pictures at the size the stages' land has (`land_pictures`).
pub fn build_rally(
    files: &[StageFiles],
    direction: Direction,
    joins: &str,
    model_reaches: &ModelReaches,
    kinds: &land_pictures::KindRecords,
) -> Result<Built, BuildError> {
    let ways = vec![direction; files.len()];
    build_course(files, &ways, joins, model_reaches, kinds)
}

/// Where a texture kind's record holds the surface kinds of its picture's four quarters.
const SURFACES_AT: usize = 0x20;

/// The surfaces of the pictures of a stage's texture table `bank` (its preferences), from the
/// game's records of the texture kinds.
fn stage_surfaces(bank: &[u8], kinds: &land_pictures::KindRecords) -> strip::Surfaces {
    strip::Surfaces::new(
        (0..prefs::TEXTURES)
            .map(|entry| {
                let number = dword(bank, prefs::TEXTURES_AT + 4 * entry);
                let record = kinds.record(number)?;
                Some(std::array::from_fn(|k| record[SURFACES_AT + k]))
            })
            .collect(),
    )
}

/// Builds a course of stages each driven its own way (`ways`, one for each of `files`; a stage
/// that is driven backwards is turned as `build_rally` turns them all), and that may hold a stage
/// more than once: each occurrence has files of its own, its number (`StageFiles::number`) a tag
/// of its own (`course_joins::tags_of`), and the stage's own number that the tag stands for
/// (`course_joins::identity_of`) is what the joins file names. A join that occurs again (the same
/// two stages and ends) is laid as a copy of the first (`layout`), and what the joins file says of
/// it is done at each place it occurs.
pub fn build_course(
    files: &[StageFiles],
    ways: &[Direction],
    joins: &str,
    model_reaches: &ModelReaches,
    kinds: &land_pictures::KindRecords,
) -> Result<Built, BuildError> {
    if files.len() < 2 {
        return Err(BuildError::new("a rally of fewer than two stages"));
    }
    if ways.len() != files.len() {
        return Err(BuildError::new("a way for each stage"));
    }
    let direction = ways[0];
    let mut images = files
        .iter()
        .map(|f| {
            let mut image = CourseImage::parse(&f.course)?;
            image.tag_origin(f.number);
            Ok(image)
        })
        .collect::<Result<Vec<_>, BuildError>>()?;
    // A mod stage's pace notes file gives its routes their calls, as it does the stage alone.
    let mut pace_files = Vec::new();
    for (image, f) in images.iter_mut().zip(files) {
        if let Some(pace) = &f.pace_notes {
            pace_files.push((f.number, calls::put_pace_file(image, pace)?));
        }
    }
    for (image, &way) in images.iter_mut().zip(ways) {
        if way == Direction::Backward {
            image.reverse_direction();
        }
    }
    let prefs: Vec<Vec<u8>> = files.iter().map(|f| f.prefs.clone()).collect();
    let numbers: Vec<u32> = files.iter().map(|f| f.number).collect();
    let mut plan = prefs::plan(&mut images, &prefs, &numbers)?;
    let chains = images
        .iter()
        .zip(&numbers)
        .map(|(image, number)| {
            image
                .chain()
                .map_err(|e| BuildError::new(format!("stage {number}: {e}")))
        })
        .collect::<Result<Vec<_>, _>>()?;
    // A stage is what lies between its start line and its finish line: where a road joins it,
    // its route begins or ends at that line, and what it has beyond is the road's to make.
    let mut chains = chains;
    for (i, (image, chain)) in images.iter_mut().zip(&mut chains).enumerate() {
        let (joined_start, joined_finish) = (i > 0, i + 1 < files.len());
        let kept = timed_part(image, chain, joined_start, joined_finish);
        if kept == (0..chain.len()) {
            continue;
        }
        // What stands along the route left out (its lead-in, its run-out) goes with it.
        let left_out = image.cut_route(chain, kept);
        let standing: std::collections::HashSet<usize> =
            profile::objects_near(image, &left_out, ROUTE_CLEAR)
                .into_iter()
                .collect();
        image.retain_faces(|n, _| !standing.contains(&n));
        *chain = image
            .chain()
            .map_err(|e| BuildError::new(format!("stage {}: {e}", numbers[i])))?;
    }
    let shapes = images
        .iter()
        .zip(&chains)
        .zip(&numbers)
        .map(|((i, c), number)| {
            Shape::of(i, c).map_err(|e| BuildError::new(format!("stage {number}: {e}")))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let ids: Vec<u32> = numbers
        .iter()
        .map(|&n| course_joins::identity_of(n))
        .collect();
    let join_ids = course_joins::joins_of(&ids, ways);
    let copy_of = course_joins::first_of_each(&join_ids);
    let placements = layout::place_stages(&shapes, &copy_of)?;
    let mut report = Report {
        direction,
        ways: ways.to_vec(),
        merge: plan.report.clone(),
        ..Report::default()
    };
    let mut entries = entries::Planner::new(&prefs, plan.used.clone());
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
    let bulky = plan.slots_of(roadside::is_bulky_kind);
    let by_hand = joins::plan(
        joins,
        &images,
        &joins::Course {
            tags: numbers.clone(),
            ways: ways.to_vec(),
            shifts: layout::shifts_of(&placements, &copy_of),
        },
    )?;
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
    let cleared = clear_for_roads(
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
    // Each stage's pictures' surfaces, as the game's records give them: what tells its road from
    // its land.
    let surfaces: Vec<strip::Surfaces> = prefs
        .iter()
        .map(|bank| stage_surfaces(bank, kinds))
        .collect();
    let measured = |end: End| -> Vec<Profile> {
        images
            .iter()
            .zip(&chains)
            .zip(&surfaces)
            .map(|((image, chain), surfaces)| {
                let mut profile = profile::measure(image, chain, end, &furniture);
                profile.strip = strip::measure(image, chain, end, surfaces);
                // A see-through wall of trees has the stage's dense layer behind it wherever the
                // strip's rows gave it no wall behind.
                if let Some(dense) = &profile.dense {
                    let layer: Vec<strip::Tier> = std::iter::once((dense.style, dense.height))
                        .chain(dense.crown.iter().copied())
                        .map(|(style, height)| strip::Tier { height, style })
                        .collect();
                    profile
                        .strip
                        .back_see_through(&layer, profile::FENCE_HEIGHT);
                }
                road::settle_barriers(&mut profile);
                profile
            })
            .collect()
    };
    let (starts, finishes) = (measured(End::Start), measured(End::Finish));
    // The one course: the first stage, then each road and stage.
    let mut combined = images[0].clone();
    // Whose faces each part of the course is, for the one table of textures: a stage's faces name
    // entries of its own table, a road's those that both of its stages' tables hold alike.
    let mut owners = vec![entries::Owner {
        bank: 0,
        faces: 0..combined.faces.len(),
    }];
    let mut whole: Vec<usize> = chains[0].clone();
    let mut far_land: Vec<usize> = Vec::new();
    let mut stage_walls: Vec<[[f64; 2]; 2]> = Vec::new();
    let mut ranges: Vec<(u32, std::ops::Range<usize>)> = vec![(numbers[0], 0..whole.len())];
    // Each road's places in the plan for its map: its stage's last checkpoint, its own, the next
    // stage's first.
    let mut road_inputs: Vec<rally_map::RoadInput> = Vec::new();
    let mut swaps_pending: Vec<(usize, Vec<road::Swap>)> = Vec::new();
    // Each road's two ends, where a stage's lamp light may go on onto the road (`lamp_fade`).
    let mut lamp_ends: Vec<lamp_fade::End> = Vec::new();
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
        // The next stage's route goes on the one chain: a start mark of its own (a stage kept
        // whole) is cleared.
        let mut next = images[i].clone();
        let start = chains[i][0];
        if next.faces[start][0x26] == course::START_MARK {
            next.faces[start][0x26] = 0;
        }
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
        // The textures fade over the road's middle, the first stage's own into the second's, and
        // the ground's at each end of the road fades from the stage's own pictures at the join
        // into the road's: the pictures are the profiles' (the road's entries both banks hold), the
        // fade's a second picture laid over a face's own with opacity along the road
        // (`road::generate`).
        let end_fade = |end, from: &Profile| road::EndFade {
            end,
            first: from.rim,
            last: from.styles().map(<Option<&Style>>::copied),
            cycle: from.rim_cycle.clone(),
            edge_cycle: from.edge_cycle.clone(),
        };
        let ends = [
            Some(end_fade(road::RoadEnd::Start, &from_profile)),
            Some(end_fade(road::RoadEnd::Finish, &to_profile)),
        ];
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
            fade: true,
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
        // The road leaves the first stage along its heading and arrives at the second along the
        // second's: into the road is the other way there.
        for (place, stage, into_road) in [
            (spec.from, numbers[i - 1], spec.from.heading),
            (spec.to, numbers[i], spec.to.heading + std::f64::consts::PI),
        ] {
            lamp_ends.push(lamp_fade::End {
                x: place.x,
                y: place.y,
                z: place.z,
                into_road,
                stage,
            });
        }
        swaps_pending.push((i - 1, made.swaps.clone()));
        far_land.extend(&made.far_land);
        stage_walls.extend(&made.stage_walls);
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
            fade_misses: made.fade_misses.clone(),
            fade_faces: made.fade_faces,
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
    report.calls = lay_calls(&mut combined, &whole, &ranges, by_hand.road_calls)?;
    report.calls.files = pace_files;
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
    let mut textures = entries::unify(&banks, &owners, &mut combined.faces)?;
    // The land beyond the roads' walls repeats its pictures in their own places, mirrored, at the
    // size of the stages' land (the faces are large; they keep their corners).
    let laid = land_pictures::lay_again(&mut combined.faces, &far_land, &mut textures, kinds)?;
    report.land_repeated = laid.faces;
    report.land_kept = laid.kept;
    let mut texture_records: Vec<(u32, Box<[u8; join_edit::RECORD_BYTES]>)> = laid.records;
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
    // (The stretches of the route the builder laid, each with a margin into its stages: where
    // the line of walls beside them is looked at below.)
    let built_runs: Vec<Vec<barrier_line::Sample>> = {
        let built: Vec<bool> = whole.iter().map(|&c| made[c]).collect();
        let mut runs = Vec::new();
        let mut k = 0;
        while k < built.len() {
            if !built[k] {
                k += 1;
                continue;
            }
            let first = k;
            while k + 1 < built.len() && built[k + 1] {
                k += 1;
            }
            runs.push(barrier_line::samples_along(&route, first, k, LINE_MARGIN));
            k += 1;
        }
        runs
    };
    wall_ends::join_walls(&mut combined, |face| made[face], &route);
    // The stages' walls that stand beyond a joined end over no land, where the road turned away,
    // are taken away.
    report.floating_walls = floating::drop_unsupported(&mut combined, &cleared.standing_beyond);
    // Where a car could drive through between the end of one wall and the next (a wall that
    // begins off the line of the one before it), the builder's wall is laid across: before the
    // stages' cut walls are brought down, so that one a piece is joined to keeps its end.
    let made: Vec<bool> = (0..combined.faces.len())
        .map(|n| combined.origin.get(n).copied().flatten().is_none())
        .collect();
    // (The faces it lays are the builder's too.)
    report.wall_gaps = barrier_line::close(
        &mut combined,
        |face| made.get(face).copied().unwrap_or(true),
        &built_runs,
    );
    // A stage's wall that ends on a joined end's line with none of the builder's going on from
    // it comes down to the ground there.
    let made: Vec<bool> = (0..combined.faces.len())
        .map(|n| combined.origin.get(n).copied().flatten().is_none())
        .collect();
    for (end, inward) in &cleared.lines {
        cut::taper_ends(&mut combined, end, inward, |face| made[face]);
    }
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
    over_stage::drop_on_stage_land(&mut combined, &made, &stage_walls);
    let made: Vec<bool> = (0..combined.faces.len())
        .map(|n| combined.origin.get(n).copied().flatten().is_none())
        .collect();
    // (Not a stage's own ground right behind its line: the builder's land runs a row under it.)
    let behind_line = |p: [f64; 2]| {
        cleared.lines.iter().any(|(end, inward)| {
            let (dx, dz) = (inward.place.0 - end.place.0, inward.place.1 - end.place.1);
            let length = maths::hypot(dx, dz).max(1e-9);
            let (rx, rz) = (p[0] - end.place.0, p[1] - end.place.1);
            let (ahead, side) = ((rx * dx + rz * dz) / length, (rz * dx - rx * dz) / length);
            (0.0..=OWN_BEHIND_LINE).contains(&ahead) && side.abs() <= cut::CUT_WIDTH
        })
    };
    over_stage::drop_slabs(&mut combined, &made, behind_line);
    // The stages' land goes on beyond its own edges near the lines: what a stage has no land
    // behind is seen from a road that comes at it from outside.
    let before_laid = combined.faces.len();
    for (end, inward) in &cleared.lines {
        let stages = combined.origin.clone();
        let mine = |face: usize| stages.get(face).copied().flatten().is_none();
        report.land_laid_on += outland::extend(&mut combined, end, inward, mine, &far_land);
    }
    // The builder's land that runs on behind a line over the stage's own ends in it, and the
    // upright slits between the stage's land at its line and the builder's are closed. (The
    // land laid on from the stages' edges is the stages' here: it meets the roads' land at
    // the lines as the stages' own does.)
    let laid_end = combined.faces.len();
    let made: Vec<bool> = (0..combined.faces.len())
        .map(|n| {
            combined.origin.get(n).copied().flatten().is_none()
                && !(before_laid..laid_end).contains(&n)
        })
        .collect();
    for (end, inward) in &cleared.lines {
        // (The skirts laid at the lines before this one are the builder's too.)
        let mine = |face: usize| made.get(face).copied().unwrap_or(true);
        report.seam_sunk += seam::sink_behind(&mut combined, end, inward, mine);
        report.seam_skirts += seam::close(&mut combined, end, inward, mine);
    }
    // The stages' objects beyond their lines stand on the land that lies there now.
    report.objects_set_down = set_down::set_down(&mut combined, &cleared.stood);
    // The line of walls once more, now that the walls that had to go are gone and the cut
    // ones are brought down: what those left open is closed too.
    let made: Vec<bool> = (0..combined.faces.len())
        .map(|n| combined.origin.get(n).copied().flatten().is_none())
        .collect();
    report.wall_gaps += barrier_line::close(
        &mut combined,
        |face| made.get(face).copied().unwrap_or(true),
        &built_runs,
    );
    // Points of the builder's a hair from another point of the course are that point: the editor
    // shows the places the points make, and two a few millimetres apart are two.
    let made: Vec<bool> = (0..combined.faces.len())
        .map(|n| combined.origin.get(n).copied().flatten().is_none())
        .collect();
    report.welded_points = stitch::weld_near_points(&mut combined, |face| made[face]);
    // No face of the builder's is half undrawn (a quad whose two triangles face opposite ways).
    bow_tie::unfold(&mut combined, |face| made[face]);
    // The builder's land is lit alike where its faces meet, and as the stages' land at their edges.
    shade::even_lights(&mut combined, |face| made[face]);
    // Every tree wall's foot has the shade the stages' walls have: the builder's land at the foot
    // is darkened, the second rows' and those at joins too.
    // (The faces it cuts are the builder's, past the end of `made`.)
    report.foot_shade = shade::shade_feet(&mut combined, |face| {
        made.get(face).copied().unwrap_or(true)
    });
    // No two drawn faces of the builder's lie on each other, nor on a stage's: of two with the same
    // corners (laid twice, or made so by welded points or by a cut) the later is taken away.
    twins::drop_made(&mut combined);
    // The builder's faces at a stage's lamp-lit end take its lamp light, fading along the road.
    {
        let made: Vec<bool> = (0..combined.faces.len())
            .map(|n| combined.origin.get(n).copied().flatten().is_none())
            .collect();
        report.lamp_lit = lamp_fade::carry(&mut combined, &lamp_ends, |face| made[face]);
    }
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
    // The joins file's objects and edits of the finished course's faces come last of all, applied to
    // the course as it is packed for the loader (the faces in their cells' order): what the editor's
    // second phase is given, so that a build with the edits and a build followed by them are one
    // course. The objects are put first: an entry may name one.
    let mut put = put_objects::Put::default();
    if !by_hand.edits.is_empty() || !by_hand.objects.is_empty() {
        let first = combined.pack();
        combined = CourseImage::parse(&first.file())?;
        combined.origin = first.origins;
        // The objects the joins file puts on the finished course: their slots, pictures and ground
        // are the course's as it stands.
        if !by_hand.objects.is_empty() {
            put = put_objects::put(&mut combined, &mut plan, &by_hand.objects);
        }
    }
    if !by_hand.edits.is_empty() {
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
        let records = kinds;
        let kinds: Vec<u32> = textures.iter().map(|t| t.number).collect();
        // The textures the entries add (a texture the course lacks, a picture laid another way) are
        // put in the table after the stage's own 256, which the faces then name.
        let mut table = join_edit::TextureTable::of(&kinds);
        table.owned = std::mem::take(&mut texture_records)
            .into_iter()
            .map(|(at, record)| (at as usize, record))
            .collect();
        table.grow_for(&by_hand.edits);
        table.game = game_records(&table.kinds, records);
        let done = join_edit::apply_with(&mut combined, &by_hand.edits, &frame, &table);
        for &number in table.kinds.iter().skip(textures.len()) {
            textures.push(entries::TextureEntry {
                number,
                tint: 0,
                speed: 0,
                frames: [0; crate::prefs::FRAMES],
            });
        }
        texture_records = table
            .owned
            .into_iter()
            .map(|(at, record)| (at as u32, record))
            .collect();
        report.edits = done.applied;
        report.edit_notes = done.notes_lines();
        // An edit may move a corner of a face of the builder's across the others.
        let origin = &combined.origin;
        let made: Vec<bool> = (0..combined.faces.len())
            .map(|n| origin.get(n).copied().flatten().is_none())
            .collect();
        bow_tie::unfold(&mut combined, |face| made[face]);
    }
    report.edits += put.placed;
    report.edit_notes.extend(put.notes);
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
    let extra_pictures = plan.extra_pictures;
    Ok(Built {
        course: packed,
        prefs: base,
        textures,
        texture_records,
        sections,
        stage_ranges: report
            .stages
            .iter()
            .map(|s| (s.first_checkpoint as u32, s.last_checkpoint as u32))
            .collect(),
        extra_slots: plan.extra_slots,
        extra_pictures,
        map,
        report,
    })
}

/// The game's records of the texture kinds `kinds` (each once), for the join editor's entries
/// that need a texture's record (a cut's pieces show their parts of the picture it lays).
pub(crate) fn game_records(
    kinds: &[u32],
    records: &land_pictures::KindRecords,
) -> Vec<(u32, Box<[u8; join_edit::RECORD_BYTES]>)> {
    let mut out: Vec<(u32, Box<[u8; join_edit::RECORD_BYTES]>)> = Vec::new();
    for &kind in kinds {
        if kind != 0
            && !out.iter().any(|(k, _)| *k == kind)
            && let Some(record) = records.record(kind)
            && let Ok(record) = <[u8; join_edit::RECORD_BYTES]>::try_from(&record[..])
        {
            out.push((kind, Box::new(record)));
        }
    }
    out
}

/// A stage's checkpoints that its map places, and where its route's first and last checkpoints
/// lie on the ground (for the end its map does not place).
type StageAnchors = (Vec<rally_map::Anchor>, [(f64, f64); 2]);

/// The stage's checkpoints that its map places, along its route, with where they lie in the plan
/// (the stage as it is placed in the rally).
/// The co-driver's calls along the joined route `whole` (`ranges`: each stage's checkpoints on
/// it): the stages' own, their start lines cleared as their own walks leave them; then each road's
/// from its shape (`choice`), as many as the game's tables have room for. Refused: the stages'
/// own calls alone more than the tables hold.
fn lay_calls(
    course: &mut CourseImage,
    whole: &[usize],
    ranges: &[(u32, std::ops::Range<usize>)],
    choice: RoadCallsChoice,
) -> Result<CallsReport, BuildError> {
    let mut report = CallsReport {
        choice,
        ..CallsReport::default()
    };
    for (_, range) in ranges.iter().skip(1) {
        report.cleared += calls::clear_before_walk(course, &whole[range.clone()]);
    }
    for (_, range) in ranges.iter().take(ranges.len().saturating_sub(1)) {
        if let Some(&next) = whole.get(range.end) {
            report.ended_at_finish +=
                usize::from(calls::end_open_note(course, &whole[range.clone()], next));
        }
    }
    let stages = calls::notes_along(course, whole);
    if !stages.fits() {
        return Err(BuildError::new(format!(
            "the stages' co-driver calls are {} notes and up to {} bytes of words along the joined route; the game's tables hold {} notes and {} bytes",
            stages.notes,
            stages.text,
            rc2k_roadkit::pace_file::MOST_NOTES,
            rc2k_roadkit::pace_file::TEXT_ROOM
        )));
    }
    report.stage_notes = stages.notes;
    let mut total = stages;
    if choice == RoadCallsChoice::Shape {
        for pair in ranges.windows(2) {
            let (before, after) = (&pair[0].1, &pair[1].1);
            let road = &whole[before.end - 1..=after.start];
            // Room in notes, and in text at the most a note's words take.
            let room = (rc2k_roadkit::pace_file::MOST_NOTES - total.notes).min(
                (rc2k_roadkit::pace_file::TEXT_ROOM as usize - total.text)
                    / (rc2k_roadkit::pace_file::MOST_CODES + calls::TEXT_BEYOND_CODES),
            );
            let laid = calls::road_calls(course, road, room);
            total.notes += laid.laid.len();
            total.text += laid.text;
            report.roads.push(laid);
        }
    }
    report.total = calls::notes_along(course, whole);
    Ok(report)
}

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
            pace_notes: None,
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
        let built = build_rally(
            &files,
            Direction::Forward,
            "",
            &flat(&files),
            &land_pictures::KindRecords::none(),
        )
        .unwrap();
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
        let forward = build_rally(
            &files,
            Direction::Forward,
            "",
            &flat(&files),
            &land_pictures::KindRecords::none(),
        )
        .unwrap();
        let built = build_rally(
            &files,
            Direction::Backward,
            "",
            &flat(&files),
            &land_pictures::KindRecords::none(),
        )
        .unwrap();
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
        let built = build_rally(
            &files,
            Direction::Forward,
            "",
            &flat(&files),
            &land_pictures::KindRecords::none(),
        )
        .unwrap();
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

    #[test]
    fn a_mod_stages_pace_notes_are_said_in_its_stretch_and_the_roads_bends_are_called() {
        let mut files = [
            stage(41, 6, -1200),
            stage(42, 7, -1100),
            stage(43, 6, -1300),
        ];
        files[1].pace_notes = Some(calls::PaceText {
            stage: "hills".into(),
            text: "[[forward]]\nat = 100.0\ncall = \"caution\"\n".into(),
        });
        let build = |joins: &str| {
            build_rally(
                &files,
                Direction::Forward,
                joins,
                &flat(&files),
                &land_pictures::KindRecords::none(),
            )
            .unwrap()
        };
        let built = build("");
        assert_eq!(
            built.report.calls.files,
            [(42, vec![(rc2k_roadkit::pace_file::Direction::Forward, 1)])]
        );
        let image = CourseImage::parse(&built.course.file()).unwrap();
        let chain = image.chain().unwrap();
        // Stage 42's stretch begins at its start line; its checkpoints are 8 m apart, so the note
        // at 100 m is at the 13th after it (104 m): its word, then its end.
        let start = built.report.stages[1].first_checkpoint;
        assert_eq!(image.faces[chain[start]][0x26], 2);
        let note = &image.faces[chain[start + 13]];
        assert_eq!((note[0x28], note[0x29]), (0x38, 0x64));
        // The roads have calls of their own from their shape (`calls::road_calls`; these roads
        // between stages in a row run straight, so they have none).
        let calls = &built.report.calls;
        assert_eq!(calls.choice, RoadCallsChoice::Shape);
        assert_eq!(calls.roads.len(), 2);
        assert_eq!(calls.stage_notes, 1);
        let laid: usize = calls.roads.iter().map(|r| r.laid.len()).sum();
        assert_eq!(calls.total.notes, 1 + laid);
        assert!(
            built
                .report
                .lines()
                .iter()
                .any(|l| l.contains("calls from its shape"))
        );
        let on_road = |image: &CourseImage, built: &Built| {
            let chain = image.chain().unwrap();
            let road =
                built.report.stages[0].last_checkpoint + 1..built.report.stages[1].first_checkpoint;
            road.filter(|&k| calls_of(image, chain[k]).iter().any(|&c| c != 0))
                .count()
        };
        assert_eq!(on_road(&image, &built) > 0, !calls.roads[0].laid.is_empty());
        // The joins file can leave the roads silent.
        let silent = build("road_calls = \"none\"\n");
        let image = CourseImage::parse(&silent.course.file()).unwrap();
        assert_eq!(silent.report.calls.choice, RoadCallsChoice::None);
        assert!(silent.report.calls.roads.is_empty());
        assert_eq!(on_road(&image, &silent), 0);
        assert_eq!(silent.report.calls.total.notes, 1);
    }

    #[test]
    fn a_pace_notes_file_the_route_cannot_take_refuses_the_rally() {
        let mut files = [stage(41, 6, -1200), stage(42, 7, -1100)];
        files[0].pace_notes = Some(calls::PaceText {
            stage: "hills".into(),
            text: "[[forward]]\nat = 9000.0\ncall = \"caution\"\n".into(),
        });
        let refused = build_rally(
            &files,
            Direction::Forward,
            "",
            &flat(&files),
            &land_pictures::KindRecords::none(),
        )
        .unwrap_err();
        assert!(
            refused
                .0
                .starts_with("stages/hills/pacenotes.toml: forward note 1:"),
            "{refused}"
        );
    }

    /// The codes of a checkpoint's slots.
    fn calls_of(image: &CourseImage, face: usize) -> Vec<u8> {
        rc2k_roadkit::pace_file::SLOT_BYTES
            .iter()
            .map(|&at| image.faces[face][at])
            .collect()
    }

    /// Every object kind the files name reaching 2 m.
    pub(crate) fn flat(files: &[StageFiles]) -> ModelReaches {
        prefs::object_kinds(files)
            .into_iter()
            .map(|k| (k, 2.0))
            .collect()
    }

    #[test]
    fn a_rally_is_built_as_one_route() {
        let files = [
            stage(41, 6, -1200),
            stage(42, 7, -1100),
            stage(43, 6, -1300),
        ];
        let built = build_rally(
            &files,
            Direction::Forward,
            "",
            &flat(&files),
            &land_pictures::KindRecords::none(),
        )
        .unwrap();
        let report = &built.report;
        assert_eq!(report.stages.len(), 3);
        assert_eq!(report.roads.len(), 2);
        // The route: the stages' own checkpoints and the roads'.
        let road_checkpoints: usize = report.roads.iter().map(|r| r.checkpoints).sum();
        // (the two later stages begin at their start lines, two checkpoints in)
        assert_eq!(report.checkpoints, 3 * 300 - 2 * 2 + road_checkpoints);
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
    fn the_roads_textures_are_the_stages_in_the_one_table() {
        let files = [
            stage(41, 6, -1200),
            stage(42, 7, -1100),
            stage(43, 6, -1300),
        ];
        let built = build_rally(
            &files,
            Direction::Forward,
            "",
            &flat(&files),
            &land_pictures::KindRecords::none(),
        )
        .unwrap();
        let image = CourseImage::parse(&built.course.file()).unwrap();
        // Every entry a face names is in the table, once, and is a stage's own texture.
        let mut named = std::collections::BTreeSet::new();
        for face in image.faces.iter().filter(|f| course::is_geometry(f)) {
            for t in [course::texture_of(face), course::second_texture_of(face)] {
                if t != 0 {
                    named.insert(usize::from(t));
                }
            }
        }
        assert_eq!(named.len(), 3);
        for &t in &named {
            let number = built.textures[t].number;
            assert!(
                (0x1230 + 41..=0x1230 + 43).contains(&number),
                "entry {t}: {number:#x}"
            );
        }
        let mut seen = std::collections::HashSet::new();
        for t in built.textures.iter().skip(1) {
            assert!(seen.insert(*t), "{t:?} twice");
        }
    }

    #[test]
    fn the_roads_textures_fade_as_the_second_picture_of_the_faces_and_make_no_pictures() {
        let files = [
            stage(41, 6, -1200),
            stage(42, 7, -1100),
            stage(43, 6, -1300),
        ];
        let built = build_rally(
            &files,
            Direction::Forward,
            "",
            &flat(&files),
            &land_pictures::KindRecords::none(),
        )
        .unwrap();
        // No picture is made for the fades: the stages' own are all there is.
        assert_eq!(
            built.extra_pictures.len(),
            built.report.merge.pictures_extra
        );
        let image = CourseImage::parse(&built.course.file()).unwrap();
        let number = |t: u16| built.textures[usize::from(t)].number;
        // The stages' textures differ, so faces over each road's middle have the one stage's
        // picture with the other's over it, in an opacity between none and all.
        let blended = image
            .faces
            .iter()
            .filter(|f| course::is_geometry(f) && course::second_texture_of(f) != 0)
            .filter(|f| {
                let (a, b) = (
                    number(course::texture_of(f)),
                    number(course::second_texture_of(f)),
                );
                a != b && f[0x22..0x26].iter().any(|&o| o != 0 && o != 255)
            })
            .count();
        assert!(blended > 20, "{blended}");
        // The faces of this rally can all hold two pictures.
        for road in &built.report.roads {
            assert!(road.fade_misses.is_empty(), "{:?}", road.fade_misses);
        }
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
                Direction::Forward,
                "",
                &ModelReaches::new(),
                &land_pictures::KindRecords::none()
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
    use crate::game::PREFS_SIZE;

    fn read(path: String) -> Vec<u8> {
        std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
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

    /// The game's records of the texture kinds, read from its info files.
    fn kind_records(game: &str) -> land_pictures::KindRecords {
        let read = |name: &str| std::fs::read(format!("{game}/files/{name}")).unwrap_or_default();
        land_pictures::KindRecords::of_files(
            &read("a/TEXTINFO"),
            &read("m/MARKINFO"),
            &read("b/TEXTINFO"),
        )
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
                pace_notes: None,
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
            direction,
            joins,
            &reaches(game, &files),
            &kind_records(game),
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
    /// How many metres of the stages' own land one picture covers (`rc2k_core`'s
    /// `LAND_PICTURE_METRES`): for each stage the faces of its land's commonest picture, the sides of
    /// the faces over the picture's size. Prints the medians; asserts they are within a quarter of
    /// the size the builder lays the land beyond the walls at.
    #[test]
    #[ignore = "needs the stages' unpacked courses (RC2K_JOINED_STAGES) and the game (RC2K_JOINED_GAME)"]
    fn the_stages_land_has_a_picture_every_eight_metres() {
        let (stages, game) = (
            std::env::var("RC2K_JOINED_STAGES").expect("RC2K_JOINED_STAGES"),
            std::env::var("RC2K_JOINED_GAME").expect("RC2K_JOINED_GAME"),
        );
        let kinds = kind_records(&game);
        let mut all = Vec::new();
        for n in (21..=26)
            .chain(31..=36)
            .chain(41..=46)
            .chain(51..=56)
            .chain(61..=66)
            .chain(71..=76)
        {
            let Ok(bytes) = std::fs::read(format!("{stages}/cdat_{n}.bin")) else {
                continue;
            };
            let image = CourseImage::parse(&bytes).unwrap();
            let Ok(chain) = image.chain() else { continue };
            let prefs = read(format!("{game}/files/levels/LEVEL{n}/LOCALDAT"));
            let profile = profile::measure(&image, &chain, End::Start, &Default::default());
            let style = profile.verge;
            let number = dword(&prefs, prefs::TEXTURES_AT + 4 * usize::from(style.texture));
            let Some(record) = kinds.record(number) else {
                continue;
            };
            let window = rc2k_core::stage_edit::placement::place_of(&record);
            let picture = |axis: usize| f64::from(window[1][axis] - window[0][axis]) / 256.0;
            let _ = picture;
            let mut sides: Vec<f64> = Vec::new();
            for f in image.faces.iter().filter(|f| {
                course::is_geometry(f) && f[1] == style.texture && f[0] & 0xF8 == style.kind & 0xF8
            }) {
                let at = |k: usize| image.corner(f, k).map(|v| f64::from(v) / f64::from(UNIT));
                let d = |a: [f64; 3], b: [f64; 3]| {
                    ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
                };
                sides.push(d(at(0), at(1)));
                sides.push(d(at(0), at(2)));
            }
            if sides.is_empty() {
                continue;
            }
            sides.sort_by(f64::total_cmp);
            let median = sides[sides.len() / 2];
            eprintln!(
                "stage {n}: kind {number}, {} faces, median side {median:.2} m, picture {:.0} x {:.0} px",
                sides.len() / 2,
                picture(0),
                picture(1)
            );
            all.push(median);
        }
        all.sort_by(f64::total_cmp);
        let median = all[all.len() / 2];
        eprintln!("median over {} stages: {median:.2} m", all.len());
        assert!((median - rc2k_roadkit::land_repeat::LAND_PICTURE_METRES).abs() < 2.0);
    }
    /// Laying the land's pictures again changes the faces' textures and nothing else: for each
    /// rally, forwards, the course built with the game's records and the one built with none have
    /// the same points and faces but for the texture numbers of the faces of the land beyond the
    /// walls, which name entries added after the first 256.
    #[test]
    #[ignore = "needs the stages' unpacked courses (RC2K_JOINED_STAGES) and the game (RC2K_JOINED_GAME)"]
    fn the_land_pictures_change_textures_only() {
        let (stages, game) = (
            std::env::var("RC2K_JOINED_STAGES").expect("RC2K_JOINED_STAGES"),
            std::env::var("RC2K_JOINED_GAME").expect("RC2K_JOINED_GAME"),
        );
        let joins = std::env::var("RC2K_JOINS")
            .map(|path| String::from_utf8(read(path)).unwrap())
            .unwrap_or_default();
        for rally in 2..=7u32 {
            let files: Vec<StageFiles> = (rally * 10 + 1..=rally * 10 + 6)
                .map(|n| StageFiles {
                    number: n,
                    course: read(format!("{stages}/cdat_{n}.bin")),
                    map: read(format!("{game}/files/maps/MAP{n}.SQ")),
                    pace_notes: None,
                    prefs: {
                        let mut p = read(format!("{game}/files/levels/LEVEL{n}/LOCALDAT"));
                        p.resize(PREFS_SIZE, 0);
                        p
                    },
                })
                .collect();
            let reaches = reaches(&game, &files);
            let plain = build_rally(
                &files,
                Direction::Forward,
                &joins,
                &reaches,
                &land_pictures::KindRecords::none(),
            )
            .unwrap();
            let laid = build_rally(
                &files,
                Direction::Forward,
                &joins,
                &reaches,
                &kind_records(&game),
            )
            .unwrap();
            let (a, b) = (
                CourseImage::parse(&plain.course.file()).unwrap(),
                CourseImage::parse(&laid.course.file()).unwrap(),
            );
            assert_eq!(a.points, b.points, "rally {rally}: points");
            assert_eq!(a.faces.len(), b.faces.len(), "rally {rally}: faces");
            let (mut changed, mut other) = (0, 0);
            for (x, y) in a.faces.iter().zip(&b.faces) {
                if x == y {
                    continue;
                }
                let mut rest = (*x, *y);
                for f in [&mut rest.0, &mut rest.1] {
                    f[1] = 0;
                    f[0x21] = 0;
                    f[course::HIGH_TEXTURES_AT] = 0;
                }
                if rest.0 == rest.1 {
                    changed += 1;
                } else {
                    other += 1;
                }
            }
            assert_eq!(
                other, 0,
                "rally {rally}: faces changed beyond their textures"
            );
            assert_eq!(
                plain.textures[..],
                laid.textures[..plain.textures.len()],
                "rally {rally}: the first entries"
            );
            eprintln!(
                "rally {rally}: {changed} of {} faces take another entry; {} entries added with records; {} land faces kept their pictures",
                a.faces.len(),
                laid.texture_records.len(),
                laid.report.land_kept,
            );
        }
    }
}
