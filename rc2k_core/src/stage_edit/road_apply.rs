//! Apply of a road line: the stage is made again from its road lines (the main road and the
//! secondary roads joined to it), and what the player did by hand since the roads were last made is
//! laid on the new stage. In named steps: which road lines are laid (`roads_to_lay`), their looks
//! turned for the stage (`turned_now`, `turned_before`), the stage built, what of the old stage is the
//! player's work (`hand_work`), the sculpted ground and the hand work carried over (`carry_sculpt`,
//! `carry_hand_work`), then the course file (`course_file`), the lines as they are kept beside it
//! (`retied`, `marked_built`) and what is told (`message`). `lay` runs the steps up to the built
//! stage, `finish` the rest once the stage's extras are known.

use super::EditError;
use super::edits::EditList;
use super::image::{CourseImage, UNIT};
use super::junction_patch::PictureRecords;
use super::line_sidecar::{self, Sidecar};
use super::lines::{Line, Owned, RoadMade, Spec};
use super::lines_tie::retie;
use super::look::Look;
use super::new_stage::{self, FlatSpec, HEIGHT, RUN_OUT, RUN_UP};
use super::road_attach;
use super::road_carry::{self, Carried};
use super::road_gates::{self, GateKit};
use super::road_line::{self, Built, Road};
use super::road_looks::{Textures, strip_look};
use super::road_network::PlaceOverride;
use super::road_work::RoadWork;
use super::session::Session;
use super::view_room::{self, MostInView};
use super::{check, sculpt};
use crate::race::extended_course::Extras;
use crate::race::loading::MOD_COURSE_ROOM;
use std::collections::HashSet;

/// Bytes in a megabyte, as the Apply's message tells a course's size.
const MEGABYTE: f64 = 1024.0 * 1024.0;

/// Why a road line is not applied on a stage whose roads were laid before and whose lines kept no
/// record of it.
pub const NO_RECORD: &str =
    "this stage's lines have no record of what they laid; make the lines again";
/// Why a road line is not applied on a stage the editor did not make from nothing.
pub const NOT_MADE_HERE: &str =
    "a road line rebuilds a stage made with New stage, and this one is not";
/// Why road lines with no main road among them are not applied.
pub const NO_MAIN_ROAD: &str =
    "the stage has no main road: choose which road line is the main road";

/// The stage's road lines among `lines`: the main road and the secondary roads.
pub fn road_lines(lines: &[Line]) -> Vec<&Line> {
    lines
        .iter()
        .filter(|l| matches!(l.spec, Spec::Road(_)))
        .collect()
}

/// The road lines an Apply of line `applied` lays, and how many wait: the stage's roads are laid
/// together, and a road line with no road yet (fewer than two points) waits, unless it is the one
/// applied.
pub fn roads_to_lay(lines: &[Line], applied: u32) -> (Vec<Line>, usize) {
    let all = road_lines(lines);
    let roads: Vec<Line> = all
        .iter()
        .filter(|l| l.id == applied || l.points.len() >= 2)
        .map(|&l| l.clone())
        .collect();
    let waiting = all.len() - roads.len();
    (roads, waiting)
}

/// The main road among `roads`, with its settings.
pub fn main_road(roads: &[Line]) -> Option<(&Line, Road)> {
    roads.iter().find_map(|l| match l.spec {
        Spec::Road(r) if r.main => Some((l, r)),
        _ => None,
    })
}

/// The roads as they are laid now: each line with its sections' road looks turned and its road's
/// own turned; the ground and verge are laid from above, on a stage with one road as on a stage
/// with several (a picture that is a part of its texture page then repeats inside its own place
/// instead of showing its neighbours on the page as bands along the road).
pub fn turned_now(roads: &[Line], textures: &mut Textures) -> Vec<(Line, Road)> {
    turned(roads.iter().map(|l| (l, None)), textures)
}

/// The roads as the road lines made them last time (the lines never built are left out): the zero
/// of what was sculpted and done by hand since.
pub fn turned_before(roads: &[Line], textures: &mut Textures) -> Vec<(Line, Road)> {
    turned(
        roads
            .iter()
            .filter_map(|l| l.built_from.as_ref().map(|was| (l, Some(was)))),
        textures,
    )
}

/// The lines with their points and roads turned (`was`: the points and road a line was made from).
fn turned<'a>(
    lines: impl Iterator<Item = (&'a Line, Option<&'a super::lines::RoadMade>)>,
    textures: &mut Textures,
) -> Vec<(Line, Road)> {
    lines
        .filter_map(|(l, was)| {
            let (points, road) = match was {
                Some(was) => (&was.points, was.road),
                None => match l.spec {
                    Spec::Road(r) => (&l.points, r),
                    _ => return None,
                },
            };
            let (road, points) = textures.turned_road(road, points);
            let line = Line {
                points,
                ..l.clone()
            };
            Some((line, road))
        })
        .collect()
}

/// The flat stage a stage made with New stage was, found from the looks and the length of the stage
/// as it is: what the road line's first Apply tells hand work from.
pub fn flat_reference(image: &CourseImage) -> Option<CourseImage> {
    let (road, ground) = new_stage::looks_of(image)?;
    let route = check::route(image, super::image::CHAIN).len();
    let span = route.checked_sub(RUN_UP + RUN_OUT + 1)?;
    new_stage::flat(FlatSpec { road, ground, span }).ok()
}

/// What of the old stage is not the stage as the player left it, as a test of a face's number:
/// faces taken away (not those a line cut: the line makes them again) and faces the lines made.
pub fn hand_work(session: &Session) -> impl Fn(u32) -> bool + '_ {
    let made_by_lines: HashSet<u32> = session
        .lines()
        .iter()
        .flat_map(|l| l.owned.iter().map(|o| o.face))
        .collect();
    let cut: HashSet<u32> = session
        .lines()
        .iter()
        .flat_map(|l| l.replaced.iter().copied())
        .collect();
    move |f: u32| made_by_lines.contains(&f) || (session.is_removed(f) && !cut.contains(&f))
}

/// The stage the roads made before, as the carrying steps need it.
pub struct Before {
    /// The stage the road lines made last time, when the main road was made by one and its roads
    /// can still be built.
    pub built: Option<CourseImage>,
    /// What hand work is told from: `built`, else the flat stage of the stage's looks.
    pub reference: Option<CourseImage>,
    /// The look the old stage's ground was made with.
    pub ground: Option<Look>,
}

/// The stage before this Apply, with the stage the roads made last time built given (`None` when
/// the main road was not made by a road line, or those roads cannot be built any more).
pub fn before_of(
    image: &CourseImage,
    built: Option<CourseImage>,
    was_main: Option<Road>,
) -> Before {
    let ground = was_main
        .map(|was| strip_look(was.ground))
        .or_else(|| new_stage::looks_of(image).map(|(_, ground)| ground));
    let reference = built.clone().or_else(|| flat_reference(image));
    Before {
        built,
        reference,
        ground,
    }
}

/// The ground sculpted since the stage was made is laid over the new ground of `new`: how many
/// points were carried. The faces of the road's ground look are the ground, whatever look the player
/// gave them since; a road with the ground's look for its road itself cannot be told apart from it,
/// and is made flat.
pub fn carry_sculpt(
    image: &CourseImage,
    skip: &dyn Fn(u32) -> bool,
    before: &Before,
    road: &Road,
    new_ground: &Look,
    new: &mut CourseImage,
) -> usize {
    if road.ground == road.first.road {
        return 0;
    }
    let is_old_ground = old_ground(image, skip, before, road);
    let old_look = before.ground.unwrap_or(road.ground);
    sculpt::carry_heights(
        image,
        &is_old_ground,
        before.built.as_ref(),
        &old_look,
        new,
        new_ground,
        HEIGHT * UNIT,
    )
}

