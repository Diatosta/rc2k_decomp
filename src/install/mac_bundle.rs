//! The macOS installation: the application (`Rally Championship.app`) holds the program alone, and
//! the game's folder (`files`, `var`, `savedata`, `mods`, logs) is the user's Application Support
//! folder. So a newer application is put over an older one like any other, and nothing of the
//! game is lost.
//!
//! The installer copies the bundle that holds the running program into `/Applications`, or
//! `~/Applications` when the user cannot write there; into the game's folder itself when the
//! player chose another one, as an application runs in the folder beside it when the game is
//! there. The copy is freed of the quarantine mark, registered with Launch Services (so Launchpad
//! lists it) and opened.
//!
//! Earlier versions put the game's `files` inside the application (`Contents/Resources/files`).
//! Such files, in the running bundle or in an installed one, are copied to Application Support at
//! the first start (`game_folder`).
//!
//! A program that does not run from a bundle (a bare binary) installs as the other systems do.
//! The paths, the copies and the command lines are tested on every system; the commands
//! themselves run on macOS only.

// The commands run on macOS only; the other Unix systems build the module for its tests.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use crate::install::record::InstallRecord;
use crate::install::tree_walk::{Kind, Links, Unreadable, walk};
use rc2k_core::install::destination::FILES_COMING;
use rc2k_core::install::state::InstallState;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The installed bundle's name.
const APP_NAME: &str = "Rally Championship.app";

/// The bundle that holds the program `exe` (`<name>.app/Contents/MacOS/<program>`).
pub fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let programs = exe.parent().filter(|p| p.ends_with("Contents/MacOS"))?;
    programs
        .parent()
        .and_then(Path::parent)
        .filter(|b| b.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")))
        .map(Path::to_path_buf)
}

/// Where earlier versions put the game's files inside a bundle.
fn files_in(bundle: &Path) -> PathBuf {
    bundle.join("Contents/Resources/files")
}

/// The user's Application Support folder for the game (the installer's first folder).
fn support_folder() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").filter(|h| !h.is_empty())?;
    Some(PathBuf::from(home).join("Library/Application Support/Rally Championship"))
}

/// The places the installed bundle may go, the first that can be written first.
fn destinations() -> Vec<PathBuf> {
    let mut places = vec![PathBuf::from("/Applications").join(APP_NAME)];
    if let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
        places.push(PathBuf::from(home).join("Applications").join(APP_NAME));
    }
    places
}

/// The folder `from` copied to `to` with its links and permissions.
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    let walked = walk(from, Links::Keep);
    if let Some(Unreadable { folder, reason }) = walked.unreadable.into_iter().next() {
        return Err(std::io::Error::new(
            reason.kind(),
            format!("{}: {reason}", folder.display()),
        ));
    }
    for node in walked.nodes {
        let target = to.join(&node.path);
        match node.kind {
            Kind::Folder => std::fs::create_dir_all(&target)?,
            Kind::File => {
                std::fs::copy(from.join(&node.path), &target)?;
            }
            #[cfg(unix)]
            Kind::Link(destination) => std::os::unix::fs::symlink(destination, &target)?,
            #[cfg(not(unix))]
            Kind::Link(_) => {}
        }
    }
    Ok(())
}

/// The application of an installation.
struct Installed {
    app: PathBuf,
    /// Whether `begin` put it there; else the program already ran from its place.
    copied: bool,
}

/// The application `begin` installed.
static INSTALLED: OnceLock<Installed> = OnceLock::new();

/// Starts the installation into the game's folder `game`: the running program's bundle copied to
/// the first place that takes it (nothing is copied when it runs from one of them already).
/// Nothing is done for a program that is not in a bundle: the install goes on as on the other
/// systems. The error is what failed.
pub fn begin(game: &Path) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let Some(own) = bundle_of(&exe) else {
        return Ok(());
    };
    // The application finds the game in Application Support, or beside itself.
    let places = if support_folder().is_some_and(|support| support == game) {
        destinations()
    } else {
        vec![game.join(APP_NAME)]
    };
    let installed = place_app(&own, &places)?;
    crate::program_log::log(&format!(
        "install: the application is {}{}",
        installed.app.display(),
        if installed.copied { "" } else { " already" }
    ));
    let _ = INSTALLED.set(installed);
    Ok(())
}

