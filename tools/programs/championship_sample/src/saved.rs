//! The championships in progress, one for each group of players, kept in the program's store (which
//! the game writes to the player's saved data). For each there are two keys:
//!
//! - `state.N`: the state the game gave in `series.progress`, given back to go on;
//! - `about.N`: what the menu entries and the load screen's panel say of it. Its first line is the
//!   rally the championship goes on with, how many it has, how many stages of that rally are
//!   done, when it was kept (`2026-12-19 21:04`) and how the players race (`turns`, or `split`
//!   for one split screen); then a line for each player, the first
//!   player first: the name, the car's id, the nationality and the four places (in the class and
//!   overall over the rally, in the class and overall over the championship). The parts of a line
//!   are separated by tabs.
//!
//! `N` is the group's place in the list `players` (one line a group, its names joined by " & ").
//! A store's keys are lower-case letters, digits and `_ . -`, so a name cannot be a key itself.

use rc2k_program::guest::{self, Failure};
use rc2k_program::results::{SeriesPlayer, Stamp};

/// The most championships in progress: each state takes some kilobytes of the store's room.
pub const MOST_KEPT: usize = 3;

/// The most bytes read of a key's value.
const ROOM: usize = rc2k_program::limits::MAX_STORE_VALUE_BYTES;

/// What joins the names of a group of players.
const AND: &str = " & ";

/// What separates the parts of a line of `about.N`.
const TAB: char = '\t';

/// A championship in progress.
pub struct Saved {
    /// The players, the first player first, with their cars and places.
    pub players: Vec<SeriesPlayer>,
    /// The rally it goes on with, from 1, and how many it has.
    pub rally: u8,
    pub rallies: u8,
    /// How many stages of that rally are done.
    pub stages_done: u8,
    /// When it was kept.
    pub kept: Stamp,
    /// Whether the players race together on one split screen (otherwise they take turns).
    pub split_screen: bool,
}

/// The words of `about.N` for the players taking turns and on one split screen.
const TURNS: &str = "turns";
const SPLIT: &str = "split";

impl Saved {
    /// The players' names as one line: "Ana", or "Ana & Rui".
    pub fn label(&self) -> String {
        let names: Vec<&str> = self.players.iter().map(|p| p.name.as_str()).collect();
        names.join(AND)
    }

    /// The players' cars, the first player's first.
    pub fn cars(&self) -> Vec<String> {
        self.players.iter().map(|p| p.car.clone()).collect()
    }

    /// The value of `about.N`.
    fn text(&self) -> String {
        let mut text = format!(
            "{}{TAB}{}{TAB}{}{TAB}{}{TAB}{}",
            self.rally,
            self.rallies,
            self.stages_done,
            self.kept.text(),
            if self.split_screen { SPLIT } else { TURNS }
        );
        for p in &self.players {
            text.push_str(&format!(
                "\n{}{TAB}{}{TAB}{}{TAB}{}{TAB}{}{TAB}{}{TAB}{}",
                p.name,
                p.car,
                p.nation,
                p.rally_class_place,
                p.rally_overall_place,
                p.class_place,
                p.overall_place
            ));
        }
        text
    }

    /// A championship of the value of `about.N`. `None`: a value this program did not write.
    fn parse(text: &str) -> Option<Saved> {
        let mut lines = text.lines();
        let head: Vec<&str> = lines.next()?.split(TAB).collect();
        let [rally, rallies, stages_done, kept, way] = head[..] else {
            return None;
        };
        let split_screen = match way {
            TURNS => false,
            SPLIT => true,
            _ => return None,
        };
        let mut players = Vec::new();
        for line in lines {
            let parts: Vec<&str> = line.split(TAB).collect();
            let [
                name,
                car,
                nation,
                rally_class,
                rally_overall,
                class,
                overall,
            ] = parts[..]
            else {
                return None;
            };
            let mut player = SeriesPlayer::new(name, car);
            player.nation = nation.parse().ok()?;
            player.rally_class_place = rally_class.parse().ok()?;
            player.rally_overall_place = rally_overall.parse().ok()?;
            player.class_place = class.parse().ok()?;
            player.overall_place = overall.parse().ok()?;
            players.push(player);
        }
        Some(Saved {
            players,
            rally: rally.parse().ok()?,
            rallies: rallies.parse().ok()?,
            stages_done: stages_done.parse().ok()?,
            kept: Stamp::parse(kept)?,
            split_screen,
        })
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
    Saved::parse(&text).map(Some).ok_or_else(|| {
        Failure(format!(
            "the store's about.{n} is not what this program writes"
        ))
    })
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
    guest::store_put(&format!("about.{n}"), saved.text().as_bytes())?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_championship_says_of_itself_reads_back() {
        let mut ana = SeriesPlayer::new("Ana", "game:3");
        ana.nation = 4;
        ana.rally_class_place = 2;
        ana.overall_place = 9;
        let saved = Saved {
            players: vec![ana, SeriesPlayer::new("Rui", "game:5")],
            rally: 2,
            rallies: 3,
            stages_done: 4,
            kept: Stamp::new(2026, 12, 19, 21, 4),
            split_screen: true,
        };
        let read = Saved::parse(&saved.text()).unwrap();
        assert_eq!(read.players, saved.players);
        assert_eq!(read.label(), "Ana & Rui");
        assert_eq!(read.cars(), ["game:3", "game:5"]);
        assert_eq!(
            (read.rally, read.rallies, read.stages_done, read.kept),
            (2, 3, 4, saved.kept)
        );
        assert!(read.split_screen);
        assert!(Saved::parse("Ana|game:3|2|3").is_none());
    }
}
