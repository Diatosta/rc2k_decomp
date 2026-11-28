//! The next voice of the pool and the count + 1; with `VOICES` in use fatal error.

use crate::audio::own::AudioOwn;
use crate::errors::{FatalError, Refused};
use std::sync::atomic::Ordering::Relaxed;

pub fn new_voice(state: &AudioOwn) -> Result<u32, Refused> {
    let mut n = state.facts.voice_count.load(Relaxed);
    let Some(place) = rc2k_core::audio::voices::new_voice(&mut n) else {
        return Err(FatalError {
            code: rc2k_core::audio::voices::POOL_USED_UP,
            message: "",
        }
        .into());
    };
    state.facts.voice_count.store(n, Relaxed);
    Ok(crate::audio::voices::voice_id(place))
}
