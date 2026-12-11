//! The pages of the mods' interface programs: asking a program for a page (`page.build`), telling
//! it what the player did on it (`page.event`) and doing what it answers, and the page a program
//! asks to be shown after a race (`OpenPage` from a result event).
//!
//! The screen that shows a page is `menu::program_page`; this is the half that talks to the
//! program. A call that fails (the program is off, has no handler for the event, or its answer was
//! refused) gives `None` and the screen leaves: a page is never made up in the program's place.

use super::interface::{CallResult, EventCall};
use super::menus::Picked;
use crate::errors::Refused;
use crate::owners::Owners;
use rc2k_core::programs::interface::reply::Decoded;
use rc2k_program::event::Event;
use rc2k_program::page::{Page, PageBuildIn, PageEventIn, PageValue};
use rc2k_program::query::MenuState;
use rc2k_program::registration::Param;
use std::sync::Mutex;

fn log(text: &str) {
    crate::program_log::log(&format!("mods: pages: {text}"));
}

/// Where the menus are while page `page` is open.
fn state_of(page: u32) -> MenuState {
    MenuState {
        page,
        entry: String::new(),
        players: 1,
        cars: Vec::new(),
    }
}

/// The program of `mod_id` has no answer to give for `event`: it is off, or it never registered
/// the handler (then it asked for something it cannot do, and is stopped for it).
fn unanswered(mod_id: &str, event: Event, result: &CallResult) {
    if matches!(result, CallResult::NoHandler) {
        let why = format!("opened a page but registered no {} handler", event.name());
        log(&format!("{mod_id}: {why}"));
        super::session::refuse(mod_id, &why);
    }
}

/// The page `page` of the mod's program, built now (`page.build`).
pub(crate) fn build(o: Owners<'static>, mod_id: &str, page: u32) -> Option<Page> {
    let input = PageBuildIn { page }.block().ok()?;
    let result = super::session::call(
        o,
        mod_id,
        &EventCall {
            event: Event::PageBuild,
            param: Param::None,
            input: &input,
            context: super::menus::context(),
            menu_state: Some(state_of(page)),
        },
    );
    match result {
        CallResult::Reply(Decoded::Page(built)) => Some(built),
        other => {
            unanswered(mod_id, Event::PageBuild, &other);
            None
        }
    }
}

/// The player changed a widget of page `page`: the program is told (`page.event`) and its answer
/// is done. `None`: the program gave no answer (it is off or was stopped).
pub(crate) fn event(
    o: Owners<'static>,
    mod_id: &str,
    mod_name: &str,
    page: u32,
    token: u32,
    value: PageValue,
) -> Result<Option<Picked>, Refused> {
    let Ok(input) = (PageEventIn { page, token, value }).block() else {
        return Ok(None);
    };
    let result = super::session::call(
        o,
        mod_id,
        &EventCall {
            event: Event::PageEvent,
            param: Param::None,
            input: &input,
            context: super::menus::context(),
            menu_state: Some(state_of(page)),
        },
    );
    match result {
        CallResult::Reply(Decoded::Action(action)) => {
            let picked = super::menus::run(o, mod_id, mod_name, action)?;
            if picked == Picked::OpenSettings {
                // The mod's settings are the Mods page's, which a page does not lead to.
                let why = "asked to open its settings from a page, which only the Mods page does";
                log(&format!("{mod_id}: {why}"));
                super::session::refuse(mod_id, why);
                return Ok(Some(Picked::Done));
            }
            Ok(Some(picked))
        }
        other => {
            unanswered(mod_id, Event::PageEvent, &other);
            Ok(None)
        }
    }
}

/// The page a program asked to be shown when the player is back from a race: its mod and the
/// page's number.
static PENDING: Mutex<Option<(String, u32)>> = Mutex::new(None);

fn pending() -> std::sync::MutexGuard<'static, Option<(String, u32)>> {
    PENDING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The mod's program answered a result event with `OpenPage(page)`: it is shown when the player
/// is back on that mod's page. A later answer replaces an earlier one.
pub(crate) fn ask_to_show(mod_id: &str, page: u32) {
    log(&format!(
        "{mod_id}: asks for page {page} when the player is back"
    ));
    *pending() = Some((mod_id.to_owned(), page));
}

/// The page the mod asked for, if one is waiting (it is taken: it shows once).
pub(crate) fn take_asked(mod_id: &str) -> Option<u32> {
    let mut slot = pending();
    match slot.take() {
        Some((id, page)) if id == mod_id => Some(page),
        other => {
            *slot = other;
            None
        }
    }
}

/// Nothing is waiting: a race is starting, or the pages are left, and a page asked for earlier
/// belongs to a race that is over.
pub(crate) fn forget_asked() {
    *pending() = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_asked_for_shows_once_and_only_for_its_mod() {
        forget_asked();
        ask_to_show("a", 3);
        assert_eq!(take_asked("b"), None);
        assert_eq!(take_asked("a"), Some(3));
        assert_eq!(take_asked("a"), None);
        ask_to_show("a", 1);
        ask_to_show("a", 2);
        assert_eq!(take_asked("a"), Some(2));
        ask_to_show("b", 9);
        forget_asked();
        assert_eq!(take_asked("b"), None);
    }
}
