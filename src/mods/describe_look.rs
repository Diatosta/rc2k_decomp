//! `--describe-look`: a look printed as the settings of a section (`[section.settings]` of a
//! `sections.toml`), for a mod maker who wants to start from a look there is and change a few
//! figures. It runs before the game starts, in the folder the program runs in.

use crate::race::section_files::{game_stage_look, padded};
use rc2k_core::mods::sections::{LookFrom, level_key, stage_look_name};
use std::path::Path;

/// The whole of the file `path` of the game's folder.
fn read(path: &str) -> Result<Vec<u8>, String> {
    let host = crate::files::host_path(path.replace('/', "\\").as_bytes());
    std::fs::read(&host).map_err(|e| format!("{}: {e}", host.display()))
}

/// The look `asked` names, and what it is called: a file of this machine, else what `look` of a
/// section may name in the game's folder.
fn look(asked: &str) -> Result<(String, Vec<u8>), String> {
    let file = Path::new(asked);
    if file.is_file() {
        let bytes = std::fs::read(file).map_err(|e| format!("{asked}: {e}"))?;
        let name = file.file_name().unwrap_or(file.as_os_str());
        let prefs = padded(&bytes).map_err(|why| format!("{asked}: {why}"))?;
        return Ok((name.to_string_lossy().into_owned(), prefs));
    }
    let none = || {
        format!(
            "`{asked}` is not a file, a level RC2KEdit keeps in this folder (level43) or a stage of the game (43, Myherin)"
        )
    };
    let from = LookFrom::named(asked).map_err(|_| none())?;
    let name = stage_look_name(&from);
    let prefs = match from {
        LookFrom::GameStage(course) => game_stage_look(course, &read)?,
        LookFrom::Level(level) => padded(&read(&level_key(level))?)?,
        LookFrom::File(_) => return Err(none()),
        LookFrom::ModStage(_) | LookFrom::Own => {
            return Err(format!(
                "`{asked}`: give the stage's own localdat file instead"
            ));
        }
    };
    Ok((name, prefs))
}

/// Prints the look the switches ask for, or why it cannot. The code the program ends with, or
/// none when no look was asked for.
pub fn command(switches: &rc2k_core::system::program_switches::Switches) -> Option<i32> {
    let asked = switches.describe_look.as_deref()?;
    let (text, code, icon) = match look(asked) {
        Ok((name, prefs)) => (
            format!(
                "# The look of {name}, as the settings of a section.\n{}",
                rc2k_core::race::look_settings::describe(&prefs)
            ),
            0,
            crate::platform::os::Icon::Information,
        ),
        Err(why) => (
            format!("The look cannot be described: {why}\n"),
            1,
            crate::platform::os::Icon::Warning,
        ),
    };
    crate::standalone::tell_at_start(icon, &text);
    Some(code)
}
