//! The options pages' remaining item handlers (sound and visual options pages): thirty small
//! left/right and action handlers, each named by what it changes, of these kinds: a switch (a
//! dword flipped), a switch with a copy (flipped, then a second dword flipped or given the
//! value), the modes switch (also making the screen-mode list again), the advanced sound page's
//! switches and quality (then `menu::apply_audio_choices`), a volume (one less / more within
//! 0 ..= 0x40, signed, then sent or heard), a counter (`champ_view.shown_stage.group` 0 .. 5,
//! `shown_stage` 1 .. 6, wrapping) and the screen mode chosen (one less, before 0 the last).
//!
//! Which item each is: the page tables' readings (the sound page's four volumes: general, race
//! music, race effects, menu effects).

use crate::errors::Refused;
use crate::owners::Owners;
use crate::race::settings_copy::{StepOperand, var};
use rc2k_core::menu::tables::{OptionSwitch, StageCounter, VolumeKind};

/// After a volume step.
#[derive(Clone, Copy)]
pub enum Then {
    /// `sound::send_command_8` with the value.
    Send,
    /// The value, stored there.
    Store(StepOperand),
    /// `sound::play_menu_sound` with this sound.
    Sound(u32),
}

/// What a handler does (see the header).
#[derive(Clone, Copy)]
pub enum Kind {
    Switch,
    /// Flipped, then `other` flipped (true) or given the value (false).
    SwitchCopy {
        other: StepOperand,
        flip: bool,
    },
    /// `options.modes_switch` flipped, the display's twin switch flipped, then the
    /// screen-mode list made again.
    SwitchModes {
        other: StepOperand,
    },
    /// Flipped, then `menu::apply_audio_choices`.
    SwitchAudio,
    /// The quality: up (0 after 3) or down (3 before 0), then `apply_audio_choices`.
    Quality {
        up: bool,
    },
    Volume {
        up: bool,
        then: Then,
    },
    Counter {
        up: bool,
        low: i32,
        high: i32,
    },
    /// `other` is how many modes there are.
    PreviousMode {
        other: StepOperand,
    },
}

/// A handler: the dword it changes and its kind.
#[derive(Clone, Copy)]
pub struct Item {
    pub var: StepOperand,
    pub kind: Kind,
}

/// The items name their variables by a `StepOperand`: a typed cell of an owner.
fn get(o: &Owners<'static>, x: StepOperand) -> i32 {
    x.get_with(o) as i32
}

fn set(o: &Owners<'static>, x: StepOperand, v: i32) {
    x.set_with(o, v as u32);
}

fn option_item(o: Owners<'static>, item: Item) -> Result<(), Refused> {
    let audio = o.audio;
    // The logic is in `rc2k_core::menu::steps` (`flip`, `quality`, `volume`, `counter`,
    // `previous_mode`).
    use rc2k_core::menu::steps;
    let v = item.var;
    let apply_audio = || crate::menu::option_steps::apply_audio_choices(o.menus, audio);
    match item.kind {
        Kind::Switch => set(&o, v, steps::flip(get(&o, v) as u32) as i32),
        Kind::SwitchCopy { other, flip } => {
            set(&o, v, steps::flip(get(&o, v) as u32) as i32);
            if flip {
                set(&o, other, steps::flip(get(&o, other) as u32) as i32);
            } else {
                set(&o, other, get(&o, v));
            }
        }
        Kind::SwitchModes { other } => {
            set(&o, v, steps::flip(get(&o, v) as u32) as i32);
            set(&o, other, steps::flip(get(&o, other) as u32) as i32);
            // `gfx::screen_mode_choices` makes the list again; its answer is not needed here.
            crate::gfx::screen_mode_choices::screen_mode_choices(
                o.gfx,
                &o.gfx.draw_calls,
                o.system,
                false,
            )?;
        }
        Kind::SwitchAudio => {
            set(&o, v, steps::flip(get(&o, v) as u32) as i32);
            apply_audio()?;
        }
        Kind::Quality { up } => {
            set(&o, v, steps::quality(get(&o, v) as u32, up) as i32);
            apply_audio()?;
        }
        Kind::Volume { up, then } => {
            let value = steps::volume(get(&o, v), up);
            set(&o, v, value);
            match then {
                Then::Send => crate::sound::send_command_8::send_command_8(o.audio, value as u32),
                Then::Store(other) => set(&o, other, value),
                Then::Sound(sound) => {
                    crate::sound::play_menu_sound::play_menu_sound(
                        o.sound,
                        o.audio,
                        o.menus,
                        &o.system.session.picture_clock,
                        sound,
                    );
                }
            }
        }
        Kind::Counter { up, low, high } => {
            set(&o, v, steps::counter(get(&o, v), up, low, high));
        }
        Kind::PreviousMode { other } => {
            set(&o, v, steps::previous_mode(get(&o, v), get(&o, other)));
        }
    }
    Ok(())
}