/// The bundle `own` put at the first of `places` that takes it, in place of one that is there;
/// left alone when it is at one of them. The error is why the last place did not take it.
fn place_app(own: &Path, places: &[PathBuf]) -> Result<Installed, String> {
    if let Some(app) = places.iter().find(|place| same_file(place, own)) {
        return Ok(Installed {
            app: app.clone(),
            copied: false,
        });
    }
    let mut why = String::new();
    for place in places {
        if let Some(folder) = place.parent()
            && std::fs::create_dir_all(folder).is_err()
        {
            continue;
        }
        let _ = std::fs::remove_dir_all(place);
        match copy_tree(own, place) {
            Ok(()) => {
                return Ok(Installed {
                    app: place.clone(),
                    copied: true,
                });
            }
            Err(e) => {
                why = format!("{}: {e}", place.display());
                crate::program_log::log(&format!("install: the bundle not copied: {why}"));
                let _ = std::fs::remove_dir_all(place);
            }
        }
    }
    Err(why)
}

/// Whether two paths are one file or folder, by whatever names they are reached.
fn same_file(one: &Path, other: &Path) -> bool {
    match (std::fs::canonicalize(one), std::fs::canonicalize(other)) {
        (Ok(one), Ok(other)) => one == other,
        _ => false,
    }
}

/// The commands that make the installed application ready, in order: for a copy, the quarantine
/// mark removed and the copy registered with Launch Services; then the application opened as a
/// new instance. The copy keeps the seal it came with: nothing in it is changed.
fn finishing_commands(app: &Installed) -> Vec<Vec<std::ffi::OsString>> {
    let a = app.app.as_os_str().to_os_string();
    let lsregister = "/System/Library/Frameworks/CoreServices.framework/Frameworks/\
                      LaunchServices.framework/Support/lsregister";
    let v = |parts: &[&str]| -> Vec<std::ffi::OsString> {
        let mut c: Vec<std::ffi::OsString> = parts.iter().map(Into::into).collect();
        c.push(a.clone());
        c
    };
    let mut commands = Vec::new();
    if app.copied {
        commands.push(v(&["/usr/bin/xattr", "-dr", "com.apple.quarantine"]));
        commands.push(v(&[lsregister, "-f"]));
    }
    commands.push(v(&["/usr/bin/open", "-n"]));
    commands
}

/// Finishes the installation `begin` made: runs `finishing_commands`. Whether the installed
/// application was opened (false too when there is none).
pub fn finish() -> bool {
    let Some(app) = INSTALLED.get() else {
        return false;
    };
    let mut opened = false;
    for command in finishing_commands(app) {
        let done = std::process::Command::new(&command[0])
            .args(&command[1..])
            .status();
        crate::program_log::log(&format!(
            "install: {:?}: {}",
            command,
            match &done {
                Ok(s) => s.to_string(),
                Err(e) => e.to_string(),
            }
        ));
        opened = done.is_ok_and(|s| s.success());
    }
    opened
}

/// The application `begin` copied removed again: the copy of the game's files was stopped.
pub fn abandon() {
    let Some(Installed { app, copied: true }) = INSTALLED.get() else {
        return;
    };
    let gone = std::fs::remove_dir_all(app);
    crate::program_log::log(&format!(
        "install: the application {} of an unfinished installation removed: {gone:?}",
        app.display()
    ));
}

/// Whether an installation was begun (the bundle is installed).
pub fn installing() -> bool {
    INSTALLED.get().is_some()
}

/// The installed application removed (the uninstaller's): the running one when the installer puts
/// applications where it is, or when it ran in the folder beside it; else those the installer may
/// have made.
pub fn remove() {
    let places = destinations();
    let own = std::env::current_exe().ok().and_then(|e| bundle_of(&e));
    let own = own.filter(|b| RUNS_BESIDE.get().is_some() || places.contains(b));
    for place in own
        .map_or(places, |b| vec![b])
        .iter()
        .filter(|p| p.exists())
    {
        let gone = std::fs::remove_dir_all(place);
        crate::program_log::log(&format!(
            "install: the application {} removed: {gone:?}",
            place.display()
        ));
    }
}

