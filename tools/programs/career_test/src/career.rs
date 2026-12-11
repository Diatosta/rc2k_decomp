//! The career's saved state: what the program keeps in its store between sessions.
//!
//! One key for each part (`money`, `car`, `ups`, `damage`, `last`, `stats`); the key `career`
//! says there is a career at all. A value that does not read as it was written is refused with
//! its key's name: the program is not started again from nothing in its place.

use crate::rules::{GAUGES, MOST_MONEY, START_MONEY, UPGRADES};
use rc2k_program::guest::{Failure, store_delete, store_get, store_put};

/// The most bytes of a value this program reads.
const ROOM: usize = 256;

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

fn get(key: &str) -> Result<Option<Vec<u8>>, Failure> {
    store_get(key, ROOM).map_err(|e| Failure(format!("the store's `{key}` cannot be read: {e}")))
}

fn put(key: &str, value: &[u8]) -> Result<(), Failure> {
    store_put(key, value)
        .map_err(|e| Failure(format!("the store's `{key}` cannot be written: {e}")))
}

fn text(key: &str) -> Result<Option<String>, Failure> {
    get(key)?
        .map(|bytes| {
            String::from_utf8(bytes)
                .map_err(|_| Failure(format!("the store's `{key}` is not text")))
        })
        .transpose()
}

fn number<T: std::str::FromStr>(key: &str) -> Result<Option<T>, Failure> {
    text(key)?
        .map(|t| {
            t.parse()
                .map_err(|_| Failure(format!("the store's `{key}` is not a number: {t:?}")))
        })
        .transpose()
}

/// The saved career, or none when the player has not begun one.
pub fn load() -> Result<Option<Career>, Failure> {
    if get("career")?.is_none() {
        return Ok(None);
    }
    let mut career = Career::new();
    career.money = number("money")?.ok_or_else(|| Failure("the store has no `money`".into()))?;
    if !(0..=MOST_MONEY).contains(&career.money) {
        return Err(Failure(format!(
            "the store's `money` {} is not between 0 and {MOST_MONEY}",
            career.money
        )));
    }
    career.car = text("car")?.filter(|id| !id.is_empty());
    if let Some(ups) = get("ups")? {
        if ups.len() != UPGRADES || ups.iter().any(|&u| u > crate::rules::MAX_LEVEL) {
            return Err(Failure(
                "the store's `ups` are not the upgrades' levels".into(),
            ));
        }
        career.ups.copy_from_slice(&ups);
    }
    if let Some(damage) = get("damage")? {
        if damage.len() != GAUGES {
            return Err(Failure(format!(
                "the store's `damage` has {} gauges, not {GAUGES}",
                damage.len()
            )));
        }
        career.damage = damage.into_iter().map(u32::from).collect();
    }
    career.last = text("last")?.unwrap_or_default();
    career.races = number("races")?.unwrap_or(0);
    career.wins = number("wins")?.unwrap_or(0);
    Ok(Some(career))
}

/// The career kept in the store.
pub fn save(career: &Career) -> Result<(), Failure> {
    put("career", b"1")?;
    put("money", career.money.to_string().as_bytes())?;
    match &career.car {
        Some(id) => put("car", id.as_bytes())?,
        None => store_delete("car").map_err(|e| Failure(e.to_string()))?,
    }
    put("ups", &career.ups)?;
    if career.damage.is_empty() {
        store_delete("damage").map_err(|e| Failure(e.to_string()))?;
    } else {
        let gauges: Vec<u8> = career.damage.iter().map(|&g| g.min(100) as u8).collect();
        put("damage", &gauges)?;
    }
    put("last", career.last.as_bytes())?;
    put("races", career.races.to_string().as_bytes())?;
    put("wins", career.wins.to_string().as_bytes())
}

/// The career taken out of the store.
pub fn erase() -> Result<(), Failure> {
    for key in [
        "career", "money", "car", "ups", "damage", "last", "races", "wins",
    ] {
        store_delete(key)
            .map_err(|e| Failure(format!("the store's `{key}` cannot be removed: {e}")))?;
    }
    Ok(())
}
