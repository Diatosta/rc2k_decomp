//! DirectSound's device, primary buffer and turn way: what the audio thread decides around them.
//! The COM calls stay the platform's. The sound mode's bits are `audio::modes`'.

use super::modes::{DIRECT_SOUND, MIXER, OWN_BUFFERS};
use crate::sound::clock::TURN_MS;
use crate::system::time::Millis;

/// `audio::reopen_sound`: DirectSound is opened again when the mode's device bits differ
/// from those it was opened with.
pub fn needs_reopen(mode: u32, opened: u32) -> bool {
    (mode ^ opened) & super::modes::DEVICE_BITS != 0
}

/// What `audio::open_sound` is made of.
pub trait Opening {
    type Error;
    fn mode(&mut self) -> u32;
    /// "AUD: open sound" and the GUID logged.
    fn log_open(&mut self, guid: u32) -> Result<(), Self::Error>;
    /// "AUD: open failed rc=" and the code logged.
    fn log_failed(&mut self, code: u32) -> Result<(), Self::Error>;
    /// `DirectSoundCreate`'s result.
    fn create(&mut self, guid: u32) -> i32;
    /// `SetCooperativeLevel` 3 (exclusive) with the window: its result.
    fn cooperate(&mut self) -> i32;
}

/// `audio::open_sound`: logs the GUID; then, only with DirectSound's bit,
/// `DirectSoundCreate` and cooperative level 3. A failure (or no DirectSound bit) logs the
/// code (the GUID, or the call's result) and gives false.
pub fn open_sound<O: Opening>(guid: u32, o: &mut O) -> Result<bool, O::Error> {
    let failed = |o: &mut O, code: u32| o.log_failed(code).map(|_| false);
    o.log_open(guid)?;
    if o.mode() & DIRECT_SOUND == 0 {
        return failed(o, guid);
    }
    let r = o.create(guid);
    if r != 0 {
        return failed(o, r as u32);
    }
    let r = o.cooperate();
    if r != 0 {
        return failed(o, r as u32);
    }
    Ok(true)
}

/// The texts `audio::read_caps` logs between the figures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapsText {
    /// "AUD: sound caps: flgs/pri/min/max:\t"
    Caps,
    /// " maxhw: all/static/stream (free)\t"
    MaxHardware,
}

/// A log entry of `audio::read_caps`: a text, or a field of the caps as hex, as a number, or as a
/// number ending the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapsLog {
    Text(CapsText),
    Hex(u32),
    Int(u32),
    IntLine(u32),
}

/// How many buffers a device offers of each kind.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BufferCounts {
    pub all: u32,
    pub static_buffers: u32,
    pub streaming: u32,
}

/// What the sound device says it can do (the fields of its caps record, in the record's order).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SoundCaps {
    /// `CAPS_EMULATED`, `CAPS_HARDWARE` and the other capability bits.
    pub flags: u32,
    pub min_rate: u32,
    pub max_rate: u32,
    pub primary_buffers: u32,
    /// The hardware mixing buffers the device has.
    pub max_hardware: BufferCounts,
    /// The hardware mixing buffers still free.
    pub free_hardware: BufferCounts,
}

impl SoundCaps {
    /// A device that offers nothing.
    pub const NONE: Self = {
        let none = BufferCounts {
            all: 0,
            static_buffers: 0,
            streaming: 0,
        };
        Self {
            flags: 0,
            min_rate: 0,
            max_rate: 0,
            primary_buffers: 0,
            max_hardware: none,
            free_hardware: none,
        }
    };

