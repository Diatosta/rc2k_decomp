//! What the player chose for each HUD piece of a mod: which players it is drawn for, its scale and
//! where it lies against its anchor. Kept in the game's own file of the mod
//! (`var\mods\<mod id>\hud.toml`), a table for each piece; nothing of it is in a replay (the HUD
//! is presentation only).
//!
//! ```toml
//! format = 1
//!
//! [piece.damage]
//! players = "all"   # "off", "all", or "1" to "4": the one player it is drawn for
//! scale = 100       # percent
//! x = 0             # shifts, in HUD units
//! y = 0
//! ```

use super::view::Style;
use crate::mods::var_files::FORMAT;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    players: String,
    scale: i32,
    x: i32,
    y: i32,
}

/// The file's text as it is written.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileText {
    format: u32,
    #[serde(default, rename = "piece")]
    pieces: BTreeMap<String, Entry>,
}

/// One mod's file: the choices of its pieces the player has changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModPieces {
    pieces: BTreeMap<String, PieceOptions>,
}

impl ModPieces {
    /// The choices `text` holds, or why it is not a file of them. A format this program does not
    /// read is refused; a value outside its range is a refusal naming the piece, not a clamp.
    pub fn parse(text: &str) -> Result<ModPieces, String> {
        let file: FileText =
            toml::from_str(text).map_err(|e| crate::mods::toml_error::first_line(&e))?;
        if file.format != FORMAT {
            return Err(format!(
                "format {} is not one this program reads (it reads {FORMAT})",
                file.format
            ));
        }
        let mut pieces = BTreeMap::new();
        for (piece, e) in file.pieces {
            let bad = |what: &str| format!("`{}`: {what}", crate::mods::clip(&piece));
            let players = Players::of(&e.players).ok_or_else(|| {
                bad(&format!(
                    "players is `{}`, not off, all or 1 to {PLAYERS}",
                    crate::mods::clip(&e.players)
                ))
            })?;
            if !(SCALE_RANGE.0..=SCALE_RANGE.1).contains(&e.scale) {
                return Err(bad(&format!(
                    "scale is {}, not {} to {}",
                    e.scale, SCALE_RANGE.0, SCALE_RANGE.1
                )));
            }
            if !(-SHIFT_MOST..=SHIFT_MOST).contains(&e.x)
                || !(-SHIFT_MOST..=SHIFT_MOST).contains(&e.y)
            {
                return Err(bad(&format!("x and y are within {SHIFT_MOST} either way")));
            }
            pieces.insert(
                piece,
                PieceOptions {
                    players,
                    scale_percent: e.scale,
                    x: e.x,
                    y: e.y,
                },
            );
        }
        Ok(ModPieces { pieces })
    }

    /// The file's text.
    pub fn to_text(&self) -> String {
        let file = FileText {
            format: FORMAT,
            pieces: self
                .pieces
                .iter()
                .map(|(piece, o)| {
                    (
                        piece.clone(),
                        Entry {
                            players: o.players.name(),
                            scale: o.scale_percent,
                            x: o.x,
                            y: o.y,
                        },
                    )
                })
                .collect(),
        };
        // Tables of plain values always serialize.
        toml::to_string(&file).expect("tables of plain values are written")
    }

    /// Whether nothing is kept (no file is needed).
    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }
}

/// What the files hold: for each mod, the choices of its pieces the player has changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Saved {
    mods: BTreeMap<String, ModPieces>,
}

impl Saved {
    /// The choices the file of the mod `mod_id` holds, in the place of any kept for it.
    pub fn put(&mut self, mod_id: &str, pieces: ModPieces) {
        if pieces.is_empty() {
            self.mods.remove(mod_id);
        } else {
            self.mods.insert(mod_id.to_owned(), pieces);
        }
    }

    /// What is kept for the mod `mod_id`, as its file holds it: none when nothing is (no file
    /// is needed).
    pub fn of(&self, mod_id: &str) -> Option<&ModPieces> {
        self.mods.get(mod_id)
    }

