//! The results pages' row steps: the first row shown (`champ_view.rows.first_row`) ten back or
//! on, then `menu::stage_range_caption`. The rows' count is the page's own
//! (`champ_view.rows.count`); the rule is `rc2k_core::menu::steps::rows`: a table of one page
//! stays at row 1.
//!
//! Left/right handlers of the results pages' items.

use crate::errors::Refused;
use crate::menu::champ_store::ChampView;

/// `on` the direction.
pub(super) fn step_rows(
    champ: &ChampView,
    text_buffers: &crate::screens::text_buffers_store::TextBuffers,
    on: bool,
) -> Result<(), Refused> {
    let (row, count) = {
        let rows = &champ.read().rows;
        (rows.first_row, rows.count)
    };
    champ.write().rows.first_row = rc2k_core::menu::steps::rows(row, count, on);
    crate::menu::stage_range_caption::stage_range_caption(champ, text_buffers)?;
    Ok(())
}
