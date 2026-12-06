//! What the player chose for each HUD piece of a mod: which players it is drawn for, its scale and
//! where it lies against its anchor. Kept in the game's own file for them (`var\rc2k_mod_hud.toml`),
//! a table for each `mod-id:piece-id`; nothing of it is in a replay (the HUD is presentation only).
//!
//! ```toml
//! ["night:damage"]
//! players = "all"   # "off", "all", or "1" to "4": the one player it is drawn for
//! scale = 100       # percent
//! x = 0             # shifts, in HUD units
//! y = 0
//! ```

use super::view::Style;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The file, as a path from the game's folder.
pub const FILE: &str = "var\\rc2k_mod_hud.toml";

/// The least and most scale, in percent, and how far a step moves it.
pub const SCALE_RANGE: (i32, i32) = (50, 200);
pub const SCALE_STEP: i32 = 10;
/// How far a piece may be shifted either way, in HUD units, and the step.
pub const SHIFT_MOST: i32 = 400;
pub const SHIFT_STEP: i32 = 10;
/// The most players a split screen has.
const PLAYERS: u8 = 4;

/// Which players' views a piece is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Players {
    Off,
    All,
    /// Only this player's (0 to 3).
    Only(u8),
}

impl Players {
    fn name(self) -> String {
        match self {
            Players::Off => "off".to_owned(),
            Players::All => "all".to_owned(),
            Players::Only(n) => (n + 1).to_string(),
        }
    }

    fn of(name: &str) -> Option<Players> {
        match name {
            "off" => Some(Players::Off),
            "all" => Some(Players::All),
            n => n
                .parse::<u8>()
                .ok()
                .filter(|n| (1..=PLAYERS).contains(n))
                .map(|n| Players::Only(n - 1)),
        }
    }
}

/// The choices for one piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PieceOptions {
    pub players: Players,
    pub scale_percent: i32,
    pub x: i32,
    pub y: i32,
}

/// The rows a piece has on the HUD page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Players,
    Scale,
    X,
    Y,
}

impl Row {
    pub const ALL: [Row; 4] = [Row::Players, Row::Scale, Row::X, Row::Y];

    /// The row a manifest's `options` name stands for.
    pub fn from_name(name: &str) -> Option<Row> {
        match name {
            "players" => Some(Row::Players),
            "scale" => Some(Row::Scale),
            "x" => Some(Row::X),
            "y" => Some(Row::Y),
            _ => None,
        }
    }
}

impl PieceOptions {
    /// What a piece has until the player chooses: on for every player when the mod says so.
    pub fn default_for(default_on: bool) -> Self {
        PieceOptions {
            players: if default_on {
                Players::All
            } else {
                Players::Off
            },
            scale_percent: 100,
            x: 0,
            y: 0,
        }
    }

    /// The choices with every row `offered` does not hold put back to its default: what the piece
    /// does not offer is not shifted or scaled by an old file's values.
    pub fn restricted_to(&self, offered: &[Row]) -> PieceOptions {
        let default = PieceOptions::default_for(true);
        PieceOptions {
            players: self.players,
            scale_percent: if offered.contains(&Row::Scale) {
                self.scale_percent
            } else {
                default.scale_percent
            },
            x: if offered.contains(&Row::X) {
                self.x
            } else {
                default.x
            },
            y: if offered.contains(&Row::Y) {
                self.y
            } else {
                default.y
            },
        }
    }

    /// Whether the piece is drawn in player `player`'s view.
    pub fn shown_for(&self, player: usize) -> bool {
        match self.players {
            Players::Off => false,
            Players::All => true,
            Players::Only(n) => usize::from(n) == player,
        }
    }

    /// Whether the piece is drawn at all.
    pub fn is_on(&self) -> bool {
        self.players != Players::Off
    }

    /// The style the geometry is put by.
    pub fn style(&self) -> Style {
        Style {
            scale: self.scale_percent as f32 / 100.0,
            dx: self.x as f32,
            dy: self.y as f32,
        }
    }

    /// What the page shows for `row`.
    pub fn shown(&self, row: Row, per_player: bool) -> String {
        match row {
            Row::Players => match (self.players, per_player) {
                (Players::Off, _) => "Off".to_owned(),
                (_, false) => "On".to_owned(),
                (Players::All, true) => "All players".to_owned(),
                (Players::Only(n), true) => format!("Player {} only", n + 1),
            },
            Row::Scale => format!("{}%", self.scale_percent),
            Row::X => self.x.to_string(),
            Row::Y => self.y.to_string(),
        }
    }

