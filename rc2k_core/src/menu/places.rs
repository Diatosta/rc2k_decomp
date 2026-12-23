//! The places of the menus: named lists the game fills with its own rows and the mods' programs'
//! entries (`menu.entries`), and the pager that shows a list too long for a page.
//!
//! The game's own rows of a place are its *base list* (`base_keys`): rows with keys,
//! given with the labels the player sees. `resolve` puts the programs' answers on a base list and
//! gives the rows a screen is built from; with no program that is the base list unchanged, so the
//! screens look as they always did. A program only adds entries; the game's own rows stay. An
//! answer that cannot be put on the list is left out whole, with the reason: nothing is guessed in
//! its place.

use rc2k_program::limits::{MAX_ENTRIES_PER_CALL, MAX_SAVED_GAME_ENTRIES};
use rc2k_program::menu::{BaseEntry, EntriesOut, Entry, Order, Place, Visibility};
use std::ops::Range;

/// The rally modes menu's items, in the order of its table: the simple rally, the two
/// simulations (the one open to start and the one that opens with the first), the arcade and the
/// time trial. A program's entries go after them.
pub const RALLY_MODES: [&str; 5] = [
    "rally.simple",
    "rally.simulation",
    "rally.simulation_next",
    "rally.arcade",
    "rally.time_trial",
];

/// How many entries the programs may add to the rally modes menu in all: every place of the menu's
/// ring after the game's own objects (`mode_ring`).
pub const MOST_RALLY_MODE_ENTRIES: usize = crate::menu::mode_ring::MOST_ENTRIES;

/// The rows of the mods' page that are the page's own: add a mod, add a folder, look again, remove.
pub const MODS_PAGES: [&str; 4] = ["mods.add", "mods.add_folder", "mods.rescan", "mods.remove"];

/// The keys of the game's own rows of a place.
pub fn base_keys(place: Place) -> &'static [&'static str] {
    match place {
        Place::ModsPages => &MODS_PAGES,
        Place::RallyModes => &RALLY_MODES,
        // The load screen's Mods pages hold only the programs' entries.
        Place::SavedGames => &[],
    }
}

/// The base list of a place with the labels the player sees: `label` gives the label of a row by
/// its key (the game's texts, in the language in use).
pub fn base_list(place: Place, label: impl Fn(&str) -> String) -> Vec<BaseEntry> {
    base_keys(place)
        .iter()
        .map(|key| BaseEntry {
            key: (*key).to_owned(),
            label: label(key),
        })
        .collect()
}

/// What one program answered for a place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contribution {
    pub mod_id: String,
    /// The mod's name.
    pub mod_name: String,
    pub out: EntriesOut,
}

/// Where a row of a place comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The game's own row.
    Base,
    /// A program's entry.
    Mod {
        mod_id: String,
        mod_name: String,
        /// The program's key for the entry (the one `menu.pick` is told).
        key: String,
    },
}

/// A row of a place's final list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The game's key, or `modid:key` for a program's entry.
    pub id: String,
    pub label: String,
    pub origin: Origin,
    pub enabled: bool,
    /// Why the row cannot be picked, for a locked entry.
    pub locked: Option<String>,
    /// The object a program's entry chose for the menu's ring; none for the game's own rows and
    /// for an entry that leaves it to the game.
    pub object: Option<rc2k_program::menu::MenuObject>,
    /// What the load screen's panel shows of a program's saved state, for an entry of the load
    /// screen's Mods pages that gives it.
    pub saved: Option<rc2k_program::menu::SavedGame>,
}

impl Row {
    /// Whether the player can pick the row.
    pub fn pickable(&self) -> bool {
        self.enabled && self.locked.is_none()
    }
}

/// The game's id of a program's entry.
pub fn entry_id(mod_id: &str, key: &str) -> String {
    format!("{mod_id}:{key}")
}

/// A program whose answer was left out, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub mod_id: String,
    pub reason: String,
}

/// A place's final list and the answers that were left out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    pub rows: Vec<Row>,
    pub problems: Vec<Problem>,
}

fn base_row(entry: &BaseEntry) -> Row {
    Row {
        id: entry.key.clone(),
        label: entry.label.clone(),
        origin: Origin::Base,
        enabled: true,
        locked: None,
        object: None,
        saved: None,
    }
}