/// One handler: `option_item!(module, "menu::name", ITEM)`.
macro_rules! option_item {
    ($module:ident, $name:literal, $item:expr) => {
        pub mod $module {
            use super::*;

            const ITEM: Item = $item;

            /// Run by the typed tables (`menu::table_calls`).
            pub fn run(o: Owners<'static>) -> Result<(), crate::errors::Refused> {
                option_item(o, ITEM)
            }
        }
    };
}

// ---- the items of the options pages (parameterised: `ItemFn::OptionSwitch`, `Volume`,
// `StageCounter`) ----

/// A volume step on `var`, then `then` (sent, kept or heard).
fn volume_item(var: StepOperand, up: bool, then: Then) -> Item {
    Item {
        var,
        kind: Kind::Volume { up, then },
    }
}

/// The variable a volume is kept in, as the sound pages step it; none for the films' volume, which
/// lives with the platform's sound.
pub(crate) fn volume_operand(which: VolumeKind) -> Option<StepOperand> {
    Some(match which {
        VolumeKind::General => var!(@atomic audio.levels.general_volume),
        VolumeKind::RaceMusic => var!(@plain menus.options; race_music_level),
        VolumeKind::RaceEffects => var!(@atomic audio.levels.race_effects_volume),
        VolumeKind::MenuEffects => var!(@plain menus.options; menu_effects_volume),
        VolumeKind::MenuMusic => var!(@plain menus.options; menu_music_volume),
        VolumeKind::MenuVoices => var!(@plain menus.options; menu_voices_volume),
        VolumeKind::CodriverVoice => var!(@atomic audio.levels.codriver_voice_volume),
        VolumeKind::Engine => var!(@atomic audio.levels.engine_volume),
        VolumeKind::Film => return None,
    })
}

/// The volume `which` as the sound pages show it (0 to 0x40).
pub(crate) fn volume_now(o: Owners<'static>, which: VolumeKind) -> i32 {
    match volume_operand(which) {
        Some(operand) => get(&o, operand),
        None => {
            crate::platform::sound::FILM_VOLUME.load(std::sync::atomic::Ordering::Relaxed) as i32
        }
    }
}

/// The volume `which` made `value` (0 to 0x40) the way the sound pages make it: the variable is
/// brought to the step before `value` and the page's own step then reaches it, so what a step
/// does besides (sending it to the audio thread, a sound to hear it by) happens once, as it does for
/// the player. The films' volume is only kept.
pub(crate) fn set_volume(o: Owners<'static>, which: VolumeKind, value: i32) -> Result<(), Refused> {
    let Some(operand) = volume_operand(which) else {
        crate::platform::sound::FILM_VOLUME
            .store(value as u32, std::sync::atomic::Ordering::Relaxed);
        return Ok(());
    };
    let now = get(&o, operand);
    if now == value {
        return Ok(());
    }
    let up = value > now;
    set(&o, operand, if up { value - 1 } else { value + 1 });
    volume(o, which, up)
}

