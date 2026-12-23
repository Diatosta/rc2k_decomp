//! What is wrong with a refused mod, for the stage editor to put right: every fault the checks of
//! the mods (`assess`) find in its stages and its rallies, each with the place it is at. The checks
//! are the ones that refuse the mod: a refusal gives the first fault, this gives them all.
//!
//! Only the stage editor reads a stage of a refused mod, and only one it can hold as it is written
//! (`Stage::read`): a file that cannot be read is named and left as it is.

use super::id::ModId;
use super::stage::{self, Part, StageDef, Written};
use crate::race::extended_course::Extras;
use crate::stage_edit::check::{course_faults, timed_points};
use crate::stage_edit::image::{CourseImage, Point};

/// Where a fault is, which says what in the editor puts it right.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// The stage's name.
    Name,
    /// The stage's details: its texts, numbers and times.
    Details,
    /// These faces of the course.
    Faces(Vec<u32>),
    /// The timed places of the route, at this point of it when it is known.
    Splits(Option<Point>),
    /// The stage's own picture of this number.
    Picture(u32),
    /// The stage's sections; `readable`: the file is a table of sections the editor can show.
    Sections { readable: bool },
    /// The stage's pace notes, whose file cannot be read.
    PaceNotes,
    /// The mod's rally of this name.
    Rally(String),
    /// Nothing the stage editor changes.
    Elsewhere,
}

/// Something that keeps a mod from being taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    /// The stage it is in (its folder's name); none: a rally's, or the mod's as a whole.
    pub stage: Option<String>,
    pub place: Place,
    /// The reason, as the refusal gives it: the file first.
    pub why: String,
}

impl Fault {
    /// A fault of the mod nothing in the stage editor puts right.
    pub fn elsewhere(why: String) -> Fault {
        Fault {
            stage: None,
            place: Place::Elsewhere,
            why,
        }
    }

    /// Whether the stage editor can put it right.
    pub fn mendable(&self) -> bool {
        self.place != Place::Elsewhere
    }
}

/// A stage of a mod as the checks found it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stage {
    /// Its folder's name.
    pub id: String,
    /// What the editor opens it with, or why it cannot be opened and what to do about that.
    pub read: Result<Written, String>,
}

/// What the checks of a mod found besides their verdict.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Told {
    /// The stages among the mod's files, by name (none when the checks ended before them).
    pub stages: Vec<Stage>,
    /// What is wrong, in the order the checks find it: the first is the refusal's reason.
    pub faults: Vec<Fault>,
}

impl Told {
    /// What is wrong when the verdict on the mod is a refusal for `why`: the faults, with `why`
    /// among them when it is none of theirs (a check of something else than stages and rallies).
    pub fn refused_for(mut self, why: &str) -> Told {
        if !self.faults.iter().any(|fault| fault.why == why) {
            self.faults.insert(0, Fault::elsewhere(why.to_owned()));
        }
        self
    }

    /// The stages the player is offered to open: those the editor can put something right in, or
    /// every one that opens when what is left is in the mod's rallies, which any stage's editor
    /// changes.
    pub fn offered(&self) -> Vec<&Stage> {
        let opens = self.stages.iter().filter(|stage| stage.read.is_ok());
        let faulty: Vec<&Stage> = opens
            .clone()
            .filter(|stage| {
                self.faults
                    .iter()
                    .any(|f| f.mendable() && f.stage.as_deref() == Some(&stage.id))
            })
            .collect();
        let rally = |f: &Fault| matches!(f.place, Place::Rally(_));
        if faulty.is_empty() && self.faults.iter().any(rally) {
            opens.collect()
        } else {
            faulty
        }
    }
}

/// The files of a stage the checks look in, by their names in its folder.
pub(super) struct Files<'a> {
    pub manifest: &'a [u8],
    pub course: Option<&'a [u8]>,
    /// Whether the folder holds a file of this name.
    pub holds: &'a dyn Fn(&str) -> bool,
    /// The bytes of a file of the stage that decides play.
    pub bytes: &'a dyn Fn(&str) -> Option<&'a [u8]>,
}

