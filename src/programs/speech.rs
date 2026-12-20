//! A program's speech: a WAVE file of its mod played as the game streams its co-driver's words
//! (a series' welcomes, a picture screen).

use rc2k_program::limits::MAX_SPEECH_FILE_BYTES;

/// The stream key of the speech `file` of mod `mod_id` in the player's language (its version
/// `lang/<code>/<file>`, or the file itself: `mods::own_version`), after the file is read and found to be
/// one the game plays. Refused in words: no such file, or one that is no speech.
pub(crate) fn key_of(mod_id: &str, file: &str) -> Result<u32, String> {
    // The speech in the player's language when the mod has it so (`lang/<code>/<file>`).
    let file = &crate::mods::own_version(mod_id, file)?.ok_or_else(|| {
        format!("the speech {file} is not in the mod, in no language and not without one")
    })?;
    let bytes = crate::mods::own_file(mod_id, file, MAX_SPEECH_FILE_BYTES)?
        .ok_or_else(|| format!("the speech {file} is not in the mod"))?;
    rc2k_core::audio::speech::check_speech(&bytes, bytes.len() as u64, MAX_SPEECH_FILE_BYTES)
        .map_err(|why| format!("the speech {file}: {why}"))?;
    let path = crate::mods::own_game_path(mod_id, file)?;
    // The stream opens it as the game opens its own files: it must be there for them too.
    if !crate::files::file_exists::file_exists(&path).map_err(|e| e.0.to_owned())? {
        return Err(format!(
            "the speech {file} is not found where the game's files are read"
        ));
    }
    crate::audio::mod_names::key_of(&path).map_err(|e| format!("the speech {file}: {}", e.0))
}

/// Plays the speech of stream key `key` as the game plays its co-driver's on the menus.
pub(crate) fn play(o: crate::owners::Owners<'static>, key: u32, volume: u32) {
    crate::program_log::log(&format!(
        "mods: speech: {}",
        crate::audio::mod_names::path_of(key).map_or_else(
            || format!("key {key}"),
            |p| String::from_utf8_lossy(&p).into_owned()
        )
    ));
    crate::sound::start_stream::start_stream(o, key, volume);
}
