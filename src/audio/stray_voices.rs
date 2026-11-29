//! A diagnostic: a sound is sometimes heard stuck over everything, one that even a pause does not
//! stop. A sound only stops through the playing and stopping lists, so a buffer that plays while
//! its voice is on neither list can never be stopped. Once a second, after the turn's update (the
//! voices' own buffers' way only), every voice whose buffer plays is looked for on the two
//! lists; one on neither is logged once ("audio: stray voice") until it is quiet again.

use crate::audio::own::AudioOwn;
use crate::audio::voices::{VOICES, voice_of};
use crate::program_log::log;
use rc2k_core::audio::device::Way;
use rc2k_core::audio::modes::OWN_BUFFERS;
use std::collections::HashSet;
use std::sync::Mutex;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicU32, Ordering};

/// The turns between two checks (a turn is 20 ms).
const EVERY: u32 = 50;

static TURNS: AtomicU32 = AtomicU32::new(0);
/// The strays already logged.
static LOGGED: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// A list's voices, from the head `head` holds (at most the pool's count).
fn list(state: &AudioOwn, head: u32) -> HashSet<u32> {
    let mut out = HashSet::new();
    let mut at = head;
    while at != 0 && out.len() <= VOICES as usize && out.insert(at) {
        at = voice_of(state, at).next;
    }
    out
}

/// The voices on the playing and stopping lists (the debug UI's, on the audio thread).
pub fn on_lists(state: &AudioOwn) -> (u32, u32) {
    (
        list(state, state.vars().playing_voices).len() as u32,
        list(state, state.vars().stopping_voices).len() as u32,
    )
}

/// Called after each turn's update.
pub fn check(state: &AudioOwn) {
    if !TURNS.fetch_add(1, Ordering::Relaxed).is_multiple_of(EVERY) {
        return;
    }
    if !state.facts.sound_mode.get().contains(OWN_BUFFERS) {
        return;
    }
    let (playing, stopping) = (
        list(state, state.vars().playing_voices),
        list(state, state.vars().stopping_voices),
    );
    let listed: HashSet<u32> = playing.union(&stopping).copied().collect();
    let count = state.facts.voice_count.load(Relaxed).min(VOICES);
    let mut strays = Vec::new();
    for n in 0..count {
        let at = crate::audio::voices::voice_id(n);
        let v = voice_of(state, at);
        if v.way != Some(Way::OwnBuffers) || v.buffer.is_none() || listed.contains(&at) {
            continue;
        }
        if crate::audio::buffer_play::is_playing(&v).is_ok_and(|playing| playing) {
            strays.push(n);
            let mut logged = LOGGED.lock().unwrap();
            if !logged.contains(&n) {
                logged.push(n);
                log(&format!(
                    "audio: stray voice {n} (sound {:#x}, kind {:?}, state {:?}, channel {:#x}, next {:#x}, volume {:#x}, priority {}) plays on neither list; the playing list holds {}, the stopping list {}",
                    v.sound,
                    v.kind,
                    v.state,
                    v.channel,
                    v.next,
                    v.volume,
                    v.priority,
                    playing.len(),
                    stopping.len()
                ));
            }
        }
    }
    LOGGED.lock().unwrap().retain(|n| strays.contains(n));
}