/// The faces of `image` an Apply takes for the road lines' own ground, whose height it carries over
/// (`carry_sculpt`): those the record of what the roads laid has as ground, else those of the
/// ground's look.
fn old_ground<'a>(
    image: &'a CourseImage,
    skip: &dyn Fn(u32) -> bool,
    before: &Before,
    road: &Road,
) -> impl Fn(u32) -> bool + 'a {
    let ground_faces = match (&before.reference, before.ground) {
        (Some(reference), Some(old_ground)) => {
            Some(road_carry::ground_faces(image, skip, reference, old_ground))
        }
        _ => None,
    };
    let old_look = before.ground.unwrap_or(road.ground);
    move |f: u32| match &ground_faces {
        Some(faces) if !faces.is_empty() => faces.contains(&f),
        _ => image
            .faces
            .get(f as usize)
            .is_some_and(|face| Look::of(face) == old_look),
    }
}

/// Which faces of the stage of `image` and `session` an Apply of its road lines carries the height
/// of (by face number): the ground sculpted (or bumped) on them comes back on the ground the roads
/// lay again. `laid` is what the last Apply laid. None when the stage's main road is not a road
/// line's; every face no when the road line's ground and road share one look (nothing is carried).
pub fn carried_ground(
    image: &CourseImage,
    session: &Session,
    laid: Option<&CourseImage>,
) -> Option<Vec<bool>> {
    let main = session.lines().iter().find_map(|l| match l.spec {
        Spec::Road(r) if r.main => Some(l.built_from.as_ref().map_or(r, |w| w.road)),
        _ => None,
    })?;
    if main.ground == main.first.road {
        return Some(vec![false; image.faces.len()]);
    }
    let before = before_of(image, laid.cloned(), Some(main));
    let skip = hand_work(session);
    let is_ground = old_ground(image, &skip, &before, &main);
    Some((0..image.faces.len() as u32).map(is_ground).collect())
}

/// The player's hand work on the old stage laid on `new`; with nothing to tell it from, nothing is
/// carried and the result says the stage is unfit.
pub fn carry_hand_work(
    image: &CourseImage,
    skip: &dyn Fn(u32) -> bool,
    before: &Before,
    new_ground: Look,
    new: &mut CourseImage,
) -> Carried {
    match (&before.reference, before.ground) {
        (Some(reference), Some(old_ground)) => {
            road_carry::carry_work(image, skip, reference, (old_ground, new_ground), new)
        }
        _ => Carried {
            unfit: true,
            ..Carried::default()
        },
    }
}

/// The stage a road line's Apply made, before it is a course file.
pub struct Laid {
    /// The road lines laid, as the stage holds them.
    pub roads: Vec<Line>,
    /// The same with their looks as they were laid.
    pub now: Vec<(Line, Road)>,
    /// Road lines with no road yet, left out.
    pub waiting: usize,
    /// The new stage, with the sculpted ground and the hand work on it.
    pub built: Built,
    /// Points of the sculpted ground carried over.
    pub sculpted: usize,
    pub carried: Carried,
    /// What the builder laid, before sculpting and hand work were put on it: kept with the stage as
    /// what the next Apply tells the player's hand work from.
    pub generated: CourseImage,
    /// The roads the places where roads meet were told run through them, as they were laid.
    pub told: Vec<PlaceOverride>,
}

/// What an Apply of a road line builds from: the roads as they are laid now and (when the main
/// road was made by a road line before) as they were made last time. What a build is found by.
#[derive(Clone, PartialEq)]
pub struct Inputs {
    pub now: Vec<(Line, Road)>,
    pub was: Option<Vec<(Line, Road)>>,
    /// The posts of the gates (`road_gates`), for the roads whose main road has them.
    pub gates: Option<GateKit>,
    /// The pictures of the stage's textures, which junctions laid as patches show parts of.
    pub pictures: PictureRecords,
    /// The roads the places where roads meet were told run through them.
    pub told: Vec<PlaceOverride>,
}

impl Inputs {
    /// The stage the roads `now` build, with the gates the main road asks for.
    pub fn build_now(&self, work: &RoadWork) -> Result<Built, EditError> {
        build_gated(
            &self.now,
            self.gates.as_ref(),
            &self.told,
            &self.pictures,
            work,
        )
    }

    /// The stage the roads as they were made last time build (`None` when the main road was not
    /// made by a road line).
    pub fn build_was(&self, work: &RoadWork) -> Option<Result<Built, EditError>> {
        let was = self.was.as_ref()?;
        Some(build_gated(
            was,
            self.gates.as_ref(),
            &self.told,
            &self.pictures,
            work,
        ))
    }
}

/// The stage `roads` build, with the main road's gates when it has them and the posts to make them of
/// are given (`kit`; a preview of the roads has none).
fn build_gated(
    roads: &[(Line, Road)],
    kit: Option<&GateKit>,
    told: &[PlaceOverride],
    pictures: &PictureRecords,
    work: &RoadWork,
) -> Result<Built, EditError> {
    let refs: Vec<(&Line, Road)> = roads.iter().map(|(l, r)| (l, *r)).collect();
    let mut built = road_line::build_stage_pictured(&refs, told, work, pictures)?;
    if let (Some(kit), Some((_, main))) = (kit, roads.iter().find(|(_, r)| r.main))
        && main.gates
    {
        road_gates::place(&mut built.image, kit, main.first.half_width)?;
    }
    Ok(built)
}

/// Whether an Apply of line `applied` needs the posts of the gates: the main road has them now, or
/// had when it was last built (they are then in the stage's zero).
pub fn needs_gate_kit(lines: &[Line], applied: u32) -> bool {
    let (roads, _) = roads_to_lay(lines, applied);
    main_road(&roads)
        .is_some_and(|(l, r)| r.gates || l.built_from.as_ref().is_some_and(|w| w.road.gates))
}

/// An Apply worked out up to the building of the roads, which takes a while for a long road and is
/// run apart (`Inputs`).
pub struct Plan {
    roads: Vec<Line>,
    waiting: usize,
    now: Vec<(Line, Road)>,
    was: Vec<(Line, Road)>,
    was_main: Option<Road>,
    road: Road,
    new_ground: Look,
    gates: Option<GateKit>,
    pictures: PictureRecords,
    /// What the last Apply laid is kept with the stage: it need not be built again.
    has_laid: bool,
    /// The stage is laid from its lines alone (`lay_bare`): what the roads made before is not
    /// wanted.
    bare: bool,
    /// The roads the places where roads meet were told run through them.
    told: Vec<PlaceOverride>,
}

impl Plan {
    /// What the build is made from.
    pub fn inputs(&self) -> Inputs {
        Inputs {
            now: self.now.clone(),
            was: (self.was_main.is_some() && !self.has_laid && !self.bare)
                .then(|| self.was.clone()),
            gates: self.gates.clone(),
            pictures: self.pictures.clone(),
            told: self.told.clone(),
        }
    }
}

/// The Apply of road line `applied` worked out up to the build. The textures the looks need are
/// added to `textures` (also when the roads are refused). `has_laid`: the stage keeps what its last
/// Apply laid (`lay_from`'s `laid`); `gates` are the posts of the gates (`needs_gate_kit`). Refused
/// with the reason.
pub fn plan(
    image: &CourseImage,
    session: &Session,
    textures: &mut Textures,
    applied: u32,
    has_laid: bool,
    gates: Option<GateKit>,
) -> Result<Plan, String> {
    if !has_laid && session.lines().iter().any(|l| l.built_from.is_some()) {
        return Err(NO_RECORD.to_owned());
    }
    plan_of(image, session, textures, applied, has_laid, gates, false)
}

/// `plan` for laying the stage again from its lines alone (`lay_bare`): no record of what the
/// lines laid before is needed, as nothing done since is carried.
pub fn plan_bare(
    image: &CourseImage,
    session: &Session,
    textures: &mut Textures,
    applied: u32,
    gates: Option<GateKit>,
) -> Result<Plan, String> {
    plan_of(image, session, textures, applied, false, gates, true)
}

