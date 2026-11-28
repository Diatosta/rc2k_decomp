//! The inspection's two fades (`menu::fade_in`, `menu::fade_out`): frames of
//! `menu::fade_frame` (`screens::run_frame`) for `fades::LENGTH` milliseconds, the fade
//! quad's see-through going from 0 up to (in) or from the fade's full see-through down
//! (out) with the time gone since the fade started.

use crate::errors::{FatalError, Refused};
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
    use rc2k_core::menu::fades;
    screens.state.write().menus.fade.start =
        crate::clock::tick_count::tick_count(&o.system.session.picture_clock);
    screens.state.write().menus.fade.see = fades::first_see(out);
    frame(o)?;
    loop {
        let gone = crate::clock::tick_count::tick_count(&o.system.session.picture_clock)
            .since(screens.state.read().menus.fade.start);
        screens.state.write().menus.fade.gone = gone;
        match fades::step(gone, out) {
            Ok(Some(see)) => screens.state.write().menus.fade.see = see,
            Ok(None) => {}
            Err(fades::DivideByZero) => return Err(DIVIDE_BY_ZERO.into()),
        }
        frame(o)?;
        if fades::over(gone) {
            break;
        }
    }
    Ok(())
}
