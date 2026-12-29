//! The first run: the program's folder holds no game data. A page asks for the folder or the
//! zip the data is in (picked on disk, dropped on the page, or named by `--game-data`); then
//! by what it holds the program goes on in it: an installed game's folder is the game's folder
//! as it is, the download / CD layout is the installer's source (`install::record`), and a
//! zip is unpacked into a folder of its own beside the program's data first. Not the web
//! build, whose page does this in the browser (`tools/web/`).

use rc2k_core::files::game_data::{self, Kind};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

/// What the first run did, line by line, for the page's share button: the program's log is
/// not begun yet.
static NOTES: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// A line of what the first run did: on the standard error, and kept for sharing.
fn note(line: &str) {
    eprintln!("rc2k: {line}");
    NOTES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(line.to_string());
}

/// The most names of a folder the record of a refused pick lists, per level, and the most
/// folders it says why of.
const LISTED_NAMES: usize = 20;

/// The names in `folder` and in the folders just inside it, for the record of a pick with no
/// game data: they show how what was picked is laid out.
fn note_contents(folder: &Path) {
    let names = |at: &Path| -> Vec<PathBuf> {
        match std::fs::read_dir(at) {
            Ok(list) => {
                let mut list: Vec<PathBuf> = list.flatten().map(|e| e.path()).collect();
                list.sort();
                list
            }
            Err(e) => {
                note(&format!("{} cannot be listed: {e}", at.display()));
                Vec::new()
            }
        }
    };
    let top = names(folder);
    note(&format!("{} holds {} names", folder.display(), top.len()));
    for path in top.iter().take(LISTED_NAMES) {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if path.is_dir() {
            let inside = names(path);
            let shown: Vec<String> = inside
                .iter()
                .take(LISTED_NAMES)
                .map(|p| {
                    p.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                })
                .collect();
            note(&format!(
                "  {name}/: {} ({} names)",
                shown.join(", "),
                inside.len()
            ));
        } else {
            note(&format!("  {name}"));
        }
    }
}

/// The first run's record as a file beside the game's folder, given to the share sheet; the
/// reason when it is not.
#[cfg(not(target_os = "ios"))]
fn share_notes() -> Result<(), String> {
    let path = staging_folder().join("first-run.log");
    let mut text = format!("rc2k {}: the first run\n", env!("CARGO_PKG_VERSION"));
    for line in NOTES.lock().unwrap_or_else(PoisonError::into_inner).iter() {
        text.push_str(line);
        text.push('\n');
    }
    std::fs::create_dir_all(staging_folder())
        .and_then(|()| std::fs::write(&path, text))
        .map_err(|e| format!("{}: the record cannot be written: {e}", path.display()))?;
    crate::platform::share_file(&path)
}

/// Whether `rel` (with `/`) exists under `base`, each name found without regard to case.
fn exists(base: &Path, rel: &str) -> bool {
    rel.split('/')
        .fold(base.to_path_buf(), |at, name| {
            crate::files::find_in(&at, name)
        })
        .exists()
}

fn kind_of(folder: &Path) -> Kind {
    let kind = game_data::classify(|rel| exists(folder, rel));
    // The phone has no installer: the game's files are played where they are, whatever
    // layout they came in.
    if cfg!(target_os = "android") && kind == Kind::Source {
        return Kind::Installed;
    }
    kind
}

/// Whether the folder the program runs in is an installed game's (or its files are read from a macOS
/// application, `install::mac_bundle`): where a mod can be made and checked.
pub(crate) fn game_is_here() -> bool {
    #[cfg(unix)]
    if crate::files::redirect::active() {
        return true;
    }
    kind_of(Path::new(".")) == Kind::Installed
}

/// What is said when a mod is to be made or checked in a folder that is not a game's.
pub(crate) const NOT_THE_GAMES_FOLDER: &str = "this folder is not an installed game's (no `files` and `var` here): run the program in the game's folder";

