//! What a road line's Apply does once its roads are built, from the stage's parts alone: the stage
//! laid on them and finished as a course file, that course opened as the stage the editor goes on
//! from, and the stage's other lines (walls, poles, streams), which stood on the ground replaced,
//! built again on the new ground. It changes nothing it is given, so the editor shows the stage as
//! it was until all of it is done and then takes the new one in one step; it runs on the thread
//! that built the roads.

use super::super::EditError;
use super::super::edits::{Base, EditList};
use super::super::image::CourseImage;
use super::super::line_sidecar;
use super::super::line_tool::other_lines::{self, PoleKind, StageTables};
use super::super::road_carry::Stuck;
use super::super::road_line::Built;
use super::super::road_work::CANCELLED;
use super::super::session::Session;
use super::super::trouble::Warning;
use super::{Plan, finish, lay_bare, lay_from, message};
use crate::mods::added::Assets;
use crate::race::extended_course::Extras;
use crate::race::loading::MOD_COURSE_ROOM;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// What the Apply settles: the stage as it is and what the new one is made with.
pub struct Settle {
    pub plan: Plan,
    /// The stage is laid from its lines alone (`lay_bare`).
    pub bare: bool,
    /// The stage as it is, with its edits (given back in `Settled::before`).
    pub image: CourseImage,
    pub session: Session,
    /// What the last Apply laid (the file kept beside the stage's lines), which hand work is told
    /// from.
    pub stored: Option<Vec<u8>>,
    /// What the new course carries, as a file names it (the gates' tables with it).
    pub carried: Extras,
    /// The game's stage the course is of, the name of the line applied, and the view's reach the
    /// stage's settings give.
    pub stage: u32,
    pub label: String,
    pub reach: u32,
    /// The models and pictures the mods in force add, with the game's numbers for them now.
    pub assets: std::sync::Arc<Assets>,
    /// The kinds of the stage's first textures, and its settings file as it is held.
    pub base: Vec<u32>,
    pub prefs: Vec<u8>,
    /// The edits are a game stage's edit list.
    pub edits: bool,
    /// What is known of each kind of object the stage's lines of poles stand (or why not).
    pub poles: Vec<(u32, Result<PoleKind, String>)>,
}

/// How far the settling is, for the one who waits, and whether it is asked to stop.
#[derive(Debug, Default)]
pub struct Watch {
    step: AtomicUsize,
    lines: AtomicUsize,
    done: AtomicUsize,
    cancelled: AtomicBool,
}

/// Where the settling is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Not begun (the roads are being built).
    Waiting,
    /// The stage is laid on the new roads, with the hand work carried over.
    Laying,
    /// The new course is written and opened.
    Finishing,
    /// The other lines are built again: how many are done, of how many.
    Lines { done: usize, of: usize },
}

impl Watch {
    pub fn step(&self) -> Step {
        match self.step.load(Ordering::Relaxed) {
            0 => Step::Waiting,
            1 => Step::Laying,
            2 => Step::Finishing,
            _ => Step::Lines {
                done: self.done.load(Ordering::Relaxed),
                of: self.lines.load(Ordering::Relaxed),
            },
        }
    }

    /// Asks the settling to stop at its next look: nothing is applied then.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    fn at(&self, step: usize) -> Result<(), EditError> {
        self.step.store(step, Ordering::Relaxed);
        self.look()
    }

    fn look(&self) -> Result<(), EditError> {
        if self.cancelled.load(Ordering::Relaxed) {
            Err(EditError::new(CANCELLED))
        } else {
            Ok(())
        }
    }
}

/// One of the stage's other lines, built again on the new ground or not.
#[derive(Debug)]
pub struct OtherLine {
    pub id: u32,
    pub label: String,
    /// What it was built with that may look or drive wrong; or why it was not built (it stays a
    /// line, unbuilt).
    pub result: Result<Vec<Warning>, EditError>,
}

