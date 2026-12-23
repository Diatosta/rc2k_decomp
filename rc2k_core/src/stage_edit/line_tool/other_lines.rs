//! A line that is not a road (a wall, poles, a stream) built on the stage as it stands and applied
//! to it, from the stage's parts alone: the editor's Apply of such a line, and the same done for
//! every such line of a stage a road line's Apply has just made again (`road_apply::settle`), on
//! whatever thread that runs.

use super::super::EditError;
use super::super::check;
use super::super::edits::EditList;
use super::super::image::{CourseImage, FaceBytes, is_drawn};
use super::super::lines::{Line, Made, Spec};
use super::super::objects::{self, ObjectChoice};
use super::super::placement::Record;
use super::super::road_line::{Road, TieRoad, tie_roads};
use super::super::session::{Applied, Session};
use super::super::stream::RoadRef;
use super::super::trouble::Warning;
use super::super::wall_attach;
use super::{ROAD_BUILDS_A_STAGE, built_message, poles_made, stream_made, wall_made};
use crate::race::extended_course::{ExtraTexture, Extras};
use crate::race::stage_files::StagePrefsFile;

/// The tables of the stage a line is built on, beside its course and its edits.
#[derive(Clone, Copy)]
pub struct StageTables<'a> {
    /// The kinds of the stage's first textures (the game's table).
    pub base: &'a [u32],
    /// What the course carries beyond the game's tables, without what the edits set.
    pub extras: &'a Extras,
    /// The stage's settings file as it is held.
    pub prefs: &'a [u8],
    /// The edits are a game stage's edit list (it has textures of its own, after the extras).
    pub edits: bool,
    /// The course is one a mod's program builds (the program names the pictures its textures need).
    pub program: bool,
}

impl<'a> StageTables<'a> {
    /// The texture table's entries in order: each its kind, with its own record when it has one
    /// (the textures past the game's table may; the first are laid by their kinds' records).
    pub fn texture_entries(
        self,
        list: &'a EditList,
    ) -> impl Iterator<Item = (u32, Option<Record>)> + 'a {
        let own = |t: &ExtraTexture| (t.kind, t.record.as_deref().copied());
        let listed = self
            .edits
            .then(|| list.textures.iter().map(own))
            .into_iter()
            .flatten();
        self.base
            .iter()
            .map(|&kind| (kind, None))
            .chain(self.extras.textures.iter().map(own))
            .chain(listed)
    }

    /// The stage's texture table: the kinds of its textures in order.
    pub fn texture_table(self, list: &'a EditList) -> Vec<u32> {
        self.texture_entries(list).map(|(kind, _)| kind).collect()
    }

    /// What the course carries with what the edits `list` set, the added models and pictures as
    /// the game's numbers for them now (what a scene is made from; never written to a file).
    pub fn extras_with_numbers(self, list: &EditList) -> Extras {
        let mut extras = self.extras.clone();
        if self.edits {
            extras.textures.extend(list.textures.iter().cloned());
        }
        if !self.program {
            // The textures' pictures, and those the file had for objects.
            let mut pictures = extras.pictures_of_kinds();
            for &p in &extras.pictures {
                if !pictures.contains(&p) {
                    pictures.push(p);
                }
            }
            extras.pictures = pictures;
        }
        for &p in &list.object_pictures {
            if !extras.pictures.contains(&p) {
                extras.pictures.push(p);
            }
        }
        // The object slots and skins the edits set are the file's too.
        let own = list.extras();
        for (slot, kind) in own.object_slots {
            if !extras.object_slots.iter().any(|&(s, _)| s == slot) {
                extras.object_slots.push((slot, kind));
            }
        }
        for (texture_kind, picture) in own.skins {
            if !extras.skins.iter().any(|&(k, _)| k == texture_kind) {
                extras.skins.push((texture_kind, picture));
            }
        }
        extras
    }

    /// The stage's settings with the object slots the course and the edits `list` set (none: the
    /// settings cannot be read, or do not take those slots).
    pub fn prefs_file(self, list: &EditList) -> Option<StagePrefsFile> {
        let mut prefs = StagePrefsFile::from_held(self.prefs).ok()?;
        prefs.add_objects(&self.extras_with_numbers(list)).ok()?;
        Some(prefs)
    }
}

