//! The career's saved state: what the program keeps in its store between sessions.
//!
//! A program has a store of its own: values kept under keys, which the game saves with the
//! player's data. The career has one key for each part (`money`, `car`, `ups`, `damage`,
//! `last`, `races`, `wins`); the key `career` says there is a career at all. A value that does
//! not read as it was written stops the program with its key's name: the career is not started
//! again from nothing in its place.

use crate::rules::{GAUGES, MAX_LEVEL, MOST_MONEY, START_MONEY, UPGRADES};
use rc2k_program::guest::{Failure, store_delete, store_get, store_put};

/// The most bytes of a value this program reads.
const VALUE_BYTES: usize = 256;

/// The career of the player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Career {
    pub money: i64,
    /// The id of the car the player owns.
    pub car: Option<String>,
    /// The power, grip and brakes levels.
    pub ups: [u8; UPGRADES],
    /// The damage gauges the car carries (none: a car as new).
    pub damage: Vec<u32>,
    /// What the last race came to, in a line.
    pub last: String,
    pub races: u32,
    pub wins: u32,
}

impl Career {
    /// A new career: the start money, no car.
    pub fn new() -> Self {
        Career {
            money: START_MONEY,
            car: None,
            ups: [0; UPGRADES],
            damage: Vec::new(),
            last: String::new(),
            races: 0,
            wins: 0,
        }
    }
}

/// The text kept under `key`, or none when the store has no such key.
fn stored_text(key: &str) -> Result<Option<String>, Failure> {
    let Some(bytes) = store_get(key, VALUE_BYTES)? else {
        return Ok(None);
    };
    match String::from_utf8(bytes) {
        Ok(text) => Ok(Some(text)),
        Err(_) => Err(Failure(format!("the store's `{key}` is not text"))),
    }
}

/// The whole number kept under `key` as text, or none when the store has no such key.
fn stored_number(key: &str) -> Result<Option<i64>, Failure> {
    let Some(text) = stored_text(key)? else {
        return Ok(None);
    };
    match text.parse() {
        Ok(number) => Ok(Some(number)),
        Err(_) => Err(Failure(format!(
            "the store's `{key}` is not a number: {text:?}"
        ))),
    }
}

/// The saved career, or none when the player has not begun one.
pub fn load() -> Result<Option<Career>, Failure> {
    // `store_get` answers the bytes kept under a key of the program's own store, or none.
    if store_get("career", VALUE_BYTES)?.is_none() {
        return Ok(None);
    }
    let mut career = Career::new();
    career.money = stored_number("money")?.ok_or("the store has no `money`")?;
    if !(0..=MOST_MONEY).contains(&career.money) {
        return Err(Failure(format!(
            "the store's `money` {} is not between 0 and {MOST_MONEY}",
            career.money
        )));
    }
    career.car = stored_text("car")?;
    // The upgrades' levels: a byte each.
    if let Some(ups) = store_get("ups", VALUE_BYTES)? {
        if ups.len() != UPGRADES || ups.iter().any(|&level| level > MAX_LEVEL) {
            return Err("the store's `ups` are not the upgrades' levels".into());
        }
        career.ups.copy_from_slice(&ups);
    }
    // The damage gauges: a byte each, 0 to 100.
    if let Some(damage) = store_get("damage", VALUE_BYTES)? {
        if damage.len() != GAUGES {
            return Err(Failure(format!(
                "the store's `damage` has {} gauges, not {GAUGES}",
                damage.len()
            )));
        }
        career.damage = damage.into_iter().map(u32::from).collect();
    }
    career.last = stored_text("last")?.unwrap_or_default();
    career.races = stored_number("races")?.unwrap_or(0) as u32;
    career.wins = stored_number("wins")?.unwrap_or(0) as u32;
    Ok(Some(career))
}

/// Keeps the career in the store: `store_put` writes a value under a key, `store_delete` takes
/// a key out. The game writes the store to the player's saved data.
pub fn save(career: &Career) -> Result<(), Failure> {
    store_put("career", b"1")?;
    store_put("money", career.money.to_string().as_bytes())?;
    match &career.car {
        Some(id) => store_put("car", id.as_bytes())?,
        None => store_delete("car")?,
    }
    store_put("ups", &career.ups)?;
    if career.damage.is_empty() {
        store_delete("damage")?;
    } else {
        let gauges: Vec<u8> = career
            .damage
            .iter()
            .map(|&gauge| gauge.min(100) as u8)
            .collect();
        store_put("damage", &gauges)?;
    }
    store_put("last", career.last.as_bytes())?;
    store_put("races", career.races.to_string().as_bytes())?;
    store_put("wins", career.wins.to_string().as_bytes())?;
    Ok(())
}

/// Takes the career out of the store.
pub fn erase() -> Result<(), Failure> {
    for key in [
        "career", "money", "car", "ups", "damage", "last", "races", "wins",
    ] {
        store_delete(key)?;
    }
    Ok(())
}
