//! What is wrong with the stages of a mod: every fault the checks of the mods (`assess`) find in a
//! stage, in the order they are found. The first fault of a mod is what refuses it.

use super::id::ModId;
use super::stage::{self, Part, StageDef, Written};
use crate::race::extended_course::Extras;
use crate::stage_edit::check::course_faults;
use crate::stage_edit::image::CourseImage;

/// The files of a stage the checks look in, by their names in its folder.
pub(super) struct Files<'a> {
    pub manifest: &'a [u8],
    pub course: Option<&'a [u8]>,
    /// Whether the folder holds a file of this name.
    pub holds: &'a dyn Fn(&str) -> bool,
    /// The bytes of a file of the stage that decides play.
    pub bytes: &'a dyn Fn(&str) -> Option<&'a [u8]>,
    /// The bytes of any file of the mod that decides play, by its key.
    pub of_mod: &'a dyn Fn(&str) -> Option<&'a [u8]>,
}

/// The stage `id` of the mod `mod_id` checked: its faults are put in `faults` after those there,
/// what an edit left behind that no longer fits in `left`. The stage as the game takes it, when
/// nothing is wrong.
pub(super) fn check(
    mod_id: &ModId,
    id: &str,
    files: &Files<'_>,
    faults: &mut Vec<String>,
    left: &mut Vec<String>,
) -> Option<StageDef> {
    let before = faults.len();
    let read = read_checked(mod_id, id, files, faults, left);
    let sound = faults.len() == before;
    read.filter(|_| sound).map(|written| written.def)
}

