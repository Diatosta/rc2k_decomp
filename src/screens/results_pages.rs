//! The championship's results pages: ten rows of the ranked times from the first row,
//! one page each of four:
//! - `draw_class_rally_results`: the title (string 0x4EA, or 0x4ED with `state.menus.rally_done`
//!   set), the stage's name (in event mode 0x13 the section's entry of the heading list, else the
//!   section's first record), the rally's times, the first time the class's, and the rows of the
//!   class by position.
//! - `draw_overall_rally_results`: the same with titles 0x4EB / 0x4EE, the first time the first
//!   classed entry's and the rows by position alone.
//! - `draw_class_stage_results`: the heading `screens::draw_record_heading`, the stage's times,
//!   the class's first time and rows.
//! - `draw_overall_stage_results`: as the last with the overall first time (the gaps' base) and
//!   the rows by position alone.
//!
//! Each then draws the column headings and per row the position, name, time (string 0x4FA, or
//! 0x4FB for a time of 0x36EE8A, when the car did not finish) and, but for position 1, the gap
//! after string 0x579, then the nationality's and the flag's sprites; a player's own row is in the
//! highlight fonts. The rows are found before anything is drawn: a position not there is the
//! look-ups' fatal error. Refuses no ranked list, a section the record table lacks, a name or a
//! line past the line buffer and what the look-ups refuse.
//!
//! While a program's results table is open (`menu::program_screen`), the page shows its lines and
//! its rows in place of the game's: both become a `ResultsView`, which alone the page draws.

use crate::errors::{BadInput, Refused};
use crate::menu::program_screen::ResultsOffer;
use crate::menu::ranked_lookups::{find_ranked_entry, find_ranked_position, first_overall_time};
use crate::screens::best_scores::{record_at, section_there};
use crate::screens::game_screen::{HeldText, held_name};
use crate::strings::append_time::show_hours;
use crate::text::draw_text::Canvas;
use rc2k_core::menu::modes::EventMode;
use rc2k_core::screens::results_pages::{
    Font, Heading as Drawn, NOT_TIMED as NONE, PAGE_ROWS, ResultsView, Row,
};

#[derive(Clone, Copy)]
enum Heading {
    /// The title (normal, with `rally_done` set) and the stage's name.
    Titles(u32, u32),
    /// `screens::draw_record_heading`.
    Record,
}

/// Which of an entry's two times a page shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TimeField {
    /// The rally's total (`rally_time`).
    Rally,
    /// The stage's time (`stage_time`).
    Stage,
}

/// What tells the four apart.
#[derive(Clone, Copy)]
pub struct Page {
    heading: Heading,
    /// The time drawn and its gap, and the one the "not timed" check looks at.
    time: TimeField,
    /// The first time: true the class's (`find_class_time`), false the first classed
    /// entry's (`first_overall_time`).
    by_class: bool,
}

const CLASS_RALLY: Page = Page {
    heading: Heading::Titles(0x4EA, 0x4ED),
    time: TimeField::Rally,
    by_class: true,
};
pub const OVERALL_RALLY: Page = Page {
    heading: Heading::Titles(0x4EB, 0x4EE),
    time: TimeField::Rally,
    by_class: false,
};
const CLASS_STAGE: Page = Page {
    heading: Heading::Record,
    time: TimeField::Stage,
    by_class: true,
};
const OVERALL_STAGE: Page = Page {
    heading: Heading::Record,
    time: TimeField::Stage,
    by_class: false,
};

/// Draws one page: a program's results table while one is open, else the game's ranked times.
fn draw_results_page(
    o: crate::owners::Owners<'static>,
    system: &crate::system::owner::System,
    page: &Page,
    canvas: &mut dyn Canvas,
    tables: &crate::saves::best_times::BestTables,
) -> Result<(), Refused> {
    let view = match crate::menu::program_screen::results() {
        Some(offer) => program_view(o, &offer, canvas)?,
        None => game_view(o, system, page, canvas, tables)?,
    };
    // The logic is in `rc2k_core::screens::results_pages`.
    rc2k_core::screens::results_pages::results_page(
        &mut crate::screens::game_screen::GameScreen::<_, _, HeldText>::new(canvas, o),
        &view,
        show_hours(o.strings),
    )?;
    Ok(())
}

