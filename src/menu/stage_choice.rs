//! The stage choice's own steps: the UK map with the chosen stage
//! (`menu::draw_stage_map`), and the choice's three settings stepped, each then
//! drawing the map again.

use crate::errors::{FatalError, Refused};
use crate::menu::event_store::{EventState, EventWord};
use crate::menu::owner::Menus;
use crate::owners::Owners;
use crate::screens::draw_stage_records::selection_in;
use rc2k_core::menu::event::MapStage;

const MAP_SPRITE: u32 = 0xA0;
/// The map that cannot be loaded: no message.
const NO_MAP: FatalError = FatalError {
    code: 0x8071_2345,
    message: "",
};

/// `menu::draw_stage_map`: the stage of a program's stage page while one is open, else the stage
/// by `ChampView.stage_mode` (the arcade level's
/// `Arcade.stage`th; the championship's `records::find_record` of the record table with `section` and
/// `index`; else the choice's group, sub and `number`th), its overlay
/// `MenuLists.map_overlays[0]` at the record's `event_slot`; `ukmap.png` is loaded with it (a failed load: fatal error
/// 0x80712345), the picture takes the screen mode's size and pixel kind, and the picture is made the
/// surface, then sprite 160 is drawn at (0, 0). Refuses a choice without its tables.
pub(super) fn draw_stage_map(o: Owners<'static>) -> Result<(), Refused> {
    let data = o.data;
    let (menus, system, gfx) = (o.menus, o.system, o.gfx);
    use crate::gfx::blit_glyph::blit_glyph_on_surface;
    use crate::gfx::convert_picture::convert_picture_now_in;
    use crate::gfx::load_picture_with_overlay::load_picture_with_overlay_in;
    use crate::gfx::picture_as_surface::picture_as_surface;
    let stages = &system.records().stage_tables();
    // A program's stage page shows the stage it is turned to.
    let page = crate::menu::program_screen::stage_page(menus.screens.event.read().stage_in_section);
    let (record, group) = match page {
        Some((stage, _)) => (
            crate::menu::program_screen::page_record(stages, stage)?,
            stage.group,
        ),
        None => game_stage_on_map(o)?,
    };
    let overlay = crate::menu::texts_store::text_at(
        &menus.texts,
        menus.lists.map_overlay(
            menus,
            stages.map_slot(record.record(stages)?.event_slot()) as usize,
            data,
        )?,
    )?;
    // A stage whose course a program builds shows its own map (built here when no build is kept).
    crate::menu::route_page::build_for(o, record, group)?;
    // A stage whose course a program built shows that map, a stage of a mod with a menu picture
    // of its own that.
    let route = crate::menu::route_page::page_picture(stages, record, group)?;
    match route {
        Some(route) => {
            if !crate::gfx::load_picture::load_picture_with(&menus.texts.ukmap_png, gfx, system)? {
                return Err(NO_MAP.into());
            }
            crate::gfx::lay_route_picture::lay_route_picture_in(gfx, &route)?;
        }
        None => {
            if load_picture_with_overlay_in(
                &menus.texts.ukmap_png,
                &overlay,
                gfx,
                system,
                o.strings,
            )? {
                return Err(NO_MAP.into());
            }
        }
    }
    convert_picture_now_in(gfx)?;
    crate::gfx::picture_as_surface::take_mode_flags(gfx);
    picture_as_surface(gfx)?;
    blit_glyph_on_surface(
        MAP_SPRITE,
        menus.screens.loop_flags.read().sprite_table,
        0,
        0,
        None,
        o.gfx,
    )?;
    Ok(())
}

/// The stage the map shows by `ChampView.stage_mode`, and its group.
fn game_stage_on_map(
    o: Owners<'static>,
) -> Result<(crate::records::stages_store::RecordRef, u32), Refused> {
    let (menus, system) = (o.menus, o.system);
    let stages = &system.records().stage_tables();
    Ok(match menus.play.champ_view.read().stage_mode {
        MapStage::ArcadeLevel => {
            let table: u32 = menus.play.arcade.read().level;
            (
                crate::records::stages_store::row(
                    stages,
                    stages.level_table(table)?,
                    menus.play.arcade.read().stage,
                )?,
                crate::menu::arcade_levels::arcade_group(o),
            )
        }
        MapStage::Championship => (
            crate::records::find_record::find_record_in(
                stages,
                stages.championship(),
                menus.screens.event.read().stage_in_section as i32,
                menus.screens.event.read().section,
            )?,
            0,
        ),
        MapStage::Choice => {
            let s = selection_in(menus, system)?.ok_or(crate::errors::BadInput(
                "no stage tables for the choice: the original reads through null",
            ))?;
            (
                crate::records::stages_store::row(
                    stages,
                    s.table,
                    menus.screens.event.read().stage.number,
                )?,
                s.group,
            )
        }
    })
}