/// What a line of poles needs to know of the kind of object it stands: the game's object, the
/// picture places it needs filled in a stage that has none there (texture kind, picture), and the
/// pictures its model names outright.
#[derive(Clone, Debug)]
pub struct PoleKind {
    pub choice: ObjectChoice,
    pub skins: Vec<(u16, u32)>,
    pub pictures: Vec<u32>,
}

/// Why `line` cannot be applied or saved as it stands on a stage whose texture table is `table`:
/// it names a texture the table has no entry for.
pub fn missing_texture(table: &[u32], line: &Line) -> Option<String> {
    let (point, found) = line
        .highest_texture()
        .filter(|(_, found)| check::texture_problem_of(table, found.texture).is_some())?;
    let place = point.map_or_else(String::new, |p| format!(" point {p}"));
    // A run's pictures are numbers in its rows, often laid by a look, which adds what is missing.
    let way_out = if found.path.ends_with("run") {
        "lay the look again (it adds the pictures the stage lacks), or give that run another picture (its number in the run's rows)"
    } else {
        "add the texture again (the Textures window) or give that setting another one (its Pick button)"
    };
    Some(format!(
        "{}{place} ({}) names texture {}, which the stage's table has no entry for: {way_out}",
        line.label(),
        found.path,
        found.texture
    ))
}

/// The record of the marker a line of poles stands for each pole, with the tables (a slot,
/// pictures) the stage needs to draw the kind, and what is to be told.
pub fn pole_record(
    image: &CourseImage,
    prefs: Option<StagePrefsFile>,
    kind: &PoleKind,
) -> Result<(FaceBytes, Extras, Vec<String>), String> {
    let prefs = prefs.ok_or_else(|| "the stage's settings are not known".to_owned())?;
    let face = image
        .faces
        .iter()
        .position(is_drawn)
        .ok_or_else(|| "the course has no drawn face".to_owned())?;
    let plan = objects::plan(
        image,
        &prefs,
        &kind.choice,
        &kind.skins,
        &kind.pictures,
        [0; 3],
        0,
        face as u32,
    )
    .map_err(|e| e.0)?;
    let record = plan
        .face
        .marker
        .ok_or_else(|| "the object has no record".to_owned())?;
    Ok((record, plan.tables, plan.notes))
}

/// The road lines as they were last applied (or as they are, when never applied and fit to be):
/// what the ground of the stage is made from, which a line stands on.
pub fn road_set(lines: &[Line]) -> Vec<(Line, Road)> {
    lines
        .iter()
        .filter_map(|l| {
            let Spec::Road(r) = l.spec else {
                return None;
            };
            match &l.built_from {
                Some(was) => Some((
                    Line {
                        points: was.points.clone(),
                        ..l.clone()
                    },
                    was.road,
                )),
                None => (l.points.len() >= 2).then(|| (l.clone(), r)),
            }
        })
        .collect()
}

/// The stage's roads worked out for a stream to meet, each with its name (none when the stage has
/// no road line): refused, with the reason, when they cannot be worked out.
pub fn roads_for_stream(session: &Session) -> Result<Vec<(String, TieRoad)>, String> {
    let set = road_set(session.lines());
    if set.is_empty() {
        return Ok(Vec::new());
    }
    let list: Vec<(&Line, Road)> = set.iter().map(|(l, r)| (l, *r)).collect();
    let worked = tie_roads(&list, session.junctions()).map_err(|e| {
        format!(
            "the stage's roads cannot be worked out for the stream: {}",
            e.0
        )
    })?;
    Ok(set.iter().map(|(l, _)| l.label()).zip(worked).collect())
}

