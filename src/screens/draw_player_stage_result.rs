//! The player's result on a championship stage: three labels, the stage's heading, the
//! player's time and top speed (with its unit), the car's sprite, the name and the flag's sprite
//! after it. Refuses no current player or name, no stage records and what `strings::append_speed`
//! refuses.
//!
//! While a program's result page is open (`menu::program_screen`), the page shows its lines and
//! its driver in place of the game's player: both become a `player_result::Player`, which alone
//! the page draws.

use crate::errors::{BadInput, Refused};
use crate::menu::program_screen::PlayerResultOffer;
use crate::screens::best_scores::{STAGE_TIMES, draw_times_heading};
use crate::screens::game_screen::PlayerResultScreen;
use crate::text::draw_text::Canvas;
use rc2k_core::screens::player_result::{NAME_ROOM, Player, program_time, stage_result};

pub fn draw_player_stage_result(
    o: crate::owners::Owners<'static>,
    system: &crate::system::owner::System,
    canvas: &mut dyn Canvas,
) -> Result<(), Refused> {
    if let Some(offer) = crate::menu::program_screen::player_result() {
        return draw_program_result(o, &offer, canvas);
    }
    let data = o.data;
    let menus = o.menus;
    let player = crate::menu::player_settings::current(menus, data)?.get();
    let name =
        crate::screens::game_screen::player_name_of(crate::menu::player_name::name(menus, data)?);
    let top_speed = player.figure;
    let speed = speed_text(o, top_speed)?;
    (STAGE_TIMES.records)(menus, system)?;
    // The logic is in `rc2k_core::screens::player_result::stage_result`.
    let p = Player {
        name,
        nation: player.nationality,
        car: player.car_number,
        time: player.time,
        speed,
    };
    stage_result(
        &mut PlayerResultScreen::new(canvas, o),
        &mut |s: &mut PlayerResultScreen| draw_times_heading(o, system, &STAGE_TIMES, s.canvas),
        &p,
        crate::strings::append_time::show_hours(o.strings),
    )?;
    Ok(())
}

/// A top speed in tenths of a mile an hour, in the player's units with its unit, no NUL.
fn speed_text(o: crate::owners::Owners<'static>, tenths: u32) -> Result<Vec<u8>, BadInput> {
    crate::strings::append_speed::append_speed(
        o.string_owners(),
        tenths,
        true,
        crate::strings::units::units(o.strings),
    )
}

/// A program's result page: its lines and its driver's name cut to their places, its car's small
/// picture (read when the screen was asked for).
fn draw_program_result(
    o: crate::owners::Owners<'static>,
    offer: &PlayerResultOffer,
    canvas: &mut dyn Canvas,
) -> Result<(), Refused> {
    use crate::gfx::typefaces::fonts;
    use crate::screens::program_screen::fit;
    let result = &offer.result;
    let room = rc2k_core::screens::results_pages::HEADING_ROOM;
    let first = fit(fonts::STAGE_TITLE, &result.heading, room, canvas).0;
    let second = (!result.subheading.is_empty())
        .then(|| fit(fonts::STAGE_TITLE, &result.subheading, room, canvas).0);
    let mut name = fit(fonts::VALUES, &result.name, NAME_ROOM, canvas).0;
    name.push(0);
    let speed = match result.top_speed_tenths_mph {
        Some(tenths) => speed_text(o, tenths)?,
        None => Vec::new(),
    };
    let p = Player {
        name: crate::screens::game_screen::held_name(Some(name))?,
        nation: u32::from(result.nation),
        car: offer.car,
        time: program_time(result.time_ms),
        speed,
    };
    stage_result(
        &mut PlayerResultScreen::new(canvas, o),
        &mut |s: &mut PlayerResultScreen| {
            rc2k_core::screens::best_scores::own_heading(
                &mut crate::screens::best_scores::ScoresScreen::new(s.canvas, o),
                &first,
                second.as_deref(),
            )?;
            Ok(())
        },
        &p,
        crate::strings::append_time::show_hours(o.strings),
    )?;
    Ok(())
}
