//! What a stage of a mod that sets no `surfaces` shows of its road on its page: the shares of its
//! route on tarmac, gravel, mud and snow, worked out from the faces the route is driven on
//! (`rc2k_core::stage_edit::road_surfaces`). Worked out once for a stage as it is in the mod (its
//! fingerprint) and kept.

use super::ModStage;
use rc2k_core::race::stage_files::{
    CourseInfo, PREFS_SIZE, StagePrefsFile, TEXTURE_INFO_A, TEXTURE_INFO_B,
};
use rc2k_core::stage_edit::image::CourseImage;
use std::collections::BTreeMap;
use std::sync::Mutex;

/// The most stages whose answers one cache keeps (far more than the stages of the mods in force,
/// so that a menu asking for all of them reads no file twice; when it is full, it starts again).
const KEPT: usize = 4096;

/// What was worked out for stages, by the stage's key.
struct Kept<T>(BTreeMap<String, T>);

impl<T: Copy> Kept<T> {
    const fn new() -> Self {
        Self(BTreeMap::new())
    }

    fn get(&self, key: &str) -> Option<T> {
        self.0.get(key).copied()
    }

    fn keep(&mut self, key: String, value: T) {
        if self.0.len() >= KEPT {
            self.0.clear();
        }
        self.0.insert(key, value);
    }
}

/// The shares kept: a stage's key and what was worked out (none: the stage has no road to count,
/// or its files do not read).
static KNOWN: Mutex<Kept<Option<[u32; 4]>>> = Mutex::new(Kept::new());

/// The game's texture records, by kind, when its files can be read.
pub fn texture_info() -> Option<Vec<u8>> {
    let mut files = Vec::with_capacity(TEXTURE_INFO_FILES.len());
    for (path, part) in TEXTURE_INFO_FILES {
        let mut file = vec![0u8; part.1];
        let read = crate::files::read_whole_file::read_whole_file_len(path, &mut file).ok()?;
        file.truncate(read);
        files.push(file);
    }
    texture_info_of(&files[0], &files[1])
}

/// The game's two texture info files, and the part of the records each fills.
pub const TEXTURE_INFO_FILES: [(&[u8], (usize, usize)); 2] = [
    (b"files\\a\\textinfo", TEXTURE_INFO_A),
    (b"files\\b\\textinfo", TEXTURE_INFO_B),
];

/// The game's texture records, by kind, from the texture info files' bytes (`TEXTURE_INFO_FILES`'
/// order); none when one does not fit its part.
pub fn texture_info_of(a: &[u8], b: &[u8]) -> Option<Vec<u8>> {
    let mut info = CourseInfo::new();
    for (file, (_, part)) in [a, b].into_iter().zip(TEXTURE_INFO_FILES) {
        info.lay_file(part, &file[..part.1.min(file.len())]).ok()?;
    }
    info.finish_texture_info();
    Some(info.bytes().to_vec())
}

/// The shares, in per cent, of the route of a stage driven as `base_course` whose course file is
/// `course` (and its settings, laid over the base stage's, `prefs`), on tarmac, gravel, mud and
/// snow; the reason when they cannot be worked out.
pub fn of_files(
    base_course: u32,
    course: &[u8],
    prefs: Option<&[u8]>,
) -> Result<Option<[u32; 4]>, String> {
    let (image, extras) = CourseImage::parse_file(course).map_err(|e| e.0)?;
    let mut settings = StagePrefsFile::from_held(&[0; PREFS_SIZE]).map_err(|e| e.0.to_owned())?;
    let path = format!("files\\levels\\level{base_course:02}\\localdat").into_bytes();
    let mut file = vec![0u8; PREFS_SIZE];
    let read = crate::files::read_whole_file::read_whole_file_len(&path, &mut file)
        .map_err(|e| e.0.to_owned())?;
    settings.overlay(&file[..read]);
    if let Some(own) = prefs {
        settings.overlay(own);
    }
    let table: Vec<u32> = settings
        .texture_kinds()
        .into_iter()
        .chain(extras.textures.iter().map(|t| t.kind))
        .collect();
    let info = texture_info().ok_or("the game's texture records do not read")?;
    Ok(rc2k_core::stage_edit::road_surfaces::route_per_cents(
        &image, &table, &info,
    ))
}

