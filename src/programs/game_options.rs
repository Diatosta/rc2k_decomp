//! The game's options a program may read and set (`rc2k_core::programs::game_options` lists them):
//! each is kept where the game's options pages keep it, and a change goes through the code those
//! pages run, so the audio thread, the race's settings and the files are given what a player's
//! change gives them.

use crate::errors::Refused;
use crate::menu::advanced_items::{cfg_flag_shown, set_cfg_flag, set_rain_and_snow};
use crate::menu::option_items::{set_volume, switch, switch_on, volume_now};
use crate::owners::Owners;
use crate::programs::menus::Unable;
use rc2k_core::menu::tables::{OptionSwitch, VolumeKind};
use rc2k_core::options::advanced::flag_number;
use rc2k_core::programs::game_options::{self, OPTIONS};
use rc2k_program::query::GameOptionRecord;

/// Where an option lives.
enum Home {
    /// A `var\ral.cfg` switch (`inverted`: the key names what is off).
    Cfg {
        key: &'static str,
        inverted: bool,
    },
    /// A volume of the sound pages.
    Volume(VolumeKind),
    /// A switch of the options pages.
    Switch(OptionSwitch),
    /// The audio quality's choice.
    Quality,
    RainAndSnow,
    SmoothFrames,
    CarNames,
    AutoSaveReplays,
    AutoSaveProgress,
}

fn home(name: &str) -> Option<Home> {
    use Home::*;
    Some(match name {
        "nonlinear_steering" => Cfg {
            key: "nonlinearsteering",
            inverted: false,
        },
        "auto_neutral" => Cfg {
            key: "noautoneutral",
            inverted: true,
        },
        "sensible_saving" => Cfg {
            key: "sensiblesaving",
            inverted: false,
        },
        "savegame_keys" => Cfg {
            key: "usesavegamekeys",
            inverted: false,
        },
        "auto_save_replays" => AutoSaveReplays,
        "auto_save_progress" => AutoSaveProgress,
        "general_volume" => Volume(VolumeKind::General),
        "menu_music_volume" => Volume(VolumeKind::MenuMusic),
        "race_music_volume" => Volume(VolumeKind::RaceMusic),
        "race_effects_volume" => Volume(VolumeKind::RaceEffects),
        "menu_voices_volume" => Volume(VolumeKind::MenuVoices),
        "codriver_voice_volume" => Volume(VolumeKind::CodriverVoice),
        "engine_volume" => Volume(VolumeKind::Engine),
        "menu_effects_volume" => Volume(VolumeKind::MenuEffects),
        "film_volume" => Volume(VolumeKind::Film),
        "race_music" => Switch(OptionSwitch::RaceMusicOn),
        "sound_in_background" => Switch(OptionSwitch::SoundInBackground),
        "dolby" => Switch(OptionSwitch::Dolby),
        "channels" => Switch(OptionSwitch::Channels),
        "audio_quality" => Quality,
        "mipmapping" => Switch(OptionSwitch::Mipmapping),
        "buffering" => Switch(OptionSwitch::Buffering),
        "lens_flare" => Switch(OptionSwitch::LensFlare),
        "reflections" => Switch(OptionSwitch::Reflections),
        "car_shadows" => Switch(OptionSwitch::CarShadows),
        "headlights" => Switch(OptionSwitch::Headlights),
        "rain_and_snow" => RainAndSnow,
        "smooth_frames" => SmoothFrames,
        "car_names" => CarNames,
        _ => return None,
    })
}

fn audio_quality(o: Owners<'static>) -> i64 {
    i64::from(crate::race::settings_copy::var!(@plain menus.options; audio_quality).get_with(&o))
}