/// Where a zip is unpacked: the user's data folder, in a folder of its own.
fn staging_folder() -> PathBuf {
    // On Android the game's own folder (the program runs in it): the zip is unpacked there.
    #[cfg(target_os = "android")]
    if let Ok(here) = std::env::current_dir() {
        return here;
    }
    // iOS: inside the app's Documents folder, which is the only one the Files app shows.
    #[cfg(target_os = "ios")]
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home)
            .join("Documents")
            .join("rally-championship-source");
    }
    let base = crate::platform::os::data_home().unwrap_or_else(std::env::temp_dir);
    base.join("rally-championship-source")
}

/// How far the work on what was picked is, as the progress page shows it.
#[derive(Clone, Copy, Default)]
struct Progress {
    /// What is being done.
    stage: &'static str,
    /// The bytes done.
    done: u64,
    /// The bytes to do; 0 when not known.
    total: u64,
}

/// Where the work tells how far it is.
type Report<'a> = &'a mut dyn FnMut(Progress);

/// The zip at `path` unpacked into `into`: every safe name, stored or deflated.
fn unpack(path: &Path, into: &Path, report: Report) -> Result<(), String> {
    use std::io::{Read, Seek, SeekFrom};
    let name = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let mut file = std::fs::File::open(path).map_err(|e| name(&e))?;
    let length = file.metadata().map_err(|e| name(&e))?.len();
    let tail_from = length.saturating_sub(70_000);
    file.seek(SeekFrom::Start(tail_from))
        .map_err(|e| name(&e))?;
    let mut tail = Vec::new();
    file.read_to_end(&mut tail).map_err(|e| name(&e))?;
    let (offset, count) = game_data::directory_of(&tail).map_err(|e| name(&e))?;
    file.seek(SeekFrom::Start(offset)).map_err(|e| name(&e))?;
    let mut directory = Vec::new();
    file.by_ref()
        .take(length - offset)
        .read_to_end(&mut directory)
        .map_err(|e| name(&e))?;
    let entries = game_data::entries_of(&directory, count).map_err(|e| name(&e))?;
    let total: u64 = entries.iter().map(|e| e.size).sum();
    let mut done = 0u64;
    for entry in entries {
        report(Progress {
            stage: UNPACKING,
            done,
            total,
        });
        done += entry.size;
        let Some(parts) = game_data::safe_parts(&entry.name) else {
            continue;
        };
        let target = parts
            .iter()
            .fold(into.to_path_buf(), |p, part| p.join(part));
        if entry.name.ends_with('/') {
            std::fs::create_dir_all(&target).map_err(|e| name(&e))?;
            continue;
        }
        if entry.size > 1 << 30 {
            return Err(name(&"a file of the zip is over 1 GB"));
        }
        let mut local = [0u8; 30];
        file.seek(SeekFrom::Start(entry.header))
            .map_err(|e| name(&e))?;
        file.read_exact(&mut local).map_err(|e| name(&e))?;
        let start = game_data::data_start(&entry, &local).map_err(|e| name(&e))?;
        file.seek(SeekFrom::Start(start)).map_err(|e| name(&e))?;
        // A damaged directory can name more bytes than the zip holds: said, not asked of memory.
        if entry.packed > length.saturating_sub(start) {
            return Err(name(&format!(
                "{}: the zip ends before the file does",
                entry.name
            )));
        }
        let mut packed = vec![0u8; entry.packed as usize];
        file.read_exact(&mut packed).map_err(|e| name(&e))?;
        let data = match entry.method {
            0 => packed,
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(&packed, entry.size as usize)
                .map_err(|e| name(&format!("{}: {e:?}", entry.name)))?,
            m => {
                return Err(name(&format!(
                    "{}: compression {m} is not read",
                    entry.name
                )));
            }
        };
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| name(&e))?;
        }
        std::fs::write(&target, data).map_err(|e| name(&e))?;
    }
    report(Progress {
        stage: UNPACKING,
        done: total,
        total,
    });
    Ok(())
}