    /// The row's choice one step up or down; the end of a range stays (the players' row goes
    /// round).
    pub fn stepped(&self, row: Row, per_player: bool, up: bool) -> PieceOptions {
        let mut next = *self;
        let sign = if up { 1 } else { -1 };
        match row {
            Row::Players => {
                // Off, all, then each player when the piece is drawn for each.
                let order: Vec<Players> = if per_player {
                    [Players::Off, Players::All]
                        .into_iter()
                        .chain((0..PLAYERS).map(Players::Only))
                        .collect()
                } else {
                    vec![Players::Off, Players::All]
                };
                let at = order.iter().position(|p| *p == self.players).unwrap_or(0) as i32;
                let n = order.len() as i32;
                next.players = order[(at + sign).rem_euclid(n) as usize];
            }
            Row::Scale => {
                next.scale_percent =
                    (self.scale_percent + sign * SCALE_STEP).clamp(SCALE_RANGE.0, SCALE_RANGE.1);
            }
            Row::X => next.x = (self.x + sign * SHIFT_STEP).clamp(-SHIFT_MOST, SHIFT_MOST),
            Row::Y => next.y = (self.y + sign * SHIFT_STEP).clamp(-SHIFT_MOST, SHIFT_MOST),
        }
        next
    }
}

/// The key a piece's choices are kept under.
pub fn key(mod_id: &str, piece: &str) -> String {
    format!("{mod_id}:{piece}")
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    players: String,
    scale: i32,
    x: i32,
    y: i32,
}

/// The file's content: the choices of the pieces the player has changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Saved {
    entries: BTreeMap<String, PieceOptions>,
}

impl Saved {
    /// The choices `text` holds, or why it is not a file of them. A value outside its range is a
    /// refusal naming the piece, not a clamp.
    pub fn parse(text: &str) -> Result<Saved, String> {
        let raw: BTreeMap<String, Entry> = toml::from_str(text).map_err(|e| {
            let message = e.message();
            message.lines().next().unwrap_or(message).to_owned()
        })?;
        let mut entries = BTreeMap::new();
        for (key, e) in raw {
            let bad = |what: &str| format!("`{key}`: {what}");
            let players = Players::of(&e.players).ok_or_else(|| {
                bad(&format!(
                    "players is `{}`, not off, all or 1 to {PLAYERS}",
                    e.players
                ))
            })?;
            if !(SCALE_RANGE.0..=SCALE_RANGE.1).contains(&e.scale) {
                return Err(bad(&format!(
                    "scale is {}, not {} to {}",
                    e.scale, SCALE_RANGE.0, SCALE_RANGE.1
                )));
            }
            if e.x.abs() > SHIFT_MOST || e.y.abs() > SHIFT_MOST {
                return Err(bad(&format!("x and y are within {SHIFT_MOST} either way")));
            }
            entries.insert(
                key,
                PieceOptions {
                    players,
                    scale_percent: e.scale,
                    x: e.x,
                    y: e.y,
                },
            );
        }
        Ok(Saved { entries })
    }

    /// The file's text.
    pub fn to_text(&self) -> String {
        let raw: BTreeMap<&String, Entry> = self
            .entries
            .iter()
            .map(|(k, o)| {
                (
                    k,
                    Entry {
                        players: o.players.name(),
                        scale: o.scale_percent,
                        x: o.x,
                        y: o.y,
                    },
                )
            })
            .collect();
        // Tables of plain values always serialize.
        toml::to_string(&raw).expect("tables of plain values are written")
    }

    /// The choices for a piece: the player's, or the defaults.
    pub fn get(&self, mod_id: &str, piece: &str, default_on: bool) -> PieceOptions {
        self.entries
            .get(&key(mod_id, piece))
            .copied()
            .unwrap_or_else(|| PieceOptions::default_for(default_on))
    }

    /// The piece's choices dropped: it has its defaults again.
    pub fn clear(&mut self, mod_id: &str, piece: &str) {
        self.entries.remove(&key(mod_id, piece));
    }

