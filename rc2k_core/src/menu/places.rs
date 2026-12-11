//! The places of the menus: named lists the game fills with its own rows and the mods' programs'
//! entries (`menu.entries`), and the pager that shows a list too long for a page.
//!
//! The game's own rows of a place are its *base list* (`base_keys`, `rally_keys`): rows with keys,
//! given with the labels the player sees. `resolve` puts the programs' answers on a base list and
//! gives the rows a screen is built from; with no program that is the base list unchanged, so the
//! screens look as they always did. A program may add entries, hide the base game's and replace
//! them, except the rows that lead to the mods (`is_protected`). An answer that cannot be put on
//! the list is left out whole, with the reason: nothing is guessed in its place.

use rc2k_program::limits::MAX_ENTRIES_PER_PLACE;
use rc2k_program::menu::{BaseEntry, EntriesOut, Entry, Order, Place, Visibility, is_protected};
use std::collections::HashMap;
use std::ops::Range;

/// The main menu's items, in the order of the menu's table: a single rally, the championship, the
/// network games and the options.
pub const MAIN_MODES: [&str; 4] = [
    "main.single",
    "main.championship",
    "main.network",
    "main.options",
];

/// The options menu's items, in the order of its table; the last leads to the mods and is
/// protected.
pub const OPTIONS_PAGES: [&str; 9] = [
    "options.player",
    "options.information",
    "options.replays",
    "options.audio",
    "options.visual",
    "options.intro",
    "options.advanced",
    "options.save_code",
    "options.mods",
];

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

/// How many entries the programs may add to the rally modes menu in all: the menu has room for
/// this many objects after the game's own.
pub const MOST_RALLY_MODE_ENTRIES: usize = 3;

/// The rows of the mods' page that are the page's own: add a mod, add a folder, look again, remove.
pub const MODS_PAGES: [&str; 4] = ["mods.add", "mods.add_folder", "mods.rescan", "mods.remove"];

/// The keys of the game's own fixed rows of a place. The rally places' rows are the rallies there
/// are (`rally_keys`), so they are not here.
pub fn base_keys(place: Place) -> &'static [&'static str] {
    match place {
        Place::MainModes => &MAIN_MODES,
        Place::OptionsPages => &OPTIONS_PAGES,
        Place::ModsPages => &MODS_PAGES,
        Place::RallyModes => &RALLY_MODES,
        Place::SingleRallies | Place::TimeTrialRallies | Place::ArcadeRallies => &[],
    }
}

/// Whether the rows of `place` are the rallies there are.
pub fn lists_rallies(place: Place) -> bool {
    matches!(
        place,
        Place::SingleRallies | Place::TimeTrialRallies | Place::ArcadeRallies
    )
}

/// The base list of a place with the labels the player sees: `labels` gives the label of a row by
/// its key (the game's texts, in the language in use). The rows of a rally place are `rallies`, as
/// `(id, label)` in the order the menu shows them.
pub fn base_list(
    place: Place,
    rallies: &[(String, String)],
    label: impl Fn(&str) -> String,
) -> Vec<BaseEntry> {
    if lists_rallies(place) {
        return rallies
            .iter()
            .map(|(id, name)| BaseEntry {
                key: id.clone(),
                label: name.clone(),
            })
            .collect();
    }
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
    /// The mod's name, which a replaced row shows.
    pub mod_name: String,
    pub out: EntriesOut,
}

/// Where a row of a place comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The game's own row.
    Base,
    /// A program's entry; `replaces` the game's row it stands in for, if it does.
    Mod {
        mod_id: String,
        mod_name: String,
        /// The program's key for the entry (the one `menu.pick` is told).
        key: String,
        replaces: Option<String>,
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
}

impl Row {
    /// Whether the player can pick the row.
    pub fn pickable(&self) -> bool {
        self.enabled && self.locked.is_none()
    }

