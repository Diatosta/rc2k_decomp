//! Finds the game's data when the game is started from somewhere that is not an installation.
//! Nothing when the installer is running, `var\ral.zog` is there or on a phone (no installer, no
//! CD); otherwise the sound is switched off, and nothing more if `files\d\gfx\jade.bun` is
//! there. Else the first CD-ROM drive holding the game's files becomes the current directory
//! ("Update cannot find RC CD-ROM" and a fatal error if there is none). Not the copy
//! protection's CD check. Called once, by `start`.

use crate::errors::{BadInput, FatalError, Refused};
use crate::install::outside::Outside;
use crate::install::runs_from_source::{scratch_put, scratch_text};
use crate::memory::session::Dword;

/// `no_audio` is the sound's switch.
pub fn check_at_start(
    install: &crate::install::owner::Install,
    outside: &mut dyn Outside,
    no_audio: &Dword,
) -> Result<(), Refused> {
    let record = install.texts.record_path.text();
    if install.flags.installing.get() || outside.file_exists(&record)? {
        return Ok(());
    }
    // A phone has no installer and never runs from a CD: its game folder, copied in whole or in
    // part, is the installation, with its sound.
    if cfg!(phone) {
        return Ok(());
    }
    no_audio.set(1);
    let jade = &crate::gfx::texts::JADE[..crate::gfx::texts::JADE.len() - 1];
    if outside.file_exists(jade)? {
        return Ok(());
    }
    // `text` and its NUL into the path buffer at `at`.
    let put = |at: usize, text: &[u8]| -> Result<(), BadInput> {
        scratch_put(at, &[text, &[0]].concat())
    };
    let program = crate::install::vars::fixed::PROGRAM;

    // What an installation recorded here left in the installer's names stays for the run.
    outside.read_installed();
    for letter in b'a'..=b'z' {
        if outside.drive_type(letter) != 5 {
            continue;
        }
        put(0, &[letter, b':', b'\\'])?;
        put(3, program)?;
        if !outside.file_exists(&scratch_text()?)? {
            continue;
        }
        put(3, jade)?;
        if !outside.file_exists(&scratch_text()?)? {
            continue;
        }
        put(3, b"")?;
        if !outside.set_directory(&scratch_text()?) {
            continue;
        }
        install.vars.running_from_cd.set(true);
        return Ok(());
    }
    outside.log(b"Update cannot find RC CD-ROM");
    Err(FatalError {
        code: 0x9000_2103,
        message: "Cannot find the RC CD-ROM\nPlease insert the RC CD-ROM into your CD-ROM drive and try again",
    }
    .into())
}
