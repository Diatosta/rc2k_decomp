//! Mods: folders of the player's own files, laid over the game's. The pure rules: the names a
//! mod and its content go by (`id`), the manifest every mod folder holds (`manifest`), the
//! rule for which files of a mod are looked at first (`overlay`), which of them change how the
//! game plays (`fingerprint`), the player's list of mods in the options file (`settings`) and
//! the checks that turn a folder into an accepted or a refused mod (`assess`) and the
//! look of its pictures, sounds and models (`looks`), and what is read again when the
//! mods in force change (`switch`), the mods a mod needs (`depends`), and the options a mod
//! offers (`setting_def`) with the values the player has chosen for them (`setting_values`). Reading the
//! folders is the program's (`rc2k_decomp::mods`).

pub mod added;
pub mod assess;
pub mod depends;
pub mod drive_documents;
pub mod drive_figures;
pub mod fingerprint;
#[cfg(test)]
mod hostile_tests;
pub mod id;
pub mod install;
pub mod looks;
pub mod manifest;
pub mod new_mod;
pub mod new_mod_form;
pub mod overlay;
pub mod own_list;
pub mod picture_surface;
pub mod play_set;
pub mod rally;
pub mod rally_records;
pub mod record;
pub mod sections;
pub mod series_scores;
pub mod setting_def;
pub mod setting_values;
pub mod settings;
pub mod stage;
pub mod stage_arcade;
pub mod stage_measure;
pub mod stage_pace;
pub mod stage_times;
pub mod stage_timing;
pub mod switch;
pub mod texts;
pub mod toml_error;
pub mod var_files;
pub mod zip;

/// The most bytes of a mod's `mod.toml`.
pub const MOST_MANIFEST_BYTES: usize = 64 << 10;
/// The most bytes of any other text file of a mod (a rally, a stage, its sections, the added
/// assets): a parser is not given more.
pub const MOST_TEXT_BYTES: usize = 1 << 20;
/// The most bytes of a stage's edit list or lines file, which hold many entries.
pub const MOST_EDIT_TEXT_BYTES: usize = 32 << 20;
/// How deep a mod's folders go (a mod's tree is a few levels), in a folder, an archive and a mod
/// sent by a host alike.
pub const MOST_FOLDER_DEPTH: usize = 16;
/// The longest path of a file from its mod's root that a host may send: longer than any the
/// game's own path buffer takes.
pub const MOST_SENT_PATH_BYTES: usize = 260;
/// The most characters of a mod's own text a message quotes.
const MOST_QUOTED: usize = 64;

/// Refuses `text` longer than `most` bytes, with `what` it is.
pub fn check_text_size(text: &str, most: usize, what: &str) -> Result<(), String> {
    if text.len() > most {
        return Err(format!("{what} is longer than {most} bytes"));
    }
    Ok(())
}

/// A text from a mod's file as a message may quote it: control characters escaped, long text
/// cut. A mod's own words are never put in a message or a log raw.
pub fn clip(text: &str) -> String {
    clip_to(text, MOST_QUOTED)
}

fn clip_to(text: &str, most: usize) -> String {
    let mut out: String = text
        .chars()
        .take(most)
        .flat_map(char::escape_debug)
        .collect();
    if text.chars().count() > most {
        out.push_str("...");
    }
    out
}