    pub fn set(&mut self, mod_id: &str, piece: &str, options: PieceOptions) {
        self.entries.insert(key(mod_id, piece), options);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_cleared_piece_has_its_defaults_and_a_restricted_one_ignores_the_rows_it_lacks() {
        let mut saved = Saved::default();
        let moved = PieceOptions {
            players: Players::Only(1),
            scale_percent: 150,
            x: 20,
            y: -30,
        };
        saved.set("m", "p", moved);
        assert_eq!(saved.get("m", "p", true), moved);
        let kept = moved.restricted_to(&[Row::Players, Row::X]);
        assert_eq!(
            (kept.players, kept.scale_percent, kept.x, kept.y),
            (Players::Only(1), 100, 20, 0)
        );
        saved.clear("m", "p");
        assert_eq!(saved.get("m", "p", true), PieceOptions::default_for(true));
    }

    use super::*;

    #[test]
    fn a_piece_has_the_mods_default_until_the_player_chooses() {
        let mut saved = Saved::default();
        assert_eq!(saved.get("night", "damage", true).players, Players::All);
        assert_eq!(saved.get("night", "damage", false).players, Players::Off);
        let chosen = PieceOptions {
            players: Players::Only(1),
            scale_percent: 150,
            x: -20,
            y: 30,
        };
        saved.set("night", "damage", chosen);
        assert_eq!(saved.get("night", "damage", false), chosen);
        assert_eq!(Saved::parse(&saved.to_text()), Ok(saved));
        assert!(chosen.shown_for(1) && !chosen.shown_for(0));
    }

    #[test]
    fn the_file_is_read_whole_or_refused_naming_the_piece() {
        let text = "[\"a:b\"]\nplayers = \"3\"\nscale = 80\nx = 5\ny = -5\n";
        let saved = Saved::parse(text).unwrap();
        assert_eq!(saved.get("a", "b", true).players, Players::Only(2));
        for bad in [
            "[\"a:b\"]\nplayers = \"5\"\nscale = 80\nx = 0\ny = 0\n",
            "[\"a:b\"]\nplayers = \"all\"\nscale = 20\nx = 0\ny = 0\n",
            "[\"a:b\"]\nplayers = \"all\"\nscale = 100\nx = 900\ny = 0\n",
            "[\"a:b\"]\nplayers = \"all\"\nscale = 100\nx = 0\n",
            "[\"a:b\"]\nplayers = \"all\"\nscale = 100\nx = 0\ny = 0\ncolour = 1\n",
            "not toml at all [",
        ] {
            assert!(Saved::parse(bad).is_err(), "{bad}");
        }
        assert!(
            Saved::parse("[\"a:b\"]\nplayers = \"x\"\nscale = 100\nx = 0\ny = 0\n")
                .unwrap_err()
                .contains("a:b")
        );
        assert_eq!(Saved::parse(""), Ok(Saved::default()));
    }

    #[test]
    fn rows_step_within_their_ranges_and_the_players_go_round() {
        let start = PieceOptions::default_for(true);
        let mut o = start;
        for _ in 0..30 {
            o = o.stepped(Row::Scale, true, true);
        }
        assert_eq!(o.scale_percent, SCALE_RANGE.1);
        for _ in 0..90 {
            o = o.stepped(Row::Scale, true, false);
        }
        assert_eq!(o.scale_percent, SCALE_RANGE.0);
        for _ in 0..100 {
            o = o.stepped(Row::X, true, false);
        }
        assert_eq!(o.x, -SHIFT_MOST);
        // Six states for a piece of each player, two for the others, both ways round.
        let mut seen = vec![start.players];
        let mut p = start;
        loop {
            p = p.stepped(Row::Players, true, true);
            if p.players == start.players {
                break;
            }
            seen.push(p.players);
        }
        assert_eq!(seen.len(), 6);
        let single = PieceOptions::default_for(true).stepped(Row::Players, false, true);
        assert_eq!(single.players, Players::Off);
        assert_eq!(
            single.stepped(Row::Players, false, false).players,
            Players::All
        );
    }

    #[test]
    fn the_page_words() {
        let o = PieceOptions {
            players: Players::Only(2),
            scale_percent: 120,
            x: -10,
            y: 0,
        };
        assert_eq!(o.shown(Row::Players, true), "Player 3 only");
        assert_eq!(o.shown(Row::Players, false), "On");
        assert_eq!(o.shown(Row::Scale, true), "120%");
        assert_eq!(o.shown(Row::X, true), "-10");
        assert_eq!(key("night", "damage"), "night:damage");
        assert_eq!(o.style().scale, 1.2);
        assert_eq!(o.style().dx, -10.0);
    }
}