/// How many folders down from the picked one the game's folder is looked for.
const SEARCH_DEPTH: usize = 3;

/// `folder` and the folders within it down to `SEARCH_DEPTH`, level by level, each level in
/// name order: the nearest game folder is the one found.
fn folders_within(folder: &Path) -> Vec<PathBuf> {
    let mut found = vec![folder.to_path_buf()];
    let mut level = vec![folder.to_path_buf()];
    for _ in 0..SEARCH_DEPTH {
        let mut next = Vec::new();
        for at in &level {
            if let Ok(list) = std::fs::read_dir(at) {
                let mut inside: Vec<PathBuf> = list
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_dir())
                    .collect();
                inside.sort();
                next.extend(inside);
            }
        }
        found.extend(next.iter().cloned());
        level = next;
    }
    found
}

/// The folder the game goes on in for what was picked, with its kind; a zip is unpacked.
fn game_folder(picked: &Path, report: Report) -> Result<(PathBuf, Kind), String> {
    let folder = if picked.is_file() {
        let into = staging_folder();
        unpack(picked, &into, report)?;
        // The copy of a file the Android picker named is not kept: it is as big as the game.
        #[cfg(target_os = "android")]
        if picked.file_name().is_some_and(|n| n == "picked.zip") {
            let _ = std::fs::remove_file(picked);
        }
        into
    } else {
        picked.to_path_buf()
    };
    // The game's folder is the picked one, or a folder within it (a zip of the folder, or of a
    // folder that holds it).
    let candidates = folders_within(&folder);
    for c in &candidates {
        let kind = kind_of(c);
        if kind != Kind::Nothing {
            return Ok((c.clone(), kind));
        }
    }
    note_contents(&folder);
    // Why each folder looked in is not the game's (the first ones: the nearest).
    for c in candidates.iter().take(LISTED_NAMES) {
        let reach = match game_data::marker_reach(|rel| exists(c, rel)) {
            Some(part) => format!("has {part}, not the rest of {}", game_data::MARKER),
            None => "has no files folder".to_string(),
        };
        note(&format!("{}: {reach}", c.display()));
    }
    Err(format!(
        "{}: no game data here ({} is not in it, nor in a folder up to {SEARCH_DEPTH} down)",
        picked.display(),
        game_data::MARKER
    ))
}

/// Android plays the download / CD layout where it is, without the installer: the folders the
/// installer makes for the saves and the settings are made in the game's folder (the current
/// one) where they are not there yet, whatever the case of their names.
fn make_player_folders() -> Result<(), String> {
    if !cfg!(target_os = "android") {
        return Ok(());
    }
    for folder in rc2k_core::install::script::player_folders() {
        let at = crate::files::shared_host_path(&folder);
        if !at.is_dir() {
            std::fs::create_dir(&at)
                .map_err(|e| format!("{}: the folder cannot be made: {e}", at.display()))?;
        }
    }
    Ok(())
}

/// What the picker gave as a path: Android's picker names a `content://` address, copied to a
/// file beside the game's folder first (and the folders it cannot name are refused).
#[cfg_attr(
    not(target_os = "android"),
    allow(unused_variables, reason = "only Android's copy reports progress")
)]
fn local_copy(picked: &str, report: Report) -> Result<String, String> {
    #[cfg(target_os = "android")]
    if picked.starts_with("content://") {
        let to = staging_folder().join("picked.zip");
        let size = crate::platform::ffi::sdl::copy_content(picked, &to, &mut |done, total| {
            report(Progress {
                stage: COPYING,
                done,
                total,
            });
        })?;
        note(&format!(
            "the picked file ({size} bytes) is copied to {}",
            to.display()
        ));
        return Ok(to.to_string_lossy().into_owned());
    }
    Ok(picked.to_string())
}

