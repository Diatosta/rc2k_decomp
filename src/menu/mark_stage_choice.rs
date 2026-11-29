//! `menu::mark_stage_choice`: the stage screens' map takes the stage being chosen.

use crate::menu::champ_store::ChampView;

pub fn mark_stage_choice(champ: &ChampView) {
    champ.write().stage_mode = rc2k_core::menu::event::MapStage::Choice;
}
