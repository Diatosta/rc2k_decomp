//! The players' stage results pages, with the points column (`draw_players_results_points`) and
//! without (`draw_players_results`). Both draw the same columns, one row per player in the order
//! of `results.order`, one per player; the differences are the `Layout`.
//!
//! While a program's players' results are open (`menu::program_screen`), the page shows its lines
//! and rows in place of the game's players: both become the page's `Page` and rows, which alone
//! the page draws.

use crate::errors::{BadInput, Refused};
use crate::game_data::players_store::PlayerSlots;
use crate::menu::owner::Menus;
use crate::menu::owner::Screens;
use crate::menu::results_store::Results;
use crate::records::stages_store::{RecordRef, RecordTable};
use crate::text::draw_text::Canvas;

pub use rc2k_core::screens::players_results::{Layout, WITH_POINTS, WITHOUT_POINTS};

fn rows(menus: &Menus) -> usize {
    rc2k_core::screens::players_results::rows(menus.screens.event.read().player_count)
}

fn offset(results: &Results, row: usize) -> u32 {
    results.read().order[row]
}

/// The row's player record, refused for an offset past the four or a missing record or name.
fn player<'a>(
    slots: &'a PlayerSlots,
    results: &Results,
    row: usize,
) -> Result<crate::game_data::players_store::PlayerCell<'a>, Refused> {
    let o = offset(results, row);
    if o >= 16 || !o.is_multiple_of(4) {
        return Err(BadInput("a row's offset past the four players").into());
    }
    let p = &slots.records[(o / 4) as usize];
    if p.get().name_player().is_none() {
        return Err(BadInput("a row's player without its name").into());
    }
    Ok(p)
}

/// The row's points: the sum of its player's figures.
fn points_at(results: &Results, row: usize) -> Result<u32, Refused> {
    Ok(results.player(offset(results, row) as usize / 4)?.sum)
}

/// The section's first record and the stage's (by `EventState.stage.group` and
/// `EventState.stage.sub`); none: 0.
fn records(
    screens: &Screens,
    stages: &crate::records::stages_store::StageTables,
) -> Result<(RecordTable, RecordRef), BadInput> {
    let base = stages.group_event_table(
        screens.event.read().stage.group,
        screens.event.read().stage.sub,
    )?;
    Ok((
        base,
        crate::records::stages_store::row(stages, base, screens.event.read().stage.number)?,
    ))
}

/// The rows' players, the section's first record, the stage line and the speeds.
struct Prepared<'a> {
    players: Vec<crate::game_data::players_store::PlayerCell<'a>>,
    base: RecordTable,
    stage: Vec<u8>,
    speeds: Vec<Vec<u8>>,
}

/// What the page needs, checked before anything is written: the rows' players (and points),
/// the stage line, the speeds (3 .. 0x80 characters for `draw_spaced_number`).
fn prepare<'a>(
    o: crate::owners::Owners<'static>,
    menus: &'a Menus,
    results: &Results,
    layout: &Layout,
    stages: &crate::records::stages_store::StageTables,
) -> Result<Prepared<'a>, Refused> {
    let data = o.data;
    let n = rows(menus);
    let players = (0..n)
        .map(|row| player(&data.slots, results, row))
        .collect::<Result<Vec<_>, _>>()?;
    if layout.points {
        for row in 0..n {
            points_at(results, row)?;
        }
    }
    let (base, record) = records(&menus.screens, stages)?;
    let stage = crate::screens::page_settings::stage_line_bytes(o, 0x482, record)?;
    if stage.len() > 0x100 {
        return Err(BadInput("a stage line past the line buffer").into());
    }
    let units = crate::strings::units::units(o.strings);
    let speeds = players
        .iter()
        .map(|p| speed_of(o, p.get().figure, units))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Prepared {
        players,
        base,
        stage,
        speeds,
    })
}