fn mod_row(c: &Contribution, entry: &Entry) -> Option<Row> {
    let locked = match &entry.visibility {
        Visibility::Hidden => return None,
        Visibility::Shown => None,
        Visibility::Locked(reason) => Some(reason.clone()),
    };
    Some(Row {
        id: entry_id(&c.mod_id, &entry.key),
        label: entry.label.clone(),
        origin: Origin::Mod {
            mod_id: c.mod_id.clone(),
            mod_name: c.mod_name.clone(),
            key: entry.key.clone(),
        },
        enabled: entry.enabled,
        locked,
        object: entry.object.clone(),
        saved: entry.saved.clone(),
    })
}

/// Puts one program's answer on `rows`, or says why it cannot be. The rows are left as they were
/// on a refusal.
fn apply(place: Place, rows: &mut Vec<Row>, c: &Contribution) -> Result<(), String> {
    let out = &c.out;
    if out.add.len() > MAX_ENTRIES_PER_CALL {
        return Err(format!(
            "gives {} entries to one place, more than the {MAX_ENTRIES_PER_CALL} allowed",
            out.add.len()
        ));
    }
    let mut next = rows.clone();
    for entry in &out.add {
        let Some(row) = mod_row(c, entry) else {
            continue;
        };
        let at = match &entry.order {
            Order::Last => next.len(),
            Order::Before(key) | Order::After(key) => {
                let Some(at) = position_of(&next, &c.mod_id, key) else {
                    return Err(format!(
                        "puts the entry {} before or after {key}, which the place does not have",
                        entry.key
                    ));
                };
                if matches!(entry.order, Order::After(_)) {
                    at + 1
                } else {
                    at
                }
            }
        };
        next.insert(at, row);
    }
    let mut seen = std::collections::HashSet::new();
    if let Some(row) = next.iter().find(|r| !seen.insert(r.id.as_str())) {
        return Err(format!("has the entry {} twice in the place", row.id));
    }
    let added = next.iter().filter(|r| r.origin != Origin::Base).count();
    if place == Place::RallyModes && added > MOST_RALLY_MODE_ENTRIES {
        return Err(format!(
            "makes {added} entries in all in the rally modes, whose ring has places for {MOST_RALLY_MODE_ENTRIES}"
        ));
    }
    if place == Place::SavedGames && added > MAX_SAVED_GAME_ENTRIES {
        return Err(format!(
            "makes {added} entries in all on the load screen's Mods pages, which have rows for {MAX_SAVED_GAME_ENTRIES}"
        ));
    }
    *rows = next;
    Ok(())
}

/// The row an ordering key names: a game's key, or an entry of the program itself (its own key)
/// or another program's (`modid:key`).
fn position_of(rows: &[Row], mod_id: &str, key: &str) -> Option<usize> {
    let own = entry_id(mod_id, key);
    rows.iter().position(|r| r.id == key || r.id == own)
}

/// The final list of `place`: `base` with each program's answer put on it, in the order of the
/// answers (the mods' order). An answer that cannot be put on (an ordering key the place has not,
/// an entry twice, too many entries) is left out whole and listed in `problems`.
pub fn resolve(place: Place, base: &[BaseEntry], contributions: &[Contribution]) -> Resolved {
    let mut rows: Vec<Row> = base.iter().map(base_row).collect();
    let mut problems = Vec::new();
    for c in contributions {
        if let Err(reason) = apply(place, &mut rows, c) {
            problems.push(Problem {
                mod_id: c.mod_id.clone(),
                reason,
            });
        }
    }
    Resolved { rows, problems }
}

/// How many pages a list of `count` rows has at `per_page` rows to a page (one, even when it is
/// empty).
pub fn pages(count: usize, per_page: usize) -> usize {
    count.div_ceil(per_page.max(1)).max(1)
}

/// Whether a list needs the pager's controls: it does not fit the page of the game's own screen.
/// A list that fits is that page and nothing else, so a screen with no mod is the game's.
pub fn needs_pager(count: usize, per_page: usize) -> bool {
    count > per_page
}

/// The rows of page `page` of a list of `count` (an empty range past the last page).
pub fn page_rows(page: usize, count: usize, per_page: usize) -> Range<usize> {
    let first = page.saturating_mul(per_page).min(count);
    first..first.saturating_add(per_page).min(count)
}

/// The page after `page`, and the first after the last.
pub fn next_page(page: usize, count: usize, per_page: usize) -> usize {
    (page + 1) % pages(count, per_page)
}

/// The page the row `row` is on.
pub fn page_of(row: usize, per_page: usize) -> usize {
    row / per_page.max(1)
}

