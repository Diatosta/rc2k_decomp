//! The cars' race sounds that are whole-number logic: the spoken cue queue, the timed slots, the
//! one-off hit and cue sounds and the voices' marks.

use crate::Invalid;
use crate::race::cars::DriverKind;

/// The two speech cues that are very long: after one the next cue is held off by `LONG_CUE_PAUSE`.
const LONG_CUE_SOUNDS: [u32; 2] = [0x13F, 0x140];
/// The ms added to a long cue's due time.
const LONG_CUE_PAUSE: u32 = 0x100_0000;

/// A rate or volume that means the sample's own (-0x6F).
pub const OWN: u32 = 0xFFFF_FF91;
/// The word that stands for "no sound" where a sound is kept as a word (-2): the sound objects'
/// words of the differential tests, the debug watch and the voices' words.
pub const NONE: u32 = 0xFFFF_FFFE;

/// A sound kept as a word, as an optional sound (`NONE`: none).
pub fn sound_from_word(word: u32) -> Option<u32> {
    (word != NONE).then_some(word)
}

/// An optional sound as the word it is kept as (`NONE` for none).
pub fn sound_to_word(sound: Option<u32>) -> u32 {
    sound.unwrap_or(NONE)
}

/// The word of a cue queue's place when none is begun (-1).
const NO_PLACE_WORD: u32 = u32::MAX;
/// The most cues a queue holds.
pub(crate) const MOST_CUES: u32 = 16;
/// The most sounds a cue holds.
pub(crate) const MOST_SOUNDS: u32 = 6;

/// A spoken cue (0x20 bytes in the game's layout).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cue {
    pub first: u32,
    /// How many of `sounds` it has.
    pub count: u32,
    pub sounds: [u32; 6],
}

/// A car's queue of spoken cues (the sound object's queue of 0x210 bytes;
/// `physics::queue_sound_cue` fills it).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CueQueue {
    pub first: u32,
    /// The place in the first cue (none: none begun).
    pub place: Option<u32>,
    /// When the next sound is due.
    pub due: u32,
    pub count: u32,
    pub cues: [Cue; 16],
}

impl CueQueue {
    /// From the game's 0x84 dwords.
    pub fn from_words(w: &[u32; 0x84]) -> Self {
        let mut q = CueQueue {
            first: w[0],
            place: (w[1] != NO_PLACE_WORD).then_some(w[1]),
            due: w[2],
            count: w[3],
            ..CueQueue::default()
        };
        for (k, cue) in q.cues.iter_mut().enumerate() {
            let c = &w[4 + 8 * k..12 + 8 * k];
            *cue = Cue {
                first: c[0],
                count: c[1],
                sounds: c[2..8].try_into().unwrap(),
            };
        }
        q
    }

    /// As the game's 0x84 dwords.
    pub fn to_words(&self) -> [u32; 0x84] {
        let mut w = [0u32; 0x84];
        w[..4].copy_from_slice(&[
            self.first,
            self.place.unwrap_or(NO_PLACE_WORD),
            self.due,
            self.count,
        ]);
        for (k, cue) in self.cues.iter().enumerate() {
            w[4 + 8 * k] = cue.first;
            w[5 + 8 * k] = cue.count;
            w[6 + 8 * k..12 + 8 * k].copy_from_slice(&cue.sounds);
        }
        w
    }
}

/// What a drop did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dropped {
    /// No cue at the place: the count as it is.
    None { count: u32 },
    /// The last cue dropped: the count left.
    Last { count: u32 },
    /// The cues after it moved up.
    Moved,
}

/// The cue at `place` taken out, the ones after it moved up. Refused: more than 16.
pub fn drop_cue(q: &mut CueQueue, place: u32) -> Result<Dropped, Invalid> {
    if q.count > MOST_CUES {
        return Err(Invalid("a cue queue of more than 16"));
    }
    if place >= q.count {
        return Ok(Dropped::None { count: q.count });
    }
    q.count -= 1;
    if place >= q.count {
        return Ok(Dropped::Last { count: q.count });
    }
    let (at, end) = (place as usize, q.count as usize);
    q.cues.copy_within(at + 1..end + 1, at);
    Ok(Dropped::Moved)
}

/// What a turn of the cue queue did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CueTurn {
    /// The object not in use.
    NotInUse,
    /// No cue queued.
    Empty,
    /// The next sound not due yet.
    NotDue,
    /// The cues ran out: the place looked at last.
    RanOut { place: u32 },
    /// This sound to play (the caller sends it at the sample's own volume).
    Play { sound: u32 },
}