/// The page. The logic is in `rc2k_core::screens::players_results` (what it needs read and checked
/// first, before anything is drawn).
pub fn draw_players_results(
    o: crate::owners::Owners<'static>,
    system: &crate::system::owner::System,
    results: &Results,
    layout: &Layout,
    canvas: &mut dyn Canvas,
) -> Result<(), Refused> {
    let menus = o.menus;
    use rc2k_core::screens::players_results::{Heading, Page, Row, players_results};
    if let Some(offer) = crate::menu::program_screen::players_results() {
        return draw_program_results(o, &offer, canvas);
    }
    {
        let Prepared {
            players,
            base,
            stage,
            speeds,
        } = prepare(o, menus, results, layout, &system.records().stage_tables())?;
        let mut rows = Vec::new();
        for (row, (p, speed)) in players.iter().zip(speeds).enumerate() {
            rows.push(Row {
                name: crate::screens::game_screen::player_name_of(
                    crate::game_data::player_names::name_of(&p.get())?,
                ),
                nation: p.get().nationality,
                car: p.get().car_number,
                time: p.get().time,
                speed,
                points: if layout.points {
                    points_at(results, row)?
                } else {
                    0
                },
            });
        }
        let page = Page {
            heading: Heading::Game {
                section: base.title(&system.records().stage_tables())?,
                stage,
            },
            points_head: None,
            units_set: crate::strings::units::units(o.strings) != 0,
            show_hours: crate::strings::append_time::show_hours(o.strings),
        };
        players_results(
            &mut crate::screens::game_screen::GameScreen::<
                _,
                _,
                crate::screens::game_screen::HeldText,
            >::new(canvas, o),
            layout,
            &page,
            &rows,
        )
    }
}

/// A program's players' results: its lines, points head and names cut to their places, its cars'
/// small pictures (each read when the screen was asked for), its speeds as the game's (checked
/// as the game's are), all before anything is drawn.
fn draw_program_results(
    o: crate::owners::Owners<'static>,
    offer: &crate::menu::program_screen::PlayersOffer,
    canvas: &mut dyn Canvas,
) -> Result<(), Refused> {
    use rc2k_core::screens::players_results::{Font, of_program, players_results};
    let units = crate::strings::units::units(o.strings);
    let mut fit = |text: &str, font: Font, room: i32| {
        let font = match font {
            Font::Rows => crate::gfx::typefaces::fonts::NAME,
            Font::Small => crate::gfx::typefaces::fonts::TIME,
            Font::Stage => crate::gfx::typefaces::fonts::STAGE_TITLE,
        };
        crate::screens::program_screen::fit(font, text, room, canvas).0
    };
    let (layout, page, rows) = of_program(
        &offer.table,
        units != 0,
        crate::strings::append_time::show_hours(o.strings),
        &mut fit,
        &mut |at, mut name| {
            name.push(0);
            Ok::<_, Refused>((
                crate::screens::game_screen::held_name(Some(name))?,
                offer.cars[at],
            ))
        },
        &mut |tenths| speed_of(o, tenths, units),
    )?;
    players_results(
        &mut crate::screens::game_screen::GameScreen::<_, _, crate::screens::game_screen::HeldText>::new(
            canvas, o,
        ),
        layout,
        &page,
        &rows,
    )?;
    Ok(())
}

/// A top speed in tenths of a mile an hour as the page shows it (no unit: the column's head has
/// it), refused where the game's would be (3 .. 0x80 characters for `draw_spaced_number`).
fn speed_of(
    o: crate::owners::Owners<'static>,
    tenths: u32,
    units: u32,
) -> Result<Vec<u8>, Refused> {
    let speed =
        crate::strings::append_speed::append_speed(o.string_owners(), tenths, false, units)?;
    if !(3..=0x80).contains(&speed.len()) {
        return Err(BadInput("a speed draw_spaced_number refuses").into());
    }
    Ok(speed)
}
