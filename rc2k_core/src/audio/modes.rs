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
use serde::{Deserialize, Serialize};

/// A sound mode: how sound is produced, as the bits the saved options and the settings hold (every
/// 32-bit value is one, so a file's number is kept as it is). `contains` asks for named bits
/// (`OWN_BUFFERS`, `MIXER`, `DIRECT_SOUND`, `MORE_CHANNELS`, `DOLBY`), the rest of the number is
/// the quality and the device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SoundMode(u32);

impl SoundMode {
    /// No mode (not chosen yet, or sound off).
    pub const NONE: SoundMode = SoundMode(0);

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Whether any mode is set (a mode of 0 is none).
    pub const fn is_some(self) -> bool {
        self.0 != 0
    }

    /// Whether every bit of `bits` is set (the named bits are single bits).
    pub const fn contains(self, bits: SoundMode) -> bool {
        self.0 & bits.0 == bits.0
    }

    /// The mode with the bits of `bits` set.
    pub const fn with(self, bits: SoundMode) -> Self {
        Self(self.0 | bits.0)
    }

    /// The mode without the bits of `bits`.
    pub const fn without(self, bits: SoundMode) -> Self {
        Self(self.0 & !bits.0)
    }

    /// The mode's quality byte: the sample rate, bits and channels.
    pub const fn quality(self) -> u32 {
        self.0 & 0xFF
    }

    /// Whether the way bits (own buffers, mixer) are all clear.
    const fn has_no_way(self) -> bool {
        self.0 & WAY_BITS == 0
    }

    /// Whether the device bits are all clear.
    const fn has_no_device(self) -> bool {
        self.0 & DEVICE_BITS == 0
    }

    /// Whether `other` names another device.
    pub const fn device_differs(self, other: SoundMode) -> bool {
        (self.0 ^ other.0) & DEVICE_BITS != 0
    }
}

/// The device bits, and the one device there is (DirectSound's stand-in).
const DEVICE_BITS: u32 = 0xF000;
pub const DIRECT_SOUND: SoundMode = SoundMode(0x1000);
/// The device bit of Aureal's A3D, which is no longer a device.
const A3D: SoundMode = SoundMode(0x2000);
/// The way bits: the voices' own buffers, or the software mixer on the primary buffer (also what
/// Dolby needs).
const WAY_BITS: u32 = 0xF_0000;
pub const OWN_BUFFERS: SoundMode = SoundMode(0x1_0000);
pub const MIXER: SoundMode = SoundMode(0x4_0000);
/// Sixteen mixer channels instead of eight.
pub const MORE_CHANNELS: SoundMode = SoundMode(0x40_0000);
/// The surround mode (the game mixes the channels itself, with the left side's pan inverted).
pub const DOLBY: SoundMode = SoundMode(0x200_0000);

/// The bits of the modes the original's 3D sound had: 3D placing, hardware 3D buffers, EAX. They
/// are gone, and a mode that names them is read as the same mode in plain stereo.
const REMOVED_BITS: SoundMode = SoundMode(0x10_0000 | 0x80_0000 | 0x100_0000);

/// A saved sound mode in plain stereo: the bits of 3D sound, hardware 3D buffers and EAX
/// cleared, and one that names Aureal's A3D on DirectSound in its place (quality, channels and
/// Dolby kept).
pub fn plain_mode(mode: SoundMode) -> SoundMode {
    let mode = mode.without(REMOVED_BITS);
    if mode.contains(A3D) {
        mode.without(A3D).with(DIRECT_SOUND)
    } else {
        mode
    }
}

/// The menus' sound mode.
pub const MENU_MODE: SoundMode = SoundMode(0x1_1221);

/// The quality modes.
pub(crate) const QUALITIES: u32 = 4;

/// The sound mode of each quality, which the advanced page's first choice picks from.
pub const QUALITY_MODES: [SoundMode; QUALITIES as usize] = [
    SoundMode(0x212),
    SoundMode(0x222),
    SoundMode(0x221),
    SoundMode(0x220),
];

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
    /// Whether the options were filled from the race's mode.
    pub kept: bool,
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
    Menu(SoundMode),
    Race(SoundMode),
}

