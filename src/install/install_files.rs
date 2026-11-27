//! The install itself, the action of a list item: the source is scanned to count the files and the
//! room needed, the destination checked (bad name, room, folders made, source a CD), then the
//! folders made and the files copied one by one with a frame after each and Escape watched, the
//! record written, the readme and manual copied if a language is set, and finally the status set to
//! installed and the shortcuts asked for. How it ended is returned
//! (`flow::Copied`): a folder that cannot be used, too little room, or the copy stopped with its
//! error / cancel message shown. Always the full installation.

use crate::clock::sleep::sleep;
use crate::errors::Refused;
use crate::gfx::with_locked_surface::draw_locked;
use crate::input::take_key::take_key;
use crate::install::folders::{normalise, set_cd};
use crate::install::install_error::InstallError;
use crate::install::install_frames::Progress;
use crate::install::installer::{copy_file, run_frame};
use crate::install::name_tables::{count, joined_name};
use crate::install::vars::{InstallPath, StringRecord, fixed};
use crate::shell::frame::{pump_messages_now, show_frame_now};
use crate::system::pause::{hold, pause};
use rc2k_core::input::scan_codes::ESCAPE;
use rc2k_core::install::flow::Copied;
use rc2k_core::install::state::InstallState;

/// The cancel message's place below the error message's: the two are drawn as one list for an
/// error, the cancel message alone, raised, for a cancel.
const CANCEL_MESSAGE_Y: i32 = -0x32;

/// The bar is drawn after this much copying since the last frame ended (about 15 frames a
/// second): a frame per file (about 3,000 files) waits for the display's refresh each time,
/// which costs far more than the copying.
const FRAME_GAP: std::time::Duration = std::time::Duration::from_millis(66);

/// Whether file `index` of the CD's list is not installed: the CD's `ral.exe` (the 1999 program,
/// which this one replaces), and on macOS every file outside the CD's folders (the readmes and the
/// manual), the application holding only the game's files.
fn left_out(install: &'static crate::install::owner::Install, index: u32) -> Result<bool, Refused> {
    let mut name = Vec::new();
    crate::install::name_tables::push_name(&install.files, index, &mut name)?;
    let top_level = !name.iter().any(|&c| c == b'\\' || c == b'/');
    Ok(top_level && (name.eq_ignore_ascii_case(b"ral.exe") || cfg!(target_os = "macos")))
}

/// The error message's two records: its own and the cancel message's that follows it in the
/// pages.
fn error_messages(install: &'static crate::install::owner::Install) -> [&'static StringRecord; 2] {
    [&install.pages.msg_error[0], &install.pages.msg_cancel[0]]
}

/// The error (both records, y 0) or cancel (the cancel record, y `CANCEL_MESSAGE_Y`) message
/// shown, then a wait for a key: the copy is stopped.
fn message(
    o: crate::owners::Owners<'static>,
    table: &[&StringRecord],
    y: i32,
) -> Result<Copied, Refused> {
    let (system, gfx, input) = (o.system, o.gfx, o.input);
    crate::shell::events::hold_quit(system, false);
    run_frame(o, None)?;
    if draw_locked(gfx, system, || {
        crate::install::draw_string_list::draw_string_list(o.string_owners(), table, 0, y, gfx)?;
        Ok(())
    })?
    .is_some()
    {
        show_frame_now(o);
    }
    hold(o, 500);
    take_key(input);
    loop {
        if take_key(input) != 0 {
            break;
        }
        sleep(1);
        pump_messages_now(o);
        if system.session.flags.quitting.is_set() {
            break;
        }
    }
    Ok(Copied::Stopped)
}

/// How the copying of the folders and the files ended.
enum Copying {
    /// Everything listed is where it goes.
    Finished,
    /// Escape was pressed.
    Cancelled,
}

