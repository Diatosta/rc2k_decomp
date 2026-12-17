//! The mods' page's "add a mod" and "remove a mod": what the player is asked and told, around the
//! file work of `mods::install` and the live reading of `mods::rescan`. A mod is added switched
//! off, like any mod found in the folder; the page then shows the new mod with the highlight on it.

use crate::errors::Refused;
use crate::mods::install;
use crate::mods::pick::{self, Pick};
use crate::owners::Owners;
use rc2k_core::mods::install::{dependents, replace_line, unmet_need};
use rc2k_core::strings::own::id;
use std::path::Path;

/// A notice made of the own text `text` with `with` in it.
fn notice(text: u32, with: &str) {
    crate::notices::notice(&crate::notices::text_with(text, with));
}

/// "The mod was not added" with the reason.
fn not_added(why: &str) {
    notice(id::MODS_NOT_ADDED, why);
}

/// The copy of a picked file made for this is deleted when it is not used.
fn drop_copy(path: &Path, moved: bool) {
    if moved {
        let _ = std::fs::remove_file(path);
    }
}

/// The row "add a mod" (`folder`: "add a mod folder") chosen: the dialog, the checks, the question
/// when the id is installed, the copy, and the folder read again with the new mod on the page.
pub fn add(o: Owners<'static>, folder: bool) -> Result<(), Refused> {
    if crate::mods::changes_wait() {
        notice(id::MODS_BUSY, "");
        return Ok(());
    }
    let (path, moved) = match pick::pick(o, folder) {
        Pick::Chosen { path, moved } => (path, moved),
        Pick::Nothing => return Ok(()),
        Pick::Failed(why) => {
            not_added(&why);
            return Ok(());
        }
    };
    let result = add_picked(&path, folder, moved);
    drop_copy(&path, moved);
    match result {
        Ok(Some(mod_id)) => {
            crate::mods::rescan(o)?;
            match crate::mods::rows().iter().position(|row| row.id == mod_id) {
                Some(place) => crate::menu::advanced_items::show_mod(o, place),
                None => crate::menu::advanced_items::background_again(o),
            }
        }
        Ok(None) => Ok(()),
        Err(why) => {
            not_added(&why);
            Ok(())
        }
    }
}

/// The row "look in the mods folder again": mods put there by hand are listed (off), those whose
/// files are gone leave the list, switched off first (a mod in force is read out cleanly).
pub fn look_again(o: Owners<'static>) -> Result<(), Refused> {
    if crate::mods::changes_wait() {
        notice(id::MODS_BUSY, "");
        return Ok(());
    }
    // A mod whose files were found missing by an earlier look is gone from the list too.
    crate::mods::rescan(o)?;
    let gone: Vec<String> = crate::mods::rows()
        .into_iter()
        .filter(|row| row.status == crate::mods::Status::Missing)
        .map(|row| row.id)
        .collect();
    if !gone.is_empty() {
        crate::mods::switch_off(o, &gone)?;
        for id in &gone {
            crate::mods::forget(o, id)?;
        }
    }
    crate::menu::advanced_items::background_again(o)
}

/// The picked mod checked, asked about when it replaces one, and put into the `mods` folder: its
/// id, or none when the player did not want it replaced.
fn add_picked(path: &Path, folder: bool, moved: bool) -> Result<Option<String>, String> {
    let accepted = install::check(path, folder)?;
    let manifest = &accepted.manifest;
    if let Some(why) = unmet_need(&manifest.depends, &install::installed_versions()) {
        return Err(why);
    }
    let rows = crate::mods::rows();
    if let Some(row) = rows
        .iter()
        .find(|row| row.id == manifest.id.as_str() && row.status != crate::mods::Status::Missing)
    {
        let line = replace_line(&manifest.id, row.version, manifest.version);
        let text = crate::notices::text_with(id::MODS_REPLACE_ASK, &line);
        if !crate::error_dialog::ask_yes_text(id::MODS_BUTTON, &text, 0) {
            return Ok(None);
        }
    }
    install::put_in(path, folder, moved, &manifest.id)?;
    Ok(Some(manifest.id.to_string()))
}

/// The mod at `place` of the list removed after the player says yes: the mods that need it are
/// switched off, its files deleted and with them what the game kept for it (its settings' values,
/// its HUD choices, what its program kept, the documents the editor saved for it), and it leaves
/// the list (and the list of the mods made on this machine). The records of its rallies and
/// stages stay.
pub fn remove(o: Owners<'static>, place: usize) -> Result<(), Refused> {
    if crate::mods::changes_wait() {
        notice(id::MODS_BUSY, "");
        return Ok(());
    }
    let rows = crate::mods::rows();
    let Some(row) = rows.get(place) else {
        return Ok(());
    };
    let needing = dependents(&row.id, &crate::mods::needs());
    let mut text = crate::notices::text_with(id::MODS_REMOVE_ASK, &row.name);
    if !needing.is_empty() {
        text.push('\n');
        text.push_str(&crate::notices::text_with(
            id::MODS_REMOVE_NEEDED,
            &needing.join(", "),
        ));
    }
    if !crate::error_dialog::ask_yes_text(id::MODS_BUTTON, &text, 0) {
        return Ok(());
    }
    // Out of force first, so the game reads again what the mods changed, then the files go.
    let mut off = needing;
    off.push(row.id.clone());
    crate::mods::switch_off(o, &off)?;
    if let Err(why) = install::remove(&row.id) {
        notice(id::MODS_REMOVE_FAILED, &why);
        return crate::menu::advanced_items::background_again(o);
    }
    // What the game kept for the mod goes with it. The mod's files are gone by now, so the mod
    // leaves the list whether or not this could be done, and the player is told what is left.
    if let Err(why) = crate::mods::clear_kept(&row.id) {
        let left = format!(
            "its files are gone from the mods folder, but what the game kept for it is still there ({why})"
        );
        crate::program_log::log(&format!("mods: {}: {left}", row.id));
        notice(id::MODS_REMOVE_FAILED, &left);
    }
    // A mod made here is no longer one of this machine's: another of its id, put there later, is
    // not the player's own. The mod is gone whether or not the list could be changed.
    if let Err(why) = crate::mods::own_list::remove(&crate::mods::own_list::file(), &row.id) {
        crate::program_log::log(&format!("mods: {} was removed, but {why}", row.id));
    }
    crate::mods::forget(o, &row.id)?;
    let shown = place.min(crate::mods::rows().len().saturating_sub(1));
    crate::menu::advanced_items::show_mod(o, shown)
}