/// The stage `id` of the mod `mod_id` checked: its faults are put in `told` after those there,
/// what an edit left behind that no longer fits in `left`. The stage as the game takes it, when
/// nothing is wrong.
pub(super) fn check(
    mod_id: &ModId,
    id: &str,
    files: &Files<'_>,
    told: &mut Told,
    left: &mut Vec<String>,
) -> Option<StageDef> {
    let before = told.faults.len();
    let mut found = Faults {
        id,
        faults: &mut told.faults,
    };
    let read = read_checked(mod_id, id, files, &mut found, left);
    let sound = told.faults.len() == before;
    let def = read.as_ref().ok().map(|written| written.def.clone());
    told.stages.push(Stage {
        id: id.to_owned(),
        read,
    });
    def.filter(|_| sound)
}

/// The faults of one stage, as they are found.
struct Faults<'a> {
    id: &'a str,
    faults: &'a mut Vec<Fault>,
}

impl Faults<'_> {
    fn put(&mut self, place: Place, why: String) {
        self.faults.push(Fault {
            stage: Some(self.id.to_owned()),
            place,
            why,
        });
    }

    /// A fault that keeps the stage from being opened: put with the rest, and what the player is
    /// told of it, with what to do.
    fn closed(&mut self, why: String, what_to_do: &str) -> String {
        let told = format!("{why}. {what_to_do}");
        self.put(Place::Elsewhere, why);
        told
    }
}

const MEND_TEXT: &str = "Correct that line in a text editor, then open the stage here.";
const PUT_COURSE: &str =
    "Put a good copy of the file back: the editor needs the stage's ground and road.";

/// `check`'s work: every fault put in `found`; the stage as it is written, or why it cannot be
/// opened.
fn read_checked(
    mod_id: &ModId,
    id: &str,
    files: &Files<'_>,
    found: &mut Faults<'_>,
    left: &mut Vec<String>,
) -> Result<Written, String> {
    let manifest = stage::key(id, stage::MANIFEST);
    let read = std::str::from_utf8(files.manifest)
        .map_err(|_| format!("{manifest} is not UTF-8 text"))
        .and_then(|text| StageDef::read(mod_id, id, text));
    let mut read = match read {
        Ok(written) => {
            for (part, why) in &written.faults {
                let place = match part {
                    Part::Name => Place::Name,
                    Part::Details => Place::Details,
                };
                found.put(place, why.clone());
            }
            Ok(written)
        }
        Err(why) => Err(found.closed(why, MEND_TEXT)),
    };
    let course_key = stage::key(id, stage::COURSE);
    let Some(course) = files.course else {
        // The check of the mod's list of files told it already when the file is not there.
        let why = format!("the stage {id} has no {}", stage::COURSE);
        return Err(if found.faults.iter().any(|f| f.why == why) {
            format!("{why}. {PUT_COURSE}")
        } else {
            found.closed(why, PUT_COURSE)
        });
    };
    let mut loads = true;
    for fault in course_faults(course) {
        let why = format!("{course_key}: {}", fault.why);
        if fault.faces.is_empty() {
            loads = false;
            let told = found.closed(why, PUT_COURSE);
            read = read.and(Err(told));
        } else {
            found.put(Place::Faces(fault.faces), why);
        }
    }
    if loads {
        // It passed the check of its shape: it parses.
        let (image, extras) = CourseImage::parse_file(course).map_err(|e| e.to_string())?;
        if let Ok(written) = &mut read {
            check_times(written, &manifest, course, &image, found, left);
        }
        check_pictures(&course_key, &extras, files, found);
        if let Some(added) = own_asset(mod_id, &extras) {
            read = read.and(Err(format!(
                "{course_key} uses `{added}`, which the mod itself adds: that cannot be shown while the mod is refused. Put the other faults right by hand first."
            )));
        }
    }
    check_sections(id, files, found);
    if loads {
        let left_out = pace_notes_left_out(id, files, course);
        match left_out {
            Err(why) => found.put(Place::PaceNotes, why),
            Ok(directions) => {
                for (direction, why) in directions {
                    left.push(format!(
                        "{}: the {} notes left out (the stage is driven with the course's own): {why}",
                        stage::key(id, crate::race::pace_file::FILE),
                        direction.key()
                    ));
                    if let Ok(written) = &mut read {
                        written
                            .def
                            .pace_notes_left_out
                            .push(direction.key().to_owned());
                    }
                }
            }
        }
    }
    read
}

