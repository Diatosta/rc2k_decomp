//! Makes one of the languages of `lang.cfg` (number from 1) the language of the paths: the
//! language's directory is what `%` stands for in a path. Nothing if the number is above the
//! language count. Refuses number 0.

use crate::errors::BadInput;
use rc2k_core::install::config;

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
    crate::install::apply_config::apply_locale(&language.directory)
}
