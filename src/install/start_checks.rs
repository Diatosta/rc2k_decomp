//! The checks made once at start. `find_clio`: whether the Clio's car is among the game's files.
//! `check_at_start`: finds the game's data when the game is started from somewhere that is not an
//! installation. Nothing when the installer is running, `var\ral.zog` is there or on a phone (no
//! installer, no CD); otherwise the sound is switched off, and nothing more if
//! `files\d\gfx\jade.bun` is there. Else the first CD-ROM drive holding the game's files becomes
//! the current directory ("Update cannot find RC CD-ROM" and a fatal error if there is none).
//! Not the copy protection's CD check.

use crate::errors::{FatalError, Refused};
use crate::install::vars::fixed;
use crate::memory::session::Flag;

/// Whether the Clio's car is among the game's files: `files\b\obj0570.ro3` there sets the
/// has-Clio flag, which makes the front end offer the car; without it another car's looks stand for
/// the Clio of another player or a replay. Called once, at start.
pub fn find_clio(install: &crate::install::owner::Install) -> Result<(), Refused> {
    if crate::files::file_exists::file_exists(crate::install::store::CLIO_FILE)? {
        install.vars.has_clio.set(true);
    } else {
        crate::program_log::log(
            "cars: the game's files have no Clio: another player's is shown as a Megane",
        );
        crate::race::active_cars::no_clio();
    }
    Ok(())
}

/// `no_audio` is the sound's switch.
pub fn check_at_start(
    install: &crate::install::owner::Install,
    no_audio: &Flag,
) -> Result<(), Refused> {
    use crate::files::file_exists::file_exists;
    if install.flags.installing.get() || file_exists(fixed::RECORD_PATH)? {
        return Ok(());
    }
    // A phone has no installer and never runs from a CD: its game folder, copied in whole or in
    // part, is the installation, with its sound.
    if cfg!(phone) {
        return Ok(());
    }
    no_audio.set(true);
    let jade = &crate::gfx::texts::JADE[..crate::gfx::texts::JADE.len() - 1];
    if file_exists(jade)? {
        return Ok(());
    }
    let program = fixed::PROGRAM;

    // What an installation recorded here left in the installer's names stays for the run.
    crate::install::record::read_installed(install);
    for letter in b'a'..=b'z' {
        if crate::files::drive_type::drive_type(letter) != 5 {
            continue;
        }
        let root = [letter, b':', b'\\'];
        if !file_exists(&[&root[..], program].concat())?
            || !file_exists(&[&root[..], jade].concat())?
        {
            continue;
        }
        let entered =
            crate::files::directories::set_current_directory(&crate::files::host_path(&root));
        if entered.is_err() {
            continue;
        }
        install.vars.running_from_cd.set(true);
        return Ok(());
    }
    crate::logfile::write_line::log_text(b"Update cannot find RC CD-ROM", true, 1);
    Err(FatalError {
        code: 0x9000_2103,
        message: "Cannot find the RC CD-ROM\nPlease insert the RC CD-ROM into your CD-ROM drive and try again",
    }
    .into())
}
