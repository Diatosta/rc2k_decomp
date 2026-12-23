//! A stage of a mod saved while the editor goes on: the files are made from a copy of the stage
//! taken when the save is asked for (`Shot`), so what is edited meanwhile is not in them; the route
//! map is the one the roads' last build made, kept (`MapsKept`), and is made again only when the
//! roads are not the ones any kept map is of; and a save asked for while another is being written
//! runs once after it (`Turns`).

use super::EditError;
use super::edits::EditList;
use super::image::CourseImage;
use super::line_sidecar::{self, Sidecar};
use super::lines::{Line, LinePoint, Spec};
use super::road_apply::road_lines;
use super::road_line::{self, Road};
use super::road_network::PlaceOverride;
use super::road_work::RoadWork;
use crate::race::extended_course::Extras;
use std::sync::Arc;

/// The course file `image` makes with the edits of `list` in it: the faces taken away left out, in
/// the plain format when the textures fit a byte and in the extended one when they do not.
pub fn course_file(
    image: &CourseImage,
    list: &EditList,
    extras: &Extras,
) -> Result<Vec<u8>, EditError> {
    let removed = &list.removed;
    image
        .pack_keeping_file_named(
            |n, _| !removed.contains_key(&(n as u32)),
            extras,
            false,
            0,
            list.textures_named_by_lines(),
        )
        .map(|packed| packed.file)
}

/// The road lines a stage's route map is drawn from, with their settings: every road line with a
/// road, when all of them are built as they stand. `None`: the stage has no road line, or one
/// whose road is not the one built (the course is then not what the lines would make, and no map
/// is made for it).
fn roads_of_map(lines: &[Line]) -> Option<Vec<(&Line, Road)>> {
    let roads = road_lines(lines);
    let with_road = || roads.iter().filter(|l| l.points.len() >= 2);
    if roads.is_empty() || with_road().any(|l| !l.is_built()) {
        return None;
    }
    Some(
        with_road()
            .filter_map(|&l| match l.spec {
                Spec::Road(r) => Some((l, r)),
                _ => None,
            })
            .collect(),
    )
}

/// The route map of a stage's road lines, when they are built (`roads_of_map`), with the roads the
/// places where roads meet were `told` run through them: the whole of the roads is built for it.
pub fn route_map(lines: &[Line], told: &[PlaceOverride]) -> Result<Option<Vec<u8>>, EditError> {
    let Some(roads) = roads_of_map(lines) else {
        return Ok(None);
    };
    road_line::build_stage_with(&roads, told, &RoadWork::new()).map(|built| Some(built.map))
}

/// What a stage's route map is made of: two stages with the same key have the same map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapKey {
    /// Each road line's number, points and settings.
    roads: Vec<(u32, Vec<LinePoint>, Road)>,
    told: Vec<PlaceOverride>,
}

/// The key of the route map of a stage with `lines` and the roads `told` to run through the
/// meeting places; `None` when no map is made for it (`roads_of_map`).
pub fn map_key(lines: &[Line], told: &[PlaceOverride]) -> Option<MapKey> {
    let roads = roads_of_map(lines)?;
    Some(MapKey {
        roads: roads
            .into_iter()
            .map(|(l, r)| (l.id, l.points.clone(), r))
            .collect(),
        told: told.to_vec(),
    })
}

/// How many route maps are kept: the last builds' (an Apply taken back and done again finds its
/// own).
pub const MAPS_KEPT: usize = 4;

/// The route maps the editor has at hand for the stage it holds: those the roads' builds made,
/// and which one the stage's folder holds.
#[derive(Clone, Debug, Default)]
pub struct MapsKept {
    /// The stage folder (as the editor names it) whose map file is of this key.
    on_disk: Option<(String, MapKey)>,
    /// The maps kept, the newest last.
    held: Vec<(MapKey, Arc<[u8]>)>,
}

/// What a save does about the stage's route map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MapPlan {
    /// The stage has no map of its roads: none is written (a file there is left).
    None,
    /// The folder's file is the roads' map already: it is left.
    OnDisk,
    /// This map, kept from the build of these roads, is written.
    Held(Arc<[u8]>),
    /// No map of these roads is at hand: the roads are built for it.
    Make,
}