fn plan_of(
    image: &CourseImage,
    session: &Session,
    textures: &mut Textures,
    applied: u32,
    has_laid: bool,
    gates: Option<GateKit>,
    bare: bool,
) -> Result<Plan, String> {
    if !new_stage::made_here(image) {
        return Err(NOT_MADE_HERE.to_owned());
    }
    road_attach::resolve(&mut session.lines().to_vec()).map_err(|e| e.0)?;
    let (roads, waiting) = roads_to_lay(session.lines(), applied);
    let Some((main_line, road)) = main_road(&roads) else {
        return Err(NO_MAIN_ROAD.to_owned());
    };
    let now = turned_now(&roads, textures);
    let was = turned_before(&roads, textures);
    let was_main = was
        .iter()
        .find(|(l, _)| l.id == main_line.id)
        .map(|(_, r)| *r);
    let laid_main = now
        .iter()
        .find(|(l, _)| l.id == main_line.id)
        .map(|(_, r)| *r);
    let road = laid_main.unwrap_or(road);
    let new_ground = strip_look(road.ground);
    Ok(Plan {
        roads,
        waiting,
        now,
        was,
        was_main,
        road,
        new_ground,
        has_laid,
        bare,
        gates,
        pictures: textures.picture_records(),
        told: session.junctions().to_vec(),
    })
}

/// The stage of `image` and `session` made again from `plan`, whose roads were built (`built`, and
/// `before`, what `Inputs::was` built): the sculpted ground and the hand work carried over.
/// `laid` is what the stage's last Apply laid (kept with it), which hand work is told from: it is
/// what the builder of that time made, so a builder that has changed since never turns its own faces
/// into the player's. Without it (`before` stands in) the roads are built again as the lines say.
pub fn lay_from(
    image: &CourseImage,
    session: &Session,
    plan: Plan,
    mut built: Built,
    before_built: Option<CourseImage>,
    laid: Option<CourseImage>,
) -> Laid {
    let before = before_of(image, laid.or(before_built), plan.was_main);
    let generated = built.image.clone();
    let skip = hand_work(session);
    let sculpted = carry_sculpt(
        image,
        &skip,
        &before,
        &plan.road,
        &plan.new_ground,
        &mut built.image,
    );
    let carried = carry_hand_work(image, &skip, &before, plan.new_ground, &mut built.image);
    Laid {
        roads: plan.roads,
        now: plan.now,
        waiting: plan.waiting,
        built,
        sculpted,
        carried,
        generated,
        told: plan.told,
    }
}

/// The stage `plan` makes laid from its road lines alone (`built`, the roads `plan.inputs()` builds):
/// nothing done on the stage since (sculpted ground, faces and objects put, looks changed, faces
/// taken away) is carried, and what the lines laid before is not looked at.
pub fn lay_bare(plan: Plan, built: Built) -> Laid {
    let generated = built.image.clone();
    Laid {
        roads: plan.roads,
        now: plan.now,
        waiting: plan.waiting,
        built,
        sculpted: 0,
        carried: Carried::default(),
        generated,
        told: plan.told,
    }
}

/// The hand work on the stage of `image` and `session` that laying it again from its lines alone
/// leaves out: what an Apply would carry, told from `laid` (what the lines laid at the last Apply),
/// and the points of the ground sculpted since. None: the stage has no such record (or one it does
/// not fit), so its hand work cannot be told from what the lines made.
pub fn hand_work_of(
    image: &CourseImage,
    session: &Session,
    laid: Option<&CourseImage>,
) -> Option<(Carried, usize)> {
    let reference = laid?;
    let main = session.lines().iter().find_map(|l| match l.spec {
        Spec::Road(r) if r.main => Some(l.built_from.as_ref().map_or(r, |w| w.road)),
        _ => None,
    })?;
    let before = before_of(image, Some(reference.clone()), Some(main));
    let skip = hand_work(session);
    let ground = strip_look(main.ground);
    let mut onto = reference.clone();
    let sculpted = carry_sculpt(image, &skip, &before, &main, &ground, &mut onto);
    let carried = carry_hand_work(image, &skip, &before, ground, &mut onto);
    // A stage the record is not the lines' making of: its hand work cannot be told either.
    (!carried.unfit).then_some((carried, sculpted))
}

/// The stage of `image` and `session` made again for an Apply of road line `applied`: the roads
/// laid, the sculpted ground and the hand work carried over, all in this thread (`plan`, the build,
/// `lay_from`). Refused with the reason.
pub fn lay(
    image: &CourseImage,
    session: &Session,
    textures: &mut Textures,
    applied: u32,
    laid: Option<CourseImage>,
    gates: Option<GateKit>,
) -> Result<Laid, String> {
    let plan = plan(image, session, textures, applied, laid.is_some(), gates)?;
    let inputs = plan.inputs();
    let work = RoadWork::new();
    let built = inputs.build_now(&work).map_err(|e| e.0)?;
    let before_built = inputs
        .build_was(&work)
        .and_then(Result::ok)
        .map(|b| b.image);
    Ok(lay_from(image, session, plan, built, before_built, laid))
}

/// The course file of the new stage; refused when it is larger than the game's room for a mod's
/// course (`label` names the line applied).
pub fn course_file(built: &Built, extras: &Extras, label: &str) -> Result<Vec<u8>, String> {
    let file = built.image.to_file(extras).map_err(|e| e.0)?;
    if file.len() > MOD_COURSE_ROOM {
        let finer = built.land_face.map_or(String::new(), |face| {
            format!(
                ", or lay the land in larger faces (they are {face} m) or bring the finer land's reach in"
            )
        });
        return Err(format!(
            "{label} makes a course of {} bytes, the game's room for a course is {MOD_COURSE_ROOM}: shorten the road or space its bends out{finer}",
            file.len(),
        ));
    }
    Ok(file)
}

/// `lines` with the lines tied to a road laid along it as it is now (cut at the junctions and
/// fords), and what is to be told; a line whose road is not among `now` stays where it is.
pub fn retied(
    mut lines: Vec<Line>,
    now: &[(Line, Road)],
    overrides: &[PlaceOverride],
) -> Result<(Vec<Line>, Vec<String>), String> {
    // The roads are worked out again only for the lines tied to them: it takes about as long as the
    // build itself, and with no tied line there is nothing to place.
    if lines.iter().all(|l| l.tie.is_none()) {
        return Ok((lines, Vec::new()));
    }
    let for_build: Vec<(&Line, Road)> = now.iter().map(|(l, r)| (l, *r)).collect();
    let worked = road_line::tie_roads(&for_build, overrides).map_err(|e| e.0)?;
    let mut told: Vec<String> = Vec::new();
    for l in &mut lines {
        let Some(tie) = l.tie else { continue };
        let Some(at) = now.iter().position(|(r, _)| r.id == tie.road) else {
            told.push(format!(
                "{}: its road line is gone, it stays where it is",
                l.label()
            ));
            continue;
        };
        let tied = retie(&tie, &worked[at], &l.label()).map_err(|e| e.0)?;
        l.points = tied.points;
        told.extend(tied.notes);
    }
    Ok((lines, told))
}

/// `lines` as they are on the new stage: none has made anything there yet, and the road lines laid
/// (`roads`) are built, each remembering the points and settings it was made from.
pub fn marked_built(lines: &mut [Line], roads: &[Line]) {
    for l in lines {
        l.owned.clear();
        l.replaced.clear();
        l.made_for = None;
        if let Spec::Road(r) = l.spec
            && roads.iter().any(|b| b.id == l.id)
        {
            l.made_for = Some(l.fingerprint());
            l.built_from = Some(RoadMade {
                points: l.points.clone(),
                road: r,
            });
        }
    }
}

/// The lines that are not roads, in the order they are to be applied again on a new stage so that
/// it ends as building them again by hand would: as they were last built on the stage before (each
/// line built again lays its faces after all the others', so the line whose first face of its own
/// building comes first was built first), then those that had built nothing, by their numbers. A
/// line built after another can stand on what the other made (a fence on a stream's banks).
pub fn others_in_order(lines: &[Line]) -> Vec<u32> {
    let mut others: Vec<(u32, u32)> = lines
        .iter()
        .filter(|l| !matches!(l.spec, Spec::Road(_)))
        .map(|l| {
            // Faces edited by hand were kept from an earlier building and keep their numbers.
            let first_of = |built: &dyn Fn(&Owned) -> bool| {
                l.owned.iter().filter(|o| built(o)).map(|o| o.face).min()
            };
            let first = first_of(&|o| !o.kept)
                .or_else(|| first_of(&|_| true))
                .unwrap_or(u32::MAX);
            (first, l.id)
        })
        .collect();
    others.sort_unstable();
    others.into_iter().map(|(_, id)| id).collect()
}