/// The stage the editor goes on from, and what there is to tell of the Apply.
pub struct Settled {
    /// The stage as it was, with its edits: what the Apply's undo gives back.
    pub before: (CourseImage, Session),
    /// The new stage: its course with the lines' faces, the edits that make them (no step to
    /// undo), and what the course carries, as the game's numbers.
    pub image: CourseImage,
    pub session: Session,
    pub extras: Extras,
    /// What the road lines laid, to be kept beside the stage's lines.
    pub laid: Option<Vec<u8>>,
    /// The route map the roads' build made.
    pub map: Vec<u8>,
    /// The stage's lines are kept beside the course (a stage with no line has none).
    pub from_lines: bool,
    /// The new course file as the roads made it (before the other lines).
    pub file: Vec<u8>,
    /// What the Apply says when it is done.
    pub message: String,
    /// Hand work with no place in the new stage (the first few, and how many in all), and the
    /// faces and objects kept where they were.
    pub unplaced: Vec<String>,
    pub unplaced_count: usize,
    pub stuck: Vec<Stuck>,
    /// What the build has to tell, and what the roads were laid with that may look or drive wrong.
    pub notes: Vec<String>,
    pub warnings: Vec<Warning>,
    /// The other lines, in the order they were built again.
    pub others: Vec<OtherLine>,
}

/// The refusal `why` of a step that is not about a place.
fn refused(why: impl Into<String>) -> EditError {
    EditError::new(why)
}

/// Settles the Apply `job` whose roads are `built` (`before`: the course of the roads as they
/// were, when they could be built). Refused, with nothing changed anywhere: what `lay_from` and
/// `finish` refuse, a new course that cannot be opened again, and a settling asked to stop
/// (`road_work::CANCELLED`).
pub fn settle(
    job: Settle,
    built: Built,
    before: Option<CourseImage>,
    watch: &Watch,
) -> Result<Settled, EditError> {
    watch.at(1)?;
    let stored = match job.stored.as_deref().filter(|_| !job.bare) {
        Some(file) => Some(
            CourseImage::parse_file(file)
                .map_err(|why| {
                    refused(format!(
                        "the record of what the roads laid last time (lines.laid beside the stage's lines) cannot be read: {}",
                        why.0
                    ))
                })?
                .0,
        ),
        None => None,
    };
    let laid = if job.bare {
        lay_bare(job.plan, built)
    } else {
        lay_from(&job.image, &job.session, job.plan, built, before, stored)
    };
    watch.at(2)?;
    let finished = finish(
        &laid,
        job.session.lines(),
        job.stage,
        &job.carried,
        &job.label,
        job.reach,
    )
    .map_err(refused)?;
    let said = message(&job.label, &laid, &finished);
    let cannot_open = |why: &str| refused(format!("the new course cannot be opened again: {why}"));
    if finished.file.len() > MOD_COURSE_ROOM {
        return Err(cannot_open(
            "it is larger than the game's room for a course",
        ));
    }
    // The course without what the lines made, with the list that makes it again: the state the
    // editor goes on from.
    let (mut image, mut extras, list) = match &finished.side {
        Some(side) => line_sidecar::open(side, &finished.file),
        None => CourseImage::parse_file(&finished.file)
            .map(|(image, extras)| (image, extras, EditList::new(job.stage))),
    }
    .map_err(|why| cannot_open(&why.0))?;
    let base = Base::of(&image);
    if finished.side.is_some() {
        list.apply_keeping_removed(&mut image)
            .map_err(|why| cannot_open(&why.0))?;
    }
    extras
        .resolved(&job.assets)
        .map_err(|why| cannot_open(&why))?;
    let mut session = Session::new(list, base);
    // The other lines, each applied as the player's Apply would on the stage as the ones before
    // it left it.
    let pole = |kind: u32| {
        job.poles.iter().find(|(k, _)| *k == kind).map_or_else(
            || Err(format!("object {kind} is not known")),
            |(_, known)| known.clone(),
        )
    };
    watch.lines.store(finished.others.len(), Ordering::Relaxed);
    watch.at(3)?;
    let mut others = Vec::new();
    for &id in &finished.others {
        watch.look()?;
        let Some(label) = session.line(id).map(super::Line::label) else {
            continue;
        };
        let tables = StageTables {
            base: &job.base,
            extras: &extras,
            prefs: &job.prefs,
            edits: job.edits,
            program: false,
        };
        let result = other_lines::apply(&mut image, &mut session, tables, &pole, id)
            .map(|done| done.warnings);
        others.push(OtherLine { id, label, result });
        watch.done.fetch_add(1, Ordering::Relaxed);
    }
    watch.look()?;
    // What the lines built is part of the Apply's one step: the edits start after them.
    session.begin_here();
    Ok(Settled {
        before: (job.image, job.session),
        image,
        session,
        extras,
        laid: finished.side.as_ref().and_then(|side| side.laid.clone()),
        map: laid.built.map,
        from_lines: finished.side.is_some(),
        file: finished.file,
        message: said,
        unplaced: laid.carried.unplaced,
        unplaced_count: laid.carried.unplaced_count,
        stuck: laid.carried.stuck,
        notes: laid.built.notes,
        warnings: laid.built.warnings,
        others,
    })
}