/// The shares of the road of the stage `stage` as its folder holds it, kept while the mod is as it
/// was; none when it has no course in a file (a program builds it) or none can be worked out.
pub fn of_stage(stage: &ModStage) -> Option<[u32; 4]> {
    let key = format!("{}#{:?}", stage.content_id, stage.fingerprint);
    let mut known = KNOWN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(shares) = known.get(&key) {
        return shares;
    }
    let selected = super::stage_redirect::Selected::of(stage);
    let shares = selected
        .read_file(rc2k_core::mods::stage::COURSE)
        .and_then(|course| {
            let prefs = if stage.has_prefs {
                Some(selected.read_file(rc2k_core::mods::stage::PREFS)?)
            } else {
                None
            };
            of_files(stage.def.base_course, &course, prefs.as_deref())
        })
        .inspect_err(|why| {
            crate::program_log::log(&format!(
                "mods: the road surfaces of {} are not worked out: {why}",
                stage.content_id
            ));
        })
        .ok()
        .flatten();
    crate::program_log::log(&format!(
        "mods: the road surfaces of {} (tarmac, gravel, mud, snow): {shares:?}",
        stage.content_id
    ));
    known.keep(key, shares);
    shares
}

/// What a stage's route tells of its times (`route_of`): its length from the start line to the
/// finish in metres, and how much slower a metre of it is than a metre of the base stage
/// (`stage_pace::against_base`, ten-thousandths; none when the base has no pace in the table).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouteFacts {
    pub length_m: u32,
    pub pace: Option<u32>,
}

/// The routes kept: a stage's key and what its route tells (none: no route, or the files do not
/// read).
static ROUTES: Mutex<Kept<Option<RouteFacts>>> = Mutex::new(Kept::new());

/// What the route of the stage `stage` as its folder holds it tells: its length (what a stage that
/// sets no `length_m` is: rounded, at least the shortest length a stage may have) and its pace
/// against the base stage's (what its class times follow when it sets none). Kept while the mod is
/// as it was; none when the stage has no course in a file (a program builds it) or the course has
/// no timed route.
pub fn route_of(stage: &ModStage) -> Option<RouteFacts> {
    let key = format!("{}#{:?}", stage.content_id, stage.fingerprint);
    let mut known = ROUTES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(facts) = known.get(&key) {
        return facts;
    }
    let facts = super::stage_redirect::Selected::of(stage)
        .read_file(rc2k_core::mods::stage::COURSE)
        .and_then(|course| CourseImage::parse_file(&course).map_err(|e| e.0))
        .inspect_err(|why| {
            // Once for each version of the mod (the answer is kept): the stage keeps the base
            // stage's length and times.
            crate::program_log::log(&format!(
                "mods: the course of {} has no route length: {why}",
                stage.content_id
            ));
        })
        .ok()
        .and_then(|(image, _)| rc2k_core::mods::stage_pace::Route::of_course(&image))
        .map(|route| RouteFacts {
            length_m: rc2k_core::mods::stage::route_length_m(route.length()),
            pace: rc2k_core::mods::stage_pace::against_base(&route, stage.def.base_course),
        });
    if let Some(f) = facts {
        crate::program_log::log(&format!(
            "mods: the route of {} is {} m, its pace against the base's (ten-thousandths) {:?}",
            stage.content_id, f.length_m, f.pace
        ));
    }
    known.keep(key, facts);
    facts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nine_stages_are_all_kept() {
        let mut kept: Kept<Option<u32>> = Kept::new();
        for n in 0..9 {
            kept.keep(format!("stage {n}"), Some(n));
        }
        for n in 0..9 {
            assert_eq!(kept.get(&format!("stage {n}")), Some(Some(n)));
        }
        assert_eq!(kept.get("stage 9"), None);
    }

    #[test]
    fn a_full_cache_starts_again() {
        let mut kept: Kept<u32> = Kept::new();
        for n in 0..=KEPT {
            kept.keep(n.to_string(), 1);
        }
        assert_eq!(kept.0.len(), 1);
    }
}
