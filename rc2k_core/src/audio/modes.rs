//! The sound modes: the bits a mode number is made of, and the modes chosen from the advanced
//! audio screen's options.
//!
//! A mode number says how sound is produced. Its low byte is the quality (sample rate, bits,
//! channels), 0xF000 the device, 0xF_0000 the way a turn's sounds reach it, and the higher bits
//! the options: more mixer channels, Dolby surround. Every mode plays in plain stereo: a sound is
//! placed by its own volume and pan.
//!
//! The first call of `choose_modes` fills the options from the race's mode (quality: the first of
//! the three quality modes whose low byte the mode has, else 3; the others from the mode's bits,
//! set only). Later calls apply the choices, then build the race mode: the quality's mode,
//! `MORE_CHANNELS`, `DOLBY` with `MIXER`; no way bit: `OWN_BUFFERS`; no device bit:
//! `DIRECT_SOUND`.

use crate::Invalid;

/// The device bits, and the one device there is (DirectSound's stand-in).
pub(crate) const DEVICE_BITS: u32 = 0xF000;
pub(crate) const DIRECT_SOUND: u32 = 0x1000;
/// The device bit of Aureal's A3D, which is no longer a device.
const A3D: u32 = 0x2000;
/// The way bits: the voices' own buffers, or the software mixer on the primary buffer (also what
/// Dolby needs).
pub(crate) const WAY_BITS: u32 = 0xF_0000;
pub const OWN_BUFFERS: u32 = 0x1_0000;
pub const MIXER: u32 = 0x4_0000;
/// With no `OWN_BUFFERS`, the mixer channels are held to the free streaming hardware buffers.
const HELD_TO_STREAMING: u32 = 0x2_0000;
/// Sixteen mixer channels instead of eight.
pub const MORE_CHANNELS: u32 = 0x40_0000;
/// The surround mode (the game mixes the channels itself, with the left side's pan inverted).
pub const DOLBY: u32 = 0x200_0000;

/// The bits of the modes the original's 3D sound had: 3D placing, hardware 3D buffers, EAX. They
/// are gone, and a mode that names them is read as the same mode in plain stereo.
const REMOVED_BITS: u32 = 0x10_0000 | 0x80_0000 | 0x100_0000;

/// A saved sound mode in plain stereo: the bits of 3D sound, hardware 3D buffers and EAX
/// cleared, and one that names Aureal's A3D on DirectSound in its place (quality, channels and
/// Dolby kept).
pub fn plain_mode(mode: u32) -> u32 {
    let mode = mode & !REMOVED_BITS;
    if mode & A3D != 0 {
        (mode & !A3D) | DIRECT_SOUND
    } else {
        mode
    }
}

/// The menus' sound mode.
pub const MENU_MODE: u32 = 0x1_1221;

/// The quality modes.
pub(crate) const QUALITIES: u32 = 4;

/// What the advanced audio screen sets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AudioChoices {
    /// The quality mode's number (below `QUALITIES`).
    pub quality: u32,
    /// 1: more mixer channels.
    pub channels: u32,
    /// 1: surround.
    pub dolby: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AudioOptions {
    /// 1 once the options were filled from the race's mode.
    pub kept: u32,
    /// The screen's choices.
    pub choice: AudioChoices,
    /// The same, as last applied.
    pub applied: AudioChoices,
}

/// What the new modes log: "AUD: New modes", the menus' mode (hex), the race's (hex, and
/// the line's end).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Logged {
    NewModes,
    Menu(u32),
    Race(u32),
}

/// Chooses the race's mode and the menus' (`MENU_MODE`) from the options; `qualities` are the
/// sound modes of the four qualities.
pub fn choose_modes(
    o: &mut AudioOptions,
    race: &mut u32,
    menu: &mut u32,
    qualities: &[u32; QUALITIES as usize],
    mut log: impl FnMut(Logged),
) -> Result<(), Invalid> {
    if o.kept != 1 {
        o.kept = 1;
        let mode = *race;
        o.applied = AudioChoices {
            quality: (0..3u32)
                .find(|&n| (mode ^ qualities[n as usize]) & 0xFF == 0)
                .unwrap_or(3),
            channels: u32::from(mode & MORE_CHANNELS != 0),
            dolby: u32::from(mode & DOLBY != 0),
        };
        o.choice = o.applied;
        return Ok(());
    }
    if o.choice.quality >= QUALITIES {
        return Err(Invalid("a sound quality past the table"));
    }
    o.applied = o.choice;
    let a = o.applied;
    let mut mode = qualities[a.quality as usize];
    if a.channels != 0 {
        mode |= MORE_CHANNELS;
    }
    if a.dolby != 0 {
        mode |= DOLBY | MIXER;
    }
    if mode & WAY_BITS == 0 {
        mode |= OWN_BUFFERS;
    }
    if mode & DEVICE_BITS == 0 {
        mode |= DIRECT_SOUND;
    }
    *race = mode;
    *menu = MENU_MODE;
    log(Logged::NewModes);
    log(Logged::Menu(*menu));
    log(Logged::Race(*race));
    Ok(())
}