/// Set when the program runs in the folder beside its bundle, not in Application Support.
static RUNS_BESIDE: OnceLock<()> = OnceLock::new();

/// The game's folder a bundle runs in.
#[derive(Debug, PartialEq, Eq)]
struct GameFolder {
    folder: PathBuf,
    /// Where the game's `files` are when they are not in `folder`: still in an application, as
    /// they could not be copied out of it.
    files: Option<PathBuf>,
    /// What was done, for the log (which is not begun yet).
    note: Option<String>,
}

/// Whether `folder` holds an installed game: the game's files and a record of an installation
/// that was finished.
fn is_installed(folder: &Path) -> bool {
    folder.join("files").is_dir()
        && InstallRecord::load(&folder.join("var/install.cfg"))
            .is_some_and(|r| InstallState::from_record(r.status) == InstallState::Installed)
}

/// The game's files copied out of an application (`from`) into `support`, which is then an
/// installed game's folder. The files come under another name first, so that a copy cut off is
/// not taken for the game's; the application is left as it is.
fn bring_out(from: &Path, support: &Path) -> std::io::Result<()> {
    let coming = support.join(FILES_COMING);
    let files = support.join("files");
    let clear = |folder: &Path| match std::fs::remove_dir_all(folder) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    };
    clear(&coming)?;
    if let Err(e) = copy_tree(from, &coming) {
        let _ = clear(&coming);
        return Err(e);
    }
    clear(&files)?;
    std::fs::rename(&coming, &files)?;
    let var = support.join("var");
    std::fs::create_dir_all(&var)?;
    InstallRecord {
        status: InstallState::Installed.record_status(),
    }
    .save(&var.join("install.cfg"))
}

/// The game's folder for the bundle `own`, the first of these:
/// - Application Support (`support`), when the game is installed there or the bundle holds the
///   game's files, which are then copied there;
/// - the folder that holds the bundle, when the game's `files` are in it (a game kept in one
///   folder, or the CD's files to install from). It comes before a game in Application Support
///   unless the bundle holds files of its own;
/// - Application Support, with the files of an application in one of `places`;
/// - the folder that holds the bundle: there is no game yet.
fn game_folder(own: &Path, support: Option<&Path>, places: &[PathBuf]) -> Option<GameFolder> {
    let beside = |folder: &Path| GameFolder {
        folder: folder.to_path_buf(),
        files: None,
        note: None,
    };
    let own_files = Some(files_in(own)).filter(|f| f.is_dir());
    let parent = own.parent();
    if own_files.is_none()
        && let Some(parent) = parent
        && crate::files::find_in(parent, "files").is_dir()
    {
        return Some(beside(parent));
    }
    let Some(support) = support else {
        return parent.map(beside);
    };
    if is_installed(support) {
        return Some(beside(support));
    }
    let held = own_files.or_else(|| places.iter().map(|p| files_in(p)).find(|f| f.is_dir()));
    let Some(held) = held else {
        return parent.map(beside);
    };
    let (files, note) = match bring_out(&held, support) {
        Ok(()) => (
            None,
            format!(
                "the game's files copied from {} to {}",
                held.display(),
                support.display()
            ),
        ),
        Err(e) => {
            let note = format!(
                "the game's files stay in {}: they could not be copied to {}: {e}",
                held.display(),
                support.display()
            );
            (Some(held), note)
        }
    };
    Some(GameFolder {
        folder: support.to_path_buf(),
        files,
        note: Some(note),
    })
}

/// Where a program started from a bundle runs, for the log.
#[cfg(target_os = "macos")]
pub struct Entered {
    pub folder: PathBuf,
    /// What was done with the game's files, if anything.
    pub note: Option<String>,
}

