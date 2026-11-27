//! The installation record `var\ral.zog` written: a header, `cdrom=<folder installed from>`,
//! `language=<...>` only if the locale directory is set, and `installation=<media mode>`, each line
//! ended CR LF. `install::read_record` reads it back.

use crate::install::install_error::InstallError;
use crate::install::installer::FULL_INSTALLATION;

/// The record written; the failure of the write, if it failed.
pub(super) fn write_record(
    install: &'static crate::install::owner::Install,
    strings: &'static crate::strings::owner::Strings,
) -> Result<(), InstallError> {
    let start = crate::memory::place::BytePlace::from(&strings.text.buffer.text);
    let locale = (crate::files::state::directory_byte(1) != 0)
        .then(|| crate::files::state::directory_text(1, "the locale directory"))
        .transpose()?;
    let text = rc2k_core::install::config::record_text(
        &crate::files::ansi_bytes(&install.paths.game_dir.text()),
        locale.as_deref(),
        FULL_INSTALLATION,
    );
    start.write(&text, "the install record's text")?;
    let path = install.texts.record_path.text();
    let written = crate::files::write_file::write_file_from(&path[..], &text)?;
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
        path: crate::files::ansi_text(&path),
        reason,
    })
}