/// What the road line's Apply says (`before`) once the other lines are built again on the new
/// stage: how many were, and those that were not (each named with its reason), which stay lines.
pub fn reapplied_message(before: &str, built: usize, refused: &[String]) -> String {
    let mut message = format!("{before} ({built} line(s) built again)");
    if !refused.is_empty() {
        message.push_str(&format!(
            " - NOT BUILT AGAIN, kept as lines: {}",
            refused.join("; ")
        ));
    }
    message
}

/// The new stage as the editor goes on from it.
pub struct Finished {
    /// The course file.
    pub file: Vec<u8>,
    /// The lines kept beside it.
    pub side: Option<Sidecar>,
    /// The lines that are not roads: they stood on the ground replaced and are applied again.
    pub others: Vec<u32>,
    /// What the tied lines have to tell.
    pub told: Vec<String>,
    /// The most faces one view of the race holds, and where (none with no road).
    pub most_in_view: Option<MostInView>,
}

/// The stage `laid` as a course file with the lines `lines` (the stage's, as they were) beside it.
/// `stage` is the game's stage the course is of, `extras` what the course carries, `label` the name
/// of the line applied, `reach` the most reach of the view's grid the stage's draw distance levels
/// give (`view_room::most_reach`). Refused past the game's rooms: for the course, and for the faces
/// one view holds (`in_view`).
pub fn finish(
    laid: &Laid,
    lines: &[Line],
    stage: u32,
    extras: &Extras,
    label: &str,
    reach: u32,
) -> Result<Finished, String> {
    let file = course_file(&laid.built, extras, label)?;
    let most_in_view = in_view(&laid.built, &laid.roads, &file, reach, label)?;
    let others = others_in_order(lines);
    let (mut lines, told) = retied(lines.to_vec(), &laid.now, &laid.told)?;
    marked_built(&mut lines, &laid.roads);
    let mut list = EditList::new(stage);
    list.lines = lines;
    list.junctions.clone_from(&laid.told);
    let kept = laid.generated.to_file(extras).map_err(|e| e.0)?;
    let side = line_sidecar::make(&laid.built.image, &list, extras, &file)
        .map_err(|e| e.0)?
        .map(|side| side.with_laid(Some(kept)));
    Ok(Finished {
        file,
        side,
        others,
        told,
        most_in_view,
    })
}

/// The most faces one view of the race holds on the course file `file` built of `built`, from the
/// places along the road lines `roads` (`view_room`). Refused, naming the place and what to do,
/// past the view's room (`label` names the line applied).
pub fn in_view(
    built: &Built,
    roads: &[Line],
    file: &[u8],
    reach: u32,
    label: &str,
) -> Result<Option<MostInView>, String> {
    let course = crate::race::extended_course::split(file).map_err(|e| e.0.to_owned())?;
    let places = view_room::places_along(view_room::roads_of(roads));
    let most =
        view_room::most_in_view(course.course, reach, &places).map_err(|e| e.0.to_owned())?;
    if let Some(most) = most.as_ref().filter(|m| !m.fits()) {
        let finer = built.land_face.map_or(String::new(), |face| {
            format!(
                ": lay the land in larger faces (they are {face} m) or bring the finer land's reach in"
            )
        });
        return Err(format!(
            "{label} makes a course whose view at {}, {:.0} m along it, may hold {} faces, and the game's view holds {}{finer}",
            most.at.road,
            most.at.along,
            most.faces,
            crate::race::faces::MOST_VIEW_ENTRIES,
        ));
    }
    Ok(most)
}

/// What an Apply of the road line named `label` says when it is done.
pub fn message(label: &str, laid: &Laid, finished: &Finished) -> String {
    let note = if finished.others.is_empty() {
        String::new()
    } else {
        format!(
            "; the stage's other {} line(s) are applied again on the new ground",
            finished.others.len()
        )
    };
    let note = if laid.waiting > 0 {
        format!(
            "{note}; {} road line(s) with no road yet were left out",
            laid.waiting
        )
    } else {
        note
    };
    let tied = if finished.told.is_empty() {
        String::new()
    } else {
        format!("; {}", finished.told.join("; "))
    };
    let sculpt = if laid.sculpted == 0 {
        String::new()
    } else {
        format!(
            "; {} point(s) of the sculpted ground carried over",
            laid.sculpted
        )
    };
    let kept = if laid.carried.is_empty() {
        String::new()
    } else {
        format!("; {}", laid.carried.summary())
    };
    let kept = match junction_notes_tail(&laid.built.notes) {
        Some(tail) => format!("{kept}; {tail}"),
        None => kept,
    };
    // The stage's size against the game's rooms, which land laid finer may come near.
    let laid_in = laid.built.land_face.map_or(String::new(), |face| {
        format!(" (the land laid in {face} m faces)")
    });
    let in_view = finished
        .most_in_view
        .as_ref()
        .map_or(String::new(), |m| format!("; {}", m.told()));
    let land = format!(
        "; {} faces of the game's {}, the course {:.1} MB of its {:.0} MB{laid_in}{in_view}",
        laid.built.image.faces.len(),
        check::MOST_FACES,
        finished.file.len() as f64 / MEGABYTE,
        MOD_COURSE_ROOM as f64 / MEGABYTE
    );
    format!(
        "{label} built: the stage is made again, {:.0} m between the start line and the finish line, {} checkpoints, {} split(s){note}{tied}{sculpt}{land}{kept} (Ctrl+Z takes it back)",
        laid.built.length, laid.built.span, laid.built.splits
    )
}

/// What marks a build's note as telling of a junction laid by claims (the other notes tell of
/// junctions laid as hubs: sidewalks on one road only, and the like).
const BY_CLAIMS: &str = "laid by claims";

/// How many of a build's notes tell of a junction laid by claims.
fn junctions_by_claims(notes: &[String]) -> usize {
    notes.iter().filter(|n| n.contains(BY_CLAIMS)).count()
}

/// What an Apply's message says of the build's notes about junctions, none where there are none:
/// plainer junctions only where some were laid by claims.
pub fn junction_notes_tail(notes: &[String]) -> Option<String> {
    let plainer = junctions_by_claims(notes);
    if notes.is_empty() {
        None
    } else if plainer == 0 {
        Some(format!(
            "{} note(s) about junctions (the Lines panel)",
            notes.len()
        ))
    } else {
        Some(format!(
            "{plainer} junction(s) could not be laid as curved hubs and are plainer (why: the Lines panel)"
        ))
    }
}

