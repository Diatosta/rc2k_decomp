//! Applies what the installation's config readers return: the record's directories and media
//! mode, the edition, the language list and the language's directory.

use crate::errors::BadInput;
use crate::install::choose_language::choose_language;
use rc2k_core::install::config;

/// Sets base directory A, the locale directory and the media mode the record names.
pub(super) fn apply_record(record: &config::Record) -> Result<(), BadInput> {
    for (directory, text) in [(0, &record.base), (1, &record.locale)] {
        if let Some(text) = text {
            crate::files::state::write_directory(directory, text, false, "an installer path")?;
        }
    }
    if let Some(mode) = record.mode {
        crate::files::state::MEDIA_MODE.set(mode);
    }
    Ok(())
}

/// Keeps the usable languages found, in order, and chooses the first.
pub(super) fn apply_languages(
    install: &'static crate::install::owner::Install,
    languages: &config::Languages,
) -> Result<(), BadInput> {
    install
        .names
        .set_languages(config::keep_languages(&languages.found));
    choose_language(install, 1)
}

/// Makes `directory` (with its NUL) what `%` stands for in a path.
pub(super) fn apply_locale(directory: &[u8]) -> Result<(), BadInput> {
    crate::files::state::write_directory(1, directory, true, "the locale directory")
}
