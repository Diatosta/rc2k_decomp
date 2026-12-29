//! The game's options a program may read and set (`Topic::GameOptions`, `Action::SetGameOption`):
//! which they are, what values each takes, and the driving keys' actions a program may rebind
//! (`Topic::Bindings`, `Action::CaptureKey`). The game keeps the values; this is the list and the
//! rules a value is held to.

use rc2k_program::query::{OptionGroup, OptionKind};

/// The loudest a volume goes (the options pages' sliders have 0 to this many steps).
pub const VOLUME_MOST: i64 = 0x40;

/// The audio quality's highest choice (0 to 3).
pub const QUALITY_MOST: i64 = 3;

/// One option.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OptionDef {
    pub name: &'static str,
    pub group: OptionGroup,
    pub kind: OptionKind,
    /// The highest value (the lowest is 0).
    pub max: i64,
}

const fn switch(name: &'static str, group: OptionGroup) -> OptionDef {
    OptionDef {
        name,
        group,
        kind: OptionKind::Switch,
        max: 1,
    }
}

const fn level(name: &'static str, group: OptionGroup, max: i64) -> OptionDef {
    OptionDef {
        name,
        group,
        kind: OptionKind::Level,
        max,
    }
}

/// The options, in the order of the game's pages: the gameplay options of the advanced page, the
/// sound page's volumes and switches, the visual preferences. The screen mode and the stage
/// records' choice are not here: they are the game's own screens'.
pub const OPTIONS: &[OptionDef] = &[
    switch("nonlinear_steering", OptionGroup::Gameplay),
    switch("auto_neutral", OptionGroup::Gameplay),
    switch("sensible_saving", OptionGroup::Gameplay),
    switch("savegame_keys", OptionGroup::Gameplay),
    switch("auto_save_replays", OptionGroup::Gameplay),
    switch("auto_save_progress", OptionGroup::Gameplay),
    level("general_volume", OptionGroup::Sound, VOLUME_MOST),
    level("menu_music_volume", OptionGroup::Sound, VOLUME_MOST),
    level("race_music_volume", OptionGroup::Sound, VOLUME_MOST),
    level("race_effects_volume", OptionGroup::Sound, VOLUME_MOST),
    level("menu_voices_volume", OptionGroup::Sound, VOLUME_MOST),
    level("codriver_voice_volume", OptionGroup::Sound, VOLUME_MOST),
    level("engine_volume", OptionGroup::Sound, VOLUME_MOST),
    level("menu_effects_volume", OptionGroup::Sound, VOLUME_MOST),
    level("film_volume", OptionGroup::Sound, VOLUME_MOST),
    switch("race_music", OptionGroup::Sound),
    switch("sound_in_background", OptionGroup::Sound),
    switch("dolby", OptionGroup::Sound),
    switch("channels", OptionGroup::Sound),
    level("audio_quality", OptionGroup::Sound, QUALITY_MOST),
    switch("mipmapping", OptionGroup::Visual),
    switch("buffering", OptionGroup::Visual),
    switch("lens_flare", OptionGroup::Visual),
    switch("reflections", OptionGroup::Visual),
    switch("car_shadows", OptionGroup::Visual),
    switch("headlights", OptionGroup::Visual),
    switch("rain_and_snow", OptionGroup::Visual),
    switch("smooth_frames", OptionGroup::Visual),
    switch("car_names", OptionGroup::Visual),
];

/// The option named `name`.
pub fn find(name: &str) -> Option<&'static OptionDef> {
    OPTIONS.iter().find(|o| o.name == name)
}

/// `value` as the option's number, when it is one of its values.
pub fn check_value(def: &OptionDef, value: i64) -> Result<u32, String> {
    if (0..=def.max).contains(&value) {
        Ok(value as u32)
    } else {
        Err(format!(
            "sets the option {} to {value}, which is not 0 to {}",
            def.name, def.max
        ))
    }
}

/// An action of the driving keys and the place its key has among a player's twelve (`Player::keys`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyAction {
    pub id: &'static str,
    pub place: usize,
}

/// The keys' actions in the order of the game's keys pages.
pub const KEY_ACTIONS: &[KeyAction] = &[
    KeyAction {
        id: "left",
        place: 0,
    },
    KeyAction {
        id: "right",
        place: 1,
    },
    KeyAction {
        id: "accelerate",
        place: 2,
    },
    KeyAction {
        id: "brake",
        place: 3,
    },
    KeyAction {
        id: "gear_up",
        place: 4,
    },
    KeyAction {
        id: "gear_down",
        place: 5,
    },
    KeyAction {
        id: "handbrake",
        place: 6,
    },
    KeyAction {
        id: "lights",
        place: 7,
    },
    KeyAction {
        id: "camera",
        place: 9,
    },
    KeyAction {
        id: "pause",
        place: 10,
    },
    KeyAction {
        id: "reset",
        place: 11,
    },
    KeyAction {
        id: "names",
        place: crate::screens::controls::NAMES_PLACE,
    },
];

/// The key action named `id`.
pub fn key_action(id: &str) -> Option<&'static KeyAction> {
    KEY_ACTIONS.iter().find(|a| a.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_are_plain_and_distinct() {
        for (n, o) in OPTIONS.iter().enumerate() {
            assert!(
                o.name
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            );
            assert!(o.name.len() <= rc2k_program::limits::MAX_NAME_BYTES);
            assert!(OPTIONS[..n].iter().all(|p| p.name != o.name));
        }
        for (n, a) in KEY_ACTIONS.iter().enumerate() {
            assert!(KEY_ACTIONS[..n].iter().all(|b| b.id != a.id));
        }
    }

    #[test]
    fn the_key_actions_are_the_places_the_pages_draw() {
        let places: Vec<usize> = KEY_ACTIONS.iter().map(|a| a.place).collect();
        assert_eq!(places, crate::screens::controls::KEY_PLACES.to_vec());
    }

    #[test]
    fn a_value_is_zero_to_the_most() {
        let volume = find("general_volume").unwrap();
        assert_eq!(check_value(volume, 64), Ok(64));
        assert!(check_value(volume, 65).is_err());
        assert!(check_value(volume, -1).is_err());
        let switch = find("dolby").unwrap();
        assert_eq!(check_value(switch, 1), Ok(1));
        assert!(check_value(switch, 2).is_err());
        assert!(find("nothing").is_none());
    }
}
