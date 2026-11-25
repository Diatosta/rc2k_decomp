//! Releases DirectSound's voice manager (its property set) if there is one.

use crate::audio::own::AudioOwn;

pub(super) fn release_voice_manager(state: &AudioOwn) {
    let object = state.vars().voice_manager;
    if object != 0 {
        crate::platform::sound::release(object);
        state.vars_mut().voice_manager = 0;
    }
}
