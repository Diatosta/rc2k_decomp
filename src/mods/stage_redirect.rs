//! The stage of a mod the next race is driven on. The game
//! names a stage by its number and finds its course and settings by that number
//! (`srclvls\level41\cdat00c`); a stage of a mod is driven as its base stage (so everything the
//! game keeps by stage number is the base stage's) and only these files are the mod's: while a
//! stage of a mod is selected, a read of the base stage's course (and of its settings laid over
//! the stage's own, when the mod has them) finds the mod's file.
//!
//! The selection is made where the stage choice shows a stage (`select`), taken away where a race
//! of another kind begins or ends (`clear`), and put by a replay that was made on a stage of a mod
//! (`select` again, by its content id). Nothing else about a stage's number is changed.
//!
//! A stage of a mod's rally (one of the game's or a mod's) may be given a look and a rain or snow
//! in place of its own (`rallies/<id>.toml`): the stage choice selects them with the stage
//! (`select_in_rally`) and the race takes them as it starts (`race::single_rally`). Any other
//! selection takes them away.

use super::ModStage;
use rc2k_core::mods::overlay::{key, mod_path};
use rc2k_core::mods::stage::{self, StageDef};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// A stage of a mod selected for the next load.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selected {
    pub content_id: rc2k_core::mods::id::ContentId,
    pub def: StageDef,
    /// The game's path of the course file the base stage's is read as.
    base_course: String,
    /// The same for the settings the stage lays over the base's, when it has them.
    base_prefs: Option<String>,
    /// The key the game reads the base stage's map by (`files/maps/map41.sq`), when the stage has
    /// a route map of its own.
    own_map: Option<String>,
    /// Whether the stage has a menu picture of its own (`menu.png`).
    has_menu_picture: bool,
    /// Whether the stage is cut into sections (`sections.toml`).
    has_sections: bool,
    /// Whether the stage has pace notes of its own (`pacenotes.toml`).
    has_pace_notes: bool,
    /// Where the mod's files are, as a path from the game's folder: `mods\<id>\`.
    home: String,
    /// Where the stage's are: `mods\<id>\stages\<name>\`.
    folder: String,
    /// The pictures a variant in force stands in for: each picture's file name and the folder it
    /// is in, as a path from the game's folder, ending with `\`.
    pictures: Vec<(String, String)>,
}

/// Whether anything is selected: read by every path the game resolves, so a lock is taken only
/// while it is.
static ANY: AtomicBool = AtomicBool::new(false);

static SELECTED: Mutex<Option<Selected>> = Mutex::new(None);

/// How many times a stage was selected or let go in this run: what is made from the selection is
/// out of date after one.
static CHANGES: AtomicU32 = AtomicU32::new(0);

/// How many times the selection was made anew so far in this run.
pub fn changes() -> u32 {
    CHANGES.load(Ordering::Acquire)
}

/// The look and the rain or snow a stage of a mod's rally is given in place of its own, and the
/// mod whose rally it is (a look file is one of that mod's).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RallyConditions {
    pub conditions: rc2k_core::programs::race_setup::Conditions,
    pub mod_id: String,
}

static GIVEN: Mutex<Option<RallyConditions>> = Mutex::new(None);

fn given() -> std::sync::MutexGuard<'static, Option<RallyConditions>> {
    GIVEN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn lock() -> std::sync::MutexGuard<'static, Option<Selected>> {
    SELECTED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The key the game reads a course by (`srclvls/level41/cdat00c`) and its settings by.
fn base_key(course: u32, file: &str) -> String {
    format!("srclvls/level{course:02}/{file}")
}

impl Selected {
    pub fn of(stage: &ModStage) -> Selected {
        let home = mod_path(
            &stage.under,
            stage.content_id.mod_id.as_str(),
            stage.archive,
        );
        let holds = |file: &str| match file {
            stage::PREFS => stage.has_prefs,
            stage::MAP => stage.has_map,
            stage::MENU_PICTURE => stage.has_menu_picture,
            rc2k_core::mods::sections::FILE => stage.has_sections,
            rc2k_core::race::pace_file::FILE => stage.has_pace_notes,
            _ => false,
        };
        Self::made(
            stage.content_id.clone(),
            stage.def.clone(),
            &home,
            &holds,
            &stage.pictures,
        )
    }

