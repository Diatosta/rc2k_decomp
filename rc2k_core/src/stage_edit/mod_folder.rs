//! What the player is told, after a save, about the mod it went into. (The folder of a new mod is
//! made by the one rule of `mods::new_mod`.)

use crate::mods::id::ModId;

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
}