/// A turn of a car's cue queue at `clock`: once the next sound is due (or none begun) the place
/// moves on; a played-out cue is dropped and the next begun. A place's sound is due again after its
/// length (`duration`, at the sample's own rate) and 25 ms (sounds 0x13F and 0x140: never).
/// `drop(q, place)` takes the first cue out, given the place it was at. Refused before anything:
/// more than 16 cues, a cue of more than six sounds, or what `duration` and `drop` refuse.
pub fn cue_turn<E: From<Invalid>>(
    q: &mut CueQueue,
    in_use: bool,
    clock: u32,
    duration: impl FnOnce(u32) -> Result<u32, E>,
    mut drop: impl FnMut(&mut CueQueue, u32) -> Result<(), E>,
) -> Result<CueTurn, E> {
    if !in_use {
        return Ok(CueTurn::NotInUse);
    }
    if q.count == 0 {
        return Ok(CueTurn::Empty);
    }
    if q.count > MOST_CUES {
        return Err(Invalid("a cue queue of more than 16").into());
    }
    if q.cues[..q.count as usize]
        .iter()
        .any(|c| c.count > MOST_SOUNDS)
    {
        return Err(Invalid("a cue of more than six sounds").into());
    }
    if q.place.is_some() && (clock.wrapping_sub(q.due) as i32) < 0 {
        return Ok(CueTurn::NotDue);
    }
    let mut place = q.place.map_or(0, |at| at.wrapping_add(1));
    q.place = Some(place);
    while place >= q.cues[0].count {
        drop(q, place)?;
        q.place = Some(0);
        if q.count == 0 {
            q.place = None;
            return Ok(CueTurn::RanOut { place });
        }
        place = 0;
    }
    let sound = q.cues[0].sounds[place as usize];
    q.due = duration(sound)?.wrapping_add(0x19).wrapping_add(clock);
    if LONG_CUE_SOUNDS.contains(&sound) {
        q.due = q.due.wrapping_add(LONG_CUE_PAUSE);
    }
    Ok(CueTurn::Play { sound })
}

/// A timed slot of the race's sounds: six dwords.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TimedSlot {
    pub sound: u32,
    /// Whether it is asked to start (cleared by the slot's turn).
    pub start: bool,
    pub playing: bool,
    /// When it ends.
    pub ends: u32,
    pub volume: u32,
    /// `OWN`: the sample's own.
    pub rate: u32,
}

/// The sound that starts even while playing.
pub(crate) const ALWAYS_STARTS: u32 = 0xE9;

/// What a slot's turn did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotTurn {
    Nothing,
    /// Looked at the clock (its end may have come: not playing then).
    Checked,
    /// Started: the volume and rate to send it with, and its end.
    Start {
        volume: u32,
        rate: u32,
        ends: u32,
    },
}

/// A slot's turn at `clock`: asked to start, it starts unless playing (sound 0xE9 even then) with
/// its volume and rate (`settings`), ending at the clock plus its length (`duration`). Else a
/// playing one stops once the clock is at or past its end. Refuses what the two refuse, before
/// anything is written.
pub fn slot_turn<E>(
    s: &mut TimedSlot,
    clock: u32,
    settings: impl FnOnce(u32, u32, u32) -> Result<(u32, u32), E>,
    duration: impl FnOnce(u32, u32) -> Result<u32, E>,
) -> Result<SlotTurn, E> {
    if s.start {
        if s.sound == ALWAYS_STARTS || !s.playing {
            let (volume, rate) = settings(s.sound, s.volume, s.rate)?;
            let ends = duration(s.sound, rate)?.wrapping_add(clock);
            s.start = false;
            s.ends = ends;
            s.playing = true;
            return Ok(SlotTurn::Start { volume, rate, ends });
        }
        s.start = false;
    } else if !s.playing {
        return Ok(SlotTurn::Nothing);
    }
    if (clock.wrapping_sub(s.ends) as i32) >= 0 {
        s.playing = false;
    }
    Ok(SlotTurn::Checked)
}

/// What a one-off sound's turn did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OneOff {
    /// Taken, but too quiet: nothing sent.
    Quiet { volume: u32, rate: u32 },
    /// Taken, and stopped (a volume of 0, the cue sound).
    Stop { volume: u32, rate: u32 },
    /// Taken, to be played at its place.
    Play { volume: u32, rate: u32 },
}

/// A car's one-off sound (`waiting`, none when nothing waits) taken, with its volume and the sample's own rate
/// (`settings`; none when nothing waits): under `least` (4 for a hit, 1 for a cue) it is not played, and with `stop_quiet`
/// (the cue) stopped instead. `record` refuses a sound past the samples, before anything.
pub fn one_off<E>(
    waiting: &mut Option<u32>,
    volume: u32,
    least: u32,
    stop_quiet: bool,
    record: impl FnOnce(u32) -> Result<(), E>,
    settings: impl FnOnce(u32, u32, u32) -> Result<(u32, u32), E>,
) -> Result<Option<(u32, OneOff)>, E> {
    let Some(sound) = *waiting else {
        return Ok(None);
    };
    record(sound)?;
    *waiting = None;
    let (volume, rate) = settings(sound, volume, OWN)?;
    Ok(Some((
        sound,
        if volume >= least {
            OneOff::Play { volume, rate }
        } else if stop_quiet {
            OneOff::Stop { volume, rate }
        } else {
            OneOff::Quiet { volume, rate }
        },
    )))
}

/// A whole number as an `f32`.
pub fn from_int(v: i32) -> u32 {
    (v as f32).to_bits()
}