    /// The stage `def` of the mod whose files are in `home` (a path from the game's folder, ending
    /// with `\\`): `holds` says which of a stage's files it has, `pictures` the pictures a variant
    /// stands in for (`ModStage::pictures`).
    pub(super) fn made(
        content_id: rc2k_core::mods::id::ContentId,
        def: StageDef,
        home: &str,
        holds: &dyn Fn(&str) -> bool,
        pictures: &[(String, String)],
    ) -> Selected {
        Selected {
            content_id,
            base_course: base_key(def.base_course, stage::COURSE),
            base_prefs: holds(stage::PREFS).then(|| base_key(def.base_course, stage::PREFS)),
            own_map: holds(stage::MAP).then(|| format!("files/maps/map{:02}.sq", def.base_course)),
            has_menu_picture: holds(stage::MENU_PICTURE),
            has_sections: holds(rc2k_core::mods::sections::FILE),
            has_pace_notes: holds(rc2k_core::race::pace_file::FILE),
            home: home.to_owned(),
            folder: format!(
                "{home}{}\\{}\\",
                stage::FOLDER.trim_end_matches('/'),
                def.id
            ),
            def,
            pictures: pictures
                .iter()
                .map(|(file, folder)| {
                    (
                        file.clone(),
                        format!("{home}{}\\", folder.replace('/', "\\")),
                    )
                })
                .collect(),
        }
    }

    /// The stage's own menu picture for the stage page, when it has one and the file reads.
    pub fn menu_picture(&self) -> Option<rc2k_core::programs::route_picture::RoutePicture> {
        if !self.has_menu_picture {
            return None;
        }
        let read = self.read_file(stage::MENU_PICTURE).and_then(|file| {
            rc2k_core::stage_edit::menu_picture::read_png(&file).map_err(str::to_owned)
        });
        read.inspect_err(|why| {
            crate::program_log::log(&format!(
                "mods: the menu picture of {}: {why}",
                self.content_id
            ));
        })
        .ok()
    }

    /// Whether the stage is cut into sections.
    pub fn has_sections(&self) -> bool {
        self.has_sections
    }

    /// Whether the stage has pace notes of its own.
    pub fn has_pace_notes(&self) -> bool {
        self.has_pace_notes
    }

    /// The folder of the mod whose stage it is, as a path from the game's folder.
    pub fn mod_home(&self) -> &str {
        &self.home
    }

    /// The stage's own folder, as a path from the game's folder.
    pub fn folder(&self) -> &str {
        &self.folder
    }

    /// The whole of a file of the stage's folder (its sections' file, a look, its pace notes),
    /// from the mod's folder or archive.
    pub fn read_file(&self, file: &str) -> Result<Vec<u8>, String> {
        let path = crate::files::resolve_path::resolve_unmodded(
            format!("{}{file}", self.folder).as_bytes(),
        )
        .map_err(|e| format!("{file}: {}", e.0))?;
        crate::files::read_game_file(&path).map_err(|e| format!("{file}: {e}"))
    }

    /// The path of the mod's file that stands for the game's `path`, if one does.
    fn replaced(&self, path: &[u8]) -> Option<Vec<u8>> {
        let asked = key(path)?;
        if let Some(number) = stage::picture_number_of_key(&asked) {
            // The stage's own picture: the file is in the stage's folder, or in the variant's
            // that stands in for it (none there: no picture).
            let file = stage::picture_file(number);
            let folder = self
                .pictures
                .iter()
                .find(|(name, _)| *name == file)
                .map_or(self.folder.as_str(), |(_, folder)| folder.as_str());
            return Some([folder.as_bytes(), file.as_bytes()].concat());
        }
        if self.own_map.as_deref() == Some(asked.as_str()) {
            return Some([self.folder.as_bytes(), stage::MAP.as_bytes()].concat());
        }
        let file = if asked == self.base_course {
            stage::COURSE
        } else if self.base_prefs.as_deref() == Some(asked.as_str()) {
            stage::PREFS
        } else {
            return None;
        };
        // The file's name as the game wrote it, after the folder it is in.
        let name = &path[path.len() - file.len()..];
        Some([self.folder.as_bytes(), name].concat())
    }
}

/// Selects the stage `stage` of a mod (none: the game's own), whatever was selected before, in its
/// own look.
pub fn select(stage: Option<&ModStage>) {
    select_in_rally(stage, None);
}

/// Selects the stage `stage` of a mod (none: the game's own) with the look and the rain or snow
/// its mod's rally gives it (none: its own), whatever was selected before.
pub fn select_in_rally(stage: Option<&ModStage>, conditions: Option<RallyConditions>) {
    put(stage.map(Selected::of), conditions);
}

fn put(selected: Option<Selected>, conditions: Option<RallyConditions>) {
    ANY.store(selected.is_some(), Ordering::Release);
    *lock() = selected;
    *given() = conditions;
    CHANGES.fetch_add(1, Ordering::Release);
}

/// The look and the rain or snow the selected stage's rally gives it, if it gives any.
pub fn rally_conditions() -> Option<RallyConditions> {
    given().clone()
}

/// Nothing selected.
pub fn clear() {
    select(None);
}

/// The stage selected, if one is.
pub fn current() -> Option<Selected> {
    if !ANY.load(Ordering::Acquire) {
        return None;
    }
    lock().clone()
}