#[cfg(test)]
mod tests {
    use super::super::super::lines::{Line, LinePoint, Spec, Wall};
    use super::super::super::look::Look;
    use super::super::super::new_stage::{self, FlatSpec};
    use super::super::super::road_line::Road;
    use super::super::super::road_looks::Textures;
    use super::super::super::road_sections::RoadSection;
    use super::super::super::road_work::{RoadWork, was_cancelled};
    use super::super::{Kits, plan};
    use super::*;
    use crate::race::faces::BYTE_TEXTURES;

    const STAGE: u32 = 3;
    const REACH: u32 = 12;
    /// A texture the tests' stage has no entry for.
    const MISSING: u16 = 0x60;

    fn look(texture: u16) -> Look {
        Look {
            kind: 4,
            texture,
            ..Look::default()
        }
    }

    /// A main road of gentle curves.
    fn road() -> Line {
        let mut line = Line::new(
            1,
            Spec::Road(Road {
                first: RoadSection {
                    road: look(0x44),
                    verge: look(0x50),
                    ..RoadSection::default()
                },
                ground: look(0x57),
                main: true,
                ..Road::default()
            }),
        );
        line.points = [(0, 0), (80, 20), (160, 0), (240, 0), (320, 0), (400, 0)]
            .iter()
            .map(|&(x, z)| LinePoint::new(x * 1000, z * 1000))
            .collect();
        line
    }

    fn fence(id: u32, texture: u16) -> Line {
        let mut line = Line::new(
            id,
            // Where its points are, not at the ground's corners: the land is the new roads'.
            Spec::Wall(Wall {
                texture,
                snap: false,
                ..Wall::default()
            }),
        );
        line.points = vec![
            LinePoint::new(60_000, 30_000),
            LinePoint::new(90_000, 34_000),
        ];
        line
    }

    /// The kinds of the stage's first textures: every one but `MISSING` has an entry.
    fn base() -> Vec<u32> {
        (0..BYTE_TEXTURES)
            .map(|n| {
                if n == usize::from(MISSING) {
                    0
                } else {
                    1000 + n as u32
                }
            })
            .collect()
    }

    /// A flat stage as New stage makes it, holding `lines` (none built), with the Apply of its
    /// road line planned and its roads built.
    fn planned(lines: Vec<Line>) -> (Settle, Built) {
        let mut image = new_stage::flat(FlatSpec {
            road: look(0x44),
            ground: look(0x57),
            span: 40,
        })
        .unwrap();
        let mut session = Session::new(EditList::new(STAGE), Base::of(&image));
        session.set_lines(&mut image, lines);
        let base = base();
        let mut extras = Vec::new();
        let mut textures = Textures {
            records: &[],
            base: &base,
            extras: &mut extras,
            listed: &[],
        };
        let plan = plan(&image, &session, &mut textures, 1, false, Kits::default()).unwrap();
        let built = plan.inputs().build_now(&RoadWork::new()).unwrap();
        let job = Settle {
            plan,
            bare: false,
            image,
            session,
            stored: None,
            carried: Extras::default(),
            stage: STAGE,
            label: "Road line 1".to_owned(),
            reach: REACH,
            assets: std::sync::Arc::default(),
            base,
            prefs: Vec::new(),
            edits: false,
            poles: Vec::new(),
        };
        (job, built)
    }