/// The stage's clocks against its course: those made for other splits are left out of a stage that
/// is otherwise right; the reason the rest does not fit.
fn check_times(
    written: &mut Written,
    manifest: &str,
    course: &[u8],
    image: &CourseImage,
    found: &mut Faults<'_>,
    left: &mut Vec<String>,
) {
    let ways = match super::stage_timing::timed_places(course) {
        Ok(ways) => ways,
        Err(why) => {
            let leg = crate::stage_edit::check::timing(image)
                .and_then(|ways| super::stage_timing::leg_of_no_length(&ways));
            // The leg `k` ends at the timed place after its own: the start line is the first.
            let point = leg.and_then(|k| timed_points(image).get(k + 1).copied());
            found.put(Place::Splits(point), format!("{manifest}: {why}"));
            return;
        }
    };
    // Details that are not right by themselves are told as such: how they fit says nothing more.
    if written
        .faults
        .iter()
        .any(|(part, _)| *part == Part::Details)
    {
        return;
    }
    match super::stage_timing::fitted_at(&written.def.details, &ways) {
        Err(why) => found.put(Place::Details, format!("{manifest}: {why}")),
        Ok((details, left_out)) => {
            written.def.details = details;
            if let Some(left_out) = left_out {
                let why = left_out.text();
                left.push(format!("{manifest}: {why}"));
                written.def.times_left_out = Some(why);
            }
        }
    }
}

/// The pictures of the stage's own (`stage::PICTURES`) that its course names, in the pictures it
/// lists or in the kinds of its textures past 255, that the stage's folder does not hold: the game
/// would find nothing to draw there.
fn check_pictures(course_key: &str, extras: &Extras, files: &Files<'_>, found: &mut Faults<'_>) {
    let mut told: Vec<u32> = Vec::new();
    for picture in extras
        .pictures
        .iter()
        .copied()
        .chain(extras.pictures_of_kinds())
    {
        if !stage::PICTURES.contains(&picture)
            || !picture.is_multiple_of(2)
            || told.contains(&picture)
        {
            continue;
        }
        let file = stage::picture_file(picture);
        if !(files.holds)(&file) {
            told.push(picture);
            found.put(
                Place::Picture(picture),
                format!(
                    "{course_key}: the course names the stage's own picture {picture}, but the stage's folder has no {file}"
                ),
            );
        }
    }
}

/// The first model or picture of the mod's own `assets.toml` the course names.
fn own_asset<'a>(mod_id: &ModId, extras: &'a Extras) -> Option<&'a String> {
    extras.asset_ids.iter().find(|id| {
        id.split_once('/')
            .is_some_and(|(of, _)| of == mod_id.as_str())
    })
}

/// The stage's sections (`sections.toml`): the file itself, and the looks it names.
fn check_sections(id: &str, files: &Files<'_>, found: &mut Faults<'_>) {
    let file = super::sections::FILE;
    let Some(bytes) = (files.bytes)(file) else {
        return;
    };
    match super::sections::file_faults(
        id,
        &stage::key(id, file),
        |look| stage::key(id, look),
        bytes,
        files.bytes,
    ) {
        Err(why) => found.put(Place::Sections { readable: false }, why),
        Ok(faults) => {
            for why in faults {
                found.put(Place::Sections { readable: true }, why);
            }
        }
    }
}