    /// What `audio::read_caps` logs, in order: the flags, the primary buffers' count and the
    /// secondary rates and the hardware buffer counts.
    pub fn log(&self) -> [CapsLog; 12] {
        let counts = |c: &BufferCounts| [c.all, c.static_buffers, c.streaming];
        let [mh_all, mh_static, mh_streaming] = counts(&self.max_hardware);
        let [fh_all, fh_static, fh_streaming] = counts(&self.free_hardware);
        [
            CapsLog::Text(CapsText::Caps),
            CapsLog::Hex(self.flags),
            CapsLog::Int(self.primary_buffers),
            CapsLog::Int(self.min_rate),
            CapsLog::IntLine(self.max_rate),
            CapsLog::Text(CapsText::MaxHardware),
            CapsLog::Int(mh_all),
            CapsLog::Int(mh_static),
            CapsLog::Int(mh_streaming),
            CapsLog::Int(fh_all),
            CapsLog::Int(fh_static),
            CapsLog::IntLine(fh_streaming),
        ]
    }
}

/// The primary buffer's volume kept at its making: 1 is none.
pub const NO_KEPT_VOLUME: u32 = 1;

/// `audio::release_primary`: the kept volume to put back, if any (the kept one is then
/// `NO_KEPT_VOLUME`).
pub fn kept_volume(kept: u32) -> Option<u32> {
    (kept != NO_KEPT_VOLUME).then_some(kept)
}

/// `audio::make_primary`: the primary buffer's flags (`DSBCAPS_PRIMARYBUFFER |
/// DSBCAPS_CTRLVOLUME`).
pub const PRIMARY_FLAGS: u32 = 0x81;

/// The loudest master volume.
pub(crate) const LOUDEST: u32 = 0x40;

/// `audio::make_primary`'s master volume: one past `LOUDEST` (unsigned) becomes the kept
/// volume's index (`index`, asked only then), and is stored back (the second answer).
pub fn master_volume(master: u32, index: impl FnOnce() -> u32) -> (u32, bool) {
    if master > LOUDEST {
        (index(), true)
    } else {
        (master, false)
    }
}

/// The turn's way of a mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// The voices' own buffers (`audio::clear_channels`).
    OwnBuffers,
    /// The software mixer on the primary buffer.
    Mixer,
}

/// `audio::open_way` / `close_way`: the way by the mode's bits (the own buffers first);
/// None for neither.
pub fn way(mode: u32) -> Option<Way> {
    if mode & OWN_BUFFERS != 0 {
        Some(Way::OwnBuffers)
    } else if mode & MIXER != 0 {
        Some(Way::Mixer)
    } else {
        None
    }
}

/// `audio::set_up_primary_mixer`'s formats tried in turn: the mode's, then with eight bits
/// (0x10 in its 0xF0 bits), then mono too (0x100 in its 0xF00 bits).
pub fn mixer_formats(mode: u32) -> [u32; 3] {
    let eight = (mode & !0xF0) | 0x10;
    [mode, eight, (eight & !0xF00) | 0x100]
}

/// The mixer's figures from the format's rate and block align (its low word): the most a
/// turn mixes (rate x 2 / 50 x block: 40 ms, wrapping) and the shift (block / 2).
pub fn mixer_figures(rate: u32, block_align: u32) -> (u32, u32) {
    let block = block_align & 0xFFFF;
    let most = (rate.wrapping_add(rate) / 50).wrapping_mul(block);
    (most, block >> 1)
}

/// The caps' flag of emulation.
pub const CAPS_EMULATED: u32 = 0x20;

/// `audio::start`: the modes are kept only when both are set (the menus' asked only with a
/// race mode).
pub fn modes_kept(race: u32, menu: impl FnOnce() -> u32) -> bool {
    race != 0 && menu() != 0
}