impl MapsKept {
    /// The maps of a stage just opened from the folder `place`, with `key` the key of its roads
    /// as they were read: the folder's map was written with them.
    pub fn of_opened(place: &str, key: Option<MapKey>) -> Self {
        Self {
            on_disk: key.map(|key| (place.to_owned(), key)),
            held: Vec::new(),
        }
    }

    /// `map` is the map of the roads of `key` (a build made it): kept for the saves to come.
    pub fn keep(&mut self, key: MapKey, map: Arc<[u8]>) {
        self.held.retain(|(held, _)| *held != key);
        self.held.push((key, map));
        if self.held.len() > MAPS_KEPT {
            self.held.remove(0);
        }
    }

    /// What a save into the folder `place` does about the map of the roads of `key` (`None`: the
    /// stage has no map). `file_there`: the folder has a map file.
    pub fn plan(&self, place: &str, key: Option<&MapKey>, file_there: bool) -> MapPlan {
        let Some(key) = key else {
            return MapPlan::None;
        };
        if file_there
            && self
                .on_disk
                .as_ref()
                .is_some_and(|(at, held)| at == place && held == key)
        {
            return MapPlan::OnDisk;
        }
        match self.held.iter().find(|(held, _)| held == key) {
            Some((_, map)) => MapPlan::Held(map.clone()),
            None => MapPlan::Make,
        }
    }

    /// A save into the folder `place` was written, of a stage whose map's key is `key`: the
    /// folder's map is that one (a stage with no map of its roads leaves the folder's file as it
    /// was, which is none in a folder made by this save, `new`).
    pub fn written(&mut self, place: &str, key: Option<MapKey>, new: bool) {
        match key {
            Some(key) => self.on_disk = Some((place.to_owned(), key)),
            None if new => self.on_disk = None,
            None => {}
        }
    }

    /// The fuller map of the stage ("Make the map") was written into the folder `place`, drawn of
    /// roads whose key is `key`: it is these roads' map from now on, so a save leaves it there and
    /// writes it, not the build's plain one, where the file is gone (roads not built have no key:
    /// the map of the next build takes its place).
    pub fn drawn(&mut self, place: &str, key: Option<MapKey>, map: Arc<[u8]>) {
        let Some(key) = key else {
            return;
        };
        self.keep(key.clone(), map);
        self.written(place, Some(key), false);
    }
}

/// What a save writes as the stage's route map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MapOut {
    /// Nothing: the folder's file, if any, stays.
    Stays,
    /// This map; `made`: the roads were built for it now (it is worth keeping).
    Write { map: Arc<[u8]>, made: bool },
}

impl MapOut {
    /// The bytes to write, when there are any.
    pub fn bytes(&self) -> Option<&[u8]> {
        match self {
            MapOut::Stays => None,
            MapOut::Write { map, .. } => Some(map),
        }
    }
}

/// A stage as the editor held it when a save was asked for: the files are made from it, whatever
/// is edited afterwards.
#[derive(Clone, Debug)]
pub struct Shot {
    pub image: CourseImage,
    /// The edits in `image`, with the stage's lines.
    pub list: EditList,
    /// What the course carries beyond the game's tables, as it is saved.
    pub extras: Extras,
    /// What the road lines laid at their last Apply, kept beside the stage's lines.
    pub laid: Option<Vec<u8>>,
    pub map: MapPlan,
}

impl Shot {
    /// The stage's course file.
    pub fn course(&self) -> Result<Vec<u8>, EditError> {
        course_file(&self.image, &self.list, &self.extras)
    }

    /// The stage's lines as they are kept beside the course file `course` (none: the stage has no
    /// line).
    pub fn lines(&self, course: &[u8]) -> Result<Option<Sidecar>, EditError> {
        Ok(
            line_sidecar::make(&self.image, &self.list, &self.extras, course)?
                .map(|side| side.with_laid(self.laid.clone())),
        )
    }

    /// The stage's route map as the save writes it: the roads are built only when the plan is to
    /// make it.
    pub fn map(&self) -> Result<MapOut, EditError> {
        Ok(match &self.map {
            MapPlan::None | MapPlan::OnDisk => MapOut::Stays,
            MapPlan::Held(map) => MapOut::Write {
                map: map.clone(),
                made: false,
            },
            MapPlan::Make => match route_map(&self.list.lines, &self.list.junctions)? {
                Some(map) => MapOut::Write {
                    map: map.into(),
                    made: true,
                },
                None => MapOut::Stays,
            },
        })
    }
}