/// How a setting draws the map: the game's drawing, or a counter in the tests.
pub type Draw<'a> = &'a mut dyn FnMut() -> Result<(), Refused>;
/// The rallies of a stage group: the game's six and the mods' after them.
pub(super) fn rallies_in_group(o: Owners<'static>) -> u32 {
    (crate::records::stages_store::RALLIES_IN_GROUP
        + o.system.records().stage_tables().mod_rally_count()) as u32
}

/// The choice's settings (the rules are `rc2k_core::menu::steps::stage_sub` and
/// `stage_number`): the variable stepped, then the map drawn again (`draw`). When the map
/// refuses, the variable is put back first.
fn step(
    event: &EventState,
    word: EventWord,
    next: impl Fn(u32) -> u32,
    draw: Draw,
) -> Result<(), Refused> {
    let old = word.get(event);
    word.set(event, next(old));
    draw().inspect_err(|_| word.set(event, old))
}

/// `menu::switch_stage_group`: the group 0 <-> 1.
pub fn switch_stage_group(menus: &Menus, draw: Draw) -> Result<(), Refused> {
    step(&menus.screens.event, EventWord::StageGroup, |g| g ^ 1, draw)
}

/// `menu::next_stage_sub`: the last of the group's `rallies` or more (unsigned) to 0, else on.
pub(super) fn next_stage_sub(menus: &Menus, rallies: u32, draw: Draw) -> Result<(), Refused> {
    step(
        &menus.screens.event,
        EventWord::StageSub,
        |s| rc2k_core::menu::steps::stage_sub(s, true, rallies),
        draw,
    )
}

/// `menu::previous_stage_sub`: below 1 (signed) to the last of the group's `rallies`, else back.
pub(super) fn previous_stage_sub(menus: &Menus, rallies: u32, draw: Draw) -> Result<(), Refused> {
    step(
        &menus.screens.event,
        EventWord::StageSub,
        |s| rc2k_core::menu::steps::stage_sub(s, false, rallies),
        draw,
    )
}

/// `menu::next_stage_number`: the rally's stages or more (unsigned) to 1, else on.
pub(super) fn next_stage_number(menus: &Menus, stages: u32, draw: Draw) -> Result<(), Refused> {
    step(
        &menus.screens.event,
        EventWord::StageNumber,
        |n| rc2k_core::menu::steps::stage_number(n, true, stages),
        draw,
    )
}

/// `menu::previous_stage_number`: below 2 (signed) to the rally's stages, else back one.
pub(super) fn previous_stage_number(menus: &Menus, stages: u32, draw: Draw) -> Result<(), Refused> {
    step(
        &menus.screens.event,
        EventWord::StageNumber,
        |n| rc2k_core::menu::steps::stage_number(n, false, stages),
        draw,
    )
}

/// How many stages the choice's rally has (its group's and sub's): the game's six, or what a mod's
/// rally shows (`ModRallyTable::stage_count`).
pub(super) fn stages_of_choice(o: Owners<'static>) -> u32 {
    let (group, sub) = {
        let event = o.menus.screens.event.read();
        (event.stage.group, event.stage.sub)
    };
    o.system.records().stage_tables().stages_in(group, sub)
}

/// The choice's stage number put within its rally's stages, as a step to another rally leaves it:
/// the stage 4 of a rally of six, then a rally of one drive, is its first.
pub(super) fn keep_number_within(o: Owners<'static>) {
    let stages = stages_of_choice(o);
    let event = &o.menus.screens.event;
    let number = EventWord::StageNumber.get(event);
    EventWord::StageNumber.set(
        event,
        rc2k_core::menu::steps::stage_number_within(number, stages),
    );
}

/// Before the race of a stage the stage choice made (a single rally's or a time trial's): the
/// course its rally's program builds, when the rally names one (the race then asks the program
/// for it), none otherwise.
pub(super) fn choose_course(o: Owners<'static>) -> Result<(), Refused> {
    let selection = selection_in(o.menus, o.system)?.ok_or(crate::errors::BadInput(
        "no stage tables for the choice: the race has no course to choose",
    ))?;
    let stages = &*o.system.records().stage_tables();
    crate::race::program_course::choose(stages.mod_course_of(selection.record, selection.group)?);
    Ok(())
}
