//! The mod folder the editor saves into: a new folder gets a manifest the mods page accepts.

use crate::mods::id::ModId;

/// The name the editor gives a mod it makes, and its author line.
const AUTHOR: &str = "the stage editor";

/// The text of `mod.toml` for a mod the editor makes.
pub fn manifest_text(id: &ModId) -> String {
    format!(
        "id = \"{id}\"\nname = \"{id}\"\nversion = \"0.1.0\"\nauthor = \"{AUTHOR}\"\n\
         description = \"Stage edits made with the stage editor.\"\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::manifest::Manifest;

    #[test]
    fn the_manifest_is_one_the_mods_page_accepts() {
        let id = ModId::new("my-edits").unwrap();
        let manifest = Manifest::parse(&manifest_text(&id)).unwrap();
        assert_eq!(manifest.id, id);
        assert_eq!(manifest.version.to_string(), "0.1.0");
    }
}
