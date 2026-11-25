//! Releases the EAX property set if there is one, and sets the room asked for and the room set
//! back to 6.

use crate::audio::own::AudioOwn;

/// The property set released, and the room asked for and the room set back to 6.
pub(super) fn release_eax(state: &AudioOwn) {
    let object = state.vars().eax_properties;
    if object != 0 {
        crate::platform::sound::release(object);
        state.vars_mut().eax_properties = 0;
        state.vars_mut().eax_room = 6;
        state.vars_mut().eax_room_set = 6;
    }
}
