//! The inspection's two fades (`menu::fade_in`, `menu::fade_out`): frames of
//! `menu::fade_frame` (`screens::run_frame`) for `state.menus.fade_length` milliseconds, the fade
//! quad's see-through going from 0 up to (in) or from the fade's full see-through down
//! (out) with the time gone since the fade started.

use crate::errors::{BadInput, FatalError, Refused};
use crate::owners::Owners;

const DIVIDE_BY_ZERO: FatalError = FatalError {
    code: 0x80701010,
    message: "",
};

/// `screens::run_frame` with `menu::fade_frame`: the messages, then (unless
/// quitting) the frame.
fn frame(o: Owners<'static>) -> Result<(), Refused> {
    match crate::shell::frame::run_frame_now(o, || crate::menu::fade_frame::fade_frame(o)) {
        Some(made) => made.map(|_| ()),
        None => Ok(()),
    }
}

/// A fade: `out` the way.
pub fn fade(o: Owners<'static>, out: bool) -> Result<(), Refused> {
    let screens = &o.menus.screens;
    use rc2k_core::menu::fades::{self, Stop};
    use rc2k_core::system::time::Millis;
    let length: u32 = screens.state.read().menus.fade_length;
    if fades::too_short(length) {
        return Err(BadInput("a fade shorter than 100 ms: the original divides by 0").into());
    }
    {
        screens.state.write().menus.fade_start =
            crate::clock::tick_count::tick_count(&o.system.session.picture_clock).get();
        screens.state.write().menus.fade_see =
            fades::first_see(out, screens.state.read().service_ui.fade_full);
        frame(o)?;
        loop {
            let gone = crate::clock::tick_count::tick_count(&o.system.session.picture_clock)
                .since(Millis::new(screens.state.read().menus.fade_start));
            screens.state.write().menus.fade_gone = gone;
            // The length and the full see-through are read only where they are needed.
            let made = if gone != 0 || out {
                fades::step(
                    gone,
                    screens.state.read().menus.fade_length,
                    || screens.state.read().service_ui.fade_full,
                    out,
                )
            } else {
                Ok(None)
            };
            match made {
                Ok(Some(see)) => screens.state.write().menus.fade_see = see,
                Ok(None) => {}
                Err(Stop::DivideByZero) => return Err(DIVIDE_BY_ZERO.into()),
                Err(Stop::ShortStep) => {
                    return Err(BadInput("a fade's step of 0 ms: the original divides by 0").into());
                }
            }
            frame(o)?;
            if fades::over(
                screens.state.read().menus.fade_gone,
                screens.state.read().menus.fade_length,
            ) {
                break;
            }
        }
    }
    Ok(())
}
