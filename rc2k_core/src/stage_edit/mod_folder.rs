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

/// Whether the manifest `text` is one the editor wrote (its author line is the editor's): a mod
/// the editor made may be saved into without asking. A manifest that cannot be read is not.
pub fn made_by_editor(text: &str) -> bool {
    crate::mods::manifest::Manifest::parse(text).is_ok_and(|m| m.author == AUTHOR)
}

/// Where a mod a save went into stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    On,
    Off,
    /// The mod is to be switched on when the editor is closed, when the mods are read again (the
    /// editor made it this session, or the player asked for it).
    OnWhenClosed,
}

/// What the player is told, after a save, about the mod it went into: its folder and display name
/// (`name`, when its manifest has been read), and, when the mod is off, how to switch it on.
pub fn saved_line(id: &ModId, name: Option<&str>, standing: Standing) -> String {
    let who = match name {
        Some(name) if name != id.to_string() => format!("mods/{id} (\"{name}\")"),
        _ => format!("mods/{id}"),
    };
    match standing {
        Standing::On => format!("the mod {who} is on"),
        Standing::OnWhenClosed => {
            format!("the mod {who} is switched on when the editor is closed")
        }
        Standing::Off => format!(
            "the mod {who} is off: switch it on in the options menu's mods page to race it or open it in the editor"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::manifest::Manifest;

    #[test]
    fn a_manifest_the_editor_wrote_is_its_own() {
        let id = ModId::new("my-edits").unwrap();
        assert!(made_by_editor(&manifest_text(&id)));
    }

    #[test]
    fn a_manifest_by_someone_else_or_unreadable_is_not() {
        let other = "id = \"sample_track\"\nname = \"Sample track\"\nversion = \"1.0.0\"\nauthor = \"someone\"\ndescription = \"x\"\n";
        assert!(!made_by_editor(other));
        assert!(!made_by_editor("not a manifest"));
    }

    #[test]
    fn the_line_after_a_save_names_the_mod_and_says_when_it_is_off() {
        let id = ModId::new("sample_track").unwrap();
        let off = saved_line(&id, Some("Sample track"), Standing::Off);
        assert!(off.contains("mods/sample_track (\"Sample track\") is off"));
        assert!(off.contains("options menu's mods page"));
        assert_eq!(
            saved_line(&id, None, Standing::On),
            "the mod mods/sample_track is on"
        );
        assert!(
            saved_line(&id, None, Standing::OnWhenClosed)
                .contains("is switched on when the editor")
        );
    }

    #[test]
    fn the_manifest_is_one_the_mods_page_accepts() {
        let id = ModId::new("my-edits").unwrap();
        let manifest = Manifest::parse(&manifest_text(&id)).unwrap();
        assert_eq!(manifest.id, id);
        assert_eq!(manifest.version.to_string(), "0.1.0");
    }
}
