//! A game screen a program shows (`ShowScreen`): what it names is read now (a picture of the mod's
//! or of the game's), the game's own screen runs with it (`menu::program_screen`), and the program
//! is told how the player closed it (`screen.closed`); what it answers to that is run as the
//! answer to any pick.
//!
//! A screen is never shown while a network game is set up or a race is driven: the player is told
//! why, and the program goes on without being called back.

use super::interface::{CallResult, EventCall};
use super::menus::{Picked, context};
use crate::errors::Refused;
use crate::menu::program_screen::Shown;
use crate::owners::Owners;
use rc2k_core::programs::interface::reply::Decoded;
use rc2k_core::programs::interface::screen::answer;
use rc2k_program::event::Event;
use rc2k_program::registration::Param;
use rc2k_program::screen::{GameScreen, ScreenClosedIn, ScreenSpec};

fn log(text: &str) {
    crate::program_log::log(&format!("mods: screens: {text}"));
}

/// Why no screen can be shown now, if none can.
fn not_now(o: Owners<'static>) -> Option<&'static str> {
    if o.net.link.has_transport() {
        Some("a game screen is not shown while a network game is set up")
    } else if o.race.course.in_race() {
        Some("a game screen is not shown while a race is driven")
    } else {
        None
    }
}

/// The game's side of the spec: the screen with what it shows, read; or why it cannot be shown.
fn shown_of(mod_id: &str, screen: &GameScreen) -> Result<(String, Shown), String> {
    match screen {
        GameScreen::Question(question) => Ok((
            question.title.clone(),
            Shown::Question {
                text: question.text.clone(),
            },
        )),
        GameScreen::Picture(picture) => {
            crate::menu::page_pictures::read(mod_id, &picture.picture)?;
            let read = crate::menu::page_pictures::kept(mod_id, &picture.picture)
                .ok_or_else(|| "its picture was not kept".to_owned())?;
            Ok((picture.title.clone(), Shown::Picture(read)))
        }
    }
}

/// The name of a screen, for the log.
fn name(screen: &GameScreen) -> &'static str {
    match screen {
        GameScreen::Question(_) => "question",
        GameScreen::Picture(_) => "picture",
    }
}

/// Runs the screen the mod's program asked for and what the program answers to its closing.
pub(super) fn run(
    o: Owners<'static>,
    mod_id: &str,
    mod_name: &str,
    spec: &ScreenSpec,
) -> Result<Picked, Refused> {
    if let Some(why) = not_now(o) {
        log(&format!("{mod_id}: not shown: {why}"));
        crate::notices::notice(&format!("{mod_name}: {why}"));
        return Ok(Picked::Done);
    }
    let (title, shown) = match shown_of(mod_id, &spec.screen) {
        Ok(found) => found,
        Err(why) => {
            let why = format!("asked for a game screen the game cannot show: {why}");
            log(&format!("{mod_id}: {why}"));
            super::session::refuse(mod_id, &why);
            return Ok(Picked::Done);
        }
    };
    log(&format!(
        "{mod_id}: shows the {} screen ({})",
        name(&spec.screen),
        spec.token
    ));
    let left = crate::menu::program_screen::show(o, mod_name, &title, shown)?;
    let answer = answer(&spec.screen, left.by_escape, left.said_yes);
    log(&format!(
        "{mod_id}: the {} screen ({}) closed with {answer:?}",
        name(&spec.screen),
        spec.token
    ));
    let Ok(input) = ScreenClosedIn::new(spec.token, answer).block() else {
        return Ok(Picked::Done);
    };
    let result = super::session::call(
        o,
        mod_id,
        &EventCall {
            event: Event::ScreenClosed,
            param: Param::None,
            input: &input,
            context: context(),
        },
    );
    match result {
        CallResult::Reply(Decoded::Action(action)) => {
            super::menus::run(o, mod_id, mod_name, action)
        }
        other => {
            if matches!(other, CallResult::NoHandler) {
                let why = "showed a game screen but registered no screen.closed handler";
                log(&format!("{mod_id}: {why}"));
                super::session::refuse(mod_id, why);
            }
            Ok(Picked::Done)
        }
    }
}
