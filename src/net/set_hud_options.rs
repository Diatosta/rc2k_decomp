//! Gives this machine's car the player's HUD: its bits from the saved HUD bits, or, when that
//! is -1, from the individual switches; its view from the view setting; and the mipmapping, lens
//! flare, reflection, shadow, car detail and headlight settings.

use crate::gfx::owner::Gfx;
use crate::race::owner::Race;
use crate::race::owner_shared::RaceShared;
use rc2k_core::net::cars;

/// The switches, in order (their bits: `rc2k_core::net::cars::HUD_SWITCH_BITS`).
fn switches(race: &Race) -> [u32; 9] {
    let data = race.shared.state.data();
    let car = &data.settings.cars[0];
    [
        car.map_area,
        car.rear_mirror,
        car.rev_counter,
        car.message_display,
        car.driver_info,
        car.metric_units,
        car.progress_bar,
        car.car_info,
        car.pace_notes,
    ]
}
/// The settings words copied to the race's variables
/// (`crate::test_support::own::race().shared.vars.settings_words`).
fn copied_words(race: &Race) -> [u32; 5] {
    let options = race.shared.state.data().settings.visual_options();
    [
        options.lens_flare,
        options.reflections,
        options.car_shadows,
        options.car_detail,
        options.headlights,
    ]
}

/// This machine's car's block.
pub(super) fn own_block(
    shared: &RaceShared,
    player: u32,
) -> Result<std::cell::RefMut<'_, crate::physics::car_store::Car>, crate::errors::BadInput> {
    shared.race_car_mut(player as usize)
}
pub(super) fn set_hud_options(
    race: &Race,
    net: &crate::net::owner::Net,
    gfx: &Gfx,
) -> Result<(), crate::errors::BadInput> {
    let mut bits = race.shared.state.data().results.hud_bits_current;
    // The logic is in `rc2k_core::net::cars::hud_bits`.
    if bits == cars::NOT_KEPT {
        bits = cars::hud_bits(switches(race));
    }
    let mut block = own_block(&race.shared, net.race_slot.player())?;
    block.option_bits = bits;
    block.camera_view = race.shared.state.data().settings.cars[0].view;
    race.shared
        .vars
        .get()
        .mip_setting
        .set(gfx.display.choices.mipmapping.get());
    for (to, from) in race
        .shared
        .vars
        .get()
        .settings_words
        .iter()
        .zip(copied_words(race))
    {
        to.set(from);
    }
    Ok(())
}