/// Whose turn it is to save: one save is written at a time, and saves asked for meanwhile make
/// one more, after it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Turns {
    writing: bool,
    again: bool,
}

/// What becomes of a save asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// It is written now.
    Now,
    /// Another is being written: this one is made after it, from the stage as it is then.
    After,
}

impl Turns {
    /// A save is asked for.
    pub fn asked(&mut self) -> Asked {
        if self.writing {
            self.again = true;
            Asked::After
        } else {
            self.writing = true;
            Asked::Now
        }
    }

    /// The save being written has ended (written or not). True: one was asked for meanwhile and
    /// is to be asked for now.
    pub fn ended(&mut self) -> bool {
        self.writing = false;
        std::mem::take(&mut self.again)
    }

    /// Whether a save is being written.
    pub fn writing(&self) -> bool {
        self.writing
    }

    /// Whether a save waits for the one being written.
    pub fn waiting(&self) -> bool {
        self.again
    }
}

/// What a save says once the stage itself is written: the stage's line, the lines of the parts
/// that go beside it (its sections, its pace notes) and, by name with the reason, the parts that
/// could not be written. A part that failed does not make the stage unsaved: only that part is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    said: String,
    not_saved: Vec<String>,
}

impl Outcome {
    /// The save whose stage was written, told as `stage`.
    pub fn of(stage: String) -> Self {
        Self {
            said: stage,
            not_saved: Vec::new(),
        }
    }

    /// The part `what` ("the sections") ended as `result` says: its line when it has one, or why
    /// it was not written. True when it was written.
    pub fn part(&mut self, what: &str, result: Result<Option<String>, String>) -> bool {
        match result {
            Ok(line) => {
                if let Some(line) = line {
                    self.said = format!("{}; {line}", self.said);
                }
                true
            }
            Err(why) => {
                self.not_saved.push(format!("{what} ({why})"));
                false
            }
        }
    }

    /// A line added to what is said of the parts written.
    pub fn add(&mut self, line: &str) {
        self.said = format!("{}; {line}", self.said);
    }

    /// Whether every part was written.
    pub fn whole(&self) -> bool {
        self.not_saved.is_empty()
    }