/// `check`'s work: every fault put in `found`; the stage as it is written, when its files can be
/// read.
fn read_checked(
    mod_id: &ModId,
    id: &str,
    files: &Files<'_>,
    found: &mut Vec<String>,
    left: &mut Vec<String>,
) -> Option<Written> {
    let manifest = stage::key(id, stage::MANIFEST);
    let read = std::str::from_utf8(files.manifest)
        .map_err(|_| format!("{manifest} is not UTF-8 text"))
        .and_then(|text| StageDef::read(mod_id, id, text));
    let mut read = match read {
        Ok(written) => {
            found.extend(written.faults.iter().map(|(_, why)| why.clone()));
            Some(written)
        }
        Err(why) => {
            found.push(why);
            None
        }
    };
    let course_key = stage::key(id, stage::COURSE);
    let Some(course) = files.course else {
        // The check of the mod's list of files told it already when the file is not there.
        let why = format!("the stage {id} has no {}", stage::COURSE);
        if !found.contains(&why) {
            found.push(why);
        }
        return None;
    };
    let mut loads = true;
    for fault in course_faults(course) {
        loads &= !fault.faces.is_empty();
        found.push(format!("{course_key}: {}", fault.why));
    }
    if loads {
        // It passed the check of its shape: it parses.
        let Ok((_, extras)) = CourseImage::parse_file(course) else {
            found.push(format!("{course_key} is not a course the game can read"));
            return None;
        };
        if let Some(written) = &mut read {
            check_times(written, &manifest, course, found, left);
        }
        check_pictures(&course_key, &extras, files, found);
    }
    check_sections(id, files, found);
    if loads {
        let left_out = pace_notes_left_out(id, files, course);
        match left_out {
            Err(why) => found.push(why),
            Ok(directions) => {
                for (direction, why) in directions {
                    left.push(format!(
                        "{}: the {} notes left out (the stage is driven with the course's own): {why}",
                        stage::key(id, crate::race::pace_file::FILE),
                        direction.key()
                    ));
                    if let Some(written) = &mut read {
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
    found: &mut Vec<String>,
    left: &mut Vec<String>,
) {
    let ways = match super::stage_timing::timed_places(course) {
        Ok(ways) => ways,
        Err(why) => {
            found.push(format!("{manifest}: {why}"));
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
        Err(why) => found.push(format!("{manifest}: {why}")),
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
fn check_pictures(course_key: &str, extras: &Extras, files: &Files<'_>, found: &mut Vec<String>) {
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
            found.push(format!(
                "{course_key}: the course names the stage's own picture {picture}, but the stage's folder has no {file}"
            ));
        }
    }
}

/// The stage's sections (`sections.toml`): the file itself, and the looks it names.
fn check_sections(id: &str, files: &Files<'_>, found: &mut Vec<String>) {
    let file = super::sections::FILE;
    let Some(bytes) = (files.bytes)(file) else {
        return;
    };
    match super::sections::file_faults(
        id,
        &stage::key(id, file),
        |look| stage::key(id, look),
        bytes,
        files.of_mod,
    ) {
        Err(why) => found.push(why),
        Ok(faults) => found.extend(faults),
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
    use crate::race::faces::store_textures;
    use crate::stage_edit::image::{CourseImage, is_drawn};

    use crate::stage_edit::flat_course::flat_course;

    const MANIFEST: &str = "id = \"m\"\nname = \"M\"\nversion = \"1.0.0\"\nauthor = \"A\"\n";
    const STAGE: &str = "name = \"Flat\"\nbase = 41\n";

    fn image() -> CourseImage {
        flat_course()
    }

    /// The faults of a mod with a stage `flat` and the files `given`, which add to its files or
    /// replace the one of the same name. The first is what refuses it (none: it is taken).
    fn told(given: &[(&str, Vec<u8>)]) -> Vec<String> {
        judged(given).0
    }

    /// `told`, with how many stages the mod has when it is taken.
    fn judged(given: &[(&str, Vec<u8>)]) -> (Vec<String>, Option<usize>) {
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
        let mut told = Vec::new();
        let verdict = judge(&found, 0, "english", &mut read, &mut told);
        assert_eq!(assess(&found, 0, &mut read).err(), verdict.clone().err());
        match &verdict {
            Ok(_) => assert!(told.is_empty(), "{told:?}"),
            Err(why) => {
                if !told.contains(why) {
                    told.insert(0, why.clone());
                }
                assert_eq!(&told[0], why, "the refusal is the first fault");
            }
        }
        (told, verdict.ok().map(|taken| taken.stages.len()))
    }

    fn stage_toml(more: &str) -> (&'static str, Vec<u8>) {
        (
            "stages/flat/stage.toml",
            format!("{STAGE}{more}").into_bytes(),
        )
    }

    /// One fault, which holds `part`.
    fn one_fault(told: &[String], part: &str) {
        assert_eq!(told.len(), 1, "{told:?}");
        assert!(told[0].contains(part), "{told:?}");
    }

    #[test]
    fn a_sound_stage_has_no_fault() {
        assert_eq!(judged(&[]), (Vec::new(), Some(1)));
    }

    #[test]
    fn every_fault_of_a_stage_is_told() {
        let told = told(&[
            stage_toml("length_m = 7\ntemperature = 99\nstart = \"25:00\"\nduration = \"soon\"\n"),
            ("stages/flat/pacenotes.toml", b"nonsense".to_vec()),
        ]);
        assert_eq!(told.len(), 5, "{told:?}");
        for (fault, part) in
            told.iter()
                .zip(["length_m", "temperature", "start", "duration", "pacenotes"])
        {
            assert!(fault.contains(part), "{fault}");
        }
    }

    #[test]
    fn a_name_the_menus_cannot_draw_is_told() {
        for name in [
            "",
            "Caf\u{e9}",
            "a name far too long for the lists of the game's menus",
        ] {
            let text = format!("name = \"{name}\"\nbase = 41\n");
            let told = told(&[("stages/flat/stage.toml", text.into_bytes())]);
            one_fault(&told, "name");
        }
    }

    #[test]
    fn times_that_are_not_right_are_told() {
        let told = told(&[stage_toml("[times]\nclass = [5000, 4000, 6000, 7000]\n")]);
        one_fault(&told, "class");
    }

    #[test]
    fn a_manifest_that_cannot_be_read_is_told_with_its_reason() {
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
            one_fault(&told, wanted);
        }
    }

    #[test]
    fn a_course_that_cannot_be_loaded_is_told() {
        let told = told(&[("stages/flat/cdat00c", b"short".to_vec())]);
        one_fault(&told, "stages/flat/cdat00c");
    }

    #[test]
    fn the_faces_with_a_texture_the_stage_lacks_are_all_named() {
        let mut image = image();
        let drawn: Vec<usize> = (0..image.faces.len())
            .filter(|&n| is_drawn(&image.faces[n]))
            .collect();
        for &n in &drawn[..2] {
            image.faces[n][0] = 4;
            store_textures(&mut image.faces[n], 300, 0);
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
        one_fault(&told, &format!("face {} uses", drawn[0]));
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
        one_fault(&told, "picture 902");
    }

    #[test]
    fn a_sound_stage_of_the_mods_own_assets_is_a_stage_of_the_mod() {
        let extras = Extras {
            pictures: vec![1 << 31],
            asset_ids: vec!["m/barn".to_owned()],
            ..Extras::default()
        };
        let course = join(&image().pack(), &extras).unwrap();
        assert_eq!(
            judged(&[("stages/flat/cdat00c", course)]),
            (Vec::new(), Some(1))
        );
    }

    #[test]
    fn sections_that_are_not_right_are_told() {
        let sections =
            |text: &str| told(&[("stages/flat/sections.toml", text.as_bytes().to_vec())]);
        let table = sections("[[section]]\nstart = 4\n[[section]]\nstart = 2\nlook = \"a.look\"\n");
        assert_eq!(table.len(), 2, "{table:?}");
        let not = sections("[[section]\n");
        one_fault(&not, "stages/flat/sections.toml");
    }

    #[test]
    fn two_timed_places_at_one_point_are_told() {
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
        let told = told(&[("stages/flat/cdat00c", image.pack())]);
        one_fault(&told, "stages/flat/stage.toml");
    }

    #[test]
    fn a_rally_of_a_missing_stage_is_told() {
        let mut rally = "name = \"R\"\n[[stage]]\nstage = \"hills\"\n".to_owned();
        for course in 42..47 {
            rally.push_str(&format!("[[stage]]\ncourse = {course}\n"));
        }
        let told = told(&[("rallies/r.toml", rally.into_bytes())]);
        one_fault(&told, "the mod has no stage `hills`");
    }

    #[test]
    fn a_stray_file_is_told_beside_the_stages_own_faults() {
        let told = told(&[
            ("stages/flat/notes.txt", Vec::new()),
            stage_toml("length_m = 7\n"),
        ]);
        assert_eq!(told.len(), 2, "{told:?}");
        assert!(told[0].contains("notes.txt") && told[1].contains("length_m"));
    }
}
