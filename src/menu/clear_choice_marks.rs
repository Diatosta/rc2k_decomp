//! `menu::clear_choice_marks`: the carousel's four held pictures set to none (the car choice's
//! picture slots).

use crate::menu::owner::Screens;

pub(super) fn clear_choice_marks(screens: &Screens) -> Result<(), crate::errors::BadInput> {
    screens.carousel.write().pictures.held = [rc2k_core::scene::carousel::NONE; 4];
    Ok(())
}