    /// The choices for a piece: the player's, or the defaults.
    pub fn get(&self, mod_id: &str, piece: &str, default_on: bool) -> PieceOptions {
        self.mods
            .get(mod_id)
            .and_then(|m| m.pieces.get(piece))
            .copied()
            .unwrap_or_else(|| PieceOptions::default_for(default_on))
    }

    /// The piece's choices dropped: it has its defaults again.
    pub fn clear(&mut self, mod_id: &str, piece: &str) {
        if let Some(m) = self.mods.get_mut(mod_id) {
            m.pieces.remove(piece);
            if m.is_empty() {
                self.mods.remove(mod_id);
            }
        }
    }

    /// Every choice kept for the mod `mod_id` dropped.
    pub fn clear_mod(&mut self, mod_id: &str) {
        self.mods.remove(mod_id);
    }

    pub fn set(&mut self, mod_id: &str, piece: &str, options: PieceOptions) {
        self.mods
            .entry(mod_id.to_owned())
            .or_default()
            .pieces
            .insert(piece.to_owned(), options);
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
        saved.set("other", "p", moved);
        saved.clear("m", "p");
        assert_eq!(saved.get("m", "p", true), PieceOptions::default_for(true));
        // A mod with no choice left needs no file; the other mod's are as they were.
        assert!(saved.of("m").is_none());
        assert_eq!(saved.get("other", "p", true), moved);
        saved.clear_mod("other");
        assert_eq!(saved, Saved::default());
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
        saved.set("day", "damage", PieceOptions::default_for(false));
        let text = saved.of("night").unwrap().to_text();
        assert_eq!(
            text,
            "format = 1\n\n[piece.damage]\nplayers = \"2\"\nscale = 150\nx = -20\ny = 30\n"
        );
        let mut back = Saved::default();
        back.put("night", ModPieces::parse(&text).unwrap());
        back.put(
            "day",
            ModPieces::parse(&saved.of("day").unwrap().to_text()).unwrap(),
        );
        assert_eq!(back, saved);
        back.put("day", ModPieces::default());
        assert!(back.of("day").is_none());
        assert!(chosen.shown_for(1) && !chosen.shown_for(0));
    }

    #[test]
    fn the_file_is_read_whole_or_refused_naming_the_piece() {
        let head = "format = 1\n[piece.b]\n";
        let pieces = ModPieces::parse(&format!(
            "{head}players = \"3\"\nscale = 80\nx = 5\ny = -5\n"
        ))
        .unwrap();
        let mut saved = Saved::default();
        saved.put("a", pieces);
        assert_eq!(saved.get("a", "b", true).players, Players::Only(2));
        for bad in [
            "players = \"5\"\nscale = 80\nx = 0\ny = 0\n",
            "players = \"all\"\nscale = 20\nx = 0\ny = 0\n",
            "players = \"all\"\nscale = 100\nx = 900\ny = 0\n",
            "players = \"all\"\nscale = 100\nx = 0\ny = -2147483648\n",
            "players = \"all\"\nscale = 100\nx = 0\n",
            "players = \"all\"\nscale = 100\nx = 0\ny = 0\ncolour = 1\n",
        ] {
            assert!(ModPieces::parse(&format!("{head}{bad}")).is_err(), "{bad}");
        }
        for bad in [
            "",
            "not toml at all [",
            "[piece.b]\nplayers = \"all\"\nscale = 100\nx = 0\ny = 0\n",
            "format = 1\n[b]\nplayers = \"all\"\nscale = 100\nx = 0\ny = 0\n",
        ] {
            assert!(ModPieces::parse(bad).is_err(), "{bad}");
        }
        assert!(
            ModPieces::parse(&format!(
                "{head}players = \"x\"\nscale = 100\nx = 0\ny = 0\n"
            ))
            .unwrap_err()
            .contains("`b`")
        );
        assert_eq!(ModPieces::parse("format = 1\n"), Ok(ModPieces::default()));
    }

    #[test]
    fn a_file_of_another_format_is_not_read() {
        for other in [0, 2] {
            let why = ModPieces::parse(&format!("format = {other}\n")).unwrap_err();
            assert!(why.contains(&format!("format {other}")), "{why}");
        }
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
        assert_eq!(o.style().scale, 1.2);
        assert_eq!(o.style().dx, -10.0);
    }
}
