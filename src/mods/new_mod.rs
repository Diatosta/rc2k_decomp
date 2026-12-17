//! Making a new mod on the disk: the files `rc2k_core::mods::new_mod` says a new mod holds,
//! written into the mods folder (and, for a mod with a program, its project's folder). Every way
//! of making a mod comes here: the program's `--new-mod`, the Mods page's "new mod" row and the
//! stage editor.
//!
//! Nothing that is there is written over: a mod or a project folder that exists refuses the
//! whole, before anything is written; and when a file cannot be written, what was written before
//! it is taken away again, so no half of a mod is left. A mod that is made is put in the game's
//! list of the mods made on this machine (`super::own_list`); a list that cannot be written
//! refuses the mod too.

use rc2k_core::mods::new_mod::{
    File, NewMod, Place, Request, SOURCES_FOLDER, cannot_write_text, exists_text,
};
use rc2k_core::mods::overlay::FOLDER;
use std::path::{Path, PathBuf};

/// A mod that was made.
#[derive(Debug)]
pub struct Made {
    pub new: NewMod,
    /// The mod's folder.
    pub folder: PathBuf,
    /// The folder of its program's project, when it has one.
    pub project: Option<PathBuf>,
}

impl Made {
    /// What the maker is told: where the mod is and what to do next.
    pub fn text(&self) -> String {
        self.new.made_text(
            &self.folder.display().to_string(),
            self.project
                .as_ref()
                .map(|p| p.display().to_string())
                .as_deref(),
        )
    }
}

/// The game's mods folder, as the game's own paths give it.
pub fn mods_root() -> Result<PathBuf, String> {
    let unmodded = crate::files::resolve_path::resolve_unmodded(FOLDER.as_bytes())
        .map_err(|e| format!("the mods folder is not known: {}", e.0))?;
    Ok(crate::files::host_path(&unmodded))
}

/// Where a new mod is made: the mods folder its folder goes into, and the file of the list of
/// the mods made on this machine it is put in.
#[derive(Clone, Debug)]
pub struct Places {
    pub mods_root: PathBuf,
    pub own_list: PathBuf,
}

/// The game's own places.
pub fn places() -> Result<Places, String> {
    Ok(Places {
        mods_root: mods_root()?,
        own_list: super::own_list::file(),
    })
}

/// Whether anything is at `path` (a link that leads nowhere is something too).
fn is_there(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

/// Whether `folder` may take a project: it is not there, or it is a folder with nothing in it.
fn is_free_for_project(folder: &Path) -> bool {
    if !is_there(folder) {
        return true;
    }
    std::fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_none())
}

/// What was written so far, to take away again when a later file cannot be written.
#[derive(Default)]
struct Written {
    folders: Vec<PathBuf>,
    files: Vec<PathBuf>,
}

impl Written {
    /// Makes `folder` and the folders above it that are missing, noting each one made.
    fn make_folder(&mut self, folder: &Path) -> std::io::Result<()> {
        if folder.is_dir() {
            return Ok(());
        }
        if let Some(parent) = folder.parent() {
            self.make_folder(parent)?;
        }
        std::fs::create_dir(folder)?;
        self.folders.push(folder.to_path_buf());
        Ok(())
    }

    /// Writes `file` under `root` as a new file: one that is there already is an error.
    fn write(&mut self, root: &Path, file: &File) -> std::io::Result<()> {
        use std::io::Write;
        let mut path = root.to_path_buf();
        path.extend(file.path.split('/'));
        if let Some(parent) = path.parent() {
            self.make_folder(parent)?;
        }
        let mut out = std::fs::File::options()
            .write(true)
            .create_new(true)
            .open(&path)?;
        self.files.push(path.clone());
        out.write_all(&file.bytes)?;
        #[cfg(unix)]
        if file.executable {
            use std::os::unix::fs::PermissionsExt;
            out.set_permissions(std::fs::Permissions::from_mode(0o755))?;
        }
        Ok(())
    }

    /// Takes away what was written: the files, then the folders made, the innermost first (a
    /// folder is only removed empty, so nothing that was there before is touched).
    fn undo(self) {
        for file in self.files.iter().rev() {
            let _ = std::fs::remove_file(file);
        }
        for folder in self.folders.iter().rev() {
            let _ = std::fs::remove_dir(folder);
        }
    }
}