/// The heading over the build's notes about junctions in the Lines panel: a warning of junctions
/// that may look wrong only where some were laid by claims.
pub fn junction_notes_heading(notes: &[String]) -> String {
    let plainer = junctions_by_claims(notes);
    if plainer == 0 {
        format!("{} note(s) about junctions:", notes.len())
    } else {
        format!(
            "Warning: {} note(s) about junctions, {plainer} of them laid by claims, not as a curved hub (such a junction may look wrong at its corner; the stage still saves):",
            notes.len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::edits::Base;
    use super::super::image::{FaceBytes, Point, is_drawn};
    use super::super::lines::{Ground, LinePoint, Wall, build_wall};
    use super::*;
    use crate::race::extended_course::ExtraTexture;
    use crate::race::faces::BYTE_TEXTURES;
    use crate::stage_edit::road_sections::RoadSection;

    const STAGE: u32 = 3;
    /// The view's reach the tests' stage gives (the game's stages hold 4 to 12).
    const TEST_REACH: u32 = 12;

    fn look(texture: u16) -> Look {
        Look {
            kind: 4,
            texture,
            ..Look::default()
        }
    }

    fn settings(main: bool) -> Road {
        Road {
            first: RoadSection {
                road: look(0x44),
                verge: look(0x50),
                ..RoadSection::default()
            },
            ground: look(0x57),
            main,
            ..Road::default()
        }
    }

    fn road_line(id: u32, main: bool, metres: &[(i32, i32)]) -> Line {
        let mut line = Line::new(id, Spec::Road(settings(main)));
        line.points = metres
            .iter()
            .map(|&(x, z)| LinePoint::new(x * 1000, z * 1000))
            .collect();
        line
    }

    /// A main road of gentle curves with one bend of radius 30 m.
    fn curved() -> Line {
        let mut line = road_line(
            1,
            true,
            &[
                (0, 0),
                (80, 20),
                (160, 0),
                (240, 0),
                (320, 0),
                (400, 0),
                (400, 120),
            ],
        );
        line.points[5].radius = Some(30_000);
        line
    }

    /// A straight main road east with a square corner at (320, 0) turning north.
    fn cornered() -> Line {
        let mut line = road_line(
            1,
            true,
            &[
                (0, 0),
                (80, 0),
                (160, 0),
                (240, 0),
                (320, 0),
                (320, 80),
                (320, 160),
            ],
        );
        line.points[4].corner = Some(2000);
        line
    }

    /// A side road leaving the main road's point (160, 0) to the south: a T.
    fn tee(id: u32) -> Line {
        let mut line = road_line(id, false, &[(160, 0), (160, -70)]);
        line.points[0].corner = Some(3000);
        line
    }

    /// A side road across the main road at (240, 0): crossroads.
    fn across(id: u32) -> Line {
        road_line(id, false, &[(240, -70), (240, 0), (240, 70)])
    }

    fn fence(id: u32) -> Line {
        let mut line = Line::new(
            id,
            Spec::Wall(Wall {
                texture: 0x50,
                ..Wall::default()
            }),
        );
        line.points = vec![
            LinePoint::new(60_000, 30_000),
            LinePoint::new(90_000, 34_000),
        ];
        line
    }

    /// A flat stage as New stage makes it, holding `lines` (none built).
    fn stage(lines: Vec<Line>) -> (CourseImage, Session) {
        let mut image = new_stage::flat(FlatSpec {
            road: look(0x44),
            ground: look(0x57),
            span: 40,
        })
        .unwrap();
        let mut session = Session::new(EditList::new(STAGE), Base::of(&image));
        session.set_lines(&mut image, lines);
        (image, session)
    }

    /// What an Apply made, in numbers.
    #[derive(Debug, PartialEq)]
    struct Pin {
        bytes: usize,
        check: u32,
        message: String,
    }

    struct Applied {
        laid: Laid,
        finished: Finished,
        extras: Vec<ExtraTexture>,
        pin: Pin,
    }

    fn apply_with(
        image: &CourseImage,
        session: &Session,
        records: &[(u16, [u8; 0x80])],
        extras: Vec<ExtraTexture>,
        id: u32,
    ) -> Result<Applied, String> {
        apply_laid(image, session, records, extras, id, None, None)
    }

    /// An Apply with the gates' posts, after `before` (the Apply the stage came from, if any: its
    /// laid record is kept with the stage).
    fn apply_gated(
        image: &CourseImage,
        session: &Session,
        before: Option<&Applied>,
        id: u32,
        kit: Option<GateKit>,
    ) -> Result<Applied, String> {
        let laid = before.map(|b| {
            let kept = b.finished.side.as_ref().unwrap().laid.clone().unwrap();
            CourseImage::parse_file(&kept).unwrap().0
        });
        apply_laid(image, session, &[], Vec::new(), id, laid, kit)
    }

    /// An Apply with what the stage's last Apply laid (`laid`) kept with it.
    fn apply_laid(
        image: &CourseImage,
        session: &Session,
        records: &[(u16, [u8; 0x80])],
        extras: Vec<ExtraTexture>,
        id: u32,
        laid: Option<CourseImage>,
        kit: Option<GateKit>,
    ) -> Result<Applied, String> {
        let mut base = vec![0u32; BYTE_TEXTURES];
        for (n, kind) in base.iter_mut().enumerate() {
            *kind = 1000 + n as u32;
        }
        let mut extras = extras;
        let mut textures = Textures {
            records,
            base: &base,
            extras: &mut extras,
            listed: &[],
        };
        let laid = lay(image, session, &mut textures, id, laid, kit)?;
        let label = session.line(id).map(Line::label).unwrap_or_default();
        let carried = Extras {
            textures: extras.clone(),
            ..Extras::default()
        };
        let finished = finish(&laid, session.lines(), STAGE, &carried, &label, TEST_REACH)?;
        let pin = Pin {
            bytes: finished.file.len(),
            check: line_sidecar::check_number(&finished.file),
            message: message(&label, &laid, &finished),
        };
        Ok(Applied {
            laid,
            finished,
            extras,
            pin,
        })
    }

    #[test]
    fn lines_with_no_tie_are_kept_as_they_are_without_the_roads_worked_out_again() {
        let lines = vec![curved(), tee(2), fence(3)];
        // `now` names no road: working the roads out for a tie would find none, and nothing is told.
        let (kept, told) = retied(lines.clone(), &[], &[]).unwrap();
        assert_eq!(kept.len(), lines.len());
        assert!(kept.iter().zip(&lines).all(|(a, b)| a.points == b.points));
        assert!(told.is_empty());
    }

    fn apply(image: &CourseImage, session: &Session, id: u32) -> Result<Applied, String> {
        apply_with(image, session, &[], Vec::new(), id)
    }

    /// The editor going on from an Apply: the course without what the lines made, and the session.
    fn go_on(applied: &Applied) -> (CourseImage, Session) {
        let side = applied.finished.side.as_ref().expect("lines beside it");
        let (mut image, _, list) = line_sidecar::open(side, &applied.finished.file).unwrap();
        let base = Base::of(&image);
        list.apply_keeping_removed(&mut image).unwrap();
        (image, Session::new(list, base))
    }

    #[test]
    fn a_stage_not_made_here_and_one_with_no_main_road_are_refused() {
        let (image, session) = stage(vec![road_line(1, false, &[(0, 0), (100, 0)])]);
        assert_eq!(apply(&image, &session, 1).err().unwrap(), NO_MAIN_ROAD);
        let other = super::super::image::tests::straight(6, 10, 10);
        let session = Session::new(EditList::new(STAGE), Base::of(&other));
        assert_eq!(apply(&other, &session, 1).err().unwrap(), NOT_MADE_HERE);
    }

    #[test]
    fn a_road_line_with_no_road_yet_waits_unless_it_is_the_one_applied() {
        let lines = vec![
            curved(),
            road_line(2, false, &[(160, 0)]),
            road_line(3, false, &[]),
            fence(4),
        ];
        let (roads, waiting) = roads_to_lay(&lines, 1);
        assert_eq!(roads.iter().map(|l| l.id).collect::<Vec<_>>(), vec![1]);
        assert_eq!(waiting, 2);
        let (roads, waiting) = roads_to_lay(&lines, 2);
        assert_eq!(roads.iter().map(|l| l.id).collect::<Vec<_>>(), vec![1, 2]);
        assert_eq!(waiting, 1);
        assert_eq!(
            main_road(&roads).map(|(l, r)| (l.id, r.main)),
            Some((1, true))
        );
        assert_eq!(road_lines(&lines).len(), 3);
    }

    #[test]
    fn a_curved_road_with_a_bend_radius_is_made_as_it_was() {
        let (image, session) = stage(vec![curved()]);
        let applied = apply(&image, &session, 1).unwrap();
        assert_eq!(
            applied.pin,
            Pin {
                bytes: 58344,
                check: 3_117_020_820,
                message: "Road line 1 built: the stage is made again, 513 m between the start line and the finish line, 64 checkpoints, 2 split(s); 719 faces of the game's 524287, the course 0.1 MB of its 64 MB; most faces in one view: 719 of 65536, at Road line 1, 0 m along it (Ctrl+Z takes it back)".to_owned(),
            }
        );
        assert_eq!(applied.laid.sculpted, 0);
        assert!(
            applied.laid.carried.is_empty(),
            "{:?}",
            applied.laid.carried
        );
        assert!(applied.finished.others.is_empty());
        // The line is built and remembers what it was made from.
        let (_, session) = go_on(&applied);
        let line = session.line(1).unwrap();
        assert!(line.is_built());
        assert_eq!(
            line.built_from.as_ref().map(|m| m.points.clone()),
            Some(curved().points)
        );
    }

    #[test]
    fn a_square_corner_a_t_and_crossroads_are_made_as_they_were() {
        let (image, session) = stage(vec![cornered(), tee(2), across(3), fence(4)]);
        let applied = apply(&image, &session, 1).unwrap();
        assert_eq!(
            applied.pin,
            Pin {
                bytes: 81936,
                check: 1_264_543_572,
                message: "Road line 1 built: the stage is made again, 480 m between the start line and the finish line, 60 checkpoints, 1 split(s); the stage's other 1 line(s) are applied again on the new ground; 954 faces of the game's 524287, the course 0.1 MB of its 64 MB; most faces in one view: 954 of 65536, at Road line 1, 0 m along it (Ctrl+Z takes it back)".to_owned(),
            }
        );
        assert_eq!(applied.finished.others, vec![4]);
        // The fence made nothing yet on the new stage, the roads are built.
        let (_, session) = go_on(&applied);
        assert!(!session.line(4).unwrap().is_built());
        assert!(
            [1, 2, 3]
                .iter()
                .all(|&id| session.line(id).unwrap().is_built())
        );
    }

    fn post(slot: u8) -> FaceBytes {
        let mut record = [0u8; super::super::image::FACE];
        record[0] = super::super::image::MARKER;
        record[1] = slot;
        record
    }

    fn posts(image: &CourseImage) -> Vec<FaceBytes> {
        image
            .faces
            .iter()
            .filter(|f| super::super::look::is_object(f))
            .copied()
            .collect()
    }

    #[test]
    fn gates_are_the_roads_own_and_a_moved_post_is_hand_work() {
        let kit = GateKit {
            start: post(40),
            split: post(41),
        };
        let (image, session) = stage(vec![curved()]);
        let first = apply_gated(&image, &session, None, 1, Some(kit.clone())).unwrap();
        // Two posts at the start line, at each split and at the finish line.
        let made = posts(&first.laid.built.image);
        let splits = first.laid.built.splits;
        assert_eq!(made.len(), 2 * (splits + 2));
        assert_eq!(made.iter().filter(|r| r[1] == 40).count(), 4);
        assert_eq!(made.iter().filter(|r| r[1] == 41).count(), 2 * splits);
        // The start pair and the finish pair are turned half a turn apart.
        let yaws: Vec<u8> = made.iter().filter(|r| r[1] == 40).map(|r| r[8]).collect();
        assert_eq!(yaws[0], yaws[1]);
        assert_eq!(yaws[2], yaws[3]);
        assert!(yaws[0].wrapping_add(128).abs_diff(yaws[2]) < 64);
        // Applied again with nothing moved: the posts are the road's, none is hand work.
        let (image, session) = go_on(&first);
        let again = apply_gated(&image, &session, Some(&first), 1, Some(kit.clone())).unwrap();
        assert_eq!(again.laid.carried.objects, 0, "{:?}", again.laid.carried);
        assert_eq!(posts(&again.laid.built.image).len(), made.len());
        // A post the player moved stays where it was put; the road's own is not made twice.
        let (mut image, mut session) = go_on(&first);
        let moved = image
            .faces
            .iter()
            .position(|f| super::super::look::is_object(f) && f[1] == 41)
            .unwrap();
        let point = super::super::image::dword(&image.faces[moved], 4) as usize;
        let was = image.points[point];
        session
            .move_points(
                &mut image,
                &[(point as u32, [was[0] + 5 * UNIT, was[1], was[2]])],
            )
            .unwrap();
        let after = apply_gated(&image, &session, Some(&first), 1, Some(kit.clone())).unwrap();
        assert_eq!(after.laid.carried.objects, 1, "{:?}", after.laid.carried);
        assert_eq!(posts(&after.laid.built.image).len(), made.len() - 1 + 1);
        // Gates off: the posts the line made are taken away, none is carried.
        let mut off = session.line(1).unwrap().clone();
        let Spec::Road(r) = off.spec else {
            unreachable!()
        };
        off.spec = Spec::Road(Road { gates: false, ..r });
        let (mut image, mut session) = go_on(&first);
        session.set_lines(&mut image, vec![off]);
        let gone = apply_gated(&image, &session, Some(&first), 1, Some(kit)).unwrap();
        assert!(posts(&gone.laid.built.image).is_empty());
        assert_eq!(gone.laid.carried.objects, 0);
    }

    #[test]
    fn a_road_left_out_is_told_and_stays_unbuilt() {
        let (image, session) = stage(vec![curved(), road_line(2, false, &[(160, 0)])]);
        let applied = apply(&image, &session, 1).unwrap();
        assert!(
            applied
                .pin
                .message
                .contains("; 1 road line(s) with no road yet were left out"),
            "{}",
            applied.pin.message
        );
        let (_, session) = go_on(&applied);
        assert!(session.line(2).unwrap().built_from.is_none());
    }

    #[test]
    fn hand_work_and_a_fence_are_carried_to_the_stage_made_again() {
        let (image, session) = stage(vec![curved(), fence(2)]);
        let first = apply(&image, &session, 1).unwrap();
        let (mut image, mut session) = go_on(&first);
        // The fence is applied again on the new ground, as the editor does after the Apply.
        let line = session.line(2).unwrap().clone();
        let Spec::Wall(wall) = line.spec else {
            unreachable!()
        };
        let wall = Wall {
            snap: false,
            ..wall
        };
        let ground = Ground::new(&image, |_| true);
        let made = build_wall(&line, &wall, &ground, &image, &|_| false, &HashSet::new()).unwrap();
        session
            .apply_line(&mut image, 2, &made, &Extras::default())
            .unwrap();
        // By hand: a ground face far from the road takes another picture, one is taken away.
        let ground_look = strip_look(look(0x57));
        let far: Vec<u32> = image
            .faces
            .iter()
            .enumerate()
            .filter(|(_, f)| {
                is_drawn(f)
                    && Look::of(f) == ground_look
                    && image.corners(f).iter().all(|p| {
                        let x = f64::from(p[0]) / f64::from(UNIT);
                        (100.0..140.0).contains(&x)
                    })
            })
            .map(|(n, _)| n as u32)
            .collect();
        assert!(far.len() >= 2, "{}", far.len());
        session
            .change_looks(&mut image, &[far[0]], |l| Look { texture: 0x58, ..l })
            .unwrap();
        session.remove(&mut image, far[1]).unwrap();
        // The road changes (a point moved) and is applied again.
        let mut lines = session.lines().to_vec();
        lines[0].points[1].z = 30_000;
        session.set_lines(&mut image, lines);
        let kept = first.finished.side.as_ref().unwrap().laid.clone().unwrap();
        let laid = CourseImage::parse_file(&kept).unwrap().0;
        let again = apply_laid(&image, &session, &[], Vec::new(), 1, Some(laid), None).unwrap();
        assert_eq!(
            again.pin,
            Pin {
                bytes: 59008,
                check: 2_559_429_568,
                message: "Road line 1 built: the stage is made again, 519 m between the start line and the finish line, 65 checkpoints, 2 split(s); the stage's other 1 line(s) are applied again on the new ground; 727 faces of the game's 524287, the course 0.1 MB of its 64 MB; most faces in one view: 727 of 65536, at Road line 1, 0 m along it; hand work kept: 1 look change(s), 1 removal(s) (Ctrl+Z takes it back)".to_owned(),
            }
        );
        assert!(!again.laid.carried.unfit);
        assert_eq!(
            (again.laid.carried.looks, again.laid.carried.removed),
            (1, 1)
        );
        // What the fence made is not the player's work: it is not carried, the fence is built again.
        assert_eq!(again.laid.carried.faces, 0);
        assert_eq!(again.finished.others, vec![2]);
    }

    #[test]
    fn a_stage_laid_again_from_its_lines_alone_keeps_no_hand_work_and_says_what_it_leaves_out() {
        let (image, session) = stage(vec![curved()]);
        let first = apply(&image, &session, 1).unwrap();
        let (mut image, mut session) = go_on(&first);
        let kept = first.finished.side.as_ref().unwrap().laid.clone().unwrap();
        let laid = CourseImage::parse_file(&kept).unwrap().0;
        // Nothing done by hand: nothing to leave out.
        let (none, sculpted) = hand_work_of(&image, &session, Some(&laid)).unwrap();
        assert!(none.is_empty() && sculpted == 0, "{none:?} {sculpted}");
        // By hand: a ground face takes another picture, another is taken away.
        let ground_look = strip_look(look(0x57));
        let far: Vec<u32> = image
            .faces
            .iter()
            .enumerate()
            .filter(|(_, f)| {
                is_drawn(f)
                    && Look::of(f) == ground_look
                    && image.corners(f).iter().all(|p| {
                        let x = f64::from(p[0]) / f64::from(UNIT);
                        (100.0..140.0).contains(&x)
                    })
            })
            .map(|(n, _)| n as u32)
            .collect();
        session
            .change_looks(&mut image, &[far[0]], |l| Look { texture: 0x58, ..l })
            .unwrap();
        session.remove(&mut image, far[1]).unwrap();
        let (hand, _) = hand_work_of(&image, &session, Some(&laid)).unwrap();
        assert_eq!((hand.looks, hand.removed), (1, 1), "{hand:?}");
        assert_eq!(hand.kept.len(), 2, "{:?}", hand.kept);
        assert!(
            hand.kept
                .iter()
                .any(|k| k.starts_with("a face taken away at"))
        );
        // Without a record of what the lines laid, the hand work cannot be told.
        assert!(hand_work_of(&image, &session, None).is_none());
        // Laid again from the lines alone: the same stage the lines make on their own, also
        // with no record (a stage whose record was lost is mended this way).
        let mut base = vec![0u32; BYTE_TEXTURES];
        for (n, kind) in base.iter_mut().enumerate() {
            *kind = 1000 + n as u32;
        }
        let mut extras = Vec::new();
        let mut textures = Textures {
            records: &[],
            base: &base,
            extras: &mut extras,
            listed: &[],
        };
        let plan = plan_bare(&image, &session, &mut textures, 1, None).unwrap();
        let inputs = plan.inputs();
        assert!(inputs.was.is_none());
        let built = inputs.build_now(&RoadWork::new()).unwrap();
        let bare = lay_bare(plan, built);
        assert!(bare.carried.is_empty() && bare.sculpted == 0);
        assert_eq!(bare.generated, bare.built.image);
        assert_eq!(
            bare.built.image.to_file(&Extras::default()).unwrap(),
            laid.to_file(&Extras::default()).unwrap()
        );
    }

    /// The ground faces far from the road given another picture: what a builder of another time
    /// would have made of them.
    fn other_builder(image: &mut CourseImage) -> usize {
        let ground_look = strip_look(look(0x57));
        let mut changed = 0;
        for n in 0..image.faces.len() {
            let f = image.faces[n];
            if is_drawn(&f)
                && Look::of(&f) == ground_look
                && image.corners(&f).iter().all(|p| {
                    let x = f64::from(p[0]) / f64::from(UNIT);
                    (100.0..140.0).contains(&x)
                })
            {
                Look {
                    texture: 0x58,
                    ..ground_look
                }
                .put(&mut image.faces[n]);
                changed += 1;
            }
        }
        changed
    }

    /// What the faces whose corners all lie where `inside` says are, as the stage shows them: each
    /// face's bytes with the numbers of its points left out, and its corners' places. Sorted.
    fn region_of(
        image: &CourseImage,
        inside: impl Fn([f64; 2]) -> bool,
    ) -> Vec<(Vec<u8>, Vec<Point>)> {
        let mut out = Vec::new();
        for f in &image.faces {
            let places = if super::super::look::is_object(f) {
                image.corner(f, 0).into_iter().collect()
            } else if is_drawn(f) {
                image.corners(f)
            } else {
                continue;
            };
            if places.is_empty()
                || !places.iter().all(|p| {
                    inside([
                        f64::from(p[0]) / f64::from(UNIT),
                        f64::from(p[2]) / f64::from(UNIT),
                    ])
                })
            {
                continue;
            }
            let mut bytes = f.to_vec();
            let width = if super::super::look::is_object(f) {
                8
            } else {
                20
            };
            bytes[4..width].fill(0);
            if super::super::look::is_object(f) {
                bytes[super::super::look::OBJECT_GROUND..super::super::look::OBJECT_GROUND + 4]
                    .fill(0);
            }
            out.push((bytes, places));
        }
        out.sort();
        out
    }

    #[test]
    fn changing_one_road_leaves_what_stands_by_another_road_as_it_was() {
        let mut far = road_line(2, false, &[(40, -90), (120, -90), (200, -90)]);
        far.points[0].corner = None;
        let (image, session) = stage(vec![curved(), far, fence(3)]);
        let first = apply(&image, &session, 1).unwrap();
        let (mut image, mut session) = go_on(&first);
        let put_fence = |image: &mut CourseImage, session: &mut Session| {
            let mut line = session.line(3).unwrap().clone();
            line.points = vec![
                LinePoint::new(60_000, -80_000),
                LinePoint::new(130_000, -82_000),
            ];
            let Spec::Wall(wall) = line.spec else {
                unreachable!()
            };
            let wall = Wall {
                snap: false,
                ..wall
            };
            let ground = Ground::new(image, |_| true);
            let made =
                build_wall(&line, &wall, &ground, image, &|_| false, &HashSet::new()).unwrap();
            session
                .apply_line(image, 3, &made, &Extras::default())
                .unwrap();
        };
        let mut lines = session.lines().to_vec();
        lines[2].points = vec![
            LinePoint::new(60_000, -80_000),
            LinePoint::new(130_000, -82_000),
        ];
        session.set_lines(&mut image, lines);
        put_fence(&mut image, &mut session);
        // By hand beside the far road: a face given another picture, and an object.
        let ground_look = strip_look(look(0x57));
        let theirs = (0..image.faces.len())
            .find(|&n| {
                let f = &image.faces[n];
                is_drawn(f)
                    && Look::of(f) == ground_look
                    && image.corners(f).iter().all(|p| {
                        let (x, z) = (
                            f64::from(p[0]) / f64::from(UNIT),
                            f64::from(p[2]) / f64::from(UNIT),
                        );
                        (60.0..140.0).contains(&x) && z < -50.0
                    })
            })
            .expect("a ground face beside the far road") as u32;
        session
            .change_looks(&mut image, &[theirs], |l| Look { texture: 0x58, ..l })
            .unwrap();
        let mut record = [0u8; 0x40];
        record[0] = super::super::image::MARKER;
        record[1] = 5;
        record[super::super::look::OBJECT_YAW] = 64;
        let number = image.points.len() as u32;
        image.points.push([100 * UNIT, 10 * UNIT, -66 * UNIT]);
        record[4..8].copy_from_slice(&number.to_le_bytes());
        image.faces.push(record);
        let by_far_road = |p: [f64; 2]| p[1] < -45.0;
        let before = region_of(&image, by_far_road);
        assert!(before.len() > 20);
        // The near road changes; the stage is made again.
        let kept = first.finished.side.as_ref().unwrap().laid.clone().unwrap();
        let laid = CourseImage::parse_file(&kept).unwrap().0;
        let mut lines = session.lines().to_vec();
        lines[0].points[1].z = 30_000;
        session.set_lines(&mut image, lines);
        let again = apply_laid(&image, &session, &[], Vec::new(), 1, Some(laid), None).unwrap();
        let (mut image, mut session) = go_on(&again);
        put_fence(&mut image, &mut session);
        let after = region_of(&image, by_far_road);
        assert_eq!(before.len(), after.len());
        for (b, a) in before.iter().zip(&after) {
            assert_eq!(b, a);
        }
    }

    #[test]
    fn a_builder_that_changed_since_the_last_apply_leaves_no_false_hand_work() {
        let (image, session) = stage(vec![curved()]);
        let first = apply(&image, &session, 1).unwrap();
        // The stage as an older builder made it: some ground faces had another picture, and the
        // stage kept that as what the roads laid.
        let (mut old_image, old_session) = go_on(&first);
        assert!(other_builder(&mut old_image) >= 2);
        let kept = first.finished.side.as_ref().unwrap().laid.clone().unwrap();
        let mut laid = CourseImage::parse_file(&kept).unwrap().0;
        other_builder(&mut laid);
        // Applied again with no change by the player: nothing is hand work, and the stage is the
        // new builder's.
        let again = apply_laid(
            &old_image,
            &old_session,
            &[],
            first.extras.clone(),
            1,
            Some(laid.clone()),
            None,
        )
        .unwrap();
        assert!(again.laid.carried.is_empty(), "{:?}", again.laid.carried);
        // A stage whose roads were laid before and that kept no record of it is refused.
        assert_eq!(
            apply_laid(
                &old_image,
                &old_session,
                &[],
                first.extras.clone(),
                1,
                None,
                None
            )
            .err()
            .unwrap(),
            NO_RECORD
        );
        // What the player changed is still carried: one face given a look of their own.
        let (mut hand_image, mut hand_session) = (old_image.clone(), old_session);
        let theirs = hand_image
            .faces
            .iter()
            .enumerate()
            .find(|(_, f)| {
                is_drawn(f)
                    && Look::of(f) == strip_look(look(0x57))
                    && hand_image.corners(f).iter().all(|p| {
                        let x = f64::from(p[0]) / f64::from(UNIT);
                        (200.0..230.0).contains(&x)
                    })
            })
            .map(|(n, _)| n as u32)
            .expect("a ground face");
        hand_session
            .change_looks(&mut hand_image, &[theirs], |l| Look { texture: 0x59, ..l })
            .unwrap();
        let with_hand = apply_laid(
            &hand_image,
            &hand_session,
            &[],
            first.extras.clone(),
            1,
            Some(laid),
            None,
        )
        .unwrap();
        assert_eq!(
            with_hand.laid.carried.looks, 1,
            "{:?}",
            with_hand.laid.carried
        );
        // What was laid is kept with the new stage for the next Apply.
        assert!(with_hand.finished.side.as_ref().unwrap().laid.is_some());
    }

    #[test]
    fn the_test_of_hand_work_leaves_out_what_lines_made_and_what_was_taken_away() {
        let (mut image, mut session) = stage(vec![curved(), fence(2)]);
        let mut lines = session.lines().to_vec();
        lines[1].owned.push(super::super::lines::Owned {
            face: 5,
            hash: 0,
            kept: false,
        });
        lines[1].replaced.push(7);
        session.set_lines(&mut image, lines);
        session.remove(&mut image, 7).unwrap();
        session.remove(&mut image, 9).unwrap();
        let skip = hand_work(&session);
        assert!(skip(5), "made by a line");
        assert!(!skip(7), "cut by a line: it makes it again");
        assert!(skip(9), "taken away by hand");
        assert!(!skip(11));
    }

    #[test]
    fn a_road_picture_laid_from_the_world_is_turned() {
        let mut world = [0u8; 0x80];
        world[super::super::placement::MAPPING_AT] = 2;
        let records = [(0x44u16, world)];
        let (image, session) = stage(vec![cornered(), tee(2)]);
        let applied = apply_with(&image, &session, &records, Vec::new(), 1).unwrap();
        assert_eq!(applied.extras.len(), 1);
        assert_eq!(applied.extras[0].kind, 1000 + 0x44);
        assert!(
            applied
                .laid
                .now
                .iter()
                .all(|(_, r)| r.first.road.texture == BYTE_TEXTURES as u16)
        );
        // The lines keep the looks the player gave them.
        let (_, session) = go_on(&applied);
        let Spec::Road(kept) = session.line(1).unwrap().spec else {
            unreachable!()
        };
        assert_eq!(kept.first.road, look(0x44));
    }

    #[test]
    fn a_tied_line_whose_road_is_gone_stays_and_says_so() {
        let mut tied = fence(2);
        tied.tie = Some(tie(9));
        let (lines, told) = retied(
            vec![curved(), tied.clone()],
            &[(curved(), settings(true))],
            &[],
        )
        .unwrap();
        assert_eq!(lines[1].points, tied.points);
        assert_eq!(
            told,
            vec![format!(
                "{}: its road line is gone, it stays where it is",
                tied.label()
            )]
        );
    }

    /// A tie along 20 m to 120 m of road line `road`, 2 m to its left.
    fn tie(road: u32) -> super::super::lines_tie::Tie {
        super::super::lines_tie::Tie {
            road,
            side: super::super::road_line::RoadSide::Left,
            from: 20_000,
            to: 120_000,
            distance: 2000,
        }
    }

    #[test]
    fn a_line_tied_to_a_road_is_laid_along_it_again() {
        let mut tied = fence(2);
        tied.tie = Some(tie(1));
        let (image, session) = stage(vec![curved(), tied]);
        let applied = apply(&image, &session, 1).unwrap();
        let (_, session) = go_on(&applied);
        let points = &session.line(2).unwrap().points;
        assert_eq!(
            (
                points.len(),
                points.first().map(|p| (p.x, p.z)),
                points.last().map(|p| (p.x, p.z))
            ),
            (35, Some((21_039, -36)), Some((114_374, 6794)))
        );
    }

    #[test]
    fn a_course_larger_than_the_games_room_is_refused_naming_the_line() {
        let (image, session) = stage(vec![curved()]);
        let applied = apply(&image, &session, 1).unwrap();
        assert!(course_file(&applied.laid.built, &Extras::default(), "road line 1").is_ok());
        assert!(applied.finished.file.len() <= MOD_COURSE_ROOM);
    }

    #[test]
    fn only_junctions_laid_by_claims_are_told_as_plainer() {
        let sidewalks = "the junction on Secondary road line 2 62 m along it: Secondary road line 2 has sidewalks and Secondary road line 3 has none, so the kerb and the sidewalk follow the corners".to_owned();
        let claims = "Secondary road line 2 forks off Road line 1 at 16 degrees, 349 m along it: that junction is laid by claims, not as a curved hub (a hub needs at least 30 degrees)".to_owned();
        assert_eq!(junction_notes_tail(&[]), None);
        // Notes of junctions that are hubs speak of no claims and no plainer junction.
        let hubs = [sidewalks.clone(), sidewalks.clone()];
        let tail = junction_notes_tail(&hubs).unwrap();
        assert_eq!(tail, "2 note(s) about junctions (the Lines panel)");
        let heading = junction_notes_heading(&hubs);
        assert_eq!(heading, "2 note(s) about junctions:");
        assert!(!heading.contains("claims") && !heading.contains("Warning"));
        // One of three laid by claims: that one is counted.
        let mixed = [sidewalks.clone(), claims, sidewalks];
        let tail = junction_notes_tail(&mixed).unwrap();
        assert!(
            tail.starts_with("1 junction(s) could not be laid as curved hubs"),
            "{tail}"
        );
        let heading = junction_notes_heading(&mixed);
        assert!(
            heading.starts_with("Warning: 3 note(s) about junctions, 1 of them laid by claims"),
            "{heading}"
        );
    }

    #[test]
    fn other_lines_are_built_again_in_the_order_they_were_last_built() {
        let owning = |id: u32, faces: &[(u32, bool)]| {
            let mut line = fence(id);
            line.owned = faces
                .iter()
                .map(|&(face, kept)| Owned {
                    face,
                    hash: 0,
                    kept,
                })
                .collect();
            line
        };
        let lines = vec![
            road_line(1, true, &[(0, 0), (200, 0)]),
            // Built first, then built again last: its faces are now after the others'.
            owning(2, &[(900, false), (901, false)]),
            // Never built.
            fence(3),
            owning(4, &[(500, false)]),
            // A face kept from an earlier building (edited by hand) does not say when it was built.
            owning(5, &[(100, true), (700, false)]),
            // Only kept faces: those say it.
            owning(6, &[(300, true)]),
            fence(7),
        ];
        assert_eq!(others_in_order(&lines), vec![6, 4, 5, 2, 3, 7]);
    }

    #[test]
    fn lines_not_built_again_are_named_with_their_reasons() {
        assert_eq!(
            reapplied_message("road line 1 built", 2, &[]),
            "road line 1 built (2 line(s) built again)"
        );
        let refused = [
            "Wall line 3 (no ground under point 2)".to_owned(),
            "Poles line 5 (x)".to_owned(),
        ];
        assert_eq!(
            reapplied_message("built", 0, &refused),
            "built (0 line(s) built again) - NOT BUILT AGAIN, kept as lines: Wall line 3 (no ground under point 2); Poles line 5 (x)"
        );
    }
}
