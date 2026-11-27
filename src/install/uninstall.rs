//! The installation removed. Only when installed with a source: the status is marked busy and
//! written; a "removing" frame is shown; the source is made current and the install script run to
//! rebuild the file and folder lists; each listed file is deleted and each folder removed in
//! reverse; the parent is entered and the install folder removed; after a second the status and
//! source are cleared and written again, the DirectPlay key removed, the Start menu removal asked
//! and the installing flag cleared.
//!
//! "Remove all" (a decided difference: removing only what the script lists would leave the
//! files the game made, and so the folder): with every folder chosen (`script_mark` not 5) the
//! installation's folder goes whole once the listed files are gone; on Windows what is still in
//! use goes after the program ends (`os::remove_folder_after_exit`). Only a folder that holds an
//! installation's record (`var\install.cfg`) and is neither a root nor the home folder.

use crate::errors::Refused;
use crate::install::installer::{
    copy_picture, delete_file, draw_locked, normalise, pause, remove_dir, run_frame, set_cd, show,
};
use crate::install::name_tables::{count, joined_name};
use rc2k_core::install::state::InstallState;

fn whole_folder(install: &crate::install::owner::Install) -> Option<std::path::PathBuf> {
    if install.names.keep_saves.get() {
        return None;
    }
    let text = install.paths.installed.text();
    let mut record = text.clone();
    if !record.ends_with('\\') {
        record.push('\\');
    }
    record.push_str(crate::install::record::FILE);
    let folder = std::path::absolute(crate::files::host_path_text(&text)).ok()?;
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .and_then(|h| std::path::absolute(h).ok());
    let kept = folder.parent().is_none()
        || home.is_some_and(|h| h == folder)
        || !crate::files::host_path_text(&record).is_file();
    if kept {
        crate::program_log::log(&format!(
            "install: \"{}\" is not removed whole (not an installation's folder)",
            folder.display()
        ));
        return None;
    }
    Some(folder)
}

/// What is left of `folder` removed (now, and on Windows what is in use after the end).
fn remove_whole(folder: &std::path::Path) {
    let now = match std::fs::remove_dir_all(folder) {
        Ok(()) => "removed".to_string(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "already gone".to_string(),
        Err(e) => format!("not all removed ({e})"),
    };
    #[cfg(windows)]
    let now = if folder.exists() {
        let later = crate::platform::os::remove_folder_after_exit(folder);
        format!(
            "{now}; the rest after the end: {}",
            if later { "asked" } else { "not asked" }
        )
    } else {
        now
    };
    crate::program_log::log(&format!("install: \"{}\": {now}", folder.display()));
}

pub fn uninstall(
    install: &'static crate::install::owner::Install,
    o: crate::owners::Owners<'static>,
) -> Result<(), Refused> {
    let (system, gfx) = (o.system, o.gfx);
    use crate::install as i;
    if !install.names.status.get().is_recorded() || install.names.source.is_empty() {
        return Ok(());
    }
    install.names.status.set(InstallState::Working);
    i::record::write_installed(install);
    // the "removing" frame
    run_frame(o, None)?;
    if draw_locked(gfx, system, || {
        copy_picture(gfx, system)?;
        i::draw_string_list::draw_string_list(
            o.string_owners(),
            &install.pages.remove_strings.each_ref(),
            0,
            0,
            gfx,
        )?;
        Ok(())
    })?
    .is_some()
    {
        show(o);
    }
    if let Some(installed) = normalise(&install.names.source.text())? {
        install.paths.installed.set(&installed)?;
    }
    let whole = whole_folder(install);
    set_cd(&install.paths.installed.text());
    i::run_script::run_script(install, &install.names.uninstall_script())?;
    // Each listed file deleted, then each listed folder removed, the last first. The results
    // are not looked at.
    let installed = install.paths.installed.text();
    for n in 0..count(&install.files)? {
        delete_file(&joined_name(&installed, &install.files, n)?);
    }
    for n in (0..count(&install.folders)?).rev() {
        remove_dir(&joined_name(&installed, &install.folders, n)?);
    }
    set_cd(&crate::files::ansi_text(&install.texts.dotdot.text()));
    remove_dir(&install.paths.installed.text());
    if let Some(folder) = whole {
        remove_whole(&folder);
    }
    pause(o, 1000);
    install.names.status.set(InstallState::None);
    install.names.source.set("")?;
    i::record::write_installed(install);
    install.run.remove_items.set(true);
    install.flags.installing.set(false);
    Ok(())
}
