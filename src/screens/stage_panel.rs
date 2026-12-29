//! What the four stage panel functions share: `draw_stage_info`, `draw_service_stage_info`,
//! `draw_time_trial_stage_info` and `draw_selected_stage_menu`. They use the same layout and differ
//! only in where the stage comes from, what goes above the panel and which best-time table the
//! record rows use.

use crate::errors::{BadInput, Refused};
use crate::gfx::blit_marker_pair::marker_calls_at;
use crate::gfx::owner::Gfx;
use crate::menu::menus_store::ItemString;
use crate::menu::owner::Screens;
use crate::records::stages_store::RecordRef;
use crate::records::stages_store::TrackField;
use crate::records::trakpak_entry::track_of;
use crate::screens::draw_stage_heading::heading_text;
use crate::screens::draw_stage_records::draw_stage_records;
use crate::screens::game_screen::GameScreen;
use crate::strings::units::units;
use crate::text::draw_string_by_id::draw_string_by_id_at;
use crate::text::draw_text::Canvas;
use rc2k_core::screens::stage_panel::StagePageView;
use rc2k_core::strings::letters;

// ---- game data ----

// mmss: receives the finish time
// the summary copy[1]: a copy of the entry's rivals field
const SECOND_HEADING_STRING: u32 = 0x482;

pub const TITLE_FONT: crate::gfx::typefaces::FontId = crate::gfx::typefaces::fonts::STAGE_TITLE;
const HEADING_FONT: crate::gfx::typefaces::FontId = crate::gfx::typefaces::fonts::HEADING;
/// The title string of stage group `group` (`Results.group_titles`). The group is 0 or 1:
/// only `menu::switch_stage_group` (0 <-> 1) and `menu::view_courses_loop` (0) write it,
/// and no saved file holds it. Refused past the field.
pub fn group_title(group: u32) -> Result<u32, BadInput> {
    crate::menu::results_store::Results::group_title(group)
}

/// The title string of section `section` of the A8 championship (`MenuLists.section_titles`,
/// six titles and a -1). The section is one the championship's record table has (five section
/// records, so 0 .. 5): the championships start it at 0 or at their start setting less one and
/// add one only after a section's last record, `menu::view_stage_loop` puts back what it
/// took, and a savegame holds what the game saved; a section the table has not is refused by
/// the record look-ups before any title is drawn. Refused past the field.
pub(super) fn section_title(
    lists: &crate::menu::lists_store::MenuLists,
    section: u32,
) -> Result<u32, BadInput> {
    lists
        .read()
        .section_titles
        .get(section as usize)
        .copied()
        .ok_or(BadInput("a section past its title"))
}

// ---- the shared parts ----

/// Draws a string id with one of the game's font objects.
pub fn label(
    so: crate::strings::append_string_by_id::StringOwners<'static>,
    canvas: &mut dyn Canvas,
    id: u32,
    font: crate::gfx::typefaces::FontId,
    x: i32,
    y: i32,
) -> Result<(), Refused> {
    { draw_string_by_id_at(so, id, font, x, y, canvas) }.map(|_| ())
}

/// Builds the second heading ("<string 0x482> n/6: name") in its own buffer. Three of the
/// four panels build it; only `draw_time_trial_stage_info` also draws it (the text it
/// returns, with its NUL).
pub(super) fn build_second_heading(
    o: crate::owners::Owners<'_>,
    record: RecordRef,
) -> Result<Vec<u8>, Refused> {
    let bytes = heading_text(o, record, SECOND_HEADING_STRING)?;
    o.menus
        .text_buffers
        .stage_heading
        .write_at(0, &bytes, "the second stage heading")?;
    Ok(bytes)
}

/// Everything from the map markers down to the numbered line at the bottom left, for the
/// stage `record`. `marker_palette` is whatever the caller passes for the markers (unused).
/// `keep_entry_34` is the one store that two of the panels add: the entry's rivals field into
/// RaceState.settings.rivals[1].
///
/// The stage's track pack entry holds most of what is shown: the index of its duration, its
/// length in hundredths of a mile (0 = none), the first of three description strings, the
/// weather string, the temperature, the wind in tenths of a mile per hour, four surface
/// percentages, a number and which of two labels goes with it. The record gives the start time
/// as hours * 100 + minutes.
pub(super) fn draw_stage_body(
    o: crate::owners::Owners<'static>,
    gfx: &Gfx,
    record: RecordRef,
    group: u32,
    keep_entry_34: bool,
    canvas: &mut dyn Canvas,
) -> Result<(), Refused> {
    draw_stage_body_in(
        o,
        gfx,
        record,
        group,
        keep_entry_34,
        HEADING_FONT,
        &StagePageView::STAGES_OWN,
        canvas,
    )
}

