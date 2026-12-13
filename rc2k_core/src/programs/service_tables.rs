//! The cars' service tables a program may ask for (`Topic::ServiceTable`): the game's, set once its
//! car table is read and kept for the answers, by car id.

use rc2k_program::service::ServiceTable;
use std::sync::{Mutex, MutexGuard};

static TABLES: Mutex<Vec<(String, ServiceTable)>> = Mutex::new(Vec::new());

fn tables() -> MutexGuard<'static, Vec<(String, ServiceTable)>> {
    TABLES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The tables the game has, by car id; the ones before are gone.
pub fn set(all: Vec<(String, ServiceTable)>) {
    *tables() = all;
}

/// The service table of the car `id`: none for a car with no table (a mod's).
pub fn table_of(id: &str) -> Option<ServiceTable> {
    tables().iter().find(|(car, _)| car == id).map(|(_, t)| *t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_is_found_by_its_car() {
        let table = ServiceTable {
            pairs: [(1, 2); 14],
            flat: [3, 4, 5, 6],
        };
        set(vec![("game:3".into(), table)]);
        assert_eq!(table_of("game:3"), Some(table));
        assert_eq!(table_of("game:4"), None);
        set(Vec::new());
        assert_eq!(table_of("game:3"), None);
    }
}