/// `page` kept to a page the list has (a list that got shorter).
pub fn clamp_page(page: usize, count: usize, per_page: usize) -> usize {
    page.min(pages(count, per_page) - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(keys: &[&str]) -> Vec<BaseEntry> {
        keys.iter()
            .map(|k| BaseEntry {
                key: (*k).into(),
                label: k.to_uppercase(),
            })
            .collect()
    }

    fn entry(key: &str, order: Order) -> Entry {
        Entry {
            key: key.into(),
            label: format!("Label {key}"),
            order,
            enabled: true,
            visibility: Visibility::Shown,
            object: None,
            saved: None,
        }
    }

    fn from(mod_id: &str, out: EntriesOut) -> Contribution {
        Contribution {
            mod_id: mod_id.into(),
            mod_name: format!("Mod {mod_id}"),
            out,
        }
    }

    fn open(base: &[BaseEntry], contributions: &[Contribution]) -> Resolved {
        resolve(Place::ModsPages, base, contributions)
    }

    fn ids(r: &Resolved) -> Vec<&str> {
        r.rows.iter().map(|r| r.id.as_str()).collect()
    }

    #[test]
    fn with_no_program_the_list_is_the_base_list() {
        let b = base(&["a", "b", "c"]);
        let r = open(&b, &[]);
        assert_eq!(ids(&r), ["a", "b", "c"]);
        assert!(r.problems.is_empty());
        assert!(
            r.rows
                .iter()
                .all(|row| row.origin == Origin::Base && row.pickable())
        );
        assert_eq!(r.rows[1].label, "B");
        let empty = from("m", EntriesOut::default());
        assert_eq!(open(&b, &[empty]), r);
    }

    #[test]
    fn entries_go_last_before_or_after_a_key_in_the_order_given() {
        let b = base(&["a", "b"]);
        let out = EntriesOut {
            add: vec![
                entry("x", Order::Last),
                entry("y", Order::Before("a".into())),
                entry("z", Order::After("x".into())),
                entry("w", Order::After("a".into())),
            ],
        };
        let r = open(&b, &[from("m", out)]);
        assert_eq!(ids(&r), ["m:y", "a", "m:w", "b", "m:x", "m:z"]);
        assert!(r.problems.is_empty());
        match &r.rows[0].origin {
            Origin::Mod { key, .. } => assert_eq!(key, "y"),
            Origin::Base => panic!("not a program's entry"),
        }
    }

    #[test]
    fn a_later_program_orders_against_an_earlier_ones_entry() {
        let b = base(&["a"]);
        let first = from(
            "one",
            EntriesOut {
                add: vec![entry("x", Order::Last)],
            },
        );
        let second = from(
            "two",
            EntriesOut {
                add: vec![entry("y", Order::Before("one:x".into()))],
            },
        );
        let r = open(&b, &[first, second]);
        assert_eq!(ids(&r), ["a", "two:y", "one:x"]);
    }

    #[test]
    fn an_ordering_key_that_is_not_there_and_an_entry_twice_are_refused_whole() {
        let b = base(&["a", "b"]);
        let unknown_anchor = from(
            "m",
            EntriesOut {
                add: vec![entry("x", Order::After("nope".into()))],
            },
        );
        assert_eq!(open(&b, &[unknown_anchor]).problems.len(), 1);

        // The same entry twice.
        let clash = from(
            "m",
            EntriesOut {
                add: vec![entry("x", Order::Last), entry("x", Order::Last)],
            },
        );
        assert_eq!(open(&b, &[clash]).problems.len(), 1);
    }

    #[test]
    fn hidden_and_locked_entries_and_the_counts_per_place() {
        let b = base(&["a"]);
        let mut hidden = entry("h", Order::Last);
        hidden.visibility = Visibility::Hidden;
        let mut locked = entry("l", Order::Last);
        locked.visibility = Visibility::Locked("Win Wales".into());
        let mut off = entry("o", Order::Last);
        off.enabled = false;
        let out = EntriesOut {
            add: vec![hidden, locked, off],
        };
        let r = open(&b, &[from("m", out)]);
        assert_eq!(ids(&r), ["a", "m:l", "m:o"]);
        assert!(!r.rows[1].pickable());
        assert_eq!(r.rows[1].locked.as_deref(), Some("Win Wales"));
        assert!(!r.rows[2].pickable());
        assert!(r.rows[0].pickable());

        let many = from(
            "m",
            EntriesOut {
                add: (0..=MAX_ENTRIES_PER_CALL)
                    .map(|n| entry(&format!("e{n}"), Order::Last))
                    .collect(),
            },
        );
        assert_eq!(open(&b, &[many]).problems.len(), 1);
    }

    #[test]
    fn the_base_lists_are_the_games_rows() {
        let rally = base_list(Place::RallyModes, |k| format!("<{k}>"));
        assert_eq!(rally.len(), RALLY_MODES.len());
        assert_eq!(rally[0].label, "<rally.simple>");
        let mods = base_list(Place::ModsPages, str::to_owned);
        assert_eq!(mods.len(), MODS_PAGES.len());
    }

    #[test]
    fn the_rally_modes_take_entries_up_to_the_rings_places() {
        let b = base_list(Place::RallyModes, str::to_owned);
        assert_eq!(b.len(), RALLY_MODES.len());
        let one = |mod_id: &str, keys: Vec<String>| {
            from(
                mod_id,
                EntriesOut {
                    add: keys.iter().map(|k| entry(k, Order::Last)).collect(),
                },
            )
        };
        let keys = |prefix: &str, n: usize| (0..n).map(|k| format!("{prefix}{k}")).collect();
        let r = resolve(
            Place::RallyModes,
            &b,
            &[one("a", keys("x", 2)), one("b", keys("z", 8))],
        );
        assert!(r.problems.is_empty(), "{:?}", r.problems);
        assert_eq!(r.rows.len() - RALLY_MODES.len(), 10);
        assert_eq!(ids(&r)[5..8], ["a:x0", "a:x1", "b:z0"]);
        // Mods that together fill every place of the ring are taken; the entry past them is the
        // whole of the next program left out.
        let full = || -> Vec<_> {
            (0..MOST_RALLY_MODE_ENTRIES / 50)
                .map(|m| one(&format!("m{m}"), keys("e", 50)))
                .collect()
        };
        let r = resolve(Place::RallyModes, &b, &full());
        assert!(r.problems.is_empty(), "{:?}", r.problems);
        assert_eq!(r.rows.len(), RALLY_MODES.len() + MOST_RALLY_MODE_ENTRIES);
        let mut over = full();
        over.push(one("last", keys("e", 1)));
        let r = resolve(Place::RallyModes, &b, &over);
        assert_eq!(r.problems.len(), 1);
        assert_eq!(r.problems[0].mod_id, "last");
        assert_eq!(r.rows.len(), RALLY_MODES.len() + MOST_RALLY_MODE_ENTRIES);
    }

    #[test]
    fn the_load_screens_mods_pages_hold_the_programs_entries_up_to_their_rows() {
        assert!(base_list(Place::SavedGames, str::to_owned).is_empty());
        let one = |mod_id: &str, n: usize| {
            let mut out = EntriesOut::default();
            for k in 0..n {
                let mut e = entry(&format!("continue.{k}"), Order::Last);
                e.saved = Some(rc2k_program::menu::SavedGame::new("Rally 1/3"));
                out.add.push(e);
            }
            from(mod_id, out)
        };
        let r = resolve(Place::SavedGames, &[], &[one("a", 2), one("b", 1)]);
        assert!(r.problems.is_empty(), "{:?}", r.problems);
        assert_eq!(ids(&r), ["a:continue.0", "a:continue.1", "b:continue.0"]);
        assert_eq!(r.rows[2].saved.as_ref().unwrap().title, "Rally 1/3");
        // Two programs that fill every row are taken; the next one is left out whole.
        let half = MAX_SAVED_GAME_ENTRIES / 2;
        let r = resolve(
            Place::SavedGames,
            &[],
            &[one("a", half), one("b", half), one("c", 1)],
        );
        assert_eq!(r.rows.len(), MAX_SAVED_GAME_ENTRIES);
        assert_eq!(r.problems.len(), 1);
        assert_eq!(r.problems[0].mod_id, "c");
    }

    #[test]
    fn the_pager_shows_a_list_that_fits_as_one_page() {
        assert!(!needs_pager(12, 12));
        assert!(needs_pager(13, 12));
        assert_eq!(pages(0, 12), 1);
        assert_eq!(pages(12, 12), 1);
        assert_eq!(pages(13, 12), 2);
        assert_eq!(page_rows(0, 5, 12), 0..5);
        assert_eq!(page_rows(1, 30, 12), 12..24);
        assert_eq!(page_rows(2, 30, 12), 24..30);
        assert_eq!(page_rows(9, 30, 12), 30..30);
        assert_eq!(next_page(2, 30, 12), 0);
        assert_eq!(next_page(0, 30, 12), 1);
        assert_eq!(page_of(25, 12), 2);
        assert_eq!(clamp_page(5, 13, 12), 1);
        assert_eq!(clamp_page(5, 0, 12), 0);
    }
}