/// The folders made and the files copied, a frame after each file (and Escape watched).
fn copy_tree(
    install: &'static crate::install::owner::Install,
    o: crate::owners::Owners<'static>,
) -> Result<Copying, InstallError> {
    // On macOS the program's own bundle is installed, the game's files going inside it.
    #[cfg(target_os = "macos")]
    {
        let support = crate::files::host_path_text(&install.paths.installed.text());
        crate::install::mac_bundle::begin(&support)
            .map_err(|reason| InstallError::Application { reason })?;
    }
    let installed = install.paths.installed.text();
    let folder_count = count(&install.folders)?;
    for n in 0..folder_count {
        crate::install::make_folders::make_folders(&joined_name(&installed, &install.folders, n)?)?;
    }
    // With no folder listed the folder the game is installed from is not entered.
    if folder_count != 0 {
        set_cd(&install.paths.game_dir.text());
    }
    let game_dir = install.paths.game_dir.text();
    let file_count = count(&install.files)?;
    let mut copied = 0;
    let mut last_frame: Option<std::time::Instant> = None;
    for n in 0..file_count {
        let from = joined_name(&game_dir, &install.files, n)?;
        let to = joined_name(&installed, &install.files, n)?;
        if !left_out(install, n)? {
            copied += 1;
            copy_file(&from, &to)?;
        }
        let last_file = n.wrapping_add(1) == file_count;
        if last_frame.is_none_or(|at| at.elapsed() >= FRAME_GAP) || last_file {
            let progress = Progress {
                copied,
                to_copy: file_count,
            };
            if run_frame(
                o,
                Some(&|| crate::install::install_frames::progress_frame(o, progress)),
            )? {
                run_frame(
                    o,
                    Some(&|| crate::install::install_frames::copying_frame(o)),
                )?;
            }
            last_frame = Some(std::time::Instant::now());
        } else {
            // The window's events and keys still go on between frames.
            run_frame(o, None)?;
        }
        if take_key(o.input) == ESCAPE {
            return Ok(Copying::Cancelled);
        }
    }
    Ok(Copying::Finished)
}

/// The readme and the manual copied beside the game, in the language's folders; a failed copy is
/// only logged.
fn copy_readme_and_manual(install: &'static crate::install::owner::Install) -> Result<(), Refused> {
    for full in [fixed::README, fixed::MANUAL] {
        let full = crate::files::ansi_text(full);
        let from = InstallPath::fitted(format!("{}{full}", install.paths.game_dir.text()))?;
        if let Err(error) = copy_file(&from, &full[fixed::README_FOLDERS..]) {
            error.log_or_refuse()?;
        }
    }
    Ok(())
}

pub(super) fn install_files(
    install: &'static crate::install::owner::Install,
    o: crate::owners::Owners<'static>,
) -> Result<Copied, Refused> {
    use crate::install as i;
    crate::install::installer::set_full_installation();
    install.names.status.set(InstallState::Working);
    i::record::write_installed(install);
    if let Some(game_dir) = normalise(&install.paths.game_dir.text())? {
        install.paths.game_dir.set(&game_dir)?;
    }
    i::run_script::run_script(install, rc2k_core::install::script::INSTALL)?;
    // The folder cannot be used: the folder page says so.
    let Some(into) = normalise(&install.paths.typed.text())? else {
        return Ok(Copied::BadFolder);
    };
    install.paths.installed.set(&into)?;
    if i::folders::has_bad_name(&install.paths.installed.text()) {
        return Ok(Copied::BadFolder);
    }
    // The room where it goes, by the system's rules (`install::folders`).
    let folder = install.paths.installed.text();
    match <i::folders::Native as i::folders::Folders>::room(&folder, o.system) {
        i::folders::Room::Unreadable => return Ok(Copied::BadFolder),
        i::folders::Room::Kb(free)
            if free < fixed::ROOM_NEEDED_KB && !install.flags.ignore_room.get() =>
        {
            return Ok(Copied::NoRoom);
        }
        _ => {}
    }
    if let Err(error) = i::make_folders::make_folders(&install.paths.installed.text()) {
        error.log_or_refuse()?;
        return Ok(Copied::BadFolder);
    }
    // A close during the copy waits for its end (the progress still shown).
    crate::shell::events::hold_quit(o.system, true);
    run_frame(
        o,
        Some(&|| crate::install::install_frames::copying_frame(o)),
    )?;
    // A failed folder or copy is the error message.
    match copy_tree(install, o) {
        Ok(Copying::Finished) => {}
        Ok(Copying::Cancelled) => {
            return message(o, &install.pages.msg_cancel.each_ref(), CANCEL_MESSAGE_Y);
        }
        Err(error) => {
            error.log_or_refuse()?;
            return message(o, &error_messages(install), 0);
        }
    }
    // The change of folder's result is not looked at; a failed record write is the error
    // message.
    set_cd(&install.paths.installed.text());
    if let Err(error) = i::config_files::write_record(install, o.strings) {
        error.log_or_refuse()?;
        return message(o, &error_messages(install), 0);
    }
    // On macOS only the game's files go into the application.
    if crate::files::state::directory_byte(1) != 0 && !cfg!(target_os = "macos") {
        copy_readme_and_manual(install)?;
    }
    crate::shell::events::hold_quit(o.system, false);
    pause(o, 1000);
    install.names.status.set(InstallState::Installed);
    // The installed folder is the install source from now on.
    install.names.source.set(&install.paths.installed.text())?;
    i::record::write_installed(install);
    install.run.add_items.set(true);
    install.flags.installing.set(true);
    Ok(Copied::Installed)
}
