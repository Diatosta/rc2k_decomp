//! An arcade level's end. A level not won (the first player's place is not 1) plays the losing
//! tune, shows the level-end page (its "level over" words) and sets the retry flag. A won mod's
//! level plays the winning tune and shows the page with its "level complete" words. A won game's
//! level plays the winning tune and the finale; the first time it is won its secret car is shown
//! and added to the cars, and the game is saved. Each end is logged with its place.
//!
//! Refused before anything: a level past 5.

use crate::errors::Refused;
use crate::menu::lists_store::CarList;
use crate::menu::owner::Menus;
use crate::menu::screen_id::ScreenId;
use crate::menu::screen_loop::{Entry, run_screen};

pub fn arcade_level_end(
    menus: &Menus,
    _sound: &crate::sound::owner::Sound,
    entry: &Entry,
) -> Result<(), Refused> {
    let data = entry.owners.data;
    let play = &menus.play;
    use rc2k_core::menu::arcade::{FIRST_MOD_LEVEL, first_win, won, won_level};
    let place = play.results.read().players[0].position;
    let level = play.arcade.read().level;
    let (outcome, ending) = match (won(place), level >= FIRST_MOD_LEVEL) {
        (false, _) => ("lost", "the level-over page"),
        (true, true) => ("won", "the level-complete page"),
        (true, false) => ("won", "the finale"),
    };
    crate::program_log::log(&format!(
        "arcade level {} ends {outcome}: the first player's place is {place}; it goes to {ending}",
        level + 1
    ));
    if !won(place) {
        crate::sound::play_tune_7::play_tune_7(entry.owners);
        run_screen(ScreenId::ArcadeLevelEndResults, entry)?;
        play.arcade.write().retry = true;
        return Ok(());
    }
    // A mod's level opens nothing and gives no car: it ends with its results.
    if level >= FIRST_MOD_LEVEL {
        crate::sound::play_tune_6::play_tune_6(entry.owners);
        run_screen(ScreenId::ArcadeLevelEndResults, entry)?;
        crate::saves::save_game_data::save_game_data_to_files(entry.owners)?;
        return Ok(());
    }
    let level = won_level(level)?;
    crate::sound::play_tune_6::play_tune_6(entry.owners);
    crate::menu::arcade_finale::arcade_finale(entry.owners)?;
    if first_win(play.arcade.opened(level as usize)) {
        play.arcade.open(level as usize);
        let shown = entry.with_list(Some(CarList::Shown));
        run_screen(ScreenId::CarSpecsDisplay, &shown)?;
        crate::menu::arcade_steps::add_shown_car(menus, data)?;
        crate::menu::arcade_steps::remove_shown_car(
            menus,
            &mut || {
                crate::saves::list_car_numbers::list_car_numbers_in(&data.cars)
                    .map_err(Refused::from)
            },
            data,
        )?;
    }
    crate::saves::save_game_data::save_game_data_to_files(entry.owners)?;
    Ok(())
}
