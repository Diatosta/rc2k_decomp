//! Reads `var\ral.cfg` and stores each setting it names in its variable; this file holds the table
//! of those variables, the key list and parser are `rc2k_core::files::settings`.

use crate::errors::BadInput;
use crate::owners::Owners;
use crate::race::settings_copy::AsWord;
use crate::settings::read_text::read_text;
use crate::strings::same_text::case_table;
use rc2k_core::strings::own::id::DAMAGED_FILE;

// ---- game data ----

/// Where a setting's variable lives: how to read and write it in its store.
#[derive(Clone, Copy)]
enum Target {
    /// A variable of a store, read and written by functions (the macros below).
    Plain {
        get: fn(Owners<'static>) -> u32,
        set: fn(Owners<'static>, u32),
    },
    /// A dword that straddles two cells of its store's untyped tail: the store's own
    /// setter writes the four bytes (`race::viewer_screen_store`'s).
    Unaligned(fn(Owners<'static>, u32)),
    /// A key that is read and has no variable: a setting for the 1999 game's machines (its
    /// own heap, the process's priority, CD audio, the search for 3D cards, the processor's
    /// extensions, the Direct3D switches nothing used, the DirectSound 3D, voice manager and EAX
    /// switches). An old file with one is accepted.
    Ignored,
}

impl Target {
    /// The variable's number now; none for a key that has no variable here.
    fn get(self, o: Owners<'static>) -> Option<u32> {
        match self {
            Target::Plain { get, .. } => Some(get(o)),
            Target::Unaligned(_) | Target::Ignored => None,
        }
    }

    /// The four bytes of the variable set.
    fn set(self, o: Owners<'static>, number: u32) {
        match self {
            Target::Plain { set, .. } => set(o, number),
            Target::Unaligned(set) => set(o, number),
            Target::Ignored => {}
        }
    }
}

/// `flag!(o => o.owner.field)`: a `Flag` as a `Target` (any number but 0 sets it).
macro_rules! flag {
    ($o:ident => $($path:tt)+) => {
        Target::Plain {
            get: {
                fn get($o: Owners<'static>) -> u32 {
                    u32::from($($path)+.is_set())
                }
                get
            },
            set: {
                fn set($o: Owners<'static>, number: u32) {
                    $($path)+.set(number != 0);
                }
                set
            },
        }
    };
}

/// `atomic!(o => o.owner.field)`: an `AtomicU32` as a `Target`.
macro_rules! atomic {
    ($o:ident => $($path:tt)+) => {
        Target::Plain {
            get: {
                fn get($o: Owners<'static>) -> u32 {
                    $($path)+.load(std::sync::atomic::Ordering::Relaxed)
                }
                get
            },
            set: {
                fn set($o: Owners<'static>, number: u32) {
                    $($path)+.store(number, std::sync::atomic::Ordering::Relaxed);
                }
                set
            },
        }
    };
}

/// `shared_record!(o => o.owner.record; field)`: a field of a record shared between threads as a
/// `Target` (a flag field is set by any number but 0).
macro_rules! shared_record {
    ($o:ident => $record:expr; $($field:tt)+) => {
        Target::Plain {
            get: {
                fn get($o: Owners<'static>) -> u32 {
                    AsWord::to_word($record.get().$($field)+)
                }
                get
            },
            set: {
                fn set($o: Owners<'static>, number: u32) {
                    $record.update(|record| record.$($field)+ = AsWord::from_word(number));
                }
                set
            },
        }
    };
}

/// `plain_cell!(o => o.owner.field)`: a plain `Cell<u32>` as a `Target`.
macro_rules! plain_cell {
    ($o:ident => $($path:tt)+) => {
        Target::Plain {
            get: {
                fn get($o: Owners<'static>) -> u32 {
                    $($path)+.get()
                }
                get
            },
            set: {
                fn set($o: Owners<'static>, number: u32) {
                    $($path)+.set(number);
                }
                set
            },
        }
    };
}

/// `plain!(o => o.owner.store, field)`: a field of a store that keeps plain values behind
/// `read()` / `write()`, as a `Target`.
macro_rules! plain {
    ($o:ident => $store:expr; $($field:tt)+) => {
        Target::Plain {
            get: {
                fn get($o: Owners<'static>) -> u32 {
                    $store.read().$($field)+
                }
                get
            },
            set: {
                fn set($o: Owners<'static>, number: u32) {
                    $store.write().$($field)+ = number;
                }
                set
            },
        }
    };
}

/// `refcell!(o => o.owner.store; field)`: a field of a plain record held in a `RefCell` as a
/// `Target` (each borrow lasts the one statement).
macro_rules! refcell {
    ($o:ident => $store:expr; $($field:tt)+) => {
        Target::Plain {
            get: {
                fn get($o: Owners<'static>) -> u32 {
                    $store.borrow().$($field)+
                }
                get
            },
            set: {
                fn set($o: Owners<'static>, number: u32) {
                    $store.borrow_mut().$($field)+ = number;
                }
                set
            },
        }
    };
}

/// `work_field!(o => field)`: a field of the race's work variables as a `Target`.
macro_rules! work_field {
    ($o:ident => $($field:tt)+) => {
        Target::Plain {
            get: {
                fn get($o: Owners<'static>) -> u32 {
                    $o.race.shared.work().$($field)+
                }
                get
            },
            set: {
                fn set($o: Owners<'static>, number: u32) {
                    $o.race.shared.work_mut().$($field)+ = number;
                }
                set
            },
        }
    };
}

/// `framecounter`: whether the frame rate is shown.
fn frame_counter_shown(o: Owners<'static>) -> u32 {
    o.race.frame.counter().show
}

fn set_frame_counter_shown(o: Owners<'static>, number: u32) {
    o.race.frame.counter_mut().show = number;
}

/// `nonetwork`: the network is not started (any value but 0).
fn no_network_switched(o: Owners<'static>) -> u32 {
    u32::from(o.net.vars.receive_done.is_set())
}

fn set_no_network_switched(o: Owners<'static>, number: u32) {
    o.net.vars.receive_done.set(number != 0);
}

/// `noreplay`: replays are not recorded (any value but 0).
fn no_replay_switched(o: Owners<'static>) -> u32 {
    u32::from(o.race.shared.replay_file().no_replay_switch)
}

fn set_no_replay_switched(o: Owners<'static>, number: u32) {
    o.race.shared.replay_file_mut().no_replay_switch = number != 0;
}

/// `key`: the first dword of the replay seal's key.
fn seal_key_first(o: Owners<'static>) -> u32 {
    o.race.replay.seal_work().key[0]
}

fn set_seal_key_first(o: Owners<'static>, number: u32) {
    o.race.replay.seal_work_mut().key[0] = number;
}

/// `wrreplayenable`: `ViewerAndKinds.viewer_panel.untyped_tail[0]` (unaligned, in the viewer panel's tail).
fn set_developer_keys(o: Owners<'static>, number: u32) {
    o.race.viewer_panel_mut().set_developer_keys(number);
}

/// `wrreplayrate`: `ViewerAndKinds.viewer_panel.untyped_tail[1]` (unaligned, in the viewer panel's tail).
fn set_picture_rate(o: Owners<'static>, number: u32) {
    o.race.viewer_panel_mut().set_picture_rate(number);
}

/// The settings file.
static PATH: &[u8; 12] = b"var\\ral.cfg\0";
/// The settings in `rc2k_core::files::settings::SETTINGS` order (`tests::table_matches_the_keys`
/// checks it): key and target.
const ENTRIES: [(&[u8], Target); 77] = [
    (
        b"notaskswitch",
        plain_cell!(o => o.system.window_loop().no_task_switch),
    ),
    (b"noprichange", Target::Ignored),
    (b"ignoremmx", Target::Ignored),
    (b"ignorekatmai", Target::Ignored),
    (b"ignoreamdk3d", Target::Ignored),
    (b"altmemenable", Target::Ignored),
    (b"altmemheapsize", Target::Ignored),
    (b"noaudio", flag!(o => o.audio.state.settings.no_audio)),
    (b"nosound", flag!(o => o.audio.state.settings.no_audio)),
    (b"nocdaudio", Target::Ignored),
    (b"nomusic", flag!(o => o.audio.state.settings.no_music)),
    (
        b"audiobasefreq",
        atomic!(o => o.audio.state.settings.mix_rate),
    ),
    (b"ignoreds3d", Target::Ignored),
    (b"ignoredsv", Target::Ignored),
    (b"ignoreeax", Target::Ignored),
    (b"ignorea3d", Target::Ignored),
    (
        b"wavheapsize",
        atomic!(o => o.audio.state.settings.sample_buffer_kb),
    ),
    (
        b"bundleheapsize",
        plain_cell!(o => o.gfx.fonts.glyph_tables.units),
    ),
    (
        b"imageheapsize",
        plain_cell!(o => o.strings.lexicon.memory.kilobytes),
    ),
    (
        b"gamegfxheapsize",
        plain_cell!(o => o.gfx.fonts.game_fonts_memory.units),
    ),
    (b"forcedx5", Target::Ignored),
    (b"forceno3dcard", Target::Ignored),
    (b"ignoreprimary", Target::Ignored),
    (b"ignoresecondary", Target::Ignored),
    (b"agpmode", Target::Ignored),
    (b"force3dtrans", Target::Ignored),
    (b"force3dalpha", Target::Ignored),
    (b"force3dshadow", Target::Ignored),
    (b"force3dfogging", Target::Ignored),
    (
        b"textflashmode",
        refcell!(o => o.strings.settings; blend_mode),
    ),
    (
        b"videomodemain",
        plain_cell!(o => o.gfx.display.mode.menu_mode),
    ),
    (
        b"videomodegame",
        plain_cell!(o => o.gfx.display.mode.race_mode),
    ),
    (
        b"v3driverfix",
        plain_cell!(o => o.scene.drawing.v3_driver_fix.get()),
    ),
    (
        b"nopngdecode",
        refcell!(o => o.gfx.pictures.state; png_setting),
    ),
    (
        b"nojoy",
        shared_record!(o => o.input.devices.joystick; no_joysticks),
    ),
    (
        b"joymode",
        shared_record!(o => o.input.devices.joystick; config.kind),
    ),
    (
        b"joycode",
        shared_record!(o => o.input.devices.joystick; config.axis_code),
    ),
    (
        b"joylowerdz",
        shared_record!(o => o.input.devices.joystick; config.dead_zone),
    ),
    (
        b"joyupperdz",
        shared_record!(o => o.input.devices.joystick; config.end_zone),
    ),
    (
        b"noforcefeedback",
        shared_record!(o => o.input.devices.joystick; no_force_feedback),
    ),
    (
        b"joyffgain",
        shared_record!(o => o.input.devices.joystick; config.strength),
    ),
    (
        b"mergejoy",
        shared_record!(o => o.input.devices.joystick; two_devices_one_player),
    ),
    (
        b"nonetwork",
        Target::Plain {
            get: no_network_switched,
            set: set_no_network_switched,
        },
    ),
    (b"inetport", refcell!(o => o.net.setup().values; port)),
    (b"screensnapshot", plain_cell!(o => o.gfx.shots.on)),
    (
        b"framecounter",
        Target::Plain {
            get: frame_counter_shown,
            set: set_frame_counter_shown,
        },
    ),
    (
        b"noreplay",
        Target::Plain {
            get: no_replay_switched,
            set: set_no_replay_switched,
        },
    ),
    (
        b"replaykeys",
        refcell!(o => o.race.shared.replay_file_cell(); viewer_editing),
    ),
    (
        b"logfile",
        atomic!(_o => crate::logfile::write_line::state::LEVEL),
    ),
    (b"nofmv", plain_cell!(o => o.system.machine().no_fmv)),
    (
        b"key",
        Target::Plain {
            get: seal_key_first,
            set: set_seal_key_first,
        },
    ),
    (
        b"allsecretcars",
        plain!(o => o.data.cheats; all_secret_cars),
    ),
    (b"secretcar", plain!(o => o.data.cheats; all_secret_cars)),
    (
        b"usesavegamekeys",
        plain_cell!(o => o.saves.savegame_preview.use_savegame_keys),
    ),
    (
        b"sensiblesaving",
        plain!(o => o.menus.screens.state; menus.review_kind),
    ),
    (b"noprecipitation", work_field!(o => no_precipitation)),
    (
        b"seasoncode",
        refcell!(o => o.race.shared.replay_file_cell(); season_code),
    ),
    (
        b"noautoneutral",
        Target::Plain {
            get: |o| o.race.shared.physics_tables().no_auto_neutral,
            set: |o, number| o.race.shared.physics_tables_mut().no_auto_neutral = number,
        },
    ),
    (
        b"nonlinearsteering",
        shared_record!(o => o.input.devices.joystick; nonlinear_steering),
    ),
    (b"wrreplayenable", Target::Unaligned(set_developer_keys)),
    (b"wrreplayrate", Target::Unaligned(set_picture_rate)),
    (
        b"alt2axcode",
        shared_record!(o => o.input.devices.joystick; config.axis_pick),
    ),
    (b"fizpatch", work_field!(o => patches[0])),
    (b"patchmaxdrawdistance", work_field!(o => patches[1])),
    (b"patchstickygrass", work_field!(o => patches[2])),
    (b"patchgravity", work_field!(o => patches[3])),
    (b"patchdamages", work_field!(o => patches[4])),
    (b"patchbrakegrip", work_field!(o => patches[5])),
    (b"patchaccelgrip", work_field!(o => patches[6])),
    (b"patchslidegrip", work_field!(o => patches[7])),
    (b"patchgripgrass", work_field!(o => patches[8])),
    (b"patchgriptarmac", work_field!(o => patches[9])),
    (b"patchgripsnow", work_field!(o => patches[10])),
    (b"patchgripmud", work_field!(o => patches[11])),
    (b"patchgripgravel", work_field!(o => patches[12])),
    (
        b"lexcontrol",
        refcell!(o => o.strings.settings; recompile_level),
    ),
    (
        b"sparksmode",
        plain!(o => o.menus.screens.event; sparks_mode),
    ),
];

/// The settings of a `var\ral.cfg` text applied to their variables. Everything is parsed
/// first, so nothing is written if a key is refused.
pub fn apply_settings(o: Owners<'static>, text: &[u8]) -> Result<(), BadInput> {
    let parsed = rc2k_core::files::settings::parse_settings(text, &case_table())?;
    for (setting, number) in parsed {
        ENTRIES[setting.0].1.set(o, number);
    }
    Ok(())
}

/// The number of the variable `key` names (lower case) now, if it has one here.
pub fn value_of(o: Owners<'static>, key: &str) -> Option<u32> {
    let (_, target) = ENTRIES.iter().find(|(k, _)| *k == key.as_bytes())?;
    target.get(o)
}

/// Sets the variable `key` names to `number`; false when there is no such key.
pub fn set_value(o: Owners<'static>, key: &str, number: u32) -> bool {
    match ENTRIES.iter().find(|(k, _)| *k == key.as_bytes()) {
        Some((_, target)) => {
            target.set(o, number);
            true
        }
        None => false,
    }
}

/// Reads the settings file and applies it. A file that does not parse (one cut off inside a
/// line, say) is damaged: the player is told (`saves::damaged_file`) and no setting of it is
/// applied, so the game starts with its defaults.
pub fn read_settings(o: Owners<'static>) -> Result<(), BadInput> {
    let Some(text) = read_text(o.system, &PATH[..PATH.len() - 1])? else {
        return Ok(());
    };
    apply_or_tell(o, &text);
    Ok(())
}

/// The text's settings applied; a text that does not parse is told as damaged and none of it is
/// applied.
fn apply_or_tell(o: Owners<'static>, text: &[u8]) {
    if let Err(BadInput(why)) = apply_settings(o, text) {
        crate::saves::damaged_file::tell(DAMAGED_FILE, "ral.cfg", why);
    }
}

#[cfg(test)]
mod tests {
    use super::{ENTRIES, Owners, Target, apply_or_tell};

    /// A `var\ral.cfg` cut inside a line (its text ends with a key) is not applied at all, and
    /// does not end the program; the same text whole is applied.
    #[test]
    fn a_cut_settings_text_is_passed_over() {
        let _lock = crate::test_support::test_lock();
        let o = crate::test_support::own::owners();
        let before = super::value_of(o, "sparksmode").unwrap();
        let wanted = before.wrapping_add(1);
        apply_or_tell(o, format!("sparksmode {wanted}\r\nignoremmx\0").as_bytes());
        assert_eq!(super::value_of(o, "sparksmode"), Some(before));
        apply_or_tell(o, format!("sparksmode {wanted}\r\n\0").as_bytes());
        assert_eq!(super::value_of(o, "sparksmode"), Some(wanted));
        super::set_value(o, "sparksmode", before);
    }

    /// Where the two unaligned settings' variables are: the store (a registry name) and the
    /// field in it, by path.
    const PLACES: [(&str, &str, &str); 2] = [
        (
            "wrreplayenable",
            "owners.race.replay.viewer_panel",
            ".untyped_tail",
        ),
        (
            "wrreplayrate",
            "owners.race.replay.viewer_panel",
            ".untyped_tail",
        ),
    ];

    /// The settings whose variables are flags: any number but 0 reads back as 1.
    const FLAG_KEYS: [&str; 9] = [
        "noaudio",
        "nosound",
        "nomusic",
        "noreplay",
        "nonetwork",
        "nojoy",
        "noforcefeedback",
        "mergejoy",
        "nonlinearsteering",
    ];

    /// The two unaligned settings write the four bytes at their place in the viewer panel's
    /// untyped tail (bytes 3 and 7 of it, as in the game's image) and only those.
    #[test]
    fn unaligned_targets_write_their_bytes() {
        use crate::test_support::state::{Snapshot, walk};
        let _lock = crate::test_support::test_lock();
        for (key, target) in ENTRIES {
            if !matches!(target, Target::Unaligned(_)) {
                continue;
            }
            let (_, name, path) = PLACES.iter().find(|(k, _, _)| k.as_bytes() == key).unwrap();
            let at = match key {
                b"wrreplayenable" => 3,
                b"wrreplayrate" => 7,
                _ => unreachable!("an unaligned setting without a place"),
            };
            let snapshot = Snapshot::of(&[name]);
            let tail = walk(name);
            let before = tail.path_bytes(path).unwrap();
            target.set(Owners::the(), 0x0A0B_0C0D);
            let after = tail.path_bytes(path).unwrap();
            snapshot.restore();
            assert_eq!(
                after[at..at + 4],
                0x0A0B_0C0Du32.to_le_bytes(),
                "{}",
                String::from_utf8_lossy(key)
            );
            assert_eq!(&before[..at], &after[..at]);
            assert_eq!(&before[at + 4..], &after[at + 4..]);
        }
    }

    /// The keys of variables the game dropped (`forcedx5`, `agpmode`, `force3d*`, `ignorea3d`,
    /// `ignoreds3d`, `ignoredsv`, `ignoreeax`) are still accepted in an old file: the rest of the file applies and nothing else moves.
    #[test]
    fn keys_of_dropped_variables_are_accepted_and_skipped() {
        let _lock = crate::test_support::test_lock();
        let o = Owners::the();
        let dropped = [
            b"forcedx5".as_slice(),
            b"agpmode",
            b"force3dtrans",
            b"force3dalpha",
            b"force3dshadow",
            b"force3dfogging",
            b"ignorea3d",
            b"ignoreds3d",
            b"ignoredsv",
            b"ignoreeax",
        ];
        for key in dropped {
            let n = ENTRIES.iter().position(|(k, _)| *k == key).unwrap();
            assert!(matches!(ENTRIES[n].1, Target::Ignored));
        }
        let start = dword_values(o);
        let text = "forcedx5=1\r\nagpmode 2\r\nforce3dtrans=3\r\nforce3dalpha=4\r\nforce3dshadow=5\r\nforce3dfogging=6\r\nignorea3d=0\r\nignoreds3d=1\r\nignoredsv=1\r\nignoreeax=1\r\nnomusic=1\r\n\0";
        super::apply_settings(o, text.as_bytes()).unwrap();
        let find = |key: &[u8]| ENTRIES.iter().position(|(k, _)| *k == key).unwrap();
        let now = dword_values(o);
        assert_eq!(now[find(b"nomusic")], Some(1));
        for (m, value) in now.iter().enumerate() {
            if m != find(b"nomusic") {
                assert_eq!(
                    *value,
                    start[m],
                    "{}",
                    String::from_utf8_lossy(ENTRIES[m].0)
                );
            }
        }
        for (m, (_, target)) in ENTRIES.iter().enumerate() {
            if let Some(value) = start[m] {
                target.set(o, value);
            }
        }
    }

    #[test]
    fn table_reads_whole() {
        let table = rc2k_core::files::settings::SETTINGS;
        assert_eq!(table.len(), super::ENTRIES.len());
    }

    /// The targets are in the key list's order.
    #[test]
    fn table_matches_the_keys() {
        for (n, (key, _)) in ENTRIES.iter().enumerate() {
            let setting = rc2k_core::files::settings::Setting(n);
            assert_eq!(setting.name(), *key);
        }
    }

    /// The variables of every setting that is a whole dword, as they are now.
    fn dword_values(o: Owners<'static>) -> Vec<Option<u32>> {
        ENTRIES.iter().map(|(_, target)| target.get(o)).collect()
    }

    /// The two unaligned settings' variables, as they are now.
    fn unaligned_values(o: Owners<'static>) -> [u32; 2] {
        let panel = o.race.viewer_panel();
        [panel.developer_keys(), panel.picture_rate()]
    }

    /// A `ral.cfg` line `key=number` (and `key number`) of each of the 77 keys reaches its own
    /// variable: that one (and the key sharing its variable, `noaudio` / `nosound`,
    /// `allsecretcars` / `secretcar`) changes to the number and no other variable moves.
    #[test]
    fn each_key_reaches_its_own_variable_and_no_other() {
        let _lock = crate::test_support::test_lock();
        let o = Owners::the();
        let start = dword_values(o);
        let start_unaligned = unaligned_values(o);
        for form in ["{}={}\r\n", "{} {}\r\n"] {
            for (n, (key, target)) in ENTRIES.iter().enumerate() {
                let number = 0x0100_0000 + n as u32 * 0x101;
                let name = String::from_utf8_lossy(key).into_owned();
                let text = form
                    .replacen("{}", &name, 1)
                    .replacen("{}", &number.to_string(), 1);
                let mut bytes = text.into_bytes();
                bytes.push(0);
                super::apply_settings(o, &bytes).unwrap();
                let now = dword_values(o);
                let now_unaligned = unaligned_values(o);
                let mut changed: Vec<String> = Vec::new();
                for (m, (other, _)) in ENTRIES.iter().enumerate() {
                    if now[m] != start[m] {
                        let other_name = String::from_utf8_lossy(other);
                        let stored = if FLAG_KEYS.contains(&&*other_name) {
                            1
                        } else {
                            number
                        };
                        assert_eq!(
                            now[m],
                            Some(stored),
                            "{name}: {}",
                            String::from_utf8_lossy(other)
                        );
                        changed.push(String::from_utf8_lossy(other).into_owned());
                    }
                }
                match target {
                    Target::Plain { .. } => {
                        // A key whose number equals the variable's start value changes nothing.
                        assert!(changed.contains(&name), "{name} did not reach its variable");
                        assert_eq!(now_unaligned, start_unaligned, "{name}");
                    }
                    Target::Unaligned(_) => {
                        assert!(changed.is_empty(), "{name} moved {changed:?}");
                        assert_ne!(now_unaligned, start_unaligned, "{name}");
                    }
                    Target::Ignored => {
                        assert!(changed.is_empty(), "{name} moved {changed:?}");
                        assert_eq!(now_unaligned, start_unaligned, "{name}");
                    }
                }
                // Each of the two keys sharing a variable moves the other's.
                let shares: Vec<&String> = changed.iter().filter(|k| **k != name).collect();
                let allowed: &[&str] = match name.as_str() {
                    "noaudio" => &["nosound"],
                    "nosound" => &["noaudio"],
                    "allsecretcars" => &["secretcar"],
                    "secretcar" => &["allsecretcars"],
                    _ => &[],
                };
                assert!(
                    shares.iter().all(|k| allowed.contains(&k.as_str())),
                    "{name} also moved {shares:?}"
                );
                for (m, (_, other)) in ENTRIES.iter().enumerate() {
                    if let Some(value) = start[m] {
                        other.set(o, value);
                    }
                }
                let [keys, rate] = start_unaligned;
                o.race.viewer_panel_mut().set_developer_keys(keys);
                o.race.viewer_panel_mut().set_picture_rate(rate);
            }
        }
        assert_eq!(dword_values(o), start);
        assert_eq!(unaligned_values(o), start_unaligned);
    }

    /// A key a text lacks leaves its variable, a key with no number sets 0, and a text of
    /// several lines sets each of its keys.
    #[test]
    fn absent_keys_stay_and_missing_numbers_are_zero() {
        let _lock = crate::test_support::test_lock();
        let o = Owners::the();
        let start = dword_values(o);
        let start_unaligned = unaligned_values(o);
        super::apply_settings(o, b"nomusic=7\r\njoymode\r\nsparksmode 3\r\n\0").unwrap();
        let now = dword_values(o);
        let find = |key: &[u8]| ENTRIES.iter().position(|(k, _)| *k == key).unwrap();
        // (A flag: any number but 0 is set.)
        assert_eq!(now[find(b"nomusic")], Some(1));
        assert_eq!(now[find(b"joymode")], Some(0));
        assert_eq!(now[find(b"sparksmode")], Some(3));
        let untouched = [b"notaskswitch".as_slice(), b"noaudio", b"nojoy"];
        for key in untouched {
            assert_eq!(
                now[find(key)],
                start[find(key)],
                "{}",
                String::from_utf8_lossy(key)
            );
        }
        for (m, (_, target)) in ENTRIES.iter().enumerate() {
            if let Some(value) = start[m] {
                target.set(o, value);
            }
        }
        assert_eq!(dword_values(o), start);
        assert_eq!(unaligned_values(o), start_unaligned);
    }
}