    fn file_of(image: &CourseImage) -> Vec<u8> {
        image.to_file(&Extras::default()).unwrap()
    }

    #[test]
    fn the_settled_stage_is_what_the_steps_make_one_by_one() {
        let lines = vec![road(), fence(2, 0x50)];
        // One by one, as the editor did them over several frames.
        let (job, built) = planned(lines.clone());
        let laid = lay_from(&job.image, &job.session, job.plan, built, None, None);
        let finished = finish(
            &laid,
            job.session.lines(),
            STAGE,
            &job.carried,
            &job.label,
            REACH,
        )
        .unwrap();
        assert_eq!(finished.others, vec![2]);
        let side = finished.side.as_ref().unwrap();
        let (mut image, extras, list) = line_sidecar::open(side, &finished.file).unwrap();
        let start = Base::of(&image);
        list.apply_keeping_removed(&mut image).unwrap();
        let mut session = Session::new(list, start);
        let tables = StageTables {
            base: &job.base,
            extras: &extras,
            prefs: &[],
            edits: false,
            program: false,
        };
        let no_poles = |kind: u32| Err(format!("object {kind} is not known"));
        other_lines::apply(&mut image, &mut session, tables, &no_poles, 2).unwrap();
        session.begin_here();

        // All at once.
        let (job, built) = planned(lines);
        let (faces_before, list_before) = (job.image.faces.len(), job.session.list().clone());
        let watch = Watch::default();
        assert_eq!(watch.step(), Step::Waiting);
        let settled = settle(job, built, None, &watch).unwrap();
        assert_eq!(watch.step(), Step::Lines { done: 1, of: 1 });
        assert_eq!(file_of(&settled.image), file_of(&image));
        assert_eq!(settled.session.list(), session.list());
        assert_eq!(settled.session.steps(), 0);
        assert!(!settled.session.changed());
        assert_eq!(settled.file, finished.file);
        assert_eq!(settled.message, message("Road line 1", &laid, &finished));
        assert!(settled.from_lines && settled.laid.is_some());
        assert_eq!(settled.others.len(), 1);
        assert!(settled.others[0].result.is_ok());
        assert_eq!(settled.others[0].label, "Wall line 2");
        // The map given with it is the one a save would build the new stage's roads for.
        assert_eq!(
            super::super::super::stage_save::route_map(
                settled.session.lines(),
                settled.session.junctions()
            ),
            Ok(Some(settled.map.clone()))
        );
        // The fence stands on the new stage, and the stage given is given back as it was.
        assert!(settled.session.line(2).is_some_and(Line::is_built));
        assert_eq!(settled.before.0.faces.len(), faces_before);
        assert_eq!(settled.before.1.list(), &list_before);
    }

    #[test]
    fn a_line_that_cannot_be_built_again_stays_a_line_with_its_reason() {
        let (job, built) = planned(vec![road(), fence(2, MISSING), fence(3, 0x50)]);
        let settled = settle(job, built, None, &Watch::default()).unwrap();
        let ids: Vec<u32> = settled.others.iter().map(|o| o.id).collect();
        assert_eq!(ids, vec![2, 3]);
        let why = settled.others[0].result.as_ref().unwrap_err();
        assert!(
            why.0.starts_with("not applied: Wall line 2")
                && why.0.contains(&format!("texture {MISSING}")),
            "{}",
            why.0
        );
        // The line is kept, unbuilt; the one after it is built all the same.
        assert!(settled.session.line(2).is_some_and(|l| !l.is_built()));
        assert!(settled.others[1].result.is_ok());
        assert!(settled.session.line(3).is_some_and(Line::is_built));
    }

    #[test]
    fn a_settling_asked_to_stop_is_refused_as_a_cancelled_build() {
        let (job, built) = planned(vec![road(), fence(2, 0x50)]);
        let watch = Watch::default();
        watch.cancel();
        let why = settle(job, built, None, &watch).err().unwrap();
        assert!(was_cancelled(&why));
    }
}
