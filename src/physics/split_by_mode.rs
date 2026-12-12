//! The split's figure by the race mode (`run_kind`): 2 the car's place (the first car block's
//! `place`) into the place field; 1 `physics::rank_split_time`; 3 `physics::compare_split_times`;
//! otherwise nothing.
//!
//! Refuses what the steps refuse.
use crate::errors::Refused;
use crate::physics::compare_split_times::compare_split_times;
use crate::physics::rank_split_time::rank_split_time;
use crate::physics::split_tables_store::SplitTables;
use crate::race::league_store::League;
use crate::race::overlay_store::OverlayBlock;
use crate::race::owner_shared::RaceShared;
use rc2k_core::physics::splits::{SplitFigure, split_figure_with_field};

// Core: `rc2k_core::physics::splits::split_figure_with_field`.
pub(super) fn split_by_mode(
    o: crate::owners::Owners<'static>,
    split_tables: &mut SplitTables,
    league: &mut League,
    overlay: &std::cell::RefCell<OverlayBlock>,
    shared: &RaceShared,
    car_blocks: &crate::race::blocks_store::CarBlocks,
) -> Result<(), Refused> {
    let run_kind = shared.vars().run_kind;
    let has_field = crate::programs::race_setup::rivals().is_some();
    match split_figure_with_field(run_kind, has_field) {
        SplitFigure::Place => {
            shared.car_mut().split_gaps[0] = car_blocks.cars[0].mode2_place;
            Ok(())
        }
        SplitFigure::Rank => rank_split_time(o, split_tables, overlay, shared),
        SplitFigure::Compare => compare_split_times(
            o,
            league,
            &shared.work(),
            &shared.state,
            &mut shared.car_mut(),
        ),
        SplitFigure::Nothing => Ok(()),
    }
}
