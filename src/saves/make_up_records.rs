//! The made-up records of a game with no records file (and of a set of mods that change play, which
//! start as the game's do): best times for the tables the best times file holds and the
//! championship's rallies, and record holders for every stage of the thirteen record tables.

use crate::errors::Refused;
use crate::saves::default_times::to_the_log;

/// Made-up best times for the tables the best times file holds and the championship's rallies, as
/// the game makes them when it has no file (and for the records of a set of mods that change
/// play, which start as the game's do).
pub(crate) fn make_up_best_times(o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    let (menus, system, race, saves, data) = (o.menus, o.system, o.race, o.saves, o.data);
    use crate::saves::{
        default_best_scores, default_championship_times, default_checkpoint_times,
        default_class_times, default_stage_times, default_stage_times_alt,
    };
    default_best_scores::default_best_scores(o.string_owners(), data, race, &saves.best_tables)?;
    default_championship_times::default_championship_times(
        o.string_owners(),
        menus,
        race,
        system,
        saves,
        &mut to_the_log,
        data,
    )?;
    default_checkpoint_times::default_checkpoint_times(
        o.string_owners(),
        menus,
        race,
        &saves.best_tables,
        system,
        &mut to_the_log,
        data,
    )?;
    default_class_times::default_class_times(o.string_owners(), data, race, &saves.best_tables)?;
    default_stage_times::default_stage_times(
        o.string_owners(),
        menus,
        race,
        &saves.best_tables,
        system,
        &mut to_the_log,
        data,
    )?;
    default_stage_times_alt::default_stage_times_alt(
        o.string_owners(),
        menus,
        race,
        &saves.best_tables,
        system,
        &mut to_the_log,
        data,
    )
}

/// Made-up record holders for every stage of the thirteen record tables (those without one).
pub(crate) fn make_up_stage_records(o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    let system = o.system;
    // The tables are read before the loop: a borrow in the loop's head would last the whole loop
    // and clash with the store's borrow to write.
    let tables = system.records().stage_tables().made_up_tables();
    for table in tables {
        crate::records::default_stage_records::default_stage_records(
            o.string_owners(),
            &o.race.shared.random,
            &mut system.records().stage_tables_mut(),
            table,
            o.data,
        )?;
    }
    Ok(())
}
