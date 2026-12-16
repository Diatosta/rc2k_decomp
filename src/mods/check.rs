//! A mod checked without playing (`--check-mod <id>`): the game starts as far as its own data,
//! with that mod (and the mods it needs) in force whatever the player's list says, starts the
//! mod's programs as their first call would, prints what the log says of the mod and ends: with
//! code 0 when the game takes the mod, 1 when it refuses it or a program of it does not start.
//!
//! The run opens no window and plays no sound. It changes nothing: it takes no lock (so it runs
//! beside a game that is open), writes its log to a file of its own, leaves the player's list of
//! mods and the mod's saved data as they are, and ends before anything is saved.

use crate::owners::Owners;
use rc2k_core::system::program_switches::Switches;
use std::sync::{Mutex, OnceLock};

/// The log of a run that checks a mod, in the game's folder: the log of a game that is open (or
/// of the last one) is left as it is.
pub const LOG_FILE: &str = "rc2k_check.log";

/// The code the program ends with when the game takes the mod.
const TAKEN: i32 = 0;
/// The code when the mod is refused, not found, or a program of it does not start.
const REFUSED: i32 = 1;

/// The id of the mod this run checks.
static CHECKED: OnceLock<String> = OnceLock::new();

/// The log's lines about the mod, as they were written.
static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn lines() -> std::sync::MutexGuard<'static, Vec<String>> {
    LINES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The id of the mod this run checks, if it is such a run.
pub fn active() -> Option<&'static str> {
    CHECKED.get().map(String::as_str)
}

/// The program's switches read: whether a mod is to be checked. `Err`: why it cannot be (said to
/// the terminal by whoever asks).
pub fn begin(switches: &Switches) -> Result<(), String> {
    let Some(id) = switches.check_mod.as_deref() else {
        return Ok(());
    };
    if !crate::first_run::game_is_here() {
        return Err(crate::first_run::NOT_THE_GAMES_FOLDER.to_owned());
    }
    if crate::install::record::is_source_folder() {
        return Err("the game in this folder is not installed yet: start it once first".to_owned());
    }
    let _ = CHECKED.set(id.to_owned());
    // Nothing on the screen and nothing heard: the run prints a few lines and ends.
    if std::env::var_os("SDL_VIDEODRIVER").is_none() {
        crate::platform::ffi::sdl::use_offscreen_video();
    }
    if std::env::var_os("SDL_AUDIODRIVER").is_none() {
        crate::platform::ffi::sdl::use_dummy_audio();
    }
    crate::program_log::watch(note);
    Ok(())
}

/// Whether a line of the log is about the mod `id`: the mods' lines that begin with its id, and
/// its programs' own lines.
fn is_about(line: &str, id: &str) -> bool {
    if let Some(rest) = line.strip_prefix("mods: ") {
        return rest
            .strip_prefix(id)
            .is_some_and(|after| after.starts_with([' ', ':']))
            || rest.starts_with("no mods:");
    }
    line.strip_prefix("program of ")
        .and_then(|rest| rest.strip_prefix(id))
        .is_some_and(|after| after.starts_with(' '))
}

/// A line of the log, kept when it is about the mod.
fn note(line: &str) {
    if active().is_some_and(|id| is_about(line, id)) {
        lines().push(line.to_owned());
    }
}

/// A line of the check's own, written to the log as the mods' lines are (and so kept).
fn say(id: &str, text: &str) {
    crate::program_log::log(&format!("mods: {id}: {text}"));
}

/// What the mod `id` came to: said in the log's words, and whether the game takes it.
fn judge(o: Owners<'static>, id: &str) -> bool {
    use crate::mods::Standing;
    match crate::mods::standing(id) {
        Standing::InForce => {}
        Standing::Missing => {
            say(
                id,
                &format!("there is no folder mods/{id} and no mods/{id}.zip"),
            );
            return false;
        }
        // The reason is in the log's line of the mod already.
        Standing::Refused => return false,
        Standing::NotInForce => {
            say(
                id,
                "the mod is not in force in this run, so it was not checked",
            );
            return false;
        }
    }
    let mut taken = true;
    // The interface program: started as its first call would start it.
    if let Some(crate::programs::interface::Status::Stopped(_)) =
        crate::programs::session::start_now(o, id)
    {
        taken = false;
    }
    // The course builders: loaded and set up; nothing is built.
    match crate::mods::course_builders(id) {
        Ok(builders) => {
            for (file, program) in builders {
                let files =
                    Box::new(crate::race::program_course::BuilderFiles { own: program.own });
                match crate::programs::course_build::load(&program.module, program.api, files) {
                    Ok(()) => say(id, &format!("course builder program {file} loads")),
                    Err(why) => {
                        say(id, &format!("course builder program {file} {why}"));
                        taken = false;
                    }
                }
            }
        }
        Err(why) => {
            say(id, &why);
            taken = false;
        }
    }
    taken
}

/// The game's own data is loaded and the mods are read: the mod is judged, what the log says of
/// it is printed, and the program ends.
pub fn finish(o: Owners<'static>, id: &str) -> ! {
    let taken = judge(o, id);
    let verdict = if taken {
        format!("The game takes the mod {id}.")
    } else {
        format!(
            "The game does not take the mod {id}: see the lines above (the whole log of this check is {LOG_FILE})."
        )
    };
    let mut text = lines().join("\n");
    if !text.is_empty() {
        text.push('\n');
    }
    text.push_str(&verdict);
    text.push('\n');
    let icon = if taken {
        crate::platform::os::Icon::Information
    } else {
        crate::platform::os::Icon::Warning
    };
    crate::standalone::tell_at_start(icon, &text);
    std::process::exit(if taken { TAKEN } else { REFUSED })
}

#[cfg(test)]
mod tests {
    use super::is_about;

    #[test]
    fn the_lines_kept_are_the_mods_own() {
        for line in [
            "mods: night 0.1.0 on: no files; fingerprint 0000",
            "mods: night refused: mod.toml: `name` is empty",
            "mods: night: interface program stopped: it did not start",
            "mods: night program programs/night.wasm 1a2b 4 KB api 1",
            "program of night [info]: the speed line is ready",
            "mods: no mods: the folder mods cannot be listed",
        ] {
            assert!(is_about(line, "night"), "{line}");
        }
        for line in [
            "mods: night_hud 1.0.0 off",
            "mods: other 1.0.0 off",
            "program of night_hud [info]: x",
            "mods: 1 mod(s) in force: night",
            "standalone: night",
        ] {
            assert!(!is_about(line, "night"), "{line}");
        }
    }
}
