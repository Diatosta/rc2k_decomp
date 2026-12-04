//! The sound device, primary buffer and turn way: what the audio thread decides around them. The
//! sound output itself is the platform's. The sound mode's bits are `audio::modes`'.

use super::modes::{MIXER, OWN_BUFFERS, SoundMode};
use crate::sound::clock::TURN_MS;
use crate::system::time::Millis;

/// `audio::reopen_sound`: the sound device is opened again when the mode's device bits differ
/// from those it was opened with.
pub fn needs_reopen(mode: SoundMode, opened: SoundMode) -> bool {
    mode.device_differs(opened)
}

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
pub fn way(mode: SoundMode) -> Option<Way> {
    if mode.contains(OWN_BUFFERS) {
        Some(Way::OwnBuffers)
    } else if mode.contains(MIXER) {
        Some(Way::Mixer)
    } else {
        None
    }
}

/// `audio::set_up_primary_mixer`'s formats tried in turn: the mode's, then with eight bits
/// (0x10 in its 0xF0 bits), then mono too (0x100 in its 0xF00 bits).
pub fn mixer_formats(mode: SoundMode) -> [SoundMode; 3] {
    let eight = (mode.bits() & !0xF0) | 0x10;
    [
        mode,
        SoundMode::from_bits(eight),
        SoundMode::from_bits((eight & !0xF00) | 0x100),
    ]
}

/// The mixer's figures from the format's rate and block align (its low word): the most a
/// turn mixes (rate x 2 / 50 x block: 40 ms, wrapping) and the shift (block / 2).
pub fn mixer_figures(rate: u32, block_align: u32) -> (u32, u32) {
    let block = block_align & 0xFFFF;
    let most = (rate.wrapping_add(rate) / 50).wrapping_mul(block);
    (most, block >> 1)
}

/// `audio::start`: the modes are kept only when both are set (the menus' asked only with a
/// race mode).
pub fn modes_kept(race: SoundMode, menu: impl FnOnce() -> SoundMode) -> bool {
    race.is_some() && menu().is_some()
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
    fn reopening() {
        let mode = SoundMode::from_bits;
        assert!(
            needs_reopen(mode(0x1000), mode(0x2000)) && !needs_reopen(mode(0x1_1000), mode(0x1000))
        );
    }

    #[test]
    fn primary_and_way() {
        assert_eq!(master_volume(0x40, || 9), (0x40, false));
        assert_eq!(master_volume(0x41, || 9), (9, true));
        let mode = SoundMode::from_bits;
        assert_eq!(way(mode(0x5_0000)), Some(Way::OwnBuffers));
        assert_eq!(
            (way(mode(0x4_0000)), way(mode(0x2_0000))),
            (Some(Way::Mixer), None)
        );
        assert_eq!(
            mixer_formats(mode(0x4_1224)),
            [mode(0x4_1224), mode(0x4_1214), mode(0x4_1114)]
        );
        assert_eq!(mixer_figures(22050, 0x7_0004), (3528, 2));
    }

    #[test]
    fn probe() {
        let sleep = |last: u32, now: u32| turn_sleep(Millis::new(last), Millis::new(now));
        assert_eq!((sleep(100, 107), sleep(100, 120)), (13, 1));
        assert_eq!(sleep(100, 90), 30);
        // The clock wrapping between the turns.
        assert_eq!(sleep(0xFFFF_FFFA, 0x04), 10);
        assert_eq!(sleep(0xFFFF_FFF0, 0x10), 1);
        let one = SoundMode::from_bits(1);
        assert!(modes_kept(one, || one) && !modes_kept(SoundMode::NONE, || unreachable!()));
    }
}