/// `draw_stage_body` of a program's stage page: what `view` gives in place of the stage's own.
pub(super) fn draw_stage_body_with(
    o: crate::owners::Owners<'static>,
    gfx: &Gfx,
    record: RecordRef,
    group: u32,
    view: &StagePageView,
    canvas: &mut dyn Canvas,
) -> Result<(), Refused> {
    draw_stage_body_in(o, gfx, record, group, false, HEADING_FONT, view, canvas)
}

/// `draw_stage_body` with the two headings (surface, weather) in `heading_font`: the rally
/// stage page (`screens::draw_rally_stage_info`) uses `FontObjects.objects[14].first_char`, the
/// others `FontObjects.objects[17].first_char`. `view` is what a program's page shows in place
/// of the stage's own (the game's pages: `StagePageView::STAGES_OWN`).
#[allow(
    clippy::too_many_arguments,
    reason = "the panel's parts each come from its caller"
)]
pub(super) fn draw_stage_body_in(
    o: crate::owners::Owners<'static>,
    gfx: &Gfx,
    record: RecordRef,
    group: u32,
    keep_entry_34: bool,
    heading_font: crate::gfx::typefaces::FontId,
    view: &StagePageView,
    canvas: &mut dyn Canvas,
) -> Result<(), Refused> {
    let menus = o.menus;
    if keep_entry_34 {
        // The stage this panel keeps as the race's is the one the race is driven on: a stage of a
        // mod's rally is the base stage with the mod's course (`mods::stage_redirect`).
        o.system.records().stage_tables().select_race_stage(record);
    }
    // The logic is in `rc2k_core::screens::stage_panel::body`.
    use rc2k_core::screens::stage_panel::{Entry, Font};
    // The two markers on the map.
    let tables = &o.system.records().stage_tables();
    let calls = match crate::menu::route_page::page_picture(tables, record, group)?
        .and_then(|route| route.markers)
    {
        // A course a program built starts and finishes where its own map puts the markers.
        Some(markers) => marker_calls_at(gfx, menus, markers),
        None => marker_calls_at(gfx, menus, record.record(tables)?.markers()),
    };
    for call in calls {
        canvas.blit_glyph(call)?;
    }
    // The one drive of a mod's rally says what the whole drive is (its figures, its description),
    // not what its first stage is.
    let drive = drive_page(o, record, group)?;
    // A stage of a mod shows what its manifest sets in place of its base stage's.
    let made_stage = o.system.records().stage_tables().mod_stage_of(record);
    let own = made_stage
        .as_ref()
        .map(|made| made.def.details.clone())
        .unwrap_or_default();
    // The road's shares when the stage sets none: its route's, worked out from its faces.
    let road_surfaces = made_stage
        .as_ref()
        .filter(|_| own.surfaces.is_none() && drive.is_none())
        .and_then(crate::mods::road_surfaces::of_stage);
    let class_times = record
        .record(&o.system.records().stage_tables())?
        .class_times();
    let own_description = own
        .description
        .as_deref()
        .map(|text| rc2k_core::mods::drive_figures::description_text(&letters::bytes_of(text)));
    let entry = || -> Result<Entry, Refused> {
        // By name: past the pack's 36 entries the number reads on into what follows it
        // (`trakpak_entry::Track::get`), and every field here may be reached so.
        let stages = &o.system.records().stage_tables();
        let track = track_of(stages, record)?;
        let fault = crate::errors::Fault::default();
        let f = |field: TrackField| fault.ok(track.get(stages, field));
        let made = Entry {
            // `MenuLists::durations` (the stage durations) has 37 entries; a duration index past it
            // is refused.
            duration: *menus
                .lists
                .read()
                .durations
                .get(f(TrackField::Duration) as usize)
                .ok_or(BadInput("a stage duration past the 37"))?,
            length: f(TrackField::Length),
            description: f(TrackField::Description),
            weather: f(TrackField::Weather),
            temperature: f(TrackField::Temperature) as i32,
            wind: f(TrackField::Wind),
            surfaces: TrackField::SURFACES.map(&f),
            stage_number: f(TrackField::Stage),
            number: f(TrackField::Number),
            number_label_one: f(TrackField::NumberLabelOne) == 1,
        };
        fault.check()?;
        let made = match &drive {
            Some(drive) => Entry {
                duration: rc2k_core::math::units::minutes_to_hhmm(drive.figures.duration),
                length: drive.figures.length,
                surfaces: drive.figures.surfaces,
                ..made
            },
            None => made,
        };
        // The total of a stage of a mod is its own, or follows its class times (a made-up one is
        // as long as the stage); a game stage's is the table's.
        let duration = if made_stage.is_some() && drive.is_none() {
            rc2k_core::math::units::minutes_to_hhmm(rc2k_core::mods::stage::duration_minutes(
                own.duration,
                class_times,
            ))
        } else {
            made.duration
        };
        Ok(Entry {
            duration,
            length: own
                .length_m
                .map_or(made.length, |m| hundredths_of_a_mile(f64::from(m))),
            surfaces: own.surfaces.or(road_surfaces).unwrap_or(made.surfaces),
            temperature: own.temperature.unwrap_or(made.temperature),
            ..made
        })
    };
    // A stage a program's race or its mod's rally runs in another look or in rain or snow says so
    // in place of the weather its own entry tells of.
    let weather = o
        .system
        .records()
        .stage_tables()
        .conditions_words(record)?
        .map(|words| {
            let mut line = Vec::new();
            for (n, id) in words.text_ids().into_iter().enumerate() {
                if n > 0 {
                    line.push(b' ');
                }
                line.extend(crate::strings::append_string_by_id::own_text(o.strings, id));
            }
            line
        });
    let heading = if heading_font == HEADING_FONT {
        Font::Heading
    } else {
        Font::RallyHeading
    };
    let mut screen = PanelScreen::new(canvas, o);
    rc2k_core::screens::stage_panel::body(
        &mut screen,
        view.start_or(record.record(&o.system.records().stage_tables())?.hhmm()),
        &entry,
        units(o.strings),
        heading,
        keep_entry_34,
        view.texts(rc2k_core::screens::stage_panel::OwnTexts {
            description: own_description
                .as_deref()
                .or(drive.as_ref().map(|drive| drive.description.as_slice())),
            weather: weather.as_deref(),
        }),
    )
}