/// A car's voice marks by its car's kind (`kind`) and its place `n`: (whether it
/// sounds, and its voice when set: 0, or !n for a computer's car).
pub fn voice_mark(n: u32, driver: DriverKind) -> (bool, Option<u32>) {
    match driver {
        DriverKind::Empty => (false, None),
        DriverKind::Player => (true, Some(0)),
        DriverKind::Computer => (true, Some(!n)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(sounds: &[u32]) -> Cue {
        let mut c = Cue {
            count: sounds.len() as u32,
            ..Cue::default()
        };
        c.sounds[..sounds.len()].copy_from_slice(sounds);
        c
    }

    #[test]
    fn cues() {
        let mut q = CueQueue {
            place: None,
            count: 2,
            ..CueQueue::default()
        };
        q.cues[0] = cue(&[10, 11]);
        q.cues[1] = cue(&[0x13F]);
        assert_eq!(CueQueue::from_words(&q.to_words()), q);
        let d = |_| Ok::<u32, Invalid>(100);
        let x = |q: &mut CueQueue, _| drop_cue(q, 0).map(|_| ());
        assert_eq!(
            cue_turn(&mut q, true, 1000, d, x),
            Ok(CueTurn::Play { sound: 10 })
        );
        assert_eq!((q.place, q.due), (Some(0), 1125));
        assert_eq!(cue_turn(&mut q, true, 1124, d, x), Ok(CueTurn::NotDue));
        assert_eq!(
            cue_turn(&mut q, true, 1125, d, x),
            Ok(CueTurn::Play { sound: 11 })
        );
        assert_eq!(
            cue_turn(&mut q, true, 1300, d, x),
            Ok(CueTurn::Play { sound: 0x13F })
        );
        assert_eq!((q.count, q.due), (1, 1425 + 0x100_0000));
        q.due = 0;
        assert_eq!(
            cue_turn(&mut q, true, 2000, d, x),
            Ok(CueTurn::RanOut { place: 1 })
        );
        assert_eq!(q.place, None);
        assert_eq!(cue_turn(&mut q, false, 0, d, x), Ok(CueTurn::NotInUse));
        let mut q = CueQueue {
            count: 3,
            ..CueQueue::default()
        };
        q.cues[1].first = 5;
        q.cues[2].first = 6;
        assert_eq!(drop_cue(&mut q, 0), Ok(Dropped::Moved));
        assert_eq!((q.count, q.cues[0].first, q.cues[1].first), (2, 5, 6));
        assert_eq!(drop_cue(&mut q, 4), Ok(Dropped::None { count: 2 }));
    }

    #[test]
    fn slots_and_one_offs() {
        let set = |_, v, r| Ok::<_, ()>((v, r));
        let mut s = TimedSlot {
            sound: 3,
            start: true,
            volume: 9,
            rate: 7,
            ..TimedSlot::default()
        };
        assert_eq!(
            slot_turn(&mut s, 100, set, |_, _| Ok(50)),
            Ok(SlotTurn::Start {
                volume: 9,
                rate: 7,
                ends: 150
            })
        );
        assert_eq!(
            slot_turn(&mut s, 149, set, |_, _| Ok(50)),
            Ok(SlotTurn::Checked)
        );
        assert!(s.playing);
        assert_eq!(
            slot_turn(&mut s, 150, set, |_, _| Ok(50)),
            Ok(SlotTurn::Checked)
        );
        assert!(!s.playing);
        assert_eq!(
            slot_turn(&mut s, 150, set, |_, _| Ok(50)),
            Ok(SlotTurn::Nothing)
        );
        let mut w = Some(5);
        assert_eq!(
            one_off(
                &mut w,
                3,
                4,
                false,
                |_| Ok::<_, ()>(()),
                |_, v, _| Ok((v, 1))
            ),
            Ok(Some((5, OneOff::Quiet { volume: 3, rate: 1 })))
        );
        assert_eq!(w, None);
        let mut w = Some(5);
        assert_eq!(
            one_off(
                &mut w,
                0,
                1,
                true,
                |_| Ok::<_, ()>(()),
                |_, v, _| Ok((v, 1))
            ),
            Ok(Some((5, OneOff::Stop { volume: 0, rate: 1 })))
        );
        assert_eq!(
            one_off(
                &mut w,
                3,
                4,
                false,
                |_| Ok::<_, ()>(()),
                |_, v, _| Ok((v, 1))
            ),
            Ok(None)
        );
        assert_eq!(voice_mark(2, DriverKind::Computer), (true, Some(!2)));
        assert_eq!(sound_from_word(NONE), None);
        assert_eq!(sound_from_word(7), Some(7));
        assert_eq!(sound_to_word(None), NONE);
        assert_eq!(sound_to_word(Some(7)), 7);
        let q = CueQueue {
            place: None,
            ..CueQueue::default()
        };
        assert_eq!(CueQueue::from_words(&q.to_words()).place, None);
        assert_eq!(q.to_words()[1], u32::MAX);
        assert_eq!(from_int(-3), (-3.0f32).to_bits());
    }
}