/// Chooses the race's mode and the menus' (`MENU_MODE`) from the options; `qualities` are the
/// sound modes of the four qualities.
pub fn choose_modes(
    o: &mut AudioOptions,
    race: &mut SoundMode,
    menu: &mut SoundMode,
    qualities: &[SoundMode; QUALITIES as usize],
    mut log: impl FnMut(Logged),
) -> Result<(), Invalid> {
    if !o.kept {
        o.kept = true;
        let mode = *race;
        o.applied = AudioChoices {
            quality: (0..3u32)
                .find(|&n| mode.quality() == qualities[n as usize].quality())
                .unwrap_or(3),
            channels: u32::from(mode.contains(MORE_CHANNELS)),
            dolby: u32::from(mode.contains(DOLBY)),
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
        mode = mode.with(MORE_CHANNELS);
    }
    if a.dolby != 0 {
        mode = mode.with(DOLBY).with(MIXER);
    }
    if mode.has_no_way() {
        mode = mode.with(OWN_BUFFERS);
    }
    if mode.has_no_device() {
        mode = mode.with(DIRECT_SOUND);
    }
    *race = mode;
    *menu = MENU_MODE;
    log(Logged::NewModes);
    log(Logged::Menu(*menu));
    log(Logged::Race(*race));
    Ok(())
}

/// The mixer channels of a sound mode (`audio::set_mode`): 8, 0x10 with `MORE_CHANNELS`.
pub fn channels(mode: SoundMode) -> u32 {
    if mode.contains(MORE_CHANNELS) {
        0x10
    } else {
        8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUALITIES_MODES: [SoundMode; 4] = [
        SoundMode(0x21),
        SoundMode(0x22),
        SoundMode(0x24),
        SoundMode(0x28),
    ];

    #[test]
    fn modes() {
        let mut o = AudioOptions::default();
        let (mut race, mut menu) = (SoundMode(0x1_1022), SoundMode::NONE);
        choose_modes(&mut o, &mut race, &mut menu, &QUALITIES_MODES, |_| {}).unwrap();
        assert_eq!((o.kept, o.applied.quality, o.choice), (true, 1, o.applied));
        // Channels chosen: the mode built.
        o.choice.channels = 1;
        let mut logged = Vec::new();
        choose_modes(&mut o, &mut race, &mut menu, &QUALITIES_MODES, |l| {
            logged.push(l);
        })
        .unwrap();
        assert_eq!(
            race,
            SoundMode(0x22)
                .with(MORE_CHANNELS)
                .with(OWN_BUFFERS)
                .with(DIRECT_SOUND)
        );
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
        assert_eq!(
            race,
            SoundMode(0x22)
                .with(MORE_CHANNELS)
                .with(DOLBY)
                .with(MIXER)
                .with(DIRECT_SOUND)
        );
        o.choice.quality = 4;
        assert!(choose_modes(&mut o, &mut race, &mut menu, &QUALITIES_MODES, |_| {}).is_err());
    }

    #[test]
    fn the_first_call_reads_the_race_mode() {
        let mut o = AudioOptions::default();
        let (mut race, mut menu) = (SoundMode(0x204_1000 | 0x40_0000 | 0x28), SoundMode::NONE);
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
        assert_eq!((channels(OWN_BUFFERS), channels(MORE_CHANNELS)), (8, 0x10));
    }

    #[test]
    fn a_mode_with_removed_options_is_read_in_plain_stereo() {
        // 3D, hardware 3D and EAX go; the quality, way and device stay.
        assert_eq!(plain_mode(SoundMode(0x191_1221)), SoundMode(0x1_1221));
        assert_eq!(plain_mode(SoundMode(0x10_1022)), SoundMode(0x1022));
        // An A3D mode: the same mode on DirectSound.
        assert_eq!(plain_mode(SoundMode(0x11_2221)), SoundMode(0x1_1221));
        assert_eq!(plain_mode(SoundMode(0x10_3022)), SoundMode(0x1022));
        // Dolby and more channels are kept.
        assert_eq!(plain_mode(SoundMode(0x2D4_1221)), SoundMode(0x244_1221));
    }
}