/// What the stage page shows of a rally of one drive in place of its first stage's figures.
struct DrivePage {
    figures: rc2k_core::mods::drive_figures::DriveFigures,
    /// The text of the description area (lines joined by line breaks, no NUL).
    description: Vec<u8>,
}

/// Hundredths of a mile in a length in metres.
pub(crate) fn hundredths_of_a_mile(metres: f64) -> u32 {
    const METRES_PER_MILE: f64 = 1609.344;
    (metres / METRES_PER_MILE * 100.0).round() as u32
}

/// The drive's page when `record` is the one stage of a mod's rally of one drive: its length (the
/// built course's when it was built in this run, else the stages' own), its time and surfaces from
/// its stages, and its description (the rally's own, or the names of its stages).
fn drive_page(
    o: crate::owners::Owners<'static>,
    record: RecordRef,
    group: u32,
) -> Result<Option<DrivePage>, Refused> {
    use rc2k_core::mods::drive_figures::{StageFigures, combine, description_with_note};
    let stages = &o.system.records().stage_tables();
    let Some((table, place)) = stages.drive_of(record) else {
        return Ok(None);
    };
    let Some(view) = table.rally.rally.drive(place) else {
        return Ok(None);
    };
    let fault = crate::errors::Fault::default();
    let durations = o.menus.lists.read().durations;
    let mut figures = Vec::new();
    let mut names = Vec::new();
    for stage in table.rally.course_stages.get(place).into_iter().flatten() {
        let track = stage.track;
        let entry = stages
            .trak_pak
            .tracks
            .get(track as usize)
            .ok_or(BadInput("a rally stage past the track pack"))?;
        let field = |f: TrackField| entry.get(f);
        figures.push(StageFigures {
            length: field(TrackField::Length),
            duration: *durations
                .get(field(TrackField::Duration) as usize)
                .ok_or(BadInput("a stage duration past the 37"))?,
            surfaces: TrackField::SURFACES.map(field),
        });
        names.push(fault.ok(crate::screens::draw_stage_heading::string_bytes(
            o.string_owners(),
            field(TrackField::Name),
        )));
    }
    fault.check()?;
    let built = stages
        .mod_course_of(record, group)?
        .and_then(|chosen| crate::race::course_splits::built_length(&chosen.course_key()))
        .map(hundredths_of_a_mile);
    let text = match view.description {
        Some(text) => letters::bytes_of(text),
        None => {
            let mut line = crate::strings::append_string_by_id::own_text(
                o.strings,
                rc2k_core::strings::own::id::DRIVE_STAGES,
            );
            for (n, name) in names.iter().enumerate() {
                line.extend_from_slice(if n == 0 { b" " } else { b", " });
                line.extend_from_slice(name);
            }
            line
        }
    };
    // The mods whose edits the course is built with are named under the description.
    let note = stages
        .mod_course_of(record, group)
        .ok()
        .flatten()
        .and_then(|chosen| crate::race::program_course::edits_note(&chosen.stages, o.strings));
    Ok(Some(DrivePage {
        figures: combine(&figures, built),
        description: description_with_note(&text, note.as_deref()),
    }))
}