/// The path the mod's file has when `path`, as the game asks for it, is one the selected stage
/// replaces; `None` for every other path (the usual case, which costs a flag's read).
pub fn redirect(path: &[u8]) -> Option<Vec<u8>> {
    if !ANY.load(Ordering::Acquire) {
        return None;
    }
    lock().as_ref()?.replaced(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_core::mods::fingerprint::Fingerprint;

    fn flat(archive: bool, has_prefs: bool) -> ModStage {
        let id: rc2k_core::mods::id::ModId = "flats".parse().unwrap();
        let def = StageDef::parse(&id, "flat", "name = \"Flat\"\nbase = 41\n").unwrap();
        ModStage {
            length_from_route: false,
            route_pace: None,
            under: String::new(),
            content_id: def.content_id(&id),
            def,
            fingerprint: Fingerprint(1),
            archive,
            has_prefs,
            has_map: false,
            has_menu_picture: false,
            has_sections: false,
            has_pace_notes: false,
            pictures: Vec::new(),
        }
    }

    #[test]
    fn the_base_stages_course_is_the_mods_while_it_is_selected() {
        let s = Selected::of(&flat(false, false));
        assert_eq!(
            s.replaced(b"srclvls\\Level41\\CDAT00C").unwrap(),
            b"mods\\flats\\stages\\flat\\CDAT00C"
        );
        // Another stage's course, the packed copy and the settings (it has none) are the game's.
        assert_eq!(s.replaced(b"srclvls\\level42\\cdat00c"), None);
        assert_eq!(s.replaced(b"files\\levels\\level41\\cdat00c.sq"), None);
        assert_eq!(s.replaced(b"srclvls\\level41\\localdat"), None);
    }

    #[test]
    fn a_stage_with_its_own_map_reads_it_in_place_of_the_base_stages() {
        let mut stage = flat(false, false);
        // Without a map of its own the base stage's is read.
        assert_eq!(
            Selected::of(&stage).replaced(b"files\\maps\\map41.sq"),
            None
        );
        stage.has_map = true;
        let s = Selected::of(&stage);
        assert_eq!(
            s.replaced(b"files\\maps\\MAP41.SQ").unwrap(),
            b"mods\\flats\\stages\\flat\\map.sq"
        );
        assert_eq!(s.replaced(b"files\\maps\\map42.sq"), None);
    }

    #[test]
    fn the_stages_own_pictures_are_in_its_folder() {
        let s = Selected::of(&flat(false, false));
        assert_eq!(
            s.replaced(b"files\\a\\TX0950.PCX").unwrap(),
            b"mods\\flats\\stages\\flat\\tx0950.pcx"
        );
        // The game's pictures, the alpha partners (odd) and the numbers outside the range are the game's.
        for other in [
            &b"files\\a\\tx0073.pcx"[..],
            b"files\\a\\tx0951.pcx",
            b"files\\a\\tx0990.pcx",
            b"files\\b\\tx0950.pcx",
        ] {
            assert_eq!(s.replaced(other), None);
        }
    }

    #[test]
    fn a_variants_picture_stands_in_for_the_stages_own() {
        let mut stage = flat(false, false);
        stage.pictures = vec![("tx0902.pcx".into(), "variants/night/stages/flat".into())];
        let s = Selected::of(&stage);
        assert_eq!(
            s.replaced(b"files\\a\\tx0902.pcx").unwrap(),
            b"mods\\flats\\variants\\night\\stages\\flat\\tx0902.pcx"
        );
        // The stage's other pictures are its own.
        assert_eq!(
            s.replaced(b"files\\a\\tx0904.pcx").unwrap(),
            b"mods\\flats\\stages\\flat\\tx0904.pcx"
        );
        // In an archive the variant's folder is inside it.
        stage.archive = true;
        assert_eq!(
            Selected::of(&stage)
                .replaced(b"files\\a\\tx0902.pcx")
                .unwrap(),
            b"mods\\flats.zip\\variants\\night\\stages\\flat\\tx0902.pcx"
        );
    }

    #[test]
    fn the_settings_are_laid_over_only_when_the_mod_has_them_and_an_archives_are_inside_it() {
        let s = Selected::of(&flat(true, true));
        assert_eq!(
            s.replaced(b"srclvls\\level41\\localdat").unwrap(),
            b"mods\\flats.zip\\stages\\flat\\localdat"
        );
        // The game's own settings of the base stage are still read first.
        assert_eq!(s.replaced(b"files\\levels\\level41\\localdat"), None);
    }

    #[test]
    fn selecting_and_clearing() {
        let _lock = crate::test_support::test_lock();
        assert_eq!(redirect(b"srclvls\\level41\\cdat00c"), None);
        select(Some(&flat(false, false)));
        assert!(redirect(b"srclvls\\level41\\cdat00c").is_some());
        assert_eq!(current().unwrap().content_id.to_string(), "flats:flat");
        clear();
        assert_eq!(redirect(b"srclvls\\level41\\cdat00c"), None);
        assert_eq!(current(), None);
    }
}