/// `path` as a whole path of this machine (the folder the program runs in put before a relative
/// one), without asking the disk.
fn whole(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Makes the mod `request` asks for in the mods folder of `at`, and its program's project in
/// `project_dir` (none: `mod_sources/<id>/` beside the mods folder), and puts the mod in the
/// list of `at`. Refused, in words, with nothing written: a mod the game would refuse, a mod or
/// a project folder that is there already, a folder or a list that cannot be written.
pub fn make(
    request: &Request<'_>,
    at: &Places,
    project_dir: Option<&Path>,
) -> Result<Made, String> {
    let new = NewMod::checked(request)?;
    let mods_root = whole(&at.mods_root);
    let folder = mods_root.join(new.id.as_str());
    let archive = mods_root.join(format!("{}.zip", new.id));
    for taken in [&folder, &archive] {
        if is_there(taken) {
            return Err(exists_text(Place::Mod, &taken.display().to_string()));
        }
    }
    let project = new.program.then(|| match project_dir {
        Some(given) => whole(given),
        None => mods_root
            .parent()
            .unwrap_or(&mods_root)
            .join(SOURCES_FOLDER)
            .join(new.id.as_str()),
    });
    if let Some(project) = &project {
        if !is_free_for_project(project) {
            return Err(exists_text(Place::Project, &project.display().to_string()));
        }
        // A project inside the mods folder would be read as a mod, or as files of one.
        if project.starts_with(&mods_root) {
            return Err(format!(
                "the project folder {} is inside the mods folder: every file there is a file of a mod. Choose a folder outside it.",
                project.display()
            ));
        }
    }
    let mut written = Written::default();
    let failed = |written: Written, place: Place, at: &Path, e: &std::io::Error| {
        written.undo();
        cannot_write_text(
            place,
            &at.display().to_string(),
            &e.to_string(),
            e.kind() == std::io::ErrorKind::PermissionDenied,
        )
    };
    for file in new.mod_files() {
        if let Err(e) = written.write(&folder, &file) {
            return Err(failed(written, Place::Mod, &folder, &e));
        }
    }
    if let Some(project) = &project {
        for file in new.project_files(&mods_root.display().to_string()) {
            if let Err(e) = written.write(project, &file) {
                return Err(failed(written, Place::Project, project, &e));
            }
        }
    }
    // The list last: nothing after it can fail, so a mod is listed exactly when it was made.
    if let Err(why) = super::own_list::add(&at.own_list, &new.id, project.is_some()) {
        written.undo();
        return Err(why);
    }
    Ok(Made {
        new,
        folder,
        project,
    })
}

/// `--new-mod`: makes the mod the switches ask for in the mods folder of the folder the program
/// runs in, and tells what was made, or why nothing was. The code the program ends with, or none
/// when no mod was asked for.
pub fn command(switches: &rc2k_core::system::program_switches::Switches) -> Option<i32> {
    let id = switches.new_mod.as_deref()?;
    let request = Request {
        id,
        name: switches.mod_name.as_deref(),
        author: switches.mod_author.as_deref(),
        description: None,
        program: switches.program,
    };
    let made = if crate::first_run::game_is_here() {
        places().and_then(|at| {
            make(
                &request,
                &at,
                switches.project_dir.as_deref().map(Path::new),
            )
        })
    } else {
        Err(crate::first_run::NOT_THE_GAMES_FOLDER.to_owned())
    };
    let (text, code, icon) = match made {
        Ok(made) => (made.text(), 0, crate::platform::os::Icon::Information),
        Err(why) => (
            format!("No mod was made: {why}\n"),
            1,
            crate::platform::os::Icon::Warning,
        ),
    };
    crate::standalone::tell_at_start(icon, &text);
    Some(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_core::mods::assess::is_notes;
    use rc2k_core::mods::new_mod::MODS_FOLDER_FILE;

    /// A game folder of the test's own, with an empty mods folder.
    fn game(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("rc2k new mod {name} {}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("mods")).unwrap();
        folder
    }

    /// The places of the game folder `game`.
    fn places_of(game: &Path) -> Places {
        Places {
            mods_root: game.join("mods"),
            own_list: game.join("var").join("rc2k_own_mods.toml"),
        }
    }

    /// The list of the mods made in the game folder `game`.
    fn own(game: &Path) -> rc2k_core::mods::own_list::OwnMods {
        crate::mods::own_list::read(&places_of(game).own_list).unwrap()
    }

    fn request(id: &str, program: bool) -> Request<'_> {
        Request {
            id,
            program,
            ..Request::default()
        }
    }

    /// Every file under `folder`, as paths from it.
    fn files_under(folder: &Path) -> Vec<String> {
        let mut found = Vec::new();
        let mut open = vec![folder.to_path_buf()];
        while let Some(dir) = open.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    open.push(path);
                } else {
                    let rel = path.strip_prefix(folder).unwrap();
                    found.push(rel.to_string_lossy().replace('\\', "/"));
                }
            }
        }
        found.sort();
        found
    }

    #[test]
    fn a_data_mod_is_made_in_the_mods_folder_and_is_the_makers_own() {
        let game = game("data");
        let made = make(&request("my-mod", false), &places_of(&game), None).unwrap();
        assert_eq!(made.folder, game.join("mods").join("my-mod"));
        assert_eq!(made.project, None);
        // Nothing in the mod's folder says where it was made: the game's list does.
        assert_eq!(files_under(&made.folder), ["README.md", "mod.toml"]);
        assert!(own(&game).contains("my-mod"));
        assert!(!own(&game).has_project("my-mod"));
        assert!(!own(&game).contains("their-mod"));
        assert!(!game.join(SOURCES_FOLDER).exists());
        std::fs::remove_dir_all(&game).unwrap();
    }

    #[test]
    fn a_program_mod_gets_its_project_beside_the_mods_folder() {
        let game = game("program");
        let made = make(&request("night", true), &places_of(&game), None).unwrap();
        let project = made.project.clone().unwrap();
        assert_eq!(project, game.join(SOURCES_FOLDER).join("night"));
        assert!(project.join("src").join("lib.rs").is_file());
        assert!(project.join(".cargo").join("config.toml").is_file());
        // The project knows this machine's mods folder.
        let line = std::fs::read_to_string(project.join(MODS_FOLDER_FILE)).unwrap();
        assert_eq!(Path::new(line.trim_end()), game.join("mods"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(project.join("build.sh"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o111, 0o111);
        }
        assert!(made.text().contains(&project.display().to_string()));
        assert!(own(&game).has_project("night"));
        std::fs::remove_dir_all(&game).unwrap();
    }

    #[test]
    fn the_project_goes_where_it_is_asked_to() {
        let game = game("elsewhere");
        let elsewhere = game.join("my sources").join("night project");
        // A folder that is there and empty is taken.
        std::fs::create_dir_all(&elsewhere).unwrap();
        let made = make(&request("night", true), &places_of(&game), Some(&elsewhere)).unwrap();
        assert_eq!(made.project.as_deref(), Some(elsewhere.as_path()));
        assert!(elsewhere.join("Cargo.toml").is_file());
        assert!(!game.join(SOURCES_FOLDER).exists());
        std::fs::remove_dir_all(&game).unwrap();
    }

    #[test]
    fn nothing_that_is_there_is_written_over() {
        let game = game("taken");
        let mods = game.join("mods");
        make(&request("night", true), &places_of(&game), None).unwrap();
        let before = files_under(&game);
        // The same mod again.
        let why = make(&request("night", true), &places_of(&game), None).unwrap_err();
        assert!(why.contains("is there already"), "{why}");
        // An archive of that id.
        std::fs::write(mods.join("packed.zip"), b"x").unwrap();
        let why = make(&request("packed", false), &places_of(&game), None).unwrap_err();
        assert!(why.contains("packed.zip is there already"), "{why}");
        std::fs::remove_file(mods.join("packed.zip")).unwrap();
        // A project folder with something in it: the mod is not made either.
        let project = game.join(SOURCES_FOLDER).join("other");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join("notes.txt"), b"mine").unwrap();
        let why = make(&request("other", true), &places_of(&game), None).unwrap_err();
        assert!(why.contains("the project folder"), "{why}");
        assert!(!mods.join("other").exists());
        std::fs::remove_dir_all(&project).unwrap();
        assert_eq!(files_under(&game), before);
        // A project inside the mods folder would be a mod's files.
        let why = make(
            &request("inner", true),
            &places_of(&game),
            Some(&mods.join("inner_src")),
        )
        .unwrap_err();
        assert!(why.contains("inside the mods folder"), "{why}");
        assert_eq!(files_under(&game), before);
        // A mod the game would refuse.
        let why = make(&request("Bad Id", false), &places_of(&game), None).unwrap_err();
        assert!(why.contains("cannot be a mod's id"), "{why}");
        std::fs::remove_dir_all(&game).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_project_that_cannot_be_written_leaves_no_half_of_a_mod() {
        use std::os::unix::fs::PermissionsExt;
        let game = game("denied");
        let mods = game.join("mods");
        let locked = game.join("locked");
        std::fs::create_dir_all(&locked).unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
        // Root writes anywhere: the test says nothing then.
        if std::fs::write(locked.join("probe"), b"").is_ok() {
            std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
            std::fs::remove_dir_all(&game).unwrap();
            return;
        }
        let why = make(
            &request("night", true),
            &places_of(&game),
            Some(&locked.join("project")),
        )
        .unwrap_err();
        assert!(why.contains("cannot be written"), "{why}");
        assert!(why.contains("--project-dir"), "{why}");
        // The mod's folder, written first, is gone again, and the mod is in no list.
        assert!(!mods.join("night").exists());
        assert!(!own(&game).contains("night"));
        // The mods folder that cannot be written: the advice is about the game's place.
        std::fs::set_permissions(&mods, std::fs::Permissions::from_mode(0o555)).unwrap();
        let why = make(&request("night", false), &places_of(&game), None).unwrap_err();
        assert!(why.contains("folder of your own"), "{why}");
        for folder in [&mods, &locked] {
            std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        std::fs::remove_dir_all(&game).unwrap();
    }

    /// The new mod as the game finds it in its folder.
    #[test]
    fn the_game_accepts_a_new_data_mod_and_says_it_holds_no_files() {
        let game = game("scanned");
        let mods = game.join("mods");
        make(&request("my-mod", false), &places_of(&game), None).unwrap();
        let found = crate::mods::scan::scan(&mods, 0).unwrap();
        assert_eq!(found.len(), 1);
        let accepted = found[0].result.as_ref().unwrap();
        assert_eq!(accepted.manifest.id.as_str(), "my-mod");
        assert!(accepted.keys.is_empty());
        assert_eq!(
            rc2k_core::mods::assess::holds_text(&accepted.holds),
            "no files"
        );
        std::fs::remove_dir_all(&game).unwrap();
    }

    /// A new program mod is refused until its program is built, with what to do.
    #[test]
    fn a_new_program_mod_waits_for_its_program() {
        let game = game("unbuilt");
        let mods = game.join("mods");
        let made = make(&request("night", true), &places_of(&game), None).unwrap();
        let found = crate::mods::scan::scan(&mods, 0).unwrap();
        let why = found[0].result.as_ref().unwrap_err();
        assert!(
            why.contains("programs/night.wasm is not there (not built yet?)"),
            "{why}"
        );
        // Its maker, who has the project, is told what makes the program; a mod of the same
        // state that was not made here keeps the plain reason.
        let mut found = found;
        crate::mods::tell_build_steps(&mut found, &own(&game));
        assert_eq!(
            found[0].result.as_ref().unwrap_err(),
            "the program programs/night.wasm is not there: run build.sh or build.cmd in its project"
        );
        let mut theirs = crate::mods::scan::scan(&mods, 0).unwrap();
        crate::mods::tell_build_steps(&mut theirs, &Default::default());
        assert!(
            theirs[0]
                .result
                .as_ref()
                .unwrap_err()
                .contains("(not built yet?)"),
            "{:?}",
            theirs[0].result
        );
        // With a file there the mod is read (what the file holds is the program host's to judge).
        std::fs::create_dir_all(made.folder.join("programs")).unwrap();
        std::fs::write(made.folder.join("programs").join("night.wasm"), b"\0asm").unwrap();
        let found = crate::mods::scan::scan(&mods, 0).unwrap();
        let accepted = found[0].result.as_ref().unwrap();
        assert_eq!(accepted.keys, ["programs/night.wasm"]);
        std::fs::remove_dir_all(&game).unwrap();
    }

    /// A mod made here holds nothing that says so: its folder, as it is packed, copied or sent,
    /// is the manifest, the notes and what its maker put in it.
    #[test]
    fn nothing_of_this_machine_is_in_a_mod_made_here() {
        let game = game("plain");
        let mods = game.join("mods");
        let made = make(&request("my-mod", false), &places_of(&game), None).unwrap();
        std::fs::create_dir_all(made.folder.join("files")).unwrap();
        std::fs::write(made.folder.join("files").join("note.txt"), b"hello").unwrap();
        let files = files_under(&made.folder);
        assert_eq!(files, ["README.md", "files/note.txt", "mod.toml"]);
        assert!(files.iter().filter(|file| is_notes(file)).eq(["README.md"]));
        // What is sent to a player who joins: the mod's files, with nothing left behind but
        // the notes.
        let sent = crate::mods::scan::read_all(&mods, "my-mod").unwrap();
        let mut sent: Vec<&str> = sent.iter().map(|(name, _)| name.as_str()).collect();
        sent.sort_unstable();
        assert_eq!(sent, ["files/note.txt", "mod.toml"]);
        std::fs::remove_dir_all(&game).unwrap();
    }

    /// A list that cannot be changed refuses the mod, and no half of it is left.
    #[test]
    fn a_list_that_is_not_one_refuses_the_mod_and_nothing_is_left() {
        let game = game("badlist");
        let at = places_of(&game);
        std::fs::create_dir_all(at.own_list.parent().unwrap()).unwrap();
        std::fs::write(&at.own_list, "not a list\n").unwrap();
        let before = files_under(&game);
        let why = make(&request("night", true), &at, None).unwrap_err();
        assert!(
            why.contains("var/rc2k_own_mods.toml is not a list of mods"),
            "{why}"
        );
        assert_eq!(files_under(&game), before);
        assert!(!game.join("mods").join("night").exists());
        assert!(!game.join(SOURCES_FOLDER).exists());
        std::fs::remove_dir_all(&game).unwrap();
    }
}
