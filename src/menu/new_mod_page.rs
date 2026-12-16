//! The Mods page's "new mod" row: a form of the game's own (an id, a name, whether the mod has a
//! program), shown by the screen of the programs' pages, and the making of the mod it asks for.
//! The form is `rc2k_core::mods::new_mod_form`; the mod is made by the one rule every way of
//! making a mod uses (`mods::new_mod`). The new mod is listed switched off, like any mod found in
//! the folder, and the list is shown with the highlight on it.

use crate::errors::Refused;
use crate::owners::Owners;
use rc2k_core::mods::new_mod_form::{Change, Form, Words};
use rc2k_core::strings::own::id;
use rc2k_program::page::{Page, PageValue};
use std::sync::Mutex;

/// Whether this build offers a mod with a program: the machines a program can be built on (the
/// desktop systems, which are also those with the stage editor).
const PROGRAMS: bool = crate::platform::caps::STAGE_EDITOR;

/// What the player has filled in, kept while the form is open.
static FORM: Mutex<Option<Form>> = Mutex::new(None);

fn form() -> std::sync::MutexGuard<'static, Option<Form>> {
    FORM.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What a pick on the form came to.
pub(super) enum Done {
    /// The form is shown again (it changed, or it says why no mod was made).
    Shown,
    /// The mod was made: the form is left for the list, which shows the new mod.
    Made,
}

/// The form begun, empty.
pub(super) fn begin() {
    *form() = Some(Form::default());
}

/// The form left.
pub(super) fn end() {
    *form() = None;
}

fn words() -> Words {
    let text = |id: u32| crate::notices::text_with(id, "");
    Words {
        title: text(id::MODS_NEW_TITLE),
        help: text(id::MODS_NEW_HELP),
        id: text(id::MODS_NEW_ID),
        name: text(id::MODS_NEW_NAME),
        program: text(id::MODS_NEW_PROGRAM),
        program_help: text(id::MODS_NEW_PROGRAM_HELP),
        make: text(id::MODS_NEW_MAKE),
    }
}

/// The form's page, as it stands.
pub(super) fn page() -> Option<Page> {
    form().as_ref().map(|form| form.page(&words(), PROGRAMS))
}

/// A change the player made on the row `token` of the form.
pub(super) fn event(o: Owners<'static>, token: u32, value: &PageValue) -> Result<Done, Refused> {
    let change = form()
        .as_mut()
        .map_or(Change::Nothing, |form| form.change(token, value));
    if change != Change::Make {
        return Ok(Done::Shown);
    }
    let Some(asked) = form().clone() else {
        return Ok(Done::Shown);
    };
    let made = crate::mods::new_mod::mods_root()
        .and_then(|root| crate::mods::new_mod::make(&asked.request(PROGRAMS), &root, None));
    match made {
        Ok(made) => {
            let mut text =
                crate::notices::text_with(id::MODS_NEW_MADE, &made.folder.display().to_string());
            if let Some(project) = &made.project {
                text.push('\n');
                text.push_str(&crate::notices::text_with(
                    id::MODS_NEW_PROJECT,
                    &project.display().to_string(),
                ));
            }
            crate::notices::notice(&text);
            end();
            crate::mods::rescan(o)?;
            let place = crate::mods::rows()
                .iter()
                .position(|row| row.id == made.new.id.as_str());
            match place {
                Some(place) => super::advanced_items::show_mod(o, place)?,
                None => super::advanced_items::background_again(o)?,
            }
            Ok(Done::Made)
        }
        Err(why) => {
            crate::program_log::log(&format!("mods: no mod was made: {why}"));
            if let Some(form) = form().as_mut() {
                form.refusal = crate::notices::text_with(id::MODS_NEW_FAILED, &why);
            }
            Ok(Done::Shown)
        }
    }
}
