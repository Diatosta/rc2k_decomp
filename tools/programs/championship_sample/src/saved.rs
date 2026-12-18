//! The championships in progress, one for each player, kept in the program's store (which the game
//! writes to the player's saved data). For each there are two keys:
//!
//! - `state.N`: the state the game gave in `series.progress`, given back to go on;
//! - `about.N`: what the menu entry says of it, one line: the player's name, the car's id, the
//!   rally the championship goes on with and how many it has, separated by `|`.
//!
//! `N` is the player's place in the list `players` (one name to a line). A store's keys are
//! lower-case letters, digits and `_ . -`, so a player's name cannot be a key itself.

use rc2k_program::guest::{self, Failure};

/// The most players with a championship in progress: each state takes some kilobytes of the
/// store's room.
pub const MOST_PLAYERS: usize = 3;

/// The most bytes read of a key's value.
const ROOM: usize = rc2k_program::limits::MAX_STORE_VALUE_BYTES;

/// A championship in progress.
pub struct Saved {
    pub player: String,
    pub car: String,
    /// The rally it goes on with, from 1, and how many it has.
    pub rally: u8,
    pub rallies: u8,
}

/// The players with a championship in progress, in the store's order.
pub fn players() -> Result<Vec<String>, Failure> {
    let Some(bytes) = guest::store_get("players", ROOM)? else {
        return Ok(Vec::new());
    };
    let text = String::from_utf8(bytes).map_err(|_| Failure("the store's players".into()))?;
    Ok(text.lines().map(str::to_owned).collect())
}

/// The championship of the player at `n` of `players`, if the store has one.
pub fn about(n: usize) -> Result<Option<Saved>, Failure> {
    let Some(bytes) = guest::store_get(&format!("about.{n}"), ROOM)? else {
        return Ok(None);
    };
    let text = String::from_utf8(bytes).map_err(|_| Failure(format!("the store's about.{n}")))?;
    let parts: Vec<&str> = text.split('|').collect();
    let [player, car, rally, rallies] = parts[..] else {
        return Err(Failure(format!("the store's about.{n} is not four parts")));
    };
    Ok(Some(Saved {
        player: player.to_owned(),
        car: car.to_owned(),
        rally: rally.parse().unwrap_or(1),
        rallies: rallies.parse().unwrap_or(1),
    }))
}

/// The kept state of the player at `n`.
pub fn state(n: usize) -> Result<Option<Vec<u8>>, Failure> {
    Ok(guest::store_get(&format!("state.{n}"), ROOM)?)
}

/// Keeps `saved` and its `state` for its player: in the player's place of the list, or a new
/// place at its end (the oldest is let go when the list is full).
pub fn keep(saved: &Saved, state: &[u8]) -> Result<(), Failure> {
    let mut players = players()?;
    let n = match players.iter().position(|p| *p == saved.player) {
        Some(n) => n,
        None => {
            if players.len() == MOST_PLAYERS {
                forget(0)?;
                players = self::players()?;
            }
            players.push(saved.player.clone());
            guest::store_put("players", players.join("\n").as_bytes())?;
            players.len() - 1
        }
    };
    let about = format!(
        "{}|{}|{}|{}",
        saved.player, saved.car, saved.rally, saved.rallies
    );
    guest::store_put(&format!("about.{n}"), about.as_bytes())?;
    guest::store_put(&format!("state.{n}"), state)?;
    Ok(())
}

/// Lets go of the championship of the player at `n`: the players after it move up one place.
pub fn forget(n: usize) -> Result<(), Failure> {
    let mut players = players()?;
    if n >= players.len() {
        return Ok(());
    }
    players.remove(n);
    // The keys of the places after `n` move up one place.
    for at in n..players.len() {
        for part in ["about", "state"] {
            let moved = guest::store_get(&format!("{part}.{}", at + 1), ROOM)?;
            if let Some(value) = moved {
                guest::store_put(&format!("{part}.{at}"), &value)?;
            }
        }
    }
    guest::store_delete(&format!("about.{}", players.len()))?;
    guest::store_delete(&format!("state.{}", players.len()))?;
    if players.is_empty() {
        guest::store_delete("players")?;
    } else {
        guest::store_put("players", players.join("\n").as_bytes())?;
    }
    Ok(())
}

/// The place of `player` in the list, if the player has a championship in progress.
pub fn place_of(player: &str) -> Result<Option<usize>, Failure> {
    Ok(players()?.iter().position(|p| p == player))
}