    /// The line to tell the player: what was saved, then what was not and why.
    pub fn line(&self) -> String {
        if self.whole() {
            self.said.clone()
        } else {
            format!("{}; NOT saved: {}", self.said, self.not_saved.join("; "))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::edits::Base;
    use super::super::look::Look;
    use super::super::road_apply::marked_built;
    use super::super::road_sections::RoadSection;
    use super::super::session::Session;
    use super::*;

    fn look(texture: u16) -> Look {
        Look {
            kind: 4,
            texture,
            ..Look::default()
        }
    }

    /// A main road of gentle curves, with its last point at `end` metres.
    fn road(end: i32) -> Line {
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
        line.points = [(0, 0), (80, 20), (160, 0), (240, 0), (320, 0), (end, 0)]
            .iter()
            .map(|&(x, z)| LinePoint::new(x * 1000, z * 1000))
            .collect();
        line
    }

    /// The stage the road `line` builds, as the editor holds it after the build: its image, its
    /// session with the line marked built, and its map.
    fn built(line: Line) -> (CourseImage, Session, Vec<u8>) {
        let Spec::Road(settings) = line.spec else {
            unreachable!("a road line")
        };
        let made = road_line::build_stage(&[(&line, settings)]).unwrap();
        let mut list = EditList::new(3);
        list.lines = vec![line.clone()];
        marked_built(&mut list.lines, &[line]);
        let session = Session::new(list, Base::of(&made.image));
        (made.image, session, made.map)
    }

    fn shot(image: &CourseImage, session: &Session, map: MapPlan) -> Shot {
        Shot {
            image: image.clone(),
            list: session.list().clone(),
            extras: Extras::default(),
            laid: None,
            map,
        }
    }

    /// The first face of `image` the session can take away.
    fn removable(image: &CourseImage, session: &Session) -> u32 {
        (0..image.faces.len() as u32)
            .find(|&n| session.clone().remove(&mut image.clone(), n).is_some())
            .unwrap()
    }

    /// The road's last point moved (one step): the road is no longer the one built.
    fn move_end(image: &mut CourseImage, session: &mut Session) {
        let mut lines = session.lines().to_vec();
        lines[0].points[5].x += 20_000;
        session.set_lines(image, lines).unwrap();
    }

    #[test]
    fn a_save_writes_the_stage_as_it_was_when_asked_for_whatever_is_edited_meanwhile() {
        let (mut image, mut session, map) = built(road(400));
        let taken = shot(&image, &session, MapPlan::Held(map.clone().into()));
        let course = taken.course().unwrap();
        let lines = taken.lines(&course).unwrap();
        assert!(lines.is_some());
        // The stage is edited while the save is written: a face goes, the road is moved.
        let face = removable(&image, &session);
        session.remove(&mut image, face).unwrap();
        move_end(&mut image, &mut session);
        // The save's files are the ones made before the edits.
        assert_eq!(taken.course().unwrap(), course);
        assert_eq!(taken.lines(&course).unwrap(), lines);
        assert_eq!(
            taken.map().unwrap(),
            MapOut::Write {
                map: map.into(),
                made: false
            }
        );
        // And not the ones the stage makes now.
        let now = shot(&image, &session, MapPlan::None);
        assert_ne!(now.course().unwrap(), course);
    }

    #[test]
    fn the_files_are_the_ones_the_stage_made_before_saves_took_a_copy() {
        let (image, session, map) = built(road(400));
        let taken = shot(&image, &session, MapPlan::Make);
        // The course is the image packed without the faces taken away; the lines are the
        // sidecar of the image and the list over it.
        let course = image
            .pack_keeping_file_named(
                |n, _| !session.list().removed.contains_key(&(n as u32)),
                &Extras::default(),
                false,
                0,
                session.list().textures_named_by_lines(),
            )
            .unwrap()
            .file;
        assert_eq!(taken.course().unwrap(), course);
        assert_eq!(
            taken.lines(&course).unwrap(),
            line_sidecar::make(&image, session.list(), &Extras::default(), &course).unwrap()
        );
        // The map made for the save is the one the roads' build made.
        assert_eq!(
            taken.map().unwrap(),
            MapOut::Write {
                map: map.into(),
                made: true
            }
        );
    }

    #[test]
    fn the_map_is_kept_from_the_build_and_made_only_for_other_roads() {
        let (mut image, session, map) = built(road(400));
        let key = map_key(session.lines(), session.junctions()).unwrap();
        let map: Arc<[u8]> = map.into();
        let place = "track/one";
        // A stage opened: its folder's map is its roads', and nothing is written.
        let mut maps = MapsKept::of_opened(place, Some(key.clone()));
        assert_eq!(maps.plan(place, Some(&key), true), MapPlan::OnDisk);
        // Not into another folder, nor when the file is gone: the roads are built.
        assert_eq!(maps.plan("track/two", Some(&key), true), MapPlan::Make);
        assert_eq!(maps.plan(place, Some(&key), false), MapPlan::Make);
        // The roads changed and built again: the build's map is kept, and written once.
        let (_, longer, longer_map) = built(road(420));
        let longer_key = map_key(longer.lines(), longer.junctions()).unwrap();
        assert_ne!(longer_key, key);
        assert_eq!(maps.plan(place, Some(&longer_key), true), MapPlan::Make);
        let longer_map: Arc<[u8]> = longer_map.into();
        maps.keep(longer_key.clone(), longer_map.clone());
        assert_eq!(
            maps.plan(place, Some(&longer_key), true),
            MapPlan::Held(longer_map)
        );
        maps.written(place, Some(longer_key.clone()), false);
        assert_eq!(maps.plan(place, Some(&longer_key), true), MapPlan::OnDisk);
        // The build taken back: the first roads' map is not at hand (the folder's is the later
        // one), unless a build of them was kept.
        assert_eq!(maps.plan(place, Some(&key), true), MapPlan::Make);
        maps.keep(key.clone(), map.clone());
        assert_eq!(
            maps.plan(place, Some(&key), true),
            MapPlan::Held(map.clone())
        );
        // A road changed and not built: no map goes with the stage, the folder's stays.
        let mut edited = session.clone();
        move_end(&mut image, &mut edited);
        assert_eq!(map_key(edited.lines(), edited.junctions()), None);
        assert_eq!(maps.plan(place, None, true), MapPlan::None);
        assert_eq!(route_map(edited.lines(), edited.junctions()), Ok(None));
        maps.written(place, None, false);
        assert_eq!(maps.plan(place, Some(&longer_key), true), MapPlan::OnDisk);
        // The fuller map drawn of these roads and written: a save leaves it, and has it at hand.
        let full: Arc<[u8]> = vec![7; 3].into();
        maps.keep(key.clone(), map.clone());
        maps.drawn(place, Some(key.clone()), full.clone());
        assert_eq!(maps.plan(place, Some(&key), true), MapPlan::OnDisk);
        assert_eq!(maps.plan(place, Some(&key), false), MapPlan::Held(full));
        // Other roads have their own map again; one drawn of roads not built changes nothing.
        assert_ne!(maps.plan(place, Some(&longer_key), true), MapPlan::OnDisk);
        maps.drawn(place, None, vec![8].into());
        assert_eq!(maps.plan(place, Some(&key), true), MapPlan::OnDisk);
        maps.written(place, Some(longer_key.clone()), false);
        // A new folder made with no map has none.
        maps.written("track/three", None, true);
        assert_ne!(maps.plan(place, Some(&longer_key), true), MapPlan::OnDisk);
    }

    #[test]
    fn only_the_last_builds_maps_are_kept() {
        let mut maps = MapsKept::default();
        let keys: Vec<MapKey> = (0..=MAPS_KEPT as i32)
            .map(|n| {
                let (_, session, _) = built(road(400 + 10 * n));
                map_key(session.lines(), session.junctions()).unwrap()
            })
            .collect();
        for (n, key) in keys.iter().enumerate() {
            maps.keep(key.clone(), vec![n as u8].into());
        }
        assert_eq!(maps.plan("a", Some(&keys[0]), false), MapPlan::Make);
        assert_eq!(
            maps.plan("a", Some(&keys[1]), false),
            MapPlan::Held(vec![1].into())
        );
        // Kept again, a map is the newest and is not there twice.
        maps.keep(keys[1].clone(), vec![9].into());
        maps.keep(keys[0].clone(), vec![0].into());
        assert_eq!(
            maps.plan("a", Some(&keys[1]), false),
            MapPlan::Held(vec![9].into())
        );
        assert_eq!(maps.plan("a", Some(&keys[2]), false), MapPlan::Make);
    }

    #[test]
    fn a_save_asked_for_while_one_is_written_runs_once_after_it() {
        let mut turns = Turns::default();
        assert_eq!(turns.asked(), Asked::Now);
        assert!(turns.writing() && !turns.waiting());
        // Asked for twice meanwhile: one more save, not two.
        assert_eq!(turns.asked(), Asked::After);
        assert_eq!(turns.asked(), Asked::After);
        assert!(turns.waiting());
        assert!(turns.ended());
        assert!(!turns.writing());
        assert_eq!(turns.asked(), Asked::Now);
        // Nothing asked for meanwhile: nothing follows.
        assert!(!turns.ended());
        assert!(!turns.writing() && !turns.waiting());
    }

    #[test]
    fn a_save_whose_stage_was_written_names_the_parts_that_were_not() {
        let mut whole = Outcome::of("saved the stage m:s".to_owned());
        assert!(whole.part("the sections", Ok(Some("3 sections saved".to_owned()))));
        assert!(whole.part("the pace notes", Ok(None)));
        assert!(whole.whole());
        assert_eq!(whole.line(), "saved the stage m:s; 3 sections saved");

        let mut partly = Outcome::of("saved the stage m:s".to_owned());
        assert!(!partly.part("the sections", Err("sections.toml: read-only".to_owned())));
        assert!(partly.part(
            "the pace notes",
            Ok(Some("the pace notes saved".to_owned()))
        ));
        partly.add("told once");
        assert!(!partly.whole());
        assert_eq!(
            partly.line(),
            "saved the stage m:s; the pace notes saved; told once; NOT saved: the sections (sections.toml: read-only)"
        );
    }
}