/// `ItemFn::Volume { which, up }`: the volume `which` one step up or down on the sound
/// pages (the first four on the sound page: general, race music, race effects, menu effects;
/// the others on the volume page).
pub fn volume(o: Owners<'static>, which: VolumeKind, up: bool) -> Result<(), Refused> {
    use crate::menu::option_steps::{Then as StepThen, Volume, volume_step};
    use std::sync::atomic::Ordering::Relaxed;
    if which == VolumeKind::Film {
        // The films' volume lives with the platform's sound (the films are played there).
        let now = crate::platform::sound::FILM_VOLUME.load(Relaxed) as i32;
        let next = rc2k_core::menu::steps::volume(now, up);
        crate::platform::sound::FILM_VOLUME.store(next as u32, Relaxed);
        return Ok(());
    }
    let operand = |which| volume_operand(which).expect("a volume kept by the game");
    let item = match which {
        VolumeKind::General => volume_item(operand(which), up, Then::Send),
        VolumeKind::RaceMusic => volume_item(
            operand(which),
            up,
            Then::Store(var!(@plain sound.menu.options; race_music_volume)),
        ),
        VolumeKind::RaceEffects => volume_item(operand(which), up, Then::Sound(0x80)),
        VolumeKind::MenuEffects => volume_item(operand(which), up, Then::Sound(1)),
        // The volumes the page's own steps handle (`menu::option_steps::volume_step`).
        VolumeKind::MenuMusic => {
            volume_step(
                o,
                Volume {
                    value: operand(which),
                    up,
                    then: StepThen::Music,
                },
            );
            return Ok(());
        }
        VolumeKind::MenuVoices => {
            volume_step(
                o,
                Volume {
                    value: operand(which),
                    up,
                    then: StepThen::Speech,
                },
            );
            return Ok(());
        }
        VolumeKind::CodriverVoice => {
            // Heard with one sound going down, another going up.
            let sound = if up { 0x20 } else { 0x10 };
            volume_step(
                o,
                Volume {
                    value: operand(which),
                    up,
                    then: StepThen::Sound(sound),
                },
            );
            return Ok(());
        }
        VolumeKind::Film => return Ok(()),
        VolumeKind::Engine => {
            volume_step(
                o,
                Volume {
                    value: operand(which),
                    up,
                    then: StepThen::Sound(0x40),
                },
            );
            return Ok(());
        }
    };
    option_item(o, item)
}

/// The variable an options switch flips and how: none for the sound-in-the-background switch,
/// which lives with the platform's sound.
fn switch_item(which: OptionSwitch) -> Option<(StepOperand, Kind)> {
    let copy = |other: StepOperand| Kind::SwitchCopy { other, flip: false };
    let flip = |other: StepOperand| Kind::SwitchCopy { other, flip: true };
    let (var, kind) = match which {
        OptionSwitch::RaceMusicOn => (var!(@plain sound.menu.options; race_music_on), Kind::Switch),
        OptionSwitch::StageRecordsSet => (
            var!(@plain menus.play.champ_view; switches.records_set),
            Kind::Switch,
        ),
        OptionSwitch::StageRecordsAlt => (
            var!(@plain menus.play.champ_view; switches.records_alt),
            Kind::Switch,
        ),
        OptionSwitch::Mipmapping => (
            var!(@plain menus.options; mipmapping),
            flip(var!(@o gfx.display.choices.mipmapping)),
        ),
        OptionSwitch::Buffering => (
            var!(@plain menus.options; buffering),
            flip(var!(@o gfx.display.choices.buffering)),
        ),
        OptionSwitch::ScreenModeCard => (
            var!(@plain menus.options; modes_switch),
            Kind::SwitchModes {
                other: var!(@o gfx.display.choices.card),
            },
        ),
        OptionSwitch::LensFlare => (
            var!(@plain menus.options; lens_flare),
            copy(var!(@state settings.lens_flare)),
        ),
        OptionSwitch::Reflections => (
            var!(@plain menus.options; reflections),
            copy(var!(@state settings.reflections)),
        ),
        OptionSwitch::CarShadows => (
            var!(@plain menus.options; car_shadows),
            copy(var!(@state settings.car_shadows)),
        ),
        OptionSwitch::Headlights => (
            var!(@plain menus.options; headlights),
            copy(var!(@state settings.headlights)),
        ),
        OptionSwitch::Dolby => (var!(@plain menus.options; dolby), Kind::SwitchAudio),
        OptionSwitch::Channels => (var!(@plain menus.options; channels), Kind::SwitchAudio),
        OptionSwitch::SoundInBackground => return None,
    };
    Some((var, kind))
}