/// The panel's screen for `rc2k_core::screens::stage_panel`: the best times' names copied
/// out of their tables (`HeldText::Held`), the game's texts drawn where they are.
pub(super) type PanelScreen<'a> = GameScreen<
    'a,
    rc2k_core::screens::stage_panel::Font,
    rc2k_core::screens::stage_panel::Work,
    crate::screens::game_screen::HeldText,
>;

/// Stage `stage`'s best time (its first) in `table`, copied out. Refuses no table and a stage
/// past it.
pub(super) fn best_of(
    table: &crate::menu::event_flow::StageTable,
    stage: u32,
) -> Result<rc2k_core::saves::entries::BestTime, crate::errors::BadInput> {
    if !table.is_taken() {
        return Err(crate::errors::BadInput("no best times table"));
    }
    table
        .with(|t| t.at(stage as usize).map(|s| s[0]))?
        .ok_or(crate::errors::BadInput("a stage past its best times table"))
}

/// The record rows, with the stage's best time (the record's table number its stage) from
/// `table`. Returns whether the last text was too wide for its box.
pub(super) fn draw_records_from(
    o: crate::owners::Owners<'static>,
    system: &crate::system::owner::System,
    table: &crate::menu::event_flow::StageTable,
    set: usize,
    record: RecordRef,
    canvas: &mut dyn Canvas,
) -> Result<bool, Refused> {
    if let Some(too_wide) = draw_drive_without_records(o, system, set, record, canvas)? {
        return Ok(too_wide);
    }
    let best = best_of(
        table,
        record
            .record(&system.records().stage_tables())?
            .event_slot(),
    )?;
    draw_stage_records(o, system, &best, canvas)
}

/// The record rows as the two "selected stage" panels draw them: from the group 1 table when
/// group 1 is selected, else from the usual one, and not at all while either the group 1
/// table or the chosen one is missing. Returns whether the last text was too wide
/// for its box (false when nothing is drawn).
pub(super) fn draw_records_for_group(
    o: crate::owners::Owners<'static>,
    system: &crate::system::owner::System,
    group: u32,
    record: RecordRef,
    canvas: &mut dyn Canvas,
) -> Result<bool, Refused> {
    let tables = &o.saves.best_tables;
    if !tables.course_times.is_taken() {
        return Ok(false);
    }
    let (table, set) = if group != 1 {
        (&tables.stage_times, 0)
    } else {
        (&tables.course_times, 1)
    };
    if !table.is_taken() {
        return Ok(false);
    }
    draw_records_from(o, system, table, set, record, canvas)
}

/// The record rows of a rally of one drive that has no drive recorded in table `set` (0 .. 3, the
/// order of the records file's tables): "none" in place of the holders, which the game makes up
/// for the rally from a first stage's. Returns whether the last text was too wide for its box;
/// nothing is drawn (`None`) for any other stage, or one that has a drive recorded.
pub(super) fn draw_drive_without_records(
    o: crate::owners::Owners<'static>,
    system: &crate::system::owner::System,
    set: usize,
    record: RecordRef,
    canvas: &mut dyn Canvas,
) -> Result<Option<bool>, Refused> {
    let Some((k, stage)) = drive_rally(system, record) else {
        return Ok(None);
    };
    if crate::saves::mod_records::drives_of(k)
        .iter()
        .any(|drive| drive.stage == stage && drive.set == set)
    {
        return Ok(None);
    }
    let none = crate::strings::append_string_by_id::own_text(
        o.strings,
        rc2k_core::strings::own::id::DRIVE_NO_RECORD,
    );
    Ok(Some(rc2k_core::screens::stage_panel::records_none(
        &mut PanelScreen::new(canvas, o),
        &none,
    )?))
}

/// The place among the mods' rallies of the rally `record` is a stage of, and the stage's place in
/// it, when the stage's course is one a program builds.
fn drive_rally(system: &crate::system::owner::System, record: RecordRef) -> Option<(usize, usize)> {
    let k = record.table.mod_rally()?;
    system
        .records()
        .stage_tables()
        .drive_of(record)
        .map(|(_, n)| (k, n))
}

// ---- support ----

/// The string id of item `n` (from 0) of the current menu, or None without a menu
/// (or past its end).
pub(super) fn menu_item_id<'a>(
    screens: &'a Screens,
    tables: &'a crate::menu::menus_store::MenuTables,
    n: u32,
) -> Option<ItemString<'a>> {
    let menu = screens.loop_flags.menu.get().ok()?;
    menu.items(tables).get(n as usize).map(|i| i.string_id())
}