/// `audio::thread`'s sleep before a turn: what is left of `TURN_MS` since the last turn's
/// tick (signed), at least 1.
pub fn turn_sleep(last: Millis, now: Millis) -> u32 {
    let left = TURN_MS.wrapping_sub(now.since(last));
    if (left as i32) > 0 { left } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caps_log_lists_the_fields_in_the_records_order() {
        let caps = SoundCaps {
            flags: 0x11,
            min_rate: 100,
            max_rate: 200,
            primary_buffers: 1,
            max_hardware: BufferCounts {
                all: 2,
                static_buffers: 3,
                streaming: 4,
            },
            free_hardware: BufferCounts {
                all: 5,
                static_buffers: 6,
                streaming: 7,
            },
        };
        let log = caps.log();
        assert_eq!(log[1], CapsLog::Hex(0x11));
        assert_eq!(
            log[2..5],
            [CapsLog::Int(1), CapsLog::Int(100), CapsLog::IntLine(200)]
        );
        let numbers: Vec<u32> = log
            .iter()
            .filter_map(|e| match e {
                CapsLog::Int(n) | CapsLog::IntLine(n) => Some(*n),
                _ => None,
            })
            .collect();
        assert_eq!(numbers, [1, 100, 200, 2, 3, 4, 5, 6, 7]);
        assert_eq!(log[11], CapsLog::IntLine(7));
    }

    struct Fake {
        mode: u32,
        create: i32,
        cooperate: i32,
        log: Vec<(char, u32)>,
    }

    impl Opening for Fake {
        type Error = ();
        fn mode(&mut self) -> u32 {
            self.mode
        }
        fn log_open(&mut self, guid: u32) -> Result<(), ()> {
            self.log.push(('o', guid));
            Ok(())
        }
        fn log_failed(&mut self, code: u32) -> Result<(), ()> {
            self.log.push(('f', code));
            Ok(())
        }
        fn create(&mut self, guid: u32) -> i32 {
            self.log.push(('c', guid));
            self.create
        }
        fn cooperate(&mut self) -> i32 {
            self.log.push(('l', 0));
            self.cooperate
        }
    }

    fn fake(mode: u32) -> Fake {
        Fake {
            mode,
            create: 0,
            cooperate: 0,
            log: Vec::new(),
        }
    }

    #[test]
    fn opening() {
        let mut f = fake(0x1000);
        assert_eq!(open_sound(7, &mut f), Ok(true));
        assert_eq!(f.log, [('o', 7), ('c', 7), ('l', 0)].to_vec());
        // A mode without DirectSound's bit opens nothing.
        let mut f = fake(0x2000);
        assert_eq!(open_sound(7, &mut f), Ok(false));
        assert_eq!(f.log, [('o', 7), ('f', 7)].to_vec());
        let mut f = fake(0x1000);
        f.create = -5;
        assert_eq!(open_sound(0, &mut f), Ok(false));
        assert_eq!(f.log.last(), Some(&('f', 0xFFFF_FFFB)));
        assert!(needs_reopen(0x1000, 0x2000) && !needs_reopen(0x1_1000, 0x1000));
    }

    #[test]
    fn primary_and_way() {
        assert_eq!(master_volume(0x40, || 9), (0x40, false));
        assert_eq!(master_volume(0x41, || 9), (9, true));
        assert_eq!(way(0x5_0000), Some(Way::OwnBuffers));
        assert_eq!((way(0x4_0000), way(0x2_0000)), (Some(Way::Mixer), None));
        assert_eq!(mixer_formats(0x4_1224), [0x4_1224, 0x4_1214, 0x4_1114]);
        assert_eq!(mixer_figures(22050, 0x7_0004), (3528, 2));
        assert_eq!((kept_volume(1), kept_volume(0)), (None, Some(0)));
    }

    #[test]
    fn probe() {
        let sleep = |last: u32, now: u32| turn_sleep(Millis::new(last), Millis::new(now));
        assert_eq!((sleep(100, 107), sleep(100, 120)), (13, 1));
        assert_eq!(sleep(100, 90), 30);
        // The clock wrapping between the turns.
        assert_eq!(sleep(0xFFFF_FFFA, 0x04), 10);
        assert_eq!(sleep(0xFFFF_FFF0, 0x10), 1);
        assert!(modes_kept(1, || 1) && !modes_kept(0, || unreachable!()));
    }
}
