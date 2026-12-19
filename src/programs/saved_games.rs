//! The load screen's Mods pages (`rc2k_core::saves::mods_pages`): the saved states the programs of
//! the mods in force list there (`Place::SavedGames`), asked for when the load screen opens and
//! again after a pick of one; what the pages draw of them (the rows' names, the panel of the one
//! highlighted); and the pick, which the entry's program answers, often with its series going on.

use super::menus::{Picked, ask_entries, pick, programs_in_force, report};
use crate::errors::Refused;
use crate::owners::Owners;
use crate::text::draw_text::Canvas;
use rc2k_core::menu::places::{Contribution, Row, resolve};
use rc2k_core::screens::savegame_preview::{SavedRow, fitted};
use rc2k_program::menu::{Place, SavedGame};
use std::sync::Mutex;

/// The entries of the load screen's last opening, in the mods' order.
static ROWS: Mutex<Vec<Row>> = Mutex::new(Vec::new());

fn rows() -> std::sync::MutexGuard<'static, Vec<Row>> {
    ROWS.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Every program in force is asked for its saved states, which are kept for the pages: a mod no
/// longer in force has none, and an answer that cannot be put on the list is left out (its
/// program told off).
pub(crate) fn refresh(o: Owners<'static>) {
    let contributions: Vec<Contribution> = programs_in_force()
        .into_iter()
        .filter_map(|(id, name)| ask_entries(o, &id, &name, Place::SavedGames, &[]))
        .collect();
    let resolved = resolve(Place::SavedGames, &[], &contributions);
    report(Place::SavedGames, &resolved);
    *rows() = resolved.rows;
}

/// How many saved states the Mods pages list.
pub(crate) fn count() -> usize {
    rows().len()
}

/// The entry `at` of the Mods pages.
fn row(at: usize) -> Option<Row> {
    rows().get(at).cloned()
}

/// Whether `text` is narrower than a saved game's name may be: what a typed name is held to, so a
/// row of the Mods pages takes no more of its column than a saved game's.
fn fits_a_name(text: &[u8], canvas: &mut dyn Canvas) -> Result<bool, Refused> {
    let width = width_of(crate::gfx::typefaces::fonts::MEASURE, text, canvas)?;
    Ok(!rc2k_core::menu::text_entry::too_wide(width))
}

/// The width of `text` drawn in `font`, measured with a copy of the font set to measure, so a
/// font that draws (the panel's title's) is measured without drawing and is left as it was.
fn width_of(
    font: impl Into<crate::gfx::typefaces::FontRef>,
    text: &[u8],
    canvas: &mut dyn Canvas,
) -> Result<i32, Refused> {
    let mut copy = font.into().object(canvas.typefaces()).get();
    copy.mode = rc2k_core::strings::text::FontMode::Measure;
    let mut measured = text.to_vec();
    measured.push(0);
    let width = crate::text::measure_text::measure_text(&mut copy, &measured[..], 0, canvas)?.width;
    Ok(i32::try_from(width).unwrap_or(i32::MAX))
}

/// The rows' names of Mods page `k`, each cut to a saved game's name's width.
pub(crate) fn page_names(k: u32, canvas: &mut dyn Canvas) -> Result<Vec<Vec<u8>>, Refused> {
    use rc2k_core::saves::mods_pages::PER_PAGE;
    let labels: Vec<String> = rows()
        .iter()
        .skip(k as usize * PER_PAGE)
        .take(PER_PAGE)
        .map(|row| row.label.clone())
        .collect();
    labels
        .iter()
        .map(|label| {
            fitted(&rc2k_core::files::ansi::ansi_bytes(label), |t| {
                fits_a_name(t, canvas)
            })
        })
        .collect()
}

/// What the panel shows of an entry of the Mods pages.
pub(crate) struct Panel {
    /// The title line, in the game's characters, cut to the panel's width.
    pub title: Vec<u8>,
    /// A row for each player.
    pub players: Vec<SavedRow>,
}

/// What the panel shows of the entry `at`: its title line (the lock's reason for a locked entry,
/// the date after the title when the entry gives one) cut to the panel's width, and its players.
/// None: no entry there, or one with nothing to show (the empty slot's panel).
pub(crate) fn panel(
    o: Owners<'static>,
    at: usize,
    canvas: &mut dyn Canvas,
) -> Result<Option<Panel>, Refused> {
    let Some(row) = row(at) else {
        return Ok(None);
    };
    let saved = row.saved.clone().unwrap_or_else(|| SavedGame::new(""));
    let line = match &row.locked {
        Some(reason) => reason.clone(),
        None => match &saved.kept {
            Some(kept) if saved.title.is_empty() => kept.text(),
            Some(kept) => format!("{} - {}", saved.title, kept.text()),
            None => saved.title.clone(),
        },
    };
    if line.is_empty() && saved.players.is_empty() {
        return Ok(None);
    }
    let title_font = crate::gfx::typefaces::fonts::RANKING_TITLE;
    let title = fitted(&rc2k_core::files::ansi::ansi_bytes(&line), |t| {
        Ok::<_, Refused>(
            width_of(title_font, t, canvas)? < rc2k_core::screens::savegame_preview::TITLE_WIDEST,
        )
    })?;
    let mut players = Vec::new();
    for player in &saved.players {
        let name = fitted(&rc2k_core::files::ansi::ansi_bytes(&player.name), |t| {
            fits_a_name(t, canvas)
        })?;
        let car = (!player.car.is_empty())
            .then(|| super::game_tables::car_number(o, &player.car))
            .flatten()
            .map(crate::gfx::results_glyphs::row_car);
        players.push(SavedRow {
            name,
            nation: Some(u32::from(player.nation)),
            car,
            places: [
                player.rally_class_place,
                player.rally_overall_place,
                player.class_place,
                player.overall_place,
            ],
        });
    }
    Ok(Some(Panel { title, players }))
}

/// What picking an entry of the Mods pages came to.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Resumed {
    /// The program's answer ran a race: the load screen is left, as after a saved game.
    Ran,
    /// No race ran (the program said why, or the game refused its race): the player stays.
    Stayed,
    /// There is no entry there, or it cannot be picked.
    NoEntry,
}

/// The entry `at` of the Mods pages picked on Mods page `k`: its program is asked what to do and
/// its answer is run; the entries are asked for again, as the pick may have changed them.
pub(crate) fn pick_entry(o: Owners<'static>, at: usize, k: u32) -> Result<Resumed, Refused> {
    let Some(row) = row(at) else {
        return Ok(Resumed::NoEntry);
    };
    if !row.pickable() {
        return Ok(Resumed::NoEntry);
    }
    let before = super::menus::races_run();
    let picked = pick(o, Place::SavedGames, &row, k)?;
    // A page the program opens is shown over the load screen, as over the rally modes.
    if let (
        Picked::OpenPage(page),
        rc2k_core::menu::places::Origin::Mod {
            mod_id, mod_name, ..
        },
    ) = (&picked, &row.origin)
    {
        crate::menu::advanced_loop::run_page(o, mod_id, mod_name, *page)?;
    }
    let ran = super::menus::races_run() != before;
    refresh(o);
    Ok(match picked {
        Picked::NotAnEntry => Resumed::NoEntry,
        _ if ran => Resumed::Ran,
        _ => Resumed::Stayed,
    })
}