/// A folder with no game data in the current folder is replaced by the one picked (the program
/// goes on there), or the program ends when none is picked.
pub(super) fn find_game_data(given: Option<&str>) {
    // Files that could not be brought out of a macOS application are read there
    // (`install::mac_bundle`).
    #[cfg(unix)]
    if crate::files::redirect::active() {
        return;
    }
    if !crate::platform::caps::FOLDERS {
        return;
    }
    // The game is in the current folder, or (Android) in a folder within it, unpacked there by
    // an earlier start.
    #[cfg(target_os = "android")]
    let inside = || {
        game_folder(Path::new("."), &mut |_| {})
            .ok()
            .map(|(folder, _)| folder)
    };
    #[cfg(not(target_os = "android"))]
    let inside = || None;
    let here = if kind_of(Path::new(".")) != Kind::Nothing {
        Some(PathBuf::from("."))
    } else {
        inside()
    };
    let mut message = String::new();
    if let Some(folder) = here {
        match enter(&folder) {
            Ok(()) => return,
            Err(why) => {
                note(&why);
                message = why;
            }
        }
    }
    let mut wish = given.map(str::to_string);
    #[cfg(target_os = "ios")]
    leave_note();
    #[cfg(target_os = "ios")]
    if wish.is_none() {
        wish = Some(ios_wish());
    }
    loop {
        let picked = match wish.take() {
            Some(p) => p,
            None => match page(&message) {
                Some(p) => {
                    note(&format!("picked: {p}"));
                    p
                }
                None => {
                    note("no game data in this folder, and none was picked.");
                    std::process::exit(1);
                }
            },
        };
        let entered = with_progress(move |report| {
            let picked = local_copy(&picked, report)?;
            game_folder(Path::new(&picked), report)
        })
        .and_then(|(folder, kind)| {
            note(&format!("the game's data ({kind:?}) is picked"));
            enter(&folder)
        });
        match entered {
            Ok(()) => return,
            Err(why) => {
                note(&why);
                if given.is_some() {
                    std::process::exit(1);
                }
                message = why;
            }
        }
    }
}

/// The program goes on in the game's `folder`: it becomes the current folder, with the folders
/// the saves and the settings need.
fn enter(folder: &Path) -> Result<(), String> {
    if folder != Path::new(".") {
        std::env::set_current_dir(folder)
            .map_err(|e| format!("{} cannot be entered: {e}", folder.display()))?;
        note(&format!("the game's data is in {}", folder.display()));
    }
    make_player_folders()
}

/// iOS: what to look at first in the Documents folder (the current one): a zip of the game
/// (the first, by name), else the folder itself and the folders just inside it. There is no
/// file dialog to pick from: the person copies the game there with the Files app or the
/// computer's file sharing.
#[cfg(target_os = "ios")]
fn ios_wish() -> String {
    let mut zips: Vec<PathBuf> = std::fs::read_dir(".")
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")))
        .collect();
    zips.sort();
    zips.first()
        .map_or_else(|| ".".to_string(), |z| z.to_string_lossy().into_owned())
}

/// iOS: says where the game's data goes (a message box: the page's file dialogs do not exist
/// here), then the program ends. The technical reason (`_reason`) is only in the log.
#[cfg(target_os = "ios")]
fn page(_reason: &str) -> Option<String> {
    if crate::platform::ffi::sdl::init_video() {
        crate::platform::ffi::sdl::show_error_box(
            c"Rally Championship",
            c"No game files were found.\n\n\
              1. Open the Files app, then On My iPhone, then Rally Championship.\n\
              2. Copy the game's folder, or a zip of it, into that folder.\n\
              3. Start this app again.\n\n\
              If the folder is not listed, open this app once more and look again.",
        );
    }
    None
}

/// iOS: a small note in the Documents folder (the current one), so the Files app lists the
/// app's folder (it shows only folders that hold something) and says what goes in it. The
/// game's own files are never touched, and a note already there is left alone.
#[cfg(target_os = "ios")]
fn leave_note() {
    let note = Path::new("Put the game here.txt");
    if note.exists() {
        return;
    }
    let text = "Copy the game's folder (or a zip of it) into this folder, then start \
                Rally Championship again.\n";
    if let Err(e) = std::fs::write(note, text) {
        eprintln!("rc2k: the note in the Documents folder: {e}");
    }
}

