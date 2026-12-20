//! The overall best scores (group 4) with their heading (the section's name in event mode
//! 0x13, else string 0x362) and the player's own scores in the highlight fonts (see
//! `screens/best_scores.rs`); at a mod's series' end, the mod's table. Refuses no table.

use crate::errors::Refused;
use crate::screens::best_scores::*;
use crate::text::draw_text::Canvas;

pub fn draw(o: crate::owners::Owners<'static>, canvas: &mut dyn Canvas) -> Result<(), Refused> {
    // At a mod's series' end the page shows the mod's table.
    if draw_series_end(o, false, canvas)? {
        return Ok(());
    }
    draw_scores_with_heading(o, &OVERALL_BEST_SCORES, false, canvas)
}
