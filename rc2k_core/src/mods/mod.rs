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
pub mod drive_figures;
pub mod fingerprint;
pub mod id;
pub mod install;
pub mod looks;
pub mod manifest;
pub mod overlay;
pub mod play_set;
pub mod rally;
pub mod rally_records;
pub mod record;
pub mod sections;
pub mod setting_def;
pub mod setting_values;
pub mod settings;
pub mod stage;
pub mod switch;
pub mod toml_error;
pub mod zip;