    /// The label as a screen shows it: the entry that stands in for a row of the game has the
    /// mod's name after it, so it cannot pass for the game's own.
    pub fn shown_label(&self) -> String {
        match &self.origin {
            Origin::Mod {
                mod_name,
                replaces: Some(_),
                ..
            } => format!("{} ({mod_name})", self.label),
            _ => self.label.clone(),
        }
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
    }
}

fn mod_row(c: &Contribution, entry: &Entry, replaces: Option<String>) -> Option<Row> {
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
            replaces,
        },
        enabled: entry.enabled,
        locked,
    })
}

/// Puts one program's answer on `rows`, or says why it cannot be. The rows are left as they were
/// on a refusal.
fn apply(
    place: Place,
    rows: &mut Vec<Row>,
    c: &Contribution,
    taken_targets: &mut HashMap<String, String>,
) -> Result<(), String> {
    let out = &c.out;
    if out.add.len() + out.replace.len() > MAX_ENTRIES_PER_PLACE {
        return Err(format!(
            "gives {} entries to one place, more than the {MAX_ENTRIES_PER_PLACE} allowed",
            out.add.len() + out.replace.len()
        ));
    }
    let mut next = rows.clone();
    let mut targets = Vec::new();
    for key in out.hide.iter().chain(out.replace.iter().map(|r| &r.target)) {
        if is_protected(place, key) {
            return Err(format!(
                "hides or replaces the base entry {key}, which the game keeps"
            ));
        }
        if !next
            .iter()
            .any(|r| r.origin == Origin::Base && r.id == *key)
        {
            return Err(format!(
                "hides or replaces the base entry {key}, which the place does not have"
            ));
        }
        if let Some(other) = taken_targets.get(key) {
            return Err(format!(
                "hides or replaces the base entry {key}, which {other} already did"
            ));
        }
        targets.push(key.clone());
    }
    for replacement in &out.replace {
        let at = next
            .iter()
            .position(|r| r.origin == Origin::Base && r.id == replacement.target)
            .expect("looked up above");
        match mod_row(c, &replacement.entry, Some(replacement.target.clone())) {
            Some(row) => next[at] = row,
            None => {
                next.remove(at);
            }
        }
    }
    for key in &out.hide {
        next.retain(|r| !(r.origin == Origin::Base && r.id == *key));
    }
    for entry in &out.add {
        let Some(row) = mod_row(c, entry, None) else {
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
    if place == Place::RallyModes {
        let added = next.iter().filter(|r| r.origin != Origin::Base).count();
        if added > MOST_RALLY_MODE_ENTRIES {
            return Err(format!(
                "makes {added} entries in all in the rally modes, which have room for {MOST_RALLY_MODE_ENTRIES}"
            ));
        }
    }
    for key in targets {
        taken_targets.insert(key, c.mod_name.clone());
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
/// answers (the mods' order). An answer that cannot be put on (a protected row hidden, a row the
/// place has not, an ordering key it has not, an entry twice, too many entries) is left out whole
/// and listed in `problems`.
pub fn resolve(place: Place, base: &[BaseEntry], contributions: &[Contribution]) -> Resolved {
    let mut rows: Vec<Row> = base.iter().map(base_row).collect();
    let mut problems = Vec::new();
    let mut taken = HashMap::new();
    for c in contributions {
        if let Err(reason) = apply(place, &mut rows, c, &mut taken) {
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
    use rc2k_program::menu::Replacement;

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
        }
    }

    fn from(mod_id: &str, out: EntriesOut) -> Contribution {
        Contribution {
            mod_id: mod_id.into(),
            mod_name: format!("Mod {mod_id}"),
            out,
        }
    }

    fn ids(r: &Resolved) -> Vec<&str> {
        r.rows.iter().map(|r| r.id.as_str()).collect()
    }

    #[test]
    fn with_no_program_the_list_is_the_base_list() {
        let b = base(&["a", "b", "c"]);
        let r = resolve(Place::SingleRallies, &b, &[]);
        assert_eq!(ids(&r), ["a", "b", "c"]);
        assert!(r.problems.is_empty());
        assert!(
            r.rows
                .iter()
                .all(|row| row.origin == Origin::Base && row.pickable())
        );
        assert_eq!(r.rows[1].shown_label(), "B");
        let empty = from("m", EntriesOut::default());
        assert_eq!(resolve(Place::SingleRallies, &b, &[empty]), r);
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
            ..Default::default()
        };
        let r = resolve(Place::SingleRallies, &b, &[from("m", out)]);
        assert_eq!(ids(&r), ["m:y", "a", "m:w", "b", "m:x", "m:z"]);
        assert!(r.problems.is_empty());
        match &r.rows[0].origin {
            Origin::Mod { key, replaces, .. } => {
                assert_eq!(key, "y");
                assert_eq!(*replaces, None);
            }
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
                ..Default::default()
            },
        );
        let second = from(
            "two",
            EntriesOut {
                add: vec![entry("y", Order::Before("one:x".into()))],
                ..Default::default()
            },
        );
        let r = resolve(Place::SingleRallies, &b, &[first, second]);
        assert_eq!(ids(&r), ["a", "two:y", "one:x"]);
    }

    #[test]
    fn a_hidden_row_is_gone_and_a_replaced_one_names_the_mod_in_its_place() {
        let b = base(&["a", "b", "c"]);
        let out = EntriesOut {
            hide: vec!["a".into()],
            replace: vec![Replacement {
                target: "b".into(),
                entry: entry("nb", Order::Last),
            }],
            ..Default::default()
        };
        let r = resolve(Place::SingleRallies, &b, &[from("m", out)]);
        assert_eq!(ids(&r), ["m:nb", "c"]);
        assert_eq!(r.rows[0].shown_label(), "Label nb (Mod m)");
        assert_eq!(r.rows[1].shown_label(), "C");
    }

    #[test]
    fn the_rows_that_lead_to_the_mods_stay_and_the_answer_that_hides_one_is_left_out() {
        let b = base(&["main.single", "main.options"]);
        let bad = from(
            "m",
            EntriesOut {
                hide: vec!["main.options".into()],
                add: vec![entry("x", Order::Last)],
                ..Default::default()
            },
        );
        let good = from(
            "n",
            EntriesOut {
                add: vec![entry("y", Order::Last)],
                ..Default::default()
            },
        );
        let r = resolve(Place::MainModes, &b, &[bad, good]);
        assert_eq!(ids(&r), ["main.single", "main.options", "n:y"]);
        assert_eq!(r.problems.len(), 1);
        assert_eq!(r.problems[0].mod_id, "m");
        assert!(r.problems[0].reason.contains("main.options"));
        // Nothing of the mods' own page can be hidden.
        let b = base(&["mods.add"]);
        let hide = from(
            "m",
            EntriesOut {
                hide: vec!["mods.add".into()],
                ..Default::default()
            },
        );
        assert_eq!(resolve(Place::ModsPages, &b, &[hide]).problems.len(), 1);
    }

    #[test]
    fn a_row_that_is_not_there_or_taken_twice_and_a_clash_are_refused_whole() {
        let b = base(&["a", "b"]);
        let unknown_hide = from(
            "m",
            EntriesOut {
                hide: vec!["nope".into()],
                ..Default::default()
            },
        );
        let r = resolve(Place::SingleRallies, &b, &[unknown_hide]);
        assert_eq!(r.problems.len(), 1);
        assert_eq!(ids(&r), ["a", "b"]);

        let unknown_anchor = from(
            "m",
            EntriesOut {
                add: vec![entry("x", Order::After("nope".into()))],
                ..Default::default()
            },
        );
        assert_eq!(
            resolve(Place::SingleRallies, &b, &[unknown_anchor])
                .problems
                .len(),
            1
        );

        let first = from(
            "m",
            EntriesOut {
                hide: vec!["a".into()],
                ..Default::default()
            },
        );
        let second = from(
            "n",
            EntriesOut {
                replace: vec![Replacement {
                    target: "a".into(),
                    entry: entry("x", Order::Last),
                }],
                add: vec![entry("y", Order::Last)],
                ..Default::default()
            },
        );
        let r = resolve(Place::SingleRallies, &b, &[first, second]);
        assert_eq!(ids(&r), ["b"]);
        assert_eq!(r.problems.len(), 1);
        assert_eq!(r.problems[0].mod_id, "n");

        // The same entry twice.
        let clash = from(
            "m",
            EntriesOut {
                add: vec![entry("x", Order::Last), entry("x", Order::Last)],
                ..Default::default()
            },
        );
        assert_eq!(
            resolve(Place::SingleRallies, &b, &[clash]).problems.len(),
            1
        );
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
            ..Default::default()
        };
        let r = resolve(Place::SingleRallies, &b, &[from("m", out)]);
        assert_eq!(ids(&r), ["a", "m:l", "m:o"]);
        assert!(!r.rows[1].pickable());
        assert_eq!(r.rows[1].locked.as_deref(), Some("Win Wales"));
        assert!(!r.rows[2].pickable());
        assert!(r.rows[0].pickable());

        let many = from(
            "m",
            EntriesOut {
                add: (0..=MAX_ENTRIES_PER_PLACE)
                    .map(|n| entry(&format!("e{n}"), Order::Last))
                    .collect(),
                ..Default::default()
            },
        );
        assert_eq!(resolve(Place::SingleRallies, &b, &[many]).problems.len(), 1);
    }

    #[test]
    fn the_base_lists_are_the_games_rows() {
        let rallies = vec![
            ("game:0".to_owned(), "Finland".to_owned()),
            ("mod:r".to_owned(), "Mine".to_owned()),
        ];
        let list = base_list(Place::TimeTrialRallies, &rallies, |_| unreachable!());
        assert_eq!(list.len(), 2);
        assert_eq!(list[1].label, "Mine");
        let main = base_list(Place::MainModes, &rallies, |k| format!("<{k}>"));
        assert_eq!(main.len(), MAIN_MODES.len());
        assert_eq!(main[0].label, "<main.single>");
        // The ways to the mods are protected wherever they are.
        for place in Place::ALL {
            for key in base_keys(place) {
                let leads_to_mods = matches!(*key, "main.options" | "options.mods");
                assert_eq!(
                    is_protected(place, key),
                    leads_to_mods || matches!(place, Place::ModsPages | Place::RallyModes),
                    "{key}"
                );
            }
        }
    }

    #[test]
    fn the_rally_modes_take_a_few_entries_and_no_program_touches_the_games() {
        let b = base_list(Place::RallyModes, &[], str::to_owned);
        assert_eq!(b.len(), RALLY_MODES.len());
        let one = |mod_id: &str, keys: &[&str]| {
            from(
                mod_id,
                EntriesOut {
                    add: keys.iter().map(|k| entry(k, Order::Last)).collect(),
                    ..Default::default()
                },
            )
        };
        let r = resolve(
            Place::RallyModes,
            &b,
            &[one("a", &["x", "y"]), one("b", &["z"])],
        );
        assert!(r.problems.is_empty(), "{:?}", r.problems);
        assert_eq!(ids(&r)[5..], ["a:x", "a:y", "b:z"]);
        // The fourth entry overflows: the program that made it is left out whole.
        let r = resolve(
            Place::RallyModes,
            &b,
            &[one("a", &["x", "y"]), one("b", &["z", "w"])],
        );
        assert_eq!(r.problems.len(), 1);
        assert_eq!(r.problems[0].mod_id, "b");
        assert_eq!(ids(&r)[5..], ["a:x", "a:y"]);
        // The game's rows are not hidden or replaced.
        let hide = from(
            "a",
            EntriesOut {
                hide: vec!["rally.arcade".into()],
                ..Default::default()
            },
        );
        assert_eq!(resolve(Place::RallyModes, &b, &[hide]).problems.len(), 1);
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