/// The directions of the stage's pace notes (`pacenotes.toml`) whose route cannot take them, each
/// with the reason: notes written for the road before it was changed, which the stage is driven
/// without. The reason when the file itself is not right.
fn pace_notes_left_out(
    id: &str,
    files: &Files<'_>,
    course: &[u8],
) -> Result<Vec<(crate::race::pace_file::Direction, String)>, String> {
    use crate::race::pace_file::{CourseRoute, Direction, FILE, PaceFile, Route, place};
    let key = stage::key(id, FILE);
    let Some(bytes) = (files.bytes)(FILE) else {
        return Ok(Vec::new());
    };
    let text = std::str::from_utf8(bytes).map_err(|_| format!("{key} is not UTF-8 text"))?;
    let file = PaceFile::parse(id, text)?;
    // The course passed its own check: it parses.
    let (image, _) = CourseImage::parse_file(course).map_err(|e| format!("{key}: {e}"))?;
    Ok(Direction::ALL
        .into_iter()
        .filter_map(|direction| {
            let notes = file.notes(direction)?;
            place(notes, &Route::of_course(&image, direction))
                .err()
                .map(|why| (direction, why.to_string()))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::assess::{Found, assess, judge};
    use crate::race::extended_course::{ExtraTexture, join};
    use crate::race::faces::set_textures;
    use crate::stage_edit::image::is_drawn;
    use crate::stage_edit::look::Look;
    use crate::stage_edit::new_stage::{FlatSpec, flat};

    const MANIFEST: &str = "id = \"m\"\nname = \"M\"\nversion = \"1.0.0\"\nauthor = \"A\"\n";
    const STAGE: &str = "name = \"Flat\"\nbase = 41\n";

    fn image() -> CourseImage {
        let look = Look {
            texture: 3,
            ..Look::default()
        };
        flat(FlatSpec {
            road: look,
            ground: look,
            span: 20,
        })
        .unwrap()
    }

    /// The faults of a mod with a stage `flat` and the files `given`, which add to its files or
    /// replace the one of the same name. The first is what refuses it (none: it is taken).
    fn told(given: &[(&str, Vec<u8>)]) -> Told {
        let mut all: Vec<(&str, Vec<u8>)> = vec![
            ("mod.toml", MANIFEST.into()),
            ("stages/flat/stage.toml", STAGE.into()),
            ("stages/flat/cdat00c", image().pack()),
        ];
        all.retain(|(name, _)| !given.iter().any(|(g, _)| g == name));
        all.extend(given.iter().cloned());
        let names: Vec<String> = all.iter().map(|(n, _)| (*n).to_owned()).collect();
        let found = Found {
            folder: "m",
            archive: false,
            manifest: Ok(MANIFEST),
            files: &names,
        };
        let mut read = |path: &str, _: Option<usize>| {
            all.iter()
                .find(|(n, _)| *n == path)
                .map(|(_, b)| b.clone())
                .ok_or_else(|| "not there".to_owned())
        };
        let mut told = Told::default();
        let verdict = judge(&found, 0, "english", &mut read, &mut told);
        assert_eq!(assess(&found, 0, &mut read).err(), verdict.clone().err());
        match verdict {
            Ok(_) => assert!(told.faults.is_empty(), "{told:?}"),
            Err(why) => {
                told = told.refused_for(&why);
                assert_eq!(told.faults[0].why, why, "the refusal is the first fault");
            }
        }
        told
    }

    fn stage_toml(more: &str) -> (&'static str, Vec<u8>) {
        (
            "stages/flat/stage.toml",
            format!("{STAGE}{more}").into_bytes(),
        )
    }

    fn places(told: &Told) -> Vec<Place> {
        told.faults.iter().map(|f| f.place.clone()).collect()
    }

    #[test]
    fn a_sound_stage_has_no_fault_and_is_not_offered() {
        let told = told(&[]);
        assert!(told.faults.is_empty() && told.offered().is_empty());
        assert_eq!(told.stages.len(), 1);
    }

    #[test]
    fn every_fault_of_a_stage_is_told_and_the_stage_opens_as_it_is_written() {
        let told = told(&[
            stage_toml("length_m = 7\ntemperature = 99\nstart = \"25:00\"\nduration = \"soon\"\n"),
            ("stages/flat/pacenotes.toml", b"nonsense".to_vec()),
        ]);
        let mut wanted = vec![Place::Details; 4];
        wanted.push(Place::PaceNotes);
        assert_eq!(places(&told), wanted);
        let stage = told.stages[0].read.as_ref().unwrap();
        assert_eq!(stage.def.details.length_m, Some(7));
        assert_eq!(stage.def.details.start, None);
        assert_eq!(stage.start.as_deref(), Some("25:00"));
        assert_eq!(stage.duration.as_deref(), Some("soon"));
        assert_eq!(told.offered().len(), 1);
    }

    #[test]
    fn a_name_the_menus_cannot_draw_is_told_apart_from_the_details() {
        for name in [
            "",
            "Caf\u{e9}",
            "a name far too long for the lists of the game's menus",
        ] {
            let text = format!("name = \"{name}\"\nbase = 41\n");
            let told = told(&[("stages/flat/stage.toml", text.into_bytes())]);
            assert_eq!(places(&told), [Place::Name], "{name}");
            assert_eq!(told.stages[0].read.as_ref().unwrap().def.name, name);
        }
    }

    #[test]
    fn the_times_that_are_not_right_are_kept_as_they_are_written() {
        let told = told(&[stage_toml("[times]\nclass = [5000, 4000, 6000, 7000]\n")]);
        assert_eq!(places(&told), [Place::Details]);
        let stage = told.stages[0].read.as_ref().unwrap();
        assert_eq!(
            stage.def.details.times.class,
            Some([5000, 4000, 6000, 7000])
        );
    }

    #[test]
    fn a_manifest_that_cannot_be_read_closes_the_stage_with_what_to_do() {
        for (text, wanted) in [
            ("name = \"x\"\nbase = 41\nsize = 3\n", "size"),
            ("name = \"x\nbase = 41\n", "invalid basic string"),
            ("name = \"x\"\nbase = 99\n", "`base` 99"),
            (
                "name = \"x\"\nbase = 41\n[[times.rival]]\nrival = 1\nat = [100]\n[[times.rival]]\nrival = 1\nat = [200]\n",
                "twice",
            ),
        ] {
            let told = told(&[("stages/flat/stage.toml", text.into())]);
            assert_eq!(places(&told), [Place::Elsewhere], "{text}");
            let why = told.stages[0].read.as_ref().unwrap_err();
            assert!(why.contains(wanted) && why.contains("text editor"), "{why}");
            assert!(told.offered().is_empty());
        }
    }

    #[test]
    fn a_course_that_cannot_be_loaded_closes_the_stage() {
        let told = told(&[("stages/flat/cdat00c", b"short".to_vec())]);
        assert_eq!(places(&told), [Place::Elsewhere]);
        let why = told.stages[0].read.as_ref().unwrap_err();
        assert!(why.contains("Put a good copy"), "{why}");
    }

    #[test]
    fn the_faces_with_a_texture_the_stage_lacks_are_all_named() {
        let mut image = image();
        let drawn: Vec<usize> = (0..image.faces.len())
            .filter(|&n| is_drawn(&image.faces[n]))
            .collect();
        for &n in &drawn[..2] {
            image.faces[n][0] = 4;
            set_textures(&mut image.faces[n], 300, 0).unwrap();
        }
        // The extended format with one texture: 256 is there, 300 is not.
        let extras = Extras {
            textures: vec![ExtraTexture {
                kind: 5,
                ..ExtraTexture::default()
            }],
            ..Extras::default()
        };
        let course = join(&image.pack(), &extras).unwrap();
        let told = told(&[("stages/flat/cdat00c", course)]);
        let [Place::Faces(faces)] = &places(&told)[..] else {
            panic!("{told:?}");
        };
        assert_eq!(faces.len(), 2);
        assert!(
            told.faults[0]
                .why
                .contains(&format!("face {} uses", faces[0]))
        );
        assert!(told.stages[0].read.is_ok());
    }

    #[test]
    fn a_missing_picture_of_the_stages_own_is_told_once() {
        let extras = Extras {
            textures: vec![ExtraTexture {
                kind: 902 << 4,
                ..ExtraTexture::default()
            }],
            pictures: vec![902],
            ..Extras::default()
        };
        let course = join(&image().pack(), &extras).unwrap();
        let told = told(&[("stages/flat/cdat00c", course)]);
        assert_eq!(places(&told), [Place::Picture(902)]);
    }

    #[test]
    fn a_course_of_the_mods_own_assets_does_not_open_while_the_mod_is_refused() {
        let extras = Extras {
            pictures: vec![1 << 31],
            asset_ids: vec!["m/barn".to_owned()],
            ..Extras::default()
        };
        let course = join(&image().pack(), &extras).unwrap();
        let told = told(&[
            ("stages/flat/cdat00c", course),
            stage_toml("length_m = 7\n"),
        ]);
        assert_eq!(places(&told), [Place::Details]);
        let why = told.stages[0].read.as_ref().unwrap_err();
        assert!(why.contains("m/barn"), "{why}");
        assert!(told.offered().is_empty());
    }

    #[test]
    fn sections_are_readable_or_not() {
        let sections =
            |text: &str| told(&[("stages/flat/sections.toml", text.as_bytes().to_vec())]);
        let table = sections("[[section]]\nstart = 4\n[[section]]\nstart = 2\nlook = \"a.look\"\n");
        assert_eq!(places(&table), vec![Place::Sections { readable: true }; 2]);
        let not = sections("[[section]\n");
        assert_eq!(places(&not), [Place::Sections { readable: false }]);
    }

    #[test]
    fn two_timed_places_at_one_point_are_told_with_the_point() {
        use crate::stage_edit::check::{CHECK, TIMED, route};
        use crate::stage_edit::image::CHAIN;
        let mut image = image();
        // The checkpoint after the start line made a split at the start line's own point.
        let chain = route(&image, CHAIN);
        let start = chain
            .iter()
            .position(|&n| image.faces[n as usize][CHECK] == TIMED)
            .unwrap();
        let (a, b) = (chain[start] as usize, chain[start + 1] as usize);
        let point: [u8; 4] = image.faces[a][4..8].try_into().unwrap();
        image.faces[b][4..8].copy_from_slice(&point);
        image.faces[b][CHECK] = TIMED;
        let at = timed_points(&image)[1];
        let told = told(&[("stages/flat/cdat00c", image.pack())]);
        assert_eq!(places(&told), [Place::Splits(Some(at))]);
    }

    #[test]
    fn a_rally_of_a_missing_stage_offers_the_mods_stages() {
        let mut rally = "name = \"R\"\n[[stage]]\nstage = \"hills\"\n".to_owned();
        for course in 42..47 {
            rally.push_str(&format!("[[stage]]\ncourse = {course}\n"));
        }
        let told = told(&[("rallies/r.toml", rally.into_bytes())]);
        assert_eq!(places(&told), [Place::Rally("r".to_owned())], "{told:?}");
        assert_eq!(told.offered().len(), 1);
    }

    #[test]
    fn a_stray_file_is_told_beside_the_stages_own_faults() {
        let told = told(&[
            ("stages/flat/notes.txt", Vec::new()),
            stage_toml("length_m = 7\n"),
        ]);
        assert_eq!(places(&told), [Place::Elsewhere, Place::Details]);
        assert_eq!(told.offered().len(), 1);
    }
}