/// The progress page's names of the work.
#[cfg_attr(
    not(target_os = "android"),
    allow(dead_code, reason = "only Android copies a picked file first")
)]
const COPYING: &str = "Copying the zip";
const UNPACKING: &str = "Unpacking the zip";

/// How long the work runs before the progress page is shown: a folder picked is ready at once,
/// and no window flashes for it.
const PROGRESS_AFTER: std::time::Duration = std::time::Duration::from_millis(200);

/// `work` run on a thread of its own while a page shows how far it is (the copy of a picked file
/// and the unpacking of a zip take a while), so the program is not taken for stuck; its result.
/// Without a window (none can be made, or iOS, whose first run shows no page) it runs here.
fn with_progress<T: Send + 'static>(work: impl FnOnce(Report) -> T + Send + 'static) -> T {
    use std::sync::{Arc, Mutex, PoisonError};
    let state = Arc::new(Mutex::new(Progress::default()));
    let shared = Arc::clone(&state);
    let worker = std::thread::spawn(move || {
        work(&mut |progress| *shared.lock().unwrap_or_else(PoisonError::into_inner) = progress)
    });
    let started = std::time::Instant::now();
    while !worker.is_finished() && started.elapsed() < PROGRESS_AFTER {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    if !worker.is_finished() && !cfg!(target_os = "ios") {
        show_progress(&worker, &state);
    }
    worker
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

/// The progress page, drawn until `worker` ends (nothing when no window can be made).
fn show_progress<T>(worker: &std::thread::JoinHandle<T>, state: &std::sync::Mutex<Progress>) {
    use crate::platform::ffi::sdl;
    if !sdl::init_video() {
        return;
    }
    let Some(window) = sdl::create_window(c"Rally Championship", 960, 540) else {
        return;
    };
    let Some(renderer) = sdl::create_renderer(window) else {
        return;
    };
    let scale = page_scale(window);
    renderer.set_scale(scale);
    let started = std::time::Instant::now();
    let bar = [40.0, 140.0, 400.0, 16.0];
    while !worker.is_finished() {
        // Nothing is asked here: the events are taken so the system sees the program answer.
        while sdl::poll_event().is_some() {}
        let Progress { stage, done, total } = *state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let white = [240, 240, 240];
        renderer.clear([24, 28, 40]);
        renderer.text(white, 40.0, 30.0, "Rally Championship");
        // A dot that moves while the work goes on, even on one large file.
        let dots = ".".repeat(1 + (started.elapsed().as_millis() / 400 % 3) as usize);
        renderer.text(white, 40.0, 110.0, &format!("{stage}{dots}"));
        renderer.fill([50, 56, 72], bar);
        const MB: u64 = 1 << 20;
        if total > 0 {
            let part = (done.min(total) as f32 / total as f32) * bar[2];
            renderer.fill([60, 80, 140], [bar[0], bar[1], part, bar[3]]);
            renderer.text(
                white,
                40.0,
                166.0,
                &format!(
                    "{} of {} MB ({}%)",
                    done / MB,
                    total / MB,
                    done.min(total) * 100 / total
                ),
            );
        } else {
            renderer.text(white, 40.0, 166.0, &format!("{} MB", done / MB));
        }
        renderer.text(
            white,
            40.0,
            200.0,
            "Please wait: this takes a minute or so.",
        );
        renderer.present();
        std::thread::sleep(std::time::Duration::from_millis(33));
    }
    sdl::destroy(window, renderer);
}

/// The width of one letter of the pages' font, in the pages' units.
#[cfg(not(target_os = "ios"))]
const LETTER: i32 = 8;
/// The width the page's message is wrapped to: the page less its margins.
#[cfg(not(target_os = "ios"))]
const MESSAGE_WIDTH: i32 = 400;
/// The lines of the message the page has room for above its quit line.
#[cfg(not(target_os = "ios"))]
const MESSAGE_LINES: usize = 4;

/// The pages' scale: 480 by 270 units, as large as the window allows (2 pixels a unit on the
/// 960 x 540 window of a desktop).
fn page_scale(window: crate::platform::ffi::sdl::Window) -> f32 {
    window
        .pixel_size()
        .map_or(2.0, |(_, height)| (height as f32 / 270.0).max(1.0))
}

/// The page: where the game's data is. The path picked, dropped or None when it is closed.
#[cfg(not(target_os = "ios"))]
fn page(message: &str) -> Option<String> {
    use crate::platform::ffi::sdl;
    if !sdl::init_video() {
        return None;
    }
    let window = sdl::create_window(c"Rally Championship", 960, 540)?;
    let renderer = sdl::create_renderer(window)?;
    let scale = page_scale(window);
    renderer.set_scale(scale);
    // The buttons in the page's units.
    let folder = [40.0, 150.0, 190.0, 30.0];
    let zip = [250.0, 150.0, 190.0, 30.0];
    // Beside the quit line, where there is a share sheet.
    let share = [250.0, 242.0, 190.0, 22.0];
    let inside = |(x, y): (f32, f32), r: [f32; 4]| {
        let (x, y) = (x / scale, y / scale);
        x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3]
    };
    let mut shown = message.to_string();
    let mut answer = None;
    'page: loop {
        while let Some(event) = sdl::poll_event() {
            if event.is_quit() || event.is_escape_down() {
                break 'page;
            }
            if let Some(path) = event.dropped() {
                answer = Some(path);
                break 'page;
            }
            if let Some(at) = event.click() {
                if inside(at, folder) {
                    if cfg!(target_os = "android") {
                        shown = "Folders cannot be picked here: pick a zip.".to_string();
                    } else {
                        sdl::show_open_dialog(window, true);
                    }
                } else if inside(at, zip) {
                    sdl::show_open_dialog(window, false);
                } else if crate::platform::caps::SHARE_SHEET
                    && inside(at, share)
                    && let Err(why) = share_notes()
                {
                    note(&why);
                    shown = why;
                }
            }
        }
        if let Some(done) = sdl::dialog_answer() {
            match done {
                Some(path) => {
                    answer = Some(path);
                    break;
                }
                None => shown = "Nothing was picked.".to_string(),
            }
        }
        renderer.clear([24, 28, 40]);
        let white = [240, 240, 240];
        renderer.text(white, 40.0, 30.0, "Rally Championship");
        renderer.text(white, 40.0, 60.0, "This folder has no game data.");
        renderer.text(
            white,
            40.0,
            76.0,
            "Pick the game's folder (installed, or the",
        );
        renderer.text(white, 40.0, 88.0, "download / CD files) or a zip of it, or");
        renderer.text(
            white,
            40.0,
            100.0,
            "drop one on this window. Nothing is downloaded.",
        );
        for (rect, label) in [(folder, "Pick a folder"), (zip, "Pick a zip file")] {
            renderer.fill([60, 80, 140], rect);
            renderer.text(white, rect[0] + 12.0, rect[1] + 11.0, label);
        }
        if crate::platform::caps::SHARE_SHEET {
            renderer.fill([60, 80, 140], share);
            renderer.text(white, share[0] + 12.0, share[1] + 7.0, "Share the log");
        }
        // The message in full, wrapped to the page's width (the debug font's letters are
        // `LETTER` units wide), above the quit line.
        let lines = rc2k_core::fatal::wrap_lines(&shown, MESSAGE_WIDTH, &|s| {
            s.chars().count() as i32 * LETTER
        });
        for (row, line) in lines.iter().take(MESSAGE_LINES).enumerate() {
            renderer.text([255, 190, 120], 40.0, 196.0 + 12.0 * row as f32, line);
        }
        renderer.text(white, 40.0, 250.0, "Esc: quit");
        renderer.present();
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    sdl::destroy(window, renderer);
    answer
}