/// The page of the game's ranked times: the rows found before anything is drawn, the record
/// heading drawn here first.
fn game_view(
    o: crate::owners::Owners<'static>,
    system: &crate::system::owner::System,
    page: &Page,
    canvas: &mut dyn Canvas,
    tables: &crate::saves::best_times::BestTables,
) -> Result<ResultsView<HeldText>, Refused> {
    let menus = o.menus;
    let class = menus.screens.event.read().shown.class;
    if !section_there(menus, system)? {
        return Err(BadInput("a section past the record table").into());
    }
    let rally = page.time == TimeField::Rally;
    let first = if page.by_class {
        crate::menu::find_class_time::find_class_time(class, rally, tables)?
    } else {
        first_overall_time(rally, tables)?
    };
    let first_row = menus.play.champ_view.read().rows.first_row;
    // every row found before anything is drawn
    let rows = crate::menu::ranked_lookups::page_rows(first_row, PAGE_ROWS, |row| {
        if page.by_class {
            find_ranked_entry(row, class, tables)
        } else {
            find_ranked_position(row, tables)
        }
    })?;
    let heading = match page.heading {
        Heading::Titles(normal, alternative) => Drawn::Titles {
            title: if menus.screens.state.read().menus.rally_done {
                alternative
            } else {
                normal
            },
            name: if menus.play.champ_view.read().event_mode == EventMode::A8 {
                crate::screens::stage_panel::section_title(
                    &menus.lists,
                    menus.screens.event.read().section,
                )?
            } else {
                record_at(menus, system, 0)?
                    .record(&system.records().stage_tables())?
                    .name()
            },
        },
        Heading::Record => {
            crate::screens::best_scores::draw_record_heading(o, system, canvas)?;
            Drawn::Drawn
        }
    };
    // The page's time of an entry (`stage_time` the time, `rally_time` the total).
    let time_at = |e: &rc2k_core::saves::entries::BestTime| match page.time {
        TimeField::Rally => e.head.rally_time,
        TimeField::Stage => e.head.key,
    };
    let rows: Vec<Row<HeldText>> = rows
        .into_iter()
        .map(|e| {
            let player = (e.head.player as i32) > 0;
            Ok(Row {
                player,
                position: e.head.figure,
                name: held_name(e.name_text())?,
                finished: e.head.entered == 1,
                not_timed: time_at(&e) == NONE,
                time: time_at(&e),
                nation: e.head.nation,
                car: crate::gfx::results_glyphs::row_car(e.head.car),
                points: 0,
            })
        })
        .collect::<Result<_, BadInput>>()?;
    Ok(ResultsView {
        heading,
        first,
        first_row,
        rows,
        category: page
            .by_class
            .then(|| crate::menu::categories::borrowed_name(class))
            .flatten()
            .map(String::into_bytes),
        points_head: None,
    })
}

/// The page of a program's results table, from the row the player has turned to: its names and
/// lines cut to their places, its cars' small pictures (each car read when the screen was asked
/// for).
fn program_view(
    o: crate::owners::Owners<'static>,
    offer: &ResultsOffer,
    canvas: &mut dyn Canvas,
) -> Result<ResultsView<HeldText>, Refused> {
    let first_row = o.menus.play.champ_view.read().rows.first_row;
    let mut fit = |text: &str, font: Font, room: i32| {
        crate::screens::program_screen::fit(font_id(font), text, room, canvas).0
    };
    let view = ResultsView::of_program(&offer.table, first_row, &mut fit, &mut |at, mut name| {
        name.push(0);
        Ok::<_, BadInput>((held_name(Some(name))?, offer.cars[at]))
    })?;
    Ok(view)
}

/// The game's font the page draws in with `font`.
fn font_id(font: Font) -> crate::gfx::typefaces::FontId {
    use crate::gfx::typefaces::fonts;
    match font {
        Font::Title => fonts::HEAD,
        Font::StageName => fonts::STAGE_TITLE,
        Font::Place => fonts::RANK,
        Font::Name => fonts::NAME,
        Font::Time => fonts::TIME,
        Font::PlayerPlace => fonts::MARKED_RANK,
        Font::PlayerName => fonts::MARKED_NAME,
        Font::PlayerTime => fonts::MARKED_TIME,
    }
}

/// `results_page`: the pages the typed tables run.
macro_rules! results_page_entry {
    ($module:ident, $page:expr) => {
        pub mod $module {
            use super::*;
            /// Run by the typed tables (`menu::table_calls`).
            pub fn draw(
                o: crate::owners::Owners<'static>,
                system: &crate::system::owner::System,
                gfx: &'static crate::gfx::owner::Gfx,
            ) -> Result<(), Refused> {
                draw_results_page(
                    o,
                    system,
                    &$page,
                    &mut crate::text::draw_text::GameCanvas::new(gfx),
                    &o.saves.best_tables,
                )
            }
        }
    };
}

results_page_entry!(class_rally, CLASS_RALLY);
results_page_entry!(overall_rally, OVERALL_RALLY);
results_page_entry!(class_stage, CLASS_STAGE);
results_page_entry!(overall_stage, OVERALL_STAGE);
