//! The championships in progress, one for each group of players, kept in the program's store (which
//! the game writes to the player's saved data). For each there are two keys:
//!
//! - `state.N`: the state the game gave in `series.progress`, given back to go on;
//! - `about.N`: what the menu entry says of it, one line: the players' names (joined by " & "), the
//!   cars' ids (joined by `,`, the first player's first), the rally the championship goes on with
//!   and how many it has, separated by `|`.
//!
//! `N` is the group's place in the list `players` (one line a group, its names joined by " & ").
//! A store's keys are lower-case letters, digits and `_ . -`, so a name cannot be a key itself.

use rc2k_program::guest::{self, Failure};

/// The most championships in progress: each state takes some kilobytes of the store's room.
pub const MOST_KEPT: usize = 3;

/// The most bytes read of a key's value.
const ROOM: usize = rc2k_program::limits::MAX_STORE_VALUE_BYTES;

/// What joins the names of a group of players.
const AND: &str = " & ";

/// A championship in progress.
pub struct Saved {
    /// The players' names, the first player first.
    pub players: Vec<String>,
    /// Each player's car, in the same order.
    pub cars: Vec<String>,
    /// The rally it goes on with, from 1, and how many it has.
    pub rally: u8,
    pub rallies: u8,
}

impl Saved {
    /// The players' names as one line: "Ana", or "Ana & Rui".
    pub fn label(&self) -> String {
        self.players.join(AND)
    }
}

/// The groups of players with a championship in progress, in the store's order, each as its
/// label.
pub fn groups() -> Result<Vec<String>, Failure> {
    let Some(bytes) = guest::store_get("players", ROOM)? else {
        return Ok(Vec::new());
    };
    let text = String::from_utf8(bytes).map_err(|_| Failure("the store's players".into()))?;
    Ok(text.lines().map(str::to_owned).collect())
}

/// The championship at `n` of `groups`, if the store has one.
pub fn about(n: usize) -> Result<Option<Saved>, Failure> {
    let Some(bytes) = guest::store_get(&format!("about.{n}"), ROOM)? else {
        return Ok(None);
    };
    let text = String::from_utf8(bytes).map_err(|_| Failure(format!("the store's about.{n}")))?;
    let parts: Vec<&str> = text.split('|').collect();
    let [players, cars, rally, rallies] = parts[..] else {
        return Err(Failure(format!("the store's about.{n} is not four parts")));
    };
    Ok(Some(Saved {
        players: players.split(AND).map(str::to_owned).collect(),
        cars: cars.split(',').map(str::to_owned).collect(),
        rally: rally.parse().unwrap_or(1),
        rallies: rallies.parse().unwrap_or(1),
    }))
}

/// The kept state of the championship at `n`.
pub fn state(n: usize) -> Result<Option<Vec<u8>>, Failure> {
    Ok(guest::store_get(&format!("state.{n}"), ROOM)?)
}

/// Keeps `saved` and its `state` for its group of players: in the group's place of the list, or
/// a new place at its end (the oldest is let go when the list is full).
pub fn keep(saved: &Saved, state: &[u8]) -> Result<(), Failure> {
    let label = saved.label();
    let mut groups = groups()?;
    let n = match groups.iter().position(|g| *g == label) {
        Some(n) => n,
        None => {
            if groups.len() == MOST_KEPT {
                forget(0)?;
                groups = self::groups()?;
            }
            groups.push(label.clone());
            guest::store_put("players", groups.join("\n").as_bytes())?;
            groups.len() - 1
        }
    };
    let about = format!(
        "{label}|{}|{}|{}",
        saved.cars.join(","),
        saved.rally,
        saved.rallies
    );
    guest::store_put(&format!("about.{n}"), about.as_bytes())?;
    guest::store_put(&format!("state.{n}"), state)?;
    Ok(())
}

/// Lets go of the championship at `n`: the groups after it move up one place.
pub fn forget(n: usize) -> Result<(), Failure> {
    let mut groups = groups()?;
    if n >= groups.len() {
        return Ok(());
    }
    groups.remove(n);
    // The keys of the places after `n` move up one place.
    for at in n..groups.len() {
        for part in ["about", "state"] {
            let moved = guest::store_get(&format!("{part}.{}", at + 1), ROOM)?;
            if let Some(value) = moved {
                guest::store_put(&format!("{part}.{at}"), &value)?;
            }
        }
    }
    guest::store_delete(&format!("about.{}", groups.len()))?;
    guest::store_delete(&format!("state.{}", groups.len()))?;
    if groups.is_empty() {
        guest::store_delete("players")?;
    } else {
        guest::store_put("players", groups.join("\n").as_bytes())?;
    }
    Ok(())
}

/// The place of the championship of the players named `names` (in any order), if they have one
/// in progress.
pub fn place_of(names: &[String]) -> Result<Option<usize>, Failure> {
    let mut wanted: Vec<&str> = names.iter().map(String::as_str).collect();
    wanted.sort_unstable();
    Ok(groups()?.iter().position(|group| {
        let mut have: Vec<&str> = group.split(AND).collect();
        have.sort_unstable();
        have == wanted
    }))
}