/// Whether the options switch `which` is on now.
pub(crate) fn switch_on(o: Owners<'static>, which: OptionSwitch) -> bool {
    match switch_item(which) {
        Some((var, _)) => get(&o, var) & 1 == 1,
        None => {
            crate::platform::sound::SOUND_IN_BACKGROUND.load(std::sync::atomic::Ordering::Relaxed)
        }
    }
}

/// `ItemFn::OptionSwitch(which)`: the switch flipped; the visual ones also flip or copy
/// the setting the game reads, the audio ones apply the audio choices.
pub fn switch(o: Owners<'static>, which: OptionSwitch) -> Result<(), Refused> {
    if which == OptionSwitch::SoundInBackground {
        use std::sync::atomic::Ordering::Relaxed;
        let on = &crate::platform::sound::SOUND_IN_BACKGROUND;
        on.store(!on.load(Relaxed), Relaxed);
        return Ok(());
    }
    let Some((var, kind)) = switch_item(which) else {
        return Ok(());
    };
    option_item(o, Item { var, kind })
}

/// `ItemFn::StageCounter { which, up }`: the rally (0 .. 5 the game's, then each rally of the mods
/// in force) or the stage in its rally (1 .. 6, or as many as the mod's rally shows) shown by the
/// stage pages, one less or one more, past an end the other end. A new rally keeps the stage
/// number it can.
pub(super) fn stage_counter(
    o: Owners<'static>,
    which: StageCounter,
    up: bool,
) -> Result<(), Refused> {
    let view = &o.menus.play.champ_view;
    let (set, rally) = {
        let v = view.read();
        (v.switches.records_set, v.shown_stage.group)
    };
    let stages = o.system.records().stage_tables();
    let (var, low, high) = match which {
        StageCounter::Group => (
            var!(@plain menus.play.champ_view; shown_stage.group),
            0,
            rc2k_core::menu::steps::highest_rally(stages.mod_rally_count()) as i32,
        ),
        StageCounter::InGroup => (
            var!(@plain menus.play.champ_view; shown_stage.number),
            1,
            stages.stages_in(set, rally) as i32,
        ),
    };
    drop(stages);
    option_item(
        o,
        Item {
            var,
            kind: Kind::Counter { up, low, high },
        },
    )?;
    if which == StageCounter::Group {
        let (set, rally, stage) = {
            let v = view.read();
            (
                v.switches.records_set,
                v.shown_stage.group,
                v.shown_stage.number,
            )
        };
        let stages = o.system.records().stage_tables();
        let kept = rc2k_core::menu::steps::kept_stage(stage, stages.stages_in(set, rally));
        drop(stages);
        view.write().shown_stage.number = kept;
    }
    Ok(())
}

option_item!(
    previous_screen_mode,
    "menu::previous_screen_mode",
    Item {
        var: var!(@o gfx.display.choices.resolution),
        kind: Kind::PreviousMode {
            other: var!(@o gfx.display.choices.resolutions)
        },
    }
);
option_item!(
    next_audio_quality,
    "menu::next_audio_quality",
    Item {
        var: var!(@plain menus.options; audio_quality),
        kind: Kind::Quality { up: true },
    }
);
option_item!(
    previous_audio_quality,
    "menu::previous_audio_quality",
    Item {
        var: var!(@plain menus.options; audio_quality),
        kind: Kind::Quality { up: false },
    }
);
