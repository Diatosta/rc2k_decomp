//! The itinerary pages (`screens::draw_itinerary` and its sisters): a section of the record
//! table (records of 0xA4 bytes; a tag: 0 a stage, 1 a service, 3 / 4 the end; the time of day as
//! hhmm) listed row by row, with the rows, stages and services counted in the draw work.

use crate::errors::{FatalError, Refused};
use crate::screens::best_scores::{record_at, section_there};
use crate::screens::game_screen::GameScreen;
use crate::text::draw_text::Canvas;
use rc2k_core::files::records::RecordKind;
use rc2k_core::menu::modes::EventMode;
use rc2k_core::screens::itinerary::ItineraryView;

const INVALID_STAGE: FatalError = FatalError {
    code: 0x8070_D91A,
    message: "Invalid Stage ID",
};

/// The section's heading (event mode 0x13: `MenuLists.section_titles[0][section]`, else its
/// first record's string), the column heads, then from record 1: a service its name and time;
/// a stage (the row `index` in the highlight fonts) its track-pack entry's name, its length
/// (hundredths of a mile and the unit's string; none for 0), its number and its time; tags 3 and
/// 4 end the list, any other is fatal error 0x8070D91A "Invalid Stage ID". Refuses a section
/// past the table. A program's itinerary, while one is open, shows its own rows in place of the
/// section's.
pub fn draw_itinerary(
    o: crate::owners::Owners<'static>,
    system: &crate::system::owner::System,
    canvas: &mut dyn Canvas,
) -> Result<(), Refused> {
    let view = match crate::menu::program_screen::itinerary() {
        Some(itinerary) => ItineraryView::of_program(&itinerary, &mut |text, font, room| {
            crate::screens::program_screen::fit(font_id(font), text, room, canvas).0
        }),
        None => section_view(o, system)?,
    };
    // The logic is in `rc2k_core::screens::itinerary`.
    rc2k_core::screens::itinerary::itinerary(
        &mut GameScreen::<rc2k_core::screens::itinerary::Font, rc2k_core::screens::itinerary::Work>::new(
            canvas, o,
        ),
        &view,
        crate::strings::units::units(o.strings),
    )
}

/// The game's font the page draws in with `font`.
fn font_id(font: rc2k_core::screens::itinerary::Font) -> crate::gfx::typefaces::FontId {
    use crate::gfx::typefaces::fonts;
    use rc2k_core::screens::itinerary::Font;
    match font {
        Font::Heading => fonts::STAGE_TITLE,
        Font::Plain => fonts::NAME,
        Font::Marked => fonts::MARKED_NAME,
        Font::Clock => fonts::TIME,
        Font::MarkedClock => fonts::MARKED_TIME,
    }
}

/// The itinerary of the event's section of the record table.
fn section_view(
    o: crate::owners::Owners<'static>,
    system: &crate::system::owner::System,
) -> Result<ItineraryView, Refused> {
    let menus = o.menus;
    use rc2k_core::screens::itinerary::Record;
    if !section_there(menus, system)? {
        return Err(crate::errors::BadInput("a section past the record table").into());
    }
    let stages = &system.records().stage_tables();
    let first = record_at(menus, system, 0)?;
    let heading = if menus.play.champ_view.read().event_mode == EventMode::A8 {
        crate::screens::stage_panel::section_title(
            &menus.lists,
            menus.screens.event.read().section,
        )?
    } else {
        first.record(stages)?.name()
    };
    let base = record_at(menus, system, 1)?;
    let record = move |n: u32| base.offset(stages, n.wrapping_sub(1));
    let row = |n: u32| -> Result<Record, Refused> {
        let r = record(n)?;
        match r.kind(stages) {
            RecordKind::ServiceArea => Ok(Record::Service {
                hhmm: r.record(stages)?.hhmm(),
            }),
            RecordKind::RallyEnd => Ok(Record::End),
            RecordKind::Stage => {
                let entry = crate::records::trakpak_entry::track_of(stages, r)?;
                // A stage a mod adds is as long as its own measure, not its base stage.
                let own = stages
                    .mod_stage_of(r)
                    .and_then(|stage| stage.def.details.length_m);
                let length = match own {
                    Some(metres) => {
                        crate::screens::stage_panel::hundredths_of_a_mile(f64::from(metres))
                    }
                    None => entry.length(stages)?,
                };
                Ok(Record::Stage {
                    name: stages.stage_name_of(r)?,
                    length,
                    hhmm: r.record(stages)?.hhmm(),
                })
            }
            RecordKind::Welcome | RecordKind::End | RecordKind::Other(_) => {
                Err(INVALID_STAGE.into())
            }
        }
    };
    let fault = crate::errors::Fault::default();
    let ends_at = |n: u32| fault.ok(record(n).map(|r| r.kind(stages))) == RecordKind::End;
    let view = ItineraryView::of_records(
        heading,
        &row,
        &ends_at,
        menus.screens.event.read().stage_in_section,
    );
    fault.check()?;
    view
}