/// The mixer channels of a sound mode (`audio::set_mode`): 8, 0x10 with `MORE_CHANNELS`; held to
/// the free hardware buffers (`free`: the static ones and the streaming ones; the static count
/// when the mode has `OWN_BUFFERS`, else the streaming one when it has `HELD_TO_STREAMING`) when
/// there are any, and at least 6. Also the count looked at last (the second result).
pub fn channels(mode: u32, free: [u32; 2]) -> (u32, u32) {
    let mut channels: i32 = if mode & MORE_CHANNELS != 0 { 0x10 } else { 8 };
    let [static_buffers, streaming] = free;
    let (mut looked, mut held) = (static_buffers, mode & OWN_BUFFERS != 0);
    if !held {
        looked = streaming;
        held = mode & HELD_TO_STREAMING != 0;
    }
    let most = looked as i32;
    if held && most != 0 {
        channels = channels.min(most).max(6);
    }
    (channels as u32, looked)
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUALITIES_MODES: [u32; 4] = [0x21, 0x22, 0x24, 0x28];

    #[test]
    fn modes() {
        let mut o = AudioOptions::default();
        let (mut race, mut menu) = (0x1_1022u32, 0);
        choose_modes(&mut o, &mut race, &mut menu, &QUALITIES_MODES, |_| {}).unwrap();
        assert_eq!((o.kept, o.applied.quality, o.choice), (1, 1, o.applied));
        // Channels chosen: the mode built.
        o.choice.channels = 1;
        let mut logged = Vec::new();
        choose_modes(&mut o, &mut race, &mut menu, &QUALITIES_MODES, |l| {
            logged.push(l);
        })
        .unwrap();
        assert_eq!(race, 0x22 | MORE_CHANNELS | OWN_BUFFERS | DIRECT_SOUND);
        assert_eq!(
            logged,
            [
                Logged::NewModes,
                Logged::Menu(MENU_MODE),
                Logged::Race(race)
            ]
        );
        // Dolby chosen: the mixer's way.
        o.choice.dolby = 1;
        choose_modes(&mut o, &mut race, &mut menu, &QUALITIES_MODES, |_| {}).unwrap();
        assert_eq!(o.applied.dolby, 1);
        assert_eq!(race, 0x22 | MORE_CHANNELS | DOLBY | MIXER | DIRECT_SOUND);
        o.choice.quality = 4;
        assert!(choose_modes(&mut o, &mut race, &mut menu, &QUALITIES_MODES, |_| {}).is_err());
    }

    #[test]
    fn the_first_call_reads_the_race_mode() {
        let mut o = AudioOptions::default();
        let (mut race, mut menu) = (0x204_1000 | 0x40_0000 | 0x28, 0);
        choose_modes(&mut o, &mut race, &mut menu, &QUALITIES_MODES, |_| {}).unwrap();
        assert_eq!(
            o.applied,
            AudioChoices {
                quality: 3,
                channels: 1,
                dolby: 1
            }
        );
    }

    #[test]
    fn channels_by_the_mode() {
        assert_eq!(channels(0x1_0000, [4, 9]), (6, 4));
        assert_eq!(channels(0x40_0000, [4, 9]), (0x10, 9));
        assert_eq!(channels(0x42_0000, [4, 9]), (9, 9));
        assert_eq!(channels(0x42_0000, [0, 9]), (9, 9));
        assert_eq!(channels(0x2_0000, [4, 0]), (8, 0));
    }

    #[test]
    fn a_mode_with_removed_options_is_read_in_plain_stereo() {
        // 3D, hardware 3D and EAX go; the quality, way and device stay.
        assert_eq!(plain_mode(0x191_1221), 0x1_1221);
        assert_eq!(plain_mode(0x10_1022), 0x1022);
        // An A3D mode: the same mode on DirectSound.
        assert_eq!(plain_mode(0x11_2221), 0x1_1221);
        assert_eq!(plain_mode(0x10_3022), 0x1022);
        // Dolby and more channels are kept.
        assert_eq!(plain_mode(0x2D4_1221), 0x244_1221);
    }
}
