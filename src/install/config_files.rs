//! The installation's files read and applied, and the record written: the record `var\ral.zog`
//! (a settings text with three keys, each taken if it is there: `cdrom` becomes base directory A,
//! `installation` the media mode, held to 0 .. 3, and `language` what `%` stands for in a path;
//! the two texts get a `\` after them unless they are empty or end in `\` or `/`; a text of 0xFE
//! bytes or more is refused) and the languages file `lang.cfg` (the keys `lang1` .. `lang9`,
//! each value `name:directory`; a value of 0x80 bytes or more is refused).

use crate::errors::BadInput;
use crate::install::install_error::InstallError;
use crate::install::installer::FULL_INSTALLATION;
use crate::install::vars::fixed;
use crate::settings::read_text::read_text;
use crate::strings::same_text::case_table;
use rc2k_core::install::config;
use std::sync::atomic::Ordering::Relaxed;

/// The record read and applied: base directory A, the locale directory and the media mode it
/// names are set. Nothing changes without the file.
pub fn load_record(system: &crate::system::owner::System, path: &[u8]) -> Result<(), BadInput> {
    let Some(text) = read_text(system, path)? else {
        return Ok(());
    };
    let record = config::read_record(&text, &case_table())?;
    for (directory, text) in [(0, &record.base), (1, &record.locale)] {
        if let Some(text) = text {
            crate::files::state::write_directory(directory, text, false, "an installer path")?;
        }
    }
    if let Some(mode) = record.mode {
        crate::files::state::MEDIA_MODE.store(mode, Relaxed);
    }
    Ok(())
}

/// The languages file read and applied: the usable languages found are kept, in order, and the
/// first is chosen. Nothing changes without the file.
pub fn load_languages(
    install: &'static crate::install::owner::Install,
    system: &crate::system::owner::System,
    path: &[u8],
) -> Result<(), BadInput> {
    let Some(text) = read_text(system, path)? else {
        return Ok(());
    };
    let languages = config::read_languages(&text, &case_table())?;
    install
        .names
        .set_languages(config::keep_languages(&languages.found));
    choose_language(install, 1)
}

/// Makes one of the languages of `lang.cfg` (number from 1) the language of the paths: the
/// language's directory is what `%` stands for in a path. Nothing if the number is above the
/// language count. Refuses number 0.
pub(super) fn choose_language(
    install: &'static crate::install::owner::Install,
    number: u32,
) -> Result<(), BadInput> {
    let Some(slot) = config::language_slot(number, install.names.language_count())? else {
        return Ok(());
    };
    let language = install
        .names
        .language(slot)
        .ok_or(BadInput("a language number without a language"))?;
    // The directory with its NUL.
    crate::files::state::write_directory(1, &language.directory, true, "the locale directory")
}

/// The installation record `var\ral.zog` written: a header, `cdrom=<folder installed from>`,
/// `language=<...>` only if the locale directory is set, and `installation=<media mode>`, each
/// line ended CR LF. `load_record` reads it back. The failure of the write, if it failed.
pub(super) fn write_record(
    install: &'static crate::install::owner::Install,
    strings: &'static crate::strings::owner::Strings,
) -> Result<(), InstallError> {
    let start = crate::memory::place::BytePlace::from(&strings.text.buffer.text);
    let locale = crate::files::state::directory_is_set(1)
        .then(|| crate::files::state::directory_text(1, "the locale directory"))
        .transpose()?;
    let text = rc2k_core::install::config::record_text(
        &crate::files::ansi_bytes(&install.paths.game_dir.text()),
        locale.as_deref(),
        FULL_INSTALLATION,
    );
    start.write(&text, "the install record's text")?;
    let path = fixed::RECORD_PATH;
    let written = crate::files::write_file::write_file_from(path, &text)?;
    if written.ok {
        return Ok(());
    }
    let reason = match written.bytes_written {
        None => "the file did not open".to_string(),
        Some(bytes) => format!(
            "{bytes} of {} bytes written, or it did not close",
            text.len()
        ),
    };
    Err(InstallError::Record {
        path: crate::files::ansi_text(path),
        reason,
    })
}