/// The value of the option `name` now.
fn value_of(o: Owners<'static>, name: &str) -> Option<i64> {
    Some(match home(name)? {
        Home::Cfg { key, inverted } => i64::from(cfg_flag_shown(o, key, inverted)),
        Home::Volume(which) => i64::from(volume_now(o, which)),
        Home::Switch(which) => i64::from(switch_on(o, which)),
        Home::Quality => audio_quality(o),
        Home::RainAndSnow => i64::from(crate::menu::advanced_items::rain_and_snow_on(o)),
        Home::SmoothFrames => i64::from(crate::race::blend::smooth_on()),
        Home::AutoSaveReplays => i64::from(crate::saves::auto_save::replays_on()),
        Home::CarNames => i64::from(crate::net::car_names::on()),
        Home::AutoSaveProgress => i64::from(crate::saves::auto_save::progress_on()),
    })
}

/// The options with their values now, for the queries.
pub(crate) fn records(o: Owners<'static>) -> Vec<GameOptionRecord> {
    OPTIONS
        .iter()
        .filter_map(|def| {
            Some(GameOptionRecord {
                name: def.name.to_owned(),
                group: def.group,
                kind: def.kind,
                min: 0,
                max: def.max,
                value: value_of(o, def.name)?,
            })
        })
        .collect()
}

/// Sets the option `name` to `value` as the player would on the options pages, and keeps it with
/// the player's other options. Refused, in words: an option the game has not, a value outside its
/// values.
pub(crate) fn set(o: Owners<'static>, name: &str, value: i64) -> Result<(), Unable> {
    let unknown = || Unable::Asked(format!("sets the option {name:?}, which the game has not"));
    let def = game_options::find(name).ok_or_else(unknown)?;
    let number = game_options::check_value(def, value).map_err(Unable::Asked)?;
    let home = home(name).ok_or_else(unknown)?;
    let done: Result<(), Refused> = (|| {
        match home {
            Home::Cfg { key, inverted } => set_cfg_flag(o, key, flag_number(inverted, number == 1)),
            Home::Volume(which) => set_volume(o, which, number as i32)?,
            Home::Switch(which) => {
                if switch_on(o, which) != (number == 1) {
                    switch(o, which)?;
                }
            }
            Home::Quality => {
                // The page's choice goes round from the last to the first: forward, a few steps.
                for _ in 0..=game_options::QUALITY_MOST {
                    if audio_quality(o) == value {
                        break;
                    }
                    crate::menu::option_items::next_audio_quality::run(o)?;
                }
            }
            Home::RainAndSnow => set_rain_and_snow(o, number == 1)?,
            Home::SmoothFrames => crate::race::blend::set_smooth(number == 1),
            Home::AutoSaveReplays => crate::saves::auto_save::set_replays_on(number == 1),
            Home::CarNames => crate::net::car_names::set_on(number == 1),
            Home::AutoSaveProgress => crate::saves::auto_save::set_progress_on(number == 1),
        }
        Ok(())
    })();
    done.map_err(|e| Unable::Now(format!("the option {name} could not be set ({e:?})")))?;
    // The player's own options go to their file now, not only when a page is left.
    crate::saves::save_game_data::save_options_when_left(o);
    if value_of(o, name) != Some(value) {
        return Err(Unable::Now(format!(
            "the option {name} was set to {value}, and it reads {:?}",
            value_of(o, name)
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rc2k_program::query::OptionKind;

    /// Every option the list names has a place the game keeps it in, of the kind and size the list
    /// says, and nothing is kept that the list does not name.
    #[test]
    fn every_option_of_the_list_has_a_home_of_its_kind() {
        for def in OPTIONS {
            let home = home(def.name).unwrap_or_else(|| panic!("{} has no home", def.name));
            let (kind, max) = match home {
                Home::Volume(_) => (OptionKind::Level, game_options::VOLUME_MOST),
                Home::Quality => (OptionKind::Level, game_options::QUALITY_MOST),
                _ => (OptionKind::Switch, 1),
            };
            assert_eq!((def.kind, def.max), (kind, max), "{}", def.name);
        }
        assert!(home("nothing").is_none());
        assert!(home("General_Volume").is_none());
        assert!(home("").is_none());
    }
}
