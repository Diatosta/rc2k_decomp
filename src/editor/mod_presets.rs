//! The presets the mods in force ship for the editor (`presets.toml` in the mod): read when the
//! Lines tool's preset lists are first shown, a bad or oversized file shown under its mod's name
//! with its reason and left out.

use rc2k_core::stage_edit::mod_presets::{FILE, MOST_BYTES, ModPresets};

/// What one mod ships.
pub(super) struct Shipped {
    pub mod_id: String,
    /// The presets, or why the file is not read.
    pub result: Result<ModPresets, String>,
}

/// What every mod in force that has a presets file ships, in the mods' order.
pub(super) fn read_all() -> Vec<Shipped> {
    let mut out = Vec::new();
    for mod_id in crate::mods::in_force_ids() {
        // One byte past the most the file may be: enough for the reader to refuse it by its size.
        let result = match crate::mods::own_file(&mod_id, FILE, MOST_BYTES as u64 + 1) {
            Ok(None) => continue,
            Ok(Some(bytes)) => String::from_utf8(bytes)
                .map_err(|_| format!("{FILE} is not UTF-8 text"))
                .and_then(|text| ModPresets::parse(&text).map_err(|e| e.0)),
            Err(why) => Err(why),
        };
        if let Err(why) = &result {
            crate::program_log::log(&format!("editor: the mod {mod_id}: {why}"));
        }
        out.push(Shipped { mod_id, result });
    }
    out
}