/// On macOS a program started from its `.app` bundle (from Finder, or `open`) runs in `/`: the
/// game's folder (`game_folder`) is made current. None for a program outside a bundle (started
/// where it is to run); the error when the folder cannot be made current.
#[cfg(target_os = "macos")]
pub fn enter_folder() -> std::io::Result<Option<Entered>> {
    let exe = std::env::current_exe()?;
    let Some(own) = bundle_of(&exe) else {
        return Ok(None);
    };
    let support = support_folder();
    let Some(game) = game_folder(&own, support.as_deref(), &destinations()) else {
        return Ok(None);
    };
    if support.as_deref() == Some(&*game.folder) {
        std::fs::create_dir_all(&game.folder)?;
    } else {
        let _ = RUNS_BESIDE.set(());
    }
    std::env::set_current_dir(&game.folder)?;
    if let Some(files) = &game.files {
        crate::files::redirect::add("files", &files.to_string_lossy());
    }
    Ok(Some(Entered {
        folder: game.folder,
        note: game.note,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundle_of_a_program() {
        let exe = Path::new("/Users/me/Downloads/Rally Championship.app/Contents/MacOS/rc2k");
        assert_eq!(
            bundle_of(exe).as_deref(),
            Some(Path::new("/Users/me/Downloads/Rally Championship.app"))
        );
        assert_eq!(bundle_of(Path::new("/opt/rally/rc2k")), None);
        assert_eq!(bundle_of(Path::new("/x/Contents/MacOS/rc2k")), None);
        assert_eq!(
            files_in(Path::new("/Applications/Rally Championship.app")),
            Path::new("/Applications/Rally Championship.app/Contents/Resources/files")
        );
    }

    #[test]
    fn the_finishing_commands_end_with_the_application() {
        let app = PathBuf::from("/Applications/Rally Championship.app");
        let programs = |copied| -> Vec<std::ffi::OsString> {
            let installed = Installed {
                app: app.clone(),
                copied,
            };
            let commands = finishing_commands(&installed);
            assert!(
                commands
                    .iter()
                    .all(|c| c.last().unwrap() == app.as_os_str())
            );
            commands.into_iter().map(|c| c[0].clone()).collect()
        };
        let copied = programs(true);
        assert_eq!(copied.len(), 3);
        assert_eq!(copied[0], "/usr/bin/xattr");
        assert_eq!(copied[2], "/usr/bin/open");
        // One that was there already is only opened.
        assert_eq!(programs(false), ["/usr/bin/open"]);
    }

    #[test]
    fn a_bundle_is_copied_whole() {
        let base = std::env::temp_dir().join(format!("rc2k_bundle_{}", std::process::id()));
        let from = base.join("A.app");
        std::fs::create_dir_all(from.join("Contents/MacOS")).unwrap();
        std::fs::write(from.join("Contents/MacOS/rc2k"), b"x").unwrap();
        std::os::unix::fs::symlink("MacOS", from.join("Contents/link")).unwrap();
        let to = base.join("B.app");
        copy_tree(&from, &to).unwrap();
        assert_eq!(std::fs::read(to.join("Contents/MacOS/rc2k")).unwrap(), b"x");
        assert_eq!(
            std::fs::read_link(to.join("Contents/link")).unwrap(),
            Path::new("MacOS")
        );
        std::fs::remove_dir_all(base).unwrap();
    }

    /// An empty folder of the test `name`'s own, gone at its end.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let at = std::env::temp_dir().join(format!("rc2k_mac_{name}_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&at);
            std::fs::create_dir_all(&at).unwrap();
            Scratch(std::fs::canonicalize(at).unwrap())
        }

        fn file(&self, path: &str, text: &str) {
            let at = self.0.join(path);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, text).unwrap();
        }

        fn read(&self, path: &str) -> Option<String> {
            std::fs::read_to_string(self.0.join(path)).ok()
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const INNER: &str = "Contents/Resources/files/d/gfx/jade.bun";

    /// `game_folder` for the bundle `own`, with "Support" and an "Applications" in the test's folder.
    fn found(at: &Scratch, own: &str) -> GameFolder {
        let places = [at.0.join("Applications/Rally Championship.app")];
        game_folder(&at.0.join(own), Some(&at.0.join("Support")), &places).unwrap()
    }

    #[test]
    fn an_older_applications_files_are_brought_out_once() {
        // The new application opened from Downloads while the old one is installed; then the old
        // one's own bundle with a new program inside.
        for (name, own) in [
            ("beside", "Downloads/New.app"),
            ("inside", "Applications/Rally Championship.app"),
        ] {
            let at = Scratch::new(name);
            at.file(
                &format!("Applications/Rally Championship.app/{INNER}"),
                "jade",
            );
            at.file("Support/savedata/one", "saved");
            at.file("Support/var/install.cfg", "status=1\n");
            // A copy that was cut off is begun again.
            at.file("Support/files.part/old", "old");
            let game = found(&at, own);
            assert_eq!((&game.folder, &game.files), (&at.0.join("Support"), &None));
            assert!(game.note.is_some());
            assert_eq!(at.read("Support/files/d/gfx/jade.bun").unwrap(), "jade");
            assert_eq!(at.read("Support/savedata/one").unwrap(), "saved");
            assert!(!at.0.join("Support/files.part").exists());
            assert!(!at.0.join("Support/files/old").exists());
            assert!(is_installed(&at.0.join("Support")));
            // Afterwards the application may be replaced or removed.
            std::fs::remove_dir_all(at.0.join("Applications")).unwrap();
            let game = found(&at, own);
            assert_eq!((game.folder, game.note), (at.0.join("Support"), None));
        }
    }

    #[test]
    fn files_that_cannot_be_brought_out_are_read_where_they_are() {
        let at = Scratch::new("stay");
        at.file(
            &format!("Applications/Rally Championship.app/{INNER}"),
            "jade",
        );
        // No folder can be made in a file.
        at.file("Support", "");
        let game = found(&at, "Downloads/New.app");
        let inner =
            at.0.join("Applications/Rally Championship.app/Contents/Resources/files");
        assert_eq!(game.files, Some(inner));
        assert_eq!(game.folder, at.0.join("Support"));
    }

    #[test]
    fn an_unfinished_installation_is_no_game() {
        let at = Scratch::new("unfinished");
        at.file("Support/files/d/half", "");
        at.file("Support/var/install.cfg", "status=128\n");
        assert_eq!(
            found(&at, "Downloads/New.app").folder,
            at.0.join("Downloads")
        );
        // Its folder is replaced by an older application's whole one.
        at.file(
            &format!("Applications/Rally Championship.app/{INNER}"),
            "jade",
        );
        assert_eq!(found(&at, "Downloads/New.app").folder, at.0.join("Support"));
        assert!(!at.0.join("Support/files/d/half").exists());
    }

    #[test]
    fn a_bundle_beside_the_games_files_runs_there() {
        let at = Scratch::new("portable");
        at.file("Support/files/d/x", "");
        at.file("Support/var/install.cfg", "status=1\n");
        at.file("Games/Rally/Files/d/x", "");
        let game = found(&at, "Games/Rally/Rally Championship.app");
        assert_eq!((game.folder, game.note), (at.0.join("Games/Rally"), None));
    }

    #[test]
    fn an_application_in_its_place_is_not_copied_over_itself() {
        let at = Scratch::new("place");
        at.file(
            "Applications/Rally Championship.app/Contents/MacOS/rc2k",
            "new",
        );
        let place = at.0.join("Applications/Rally Championship.app");
        let places = [at.0.join("Elsewhere/Rally Championship.app"), place.clone()];
        let there = place_app(&place, &places).unwrap();
        assert_eq!((&there.app, there.copied), (&place, false));
        assert_eq!(
            at.read("Applications/Rally Championship.app/Contents/MacOS/rc2k"),
            Some("new".into())
        );
        // From elsewhere it takes the place of the one that is there.
        at.file("Downloads/A.app/Contents/MacOS/rc2k", "newer");
        let put = place_app(&at.0.join("Downloads/A.app"), &places[1..]).unwrap();
        assert!(put.copied);
        assert_eq!(
            at.read("Applications/Rally Championship.app/Contents/MacOS/rc2k"),
            Some("newer".into())
        );
    }
}