/// What line `id` makes on the ground of the stage as it stands: its faces (and the ground it
/// cuts, the objects it stands), the tables its objects need, and what is to be told. `pole` gives
/// what is known of a kind of object a line of poles stands, or why it is not known.
pub fn build_made(
    image: &CourseImage,
    session: &Session,
    tables: StageTables<'_>,
    pole: &dyn Fn(u32) -> Result<PoleKind, String>,
    id: u32,
) -> Result<(Made, Extras, Vec<String>), EditError> {
    let line = session
        .line(id)
        .cloned()
        .ok_or_else(|| EditError::new(format!("line {id} is not there")))?;
    let (made, tables, mut notes) = match line.spec {
        Spec::Wall(f) => (
            wall_made(image, session, &line, &f).map_err(EditError::new)?,
            Extras::default(),
            Vec::new(),
        ),
        Spec::Poles(p) => {
            let kind = pole(p.kind).map_err(EditError::new)?;
            let (record, tables, notes) =
                pole_record(image, tables.prefs_file(session.list()), &kind)
                    .map_err(EditError::new)?;
            let made = poles_made(image, session, &line, &p, &record).map_err(EditError::new)?;
            (made, tables, notes)
        }
        Spec::Stream(t) => {
            let worked = roads_for_stream(session).map_err(EditError::new)?;
            let roads: Vec<RoadRef<'_>> = worked
                .iter()
                .map(|(label, road)| RoadRef {
                    label: label.clone(),
                    road,
                })
                .collect();
            let made = stream_made(image, session, &line, &t, &roads)?;
            (made, Extras::default(), Vec::new())
        }
        Spec::Road(_) => return Err(EditError::new(ROAD_BUILDS_A_STAGE)),
    };
    notes.extend(made.notes.iter().cloned());
    Ok((made, tables, notes))
}

/// A line built again on the stage (`apply`).
#[derive(Debug)]
pub struct OtherApplied {
    pub applied: Applied,
    /// What is said of it: what it made and replaced, and the builder's notes.
    pub message: String,
    /// What it was built with that may look or drive wrong, each with its place.
    pub warnings: Vec<Warning>,
}

/// Apply of line `id`, which is not a road: it is built again from its points and settings on the
/// stage as it stands (one step of `session`), and in the same step the lines with an end attached
/// to it that were built before and are not as they would be built now (its end moved, and theirs with
/// it: `wall_attach`). Refused with nothing changed, the reason beginning "not applied: " (and its
/// place, when it is about one): a line that names a texture the stage has not, one that cannot be
/// built, a course that would not hold what it makes. An attached line that is refused is told of and
/// stays as it was.
pub fn apply(
    image: &mut CourseImage,
    session: &mut Session,
    tables: StageTables<'_>,
    pole: &dyn Fn(u32) -> Result<PoleKind, String>,
    id: u32,
) -> Result<OtherApplied, EditError> {
    session.as_one(image, |session, image| {
        // The ground may have changed since the lines did.
        session.follow_attached(image);
        let mut done = apply_alone(image, session, tables, pole, id)?;
        for follower in wall_attach::followers(session.lines(), id) {
            let Some(line) = session
                .line(follower)
                .filter(|l| l.made_for.is_some() && !l.is_built())
            else {
                continue;
            };
            let label = line.label();
            match apply_alone(image, session, tables, pole, follower) {
                Ok(also) => {
                    done.message
                        .push_str(&format!("; {label}, attached to it, built again"));
                    done.warnings.extend(also.warnings);
                }
                Err(why) => done
                    .message
                    .push_str(&format!(" - {label}, attached to it, {}", why.0)),
            }
        }
        Ok(done)
    })
}

/// `apply` of the one line.
fn apply_alone(
    image: &mut CourseImage,
    session: &mut Session,
    tables: StageTables<'_>,
    pole: &dyn Fn(u32) -> Result<PoleKind, String>,
    id: u32,
) -> Result<OtherApplied, EditError> {
    let not_applied = |why: EditError| EditError(format!("not applied: {}", why.0), why.1);
    let line = session
        .line(id)
        .cloned()
        .ok_or_else(|| not_applied(EditError::new(format!("line {id} is not there"))))?;
    if let Some(why) = missing_texture(&tables.texture_table(session.list()), &line) {
        return Err(not_applied(EditError::new(why)));
    }
    if let Some(why) = wall_attach::fault(session.lines(), &line) {
        return Err(not_applied(EditError::new(why)));
    }
    let (made, made_tables, notes) =
        build_made(image, session, tables, pole, id).map_err(not_applied)?;
    let applied = session
        .apply_line(image, id, &made, &made_tables)
        // The place of a refusal of the course's room is not the line's to mark.
        .map_err(|why| not_applied(EditError::new(why.0)))?;
    let message = built_message(&line.label(), &applied, &notes);
    Ok(OtherApplied {
        applied,
        message,
        warnings: made.warnings,
    })
}
