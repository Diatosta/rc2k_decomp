//! The manifest every mod folder holds, `mod.toml`:
//!
//! ```toml
//! id = "wales-night"            # the folder's name
//! name = "Wales at night"       # what the mods page shows
//! version = "1.2.0"             # major.minor.patch
//! author = "A. Driver"
//! description = "Night versions of the Welsh stages."
//! game = ">= 0.1"               # the program's version the mod needs (optional)
//! depends = { wales = ">= 1.0" }  # mods that must be in force, loaded before this one (optional)
//! ```
//!
//! Every field is needed except `description`, `game`, `depends`, `settings`, `files_if` and `programs`.
//! The options a mod offers and the files that depend on them are `[[settings]]` and `[[files_if]]`
//! (`setting_def`). A mod's programs (WebAssembly modules the game runs in a sandbox) are
//! `[[programs]]`: `file` (the module's place in the mod), `api` (the version of the program API it
//! was built for), `kind` (`course_builder`, the default, or `interface`). An interface program's HUD pieces are
//! `[[hud_pieces]]`: `id`, `name`, `per_player` (drawn once for each player's view), `default_on`,
//! `replaces` (the game's own piece of HUD it is drawn instead of, `programs::hud::replace`) and
//! `races` (`all`, the default, or `own`: only in races on a course the mod's own builder made). What
//! a piece is told of the race is the program's to say, where it registers the piece's handler. A field this program does not know is refused, so a
//! manifest written for a later program is not half understood.

use super::id::ModId;
use super::overlay::checked_key;
use super::setting_def::{self, Def, RawSetting, RawVariant, Variant};
use crate::programs::hud::options::Row as HudRow;
use crate::programs::hud::replace::{self, Replaceable};
use rc2k_program::api::API_VERSION;
use rc2k_program::kind::Kind;
use serde::Deserialize;
use std::fmt;

/// A mod's version, `major.minor.patch`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl std::str::FromStr for Version {
    type Err = String;
    fn from_str(text: &str) -> Result<Self, String> {
        let bad = || format!("the version `{text}` is not major.minor.patch (three numbers)");
        let mut parts = text.split('.');
        let mut number = || -> Result<u32, String> {
            let part = parts.next().ok_or_else(bad)?;
            // Digits only: no sign, no space, no empty part.
            if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                return Err(bad());
            }
            part.parse().map_err(|_| bad())
        };
        let version = Version {
            major: number()?,
            minor: number()?,
            patch: number()?,
        };
        if parts.next().is_some() {
            return Err(bad());
        }
        Ok(version)
    }
}

/// What a mod asks of a version: at least `min`, written `>= 1.2` or `>= 1.2.3` (a missing part
/// is 0). Only "at least" is asked for: a later version is taken to keep what an earlier one
/// had.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Requirement {
    pub min: Version,
}

impl Requirement {
    /// Whether `version` is what it asks for.
    pub fn met_by(self, version: Version) -> bool {
        version >= self.min
    }
}

impl fmt::Display for Requirement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, ">= {}", self.min)
    }
}

impl std::str::FromStr for Requirement {
    type Err = String;
    fn from_str(text: &str) -> Result<Self, String> {
        let bad = || {
            format!(
                "the requirement `{text}` is not `>= major.minor` or `>= major.minor.patch` \
                 (at least that version)"
            )
        };
        let number = text.trim().strip_prefix(">=").ok_or_else(bad)?.trim();
        // A missing patch (and minor) is 0.
        let parts = number.split('.').count();
        if !(1..=3).contains(&parts) {
            return Err(bad());
        }
        let padded = format!("{number}{}", ".0".repeat(3 - parts));
        Ok(Requirement {
            min: padded.parse().map_err(|_| bad())?,
        })
    }
}

/// A `[[programs]]` entry as the file has it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProgram {
    file: String,
    api: u32,
    kind: Option<String>,
}

/// A program of a mod: a WebAssembly module in the mod and the version of the API it was built for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramDef {
    /// The module's file, as the overlay keys it (lower case, `/`).
    pub file: String,
    pub api: u32,
    /// What the module is started for.
    pub kind: Kind,
}

/// A `[[hud_pieces]]` entry as the file has it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawHudPiece {
    id: String,
    name: String,
    #[serde(default)]
    per_player: bool,
    #[serde(default = "yes")]
    default_on: bool,
    /// The piece of the game's HUD this one replaces (`programs::hud::replace`).
    replaces: Option<String>,
    /// The races the piece is drawn in: `all` (the default) or `own`.
    races: Option<String>,
    /// The rows the piece has on the HUD page (`players`, `scale`, `x`, `y`); none listed: all four,
    /// or the players' alone for a piece that replaces one of the game's.
    options: Option<Vec<String>>,
}

fn yes() -> bool {
    true
}

/// A piece of HUD the mod's interface program draws; the player switches it and places it (the mod's
/// page).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HudPieceDef {
    pub id: String,
    pub name: String,
    /// Drawn once for each player's view (else once, over the whole screen).
    pub per_player: bool,
    pub default_on: bool,
    /// The piece of the game's own HUD this one is drawn instead of, while it is on.
    pub replaces: Option<Replaceable>,
    /// The races the piece is drawn in.
    pub races: PieceRaces,
    /// The rows the piece has on the HUD page, in the page's order.
    pub options: Vec<HudRow>,
}

/// The races a HUD piece is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PieceRaces {
    /// Every race and replay.
    All,
    /// Only a race on a course a program of the piece's own mod built, or of a mod that needs
    /// that mod: never on the game's own stages.
    Own,
}

/// The first mod, in the order the mods are in force, whose HUD piece replaces a piece of the
/// game's that an earlier mod's piece replaces already, both in every race: its place among
/// `mods` (each a mod's id and its pieces) and the reason. Two pieces cannot stand in the same
/// place, so the later mod is not taken. A piece for the mod's own races alone (`PieceRaces::Own`)
/// clashes with none: on its own courses it is the one drawn.
pub fn hud_clash(mods: &[(&str, &[HudPieceDef])]) -> Option<(usize, String)> {
    /// The game's pieces `pieces` replace in every race, each with the id of the piece that does.
    fn everywhere(pieces: &[HudPieceDef]) -> Vec<(Replaceable, &str)> {
        pieces
            .iter()
            .filter(|p| p.races == PieceRaces::All)
            .filter_map(|p| Some((p.replaces?, p.id.as_str())))
            .collect()
    }
    mods.iter().enumerate().find_map(|(place, (_, pieces))| {
        everywhere(pieces).into_iter().find_map(|(replaced, piece)| {
            let (earlier, _) = mods[..place]
                .iter()
                .find(|(_, before)| everywhere(before).iter().any(|(r, _)| *r == replaced))?;
            Some((
                place,
                format!(
                    "its HUD piece `{piece}` replaces the game's `{}`, which the mod {earlier} replaces already: only one mod can replace a piece of the game's HUD, so the later mod is refused (switch one of the two off)",
                    replaced.id()
                ),
            ))
        })
    })
}

/// The longest piece id.
pub const MOST_PIECE_ID_BYTES: usize = crate::programs::interface::text::MOST_PIECE_ID_BYTES;

/// The most pieces a mod has: each has at least one row, and the HUD page's rows hold this many
/// (a piece with all of its four rows leaves room for fewer pieces: the rows together are checked
/// as well).
pub const MOST_HUD_PIECES: usize = crate::options::advanced::ROW_SLOTS;

impl RawHudPiece {
    fn checked(self) -> Result<HudPieceDef, String> {
        let bad = |why: &str| format!("mod.toml: hud_pieces: `{}`: {why}", super::clip(&self.id));
        crate::programs::interface::text::check_piece_id("piece id", &self.id)
            .map_err(|e| bad(&e.to_string()))?;
        plain(&self.name, "hud_pieces name")?;
        let replaces = match &self.replaces {
            Some(id) => Some(replace::from_id(id).map_err(|why| bad(&why))?),
            None => None,
        };
        if replaces == Some(Replaceable::OverviewMap) && self.per_player {
            return Err(bad(
                "`replaces = \"overview_map\"` needs `per_player = false`: the map is drawn once, in the quarter no player has",
            ));
        }
        let races = match self.races.as_deref() {
            None | Some("all") => PieceRaces::All,
            Some("own") => PieceRaces::Own,
            Some(other) => {
                return Err(bad(&format!(
                    "`races` is `{other}`, which is neither all nor own"
                )));
            }
        };
        let options = match &self.options {
            None if replaces.is_some() => vec![HudRow::Players],
            None => HudRow::ALL.to_vec(),
            Some(names) => {
                let mut rows = Vec::new();
                for name in names {
                    let row = HudRow::from_name(name).ok_or_else(|| {
                        bad(&format!(
                            "options: `{name}` is none of players, scale, x or y"
                        ))
                    })?;
                    if rows.contains(&row) {
                        return Err(bad(&format!("options: `{name}` is listed twice")));
                    }
                    rows.push(row);
                }
                if rows.is_empty() {
                    return Err(bad("options: the list is empty (the piece needs a row)"));
                }
                // The page's order, whatever the order written.
                HudRow::ALL
                    .into_iter()
                    .filter(|r| rows.contains(r))
                    .collect()
            }
        };
        Ok(HudPieceDef {
            id: self.id,
            name: self.name,
            per_player: self.per_player,
            default_on: self.default_on,
            replaces,
            races,
            options,
        })
    }
}

impl RawProgram {
    fn checked(self) -> Result<ProgramDef, String> {
        let bad = |why: &str| format!("mod.toml: programs: `{}`: {why}", super::clip(&self.file));
        let file = checked_key(&self.file).map_err(|e| bad(&e.to_string()))?;
        if !file.ends_with(".wasm") {
            return Err(bad("a program's file ends with .wasm"));
        }
        if self.api > API_VERSION {
            return Err(bad(&format!(
                "api {} is newer than this game runs (it runs {API_VERSION}): the mod needs a newer game",
                self.api
            )));
        }
        if self.api != API_VERSION {
            return Err(bad(&format!(
                "api {} is not the one this game runs (it runs {API_VERSION})",
                self.api
            )));
        }
        let kind = match &self.kind {
            None => Kind::CourseBuilder,
            Some(name) => Kind::from_name(name).ok_or_else(|| {
                bad(&format!(
                    "`kind` is `{name}`, which is none of course_builder or interface"
                ))
            })?,
        };
        Ok(ProgramDef {
            file,
            api: self.api,
            kind,
        })
    }
}

/// The text fields as the file has them.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    id: String,
    name: String,
    version: String,
    author: String,
    #[serde(default)]
    description: String,
    /// The language a player whose own the mod lacks is shown (`texts`): none, `en`.
    default_language: Option<String>,
    /// The program's version the mod needs.
    game: Option<String>,
    /// The other mods this one needs, by id, with the version each must have.
    #[serde(default)]
    depends: std::collections::BTreeMap<String, String>,
    /// The mod's programs.
    #[serde(default)]
    programs: Vec<RawProgram>,
    /// The pieces of HUD the mod's interface program draws.
    #[serde(default)]
    hud_pieces: Vec<RawHudPiece>,
    /// The options the mod offers.
    #[serde(default)]
    settings: Vec<RawSetting>,
    /// The files that stand in for the mod's own while a setting has a value.
    #[serde(default)]
    files_if: Vec<RawVariant>,
}

/// A mod's manifest, checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    pub id: ModId,
    pub name: String,
    pub version: Version,
    pub author: String,
    pub description: String,
    /// The language the mod's texts are shown in to a player whose own language the mod has no
    /// file for (`texts`): none for the manifest's silence, which means `en`.
    pub default_language: Option<String>,
    /// The version of this program the mod needs, if it says.
    pub game: Option<Requirement>,
    /// The mods that must be in force for this one, each with the version it needs, in the order of
    /// their ids.
    pub depends: Vec<(ModId, Requirement)>,
    /// The options the mod offers, in the order the settings page lists them.
    pub settings: Vec<Def>,
    /// The folders of files that stand in for the mod's own, with the setting and value each
    /// goes with.
    pub variants: Vec<Variant>,
    /// The mod's programs, in the manifest's order.
    pub programs: Vec<ProgramDef>,
    /// The pieces of HUD the mod's interface program draws, in the order the page lists them.
    pub hud_pieces: Vec<HudPieceDef>,
}

/// Why the program of version `game` is too old for the mod whose manifest is `text`, if it is:
/// the manifest's `game`, read alone. It is asked before anything else of the mod is judged, so a
/// mod that uses what only a later game knows (a key, a kind of file, an API) is refused with the
/// version it needs and not with the first thing this game does not know. `None` when the text has
/// no `game` to compare: [`Manifest::parse`] says what is wrong with one that cannot be read.
pub fn needs_newer_game(text: &str, game: Version) -> Option<String> {
    super::check_text_size(text, super::MOST_MANIFEST_BYTES, "mod.toml").ok()?;
    let table: toml::Table = toml::from_str(text).ok()?;
    let need: Requirement = table.get("game")?.as_str()?.parse().ok()?;
    (!need.met_by(game)).then(|| format!("the mod needs the game {need}, this is the game {game}"))
}

/// The most mods a mod may need, programs it may hold.
pub const MOST_DEPENDS: usize = 32;
pub const MOST_PROGRAMS: usize = 16;

/// The longest name, author and description kept (a page shows them in a line).
pub const MOST_TEXT_LEN: usize = 200;

/// Control characters have no place in a name shown on a page or written to a log.
pub(super) fn plain(text: &str, field: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err(format!("`{field}` is empty"));
    }
    if text.chars().count() > MOST_TEXT_LEN {
        return Err(format!(
            "`{field}` is longer than {MOST_TEXT_LEN} characters"
        ));
    }
    if text.chars().any(char::is_control) {
        return Err(format!("`{field}` holds a control character"));
    }
    Ok(())
}

impl Manifest {
    /// The manifest `text` holds; the reason in words when it is not one this program accepts.
    pub fn parse(text: &str) -> Result<Manifest, String> {
        super::check_text_size(text, super::MOST_MANIFEST_BYTES, "mod.toml")?;
        let raw: Raw = toml::from_str(text)
            .map_err(|e| format!("mod.toml: {}", super::toml_error::first_line(&e)))?;
        let id = ModId::new(&raw.id)
            .map_err(|e| format!("mod.toml: id `{}`: {e}", super::clip(&raw.id)))?;
        plain(&raw.name, "name")?;
        plain(&raw.author, "author")?;
        if !raw.description.is_empty() {
            plain(&raw.description, "description")?;
        }
        let version = raw.version.parse().map_err(|e| format!("mod.toml: {e}"))?;
        let game = raw
            .game
            .map(|text| text.parse::<Requirement>())
            .transpose()
            .map_err(|e| format!("mod.toml: game: {e}"))?;
        // Counts first: every list below is walked against itself or the mod's files.
        for (count, most, what) in [
            (raw.depends.len(), MOST_DEPENDS, "depends"),
            (raw.programs.len(), MOST_PROGRAMS, "programs"),
            (raw.hud_pieces.len(), MOST_HUD_PIECES, "hud_pieces"),
            (raw.settings.len(), setting_def::MOST_SETTINGS, "settings"),
            (raw.files_if.len(), setting_def::MOST_VARIANTS, "files_if"),
        ] {
            if count > most {
                return Err(format!("mod.toml: {what}: at most {most}"));
            }
        }
        let mut depends = Vec::new();
        for (other, text) in &raw.depends {
            let named = ModId::new(other)
                .map_err(|e| format!("mod.toml: depends: id `{}`: {e}", super::clip(other)))?;
            if named == id {
                return Err("mod.toml: depends: a mod cannot depend on itself".into());
            }
            let need = text
                .parse::<Requirement>()
                .map_err(|e| format!("mod.toml: depends: `{other}`: {e}"))?;
            depends.push((named, need));
        }
        let settings = setting_def::defs_of(raw.settings).map_err(|e| format!("mod.toml: {e}"))?;
        let variants = setting_def::variants_of(raw.files_if, &settings)
            .map_err(|e| format!("mod.toml: {e}"))?;
        let mut programs: Vec<ProgramDef> = Vec::new();
        for program in raw.programs {
            let program = program.checked()?;
            if programs
                .iter()
                .any(|p| p.file == program.file && p.kind == program.kind)
            {
                return Err(format!(
                    "mod.toml: programs: `{}` is listed twice as {}",
                    program.file,
                    program.kind.name()
                ));
            }
            if program.kind == Kind::Interface && programs.iter().any(|p| p.kind == Kind::Interface)
            {
                return Err("mod.toml: programs: a mod has one interface program".to_owned());
            }
            // A rally names a builder by its mod alone (`<mod>:course_builder`), so a second one
            // could never be asked for.
            if program.kind == Kind::CourseBuilder
                && programs.iter().any(|p| p.kind == Kind::CourseBuilder)
            {
                return Err("mod.toml: programs: a mod has one course builder".to_owned());
            }
            programs.push(program);
        }
        let mut hud_pieces: Vec<HudPieceDef> = Vec::new();
        for piece in raw.hud_pieces {
            let piece = piece.checked()?;
            if hud_pieces.iter().any(|p| p.id == piece.id) {
                return Err(format!(
                    "mod.toml: hud_pieces: `{}` is listed twice",
                    piece.id
                ));
            }
            if let Some(replaced) = piece.replaces
                && hud_pieces.iter().any(|p| p.replaces == Some(replaced))
            {
                return Err(format!(
                    "mod.toml: hud_pieces: two pieces replace `{}`",
                    replaced.id()
                ));
            }
            hud_pieces.push(piece);
        }
        if !hud_pieces.is_empty() && !programs.iter().any(|p| p.kind == Kind::Interface) {
            return Err("mod.toml: hud_pieces: the pieces are drawn by an interface program, which the mod has none of".to_owned());
        }
        // The mod's page shows its own line, its settings and, with pieces, the row that opens the
        // HUD page; that page has the rows of the pieces.
        let hud_rows: usize = hud_pieces.iter().map(|p| p.options.len()).sum();
        if hud_pieces.len() > MOST_HUD_PIECES || hud_rows > crate::options::advanced::ROW_SLOTS {
            return Err(format!(
                "mod.toml: hud_pieces: the HUD page has room for {MOST_HUD_PIECES} pieces and {} rows; the mod lists {} pieces of {hud_rows} rows",
                crate::options::advanced::ROW_SLOTS,
                hud_pieces.len()
            ));
        }
        // The rows after them: the HUD row.
        let rows = 1 + settings.len() + usize::from(!hud_pieces.is_empty());
        if rows > crate::options::advanced::ROW_SLOTS {
            return Err(format!(
                "mod.toml: the mod's page has room for {} rows; its {} settings and the HUD row need {rows}",
                crate::options::advanced::ROW_SLOTS,
                settings.len()
            ));
        }
        Ok(Manifest {
            id,
            name: raw.name,
            version,
            author: raw.author,
            description: raw.description,
            default_language: raw.default_language,
            game,
            depends,
            settings,
            variants,
            programs,
            hud_pieces,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "id = \"night\"\nname = \"Night\"\nversion = \"1.2.3\"\nauthor = \"A\"\n";

    #[test]
    fn a_manifest_with_every_field_is_taken() {
        let m = Manifest::parse(&format!("{GOOD}description = \"d\"")).unwrap();
        assert_eq!(m.id.as_str(), "night");
        assert_eq!(m.name, "Night");
        assert_eq!(m.author, "A");
        assert_eq!(m.description, "d");
        assert_eq!(m.version.to_string(), "1.2.3");
        assert_eq!(Manifest::parse(GOOD).unwrap().description, "");
    }

    #[test]
    fn a_missing_field_is_named() {
        let e = Manifest::parse("id = \"x\"\nname = \"n\"\nversion = \"1.0.0\"").unwrap_err();
        assert!(e.contains("author"), "{e}");
    }

    #[test]
    fn an_unknown_field_is_refused() {
        let e = Manifest::parse(&format!("{GOOD}colour = 3")).unwrap_err();
        assert!(e.contains("colour"), "{e}");
    }

    #[test]
    fn programs_are_a_file_and_an_api() {
        let m = Manifest::parse(&format!(
            "{GOOD}[[programs]]\nfile = \"Programs/Build.wasm\"\napi = 1\n\
             [[programs]]\nfile = \"programs/other.wasm\"\napi = 1\nkind = \"interface\"\n"
        ))
        .unwrap();
        let files: Vec<_> = m
            .programs
            .iter()
            .map(|p| (p.file.as_str(), p.api))
            .collect();
        assert_eq!(
            files,
            [("programs/build.wasm", 1), ("programs/other.wasm", 1)]
        );
        assert!(Manifest::parse(GOOD).unwrap().programs.is_empty());
        assert_eq!(m.programs[0].kind, Kind::CourseBuilder);
    }

    #[test]
    fn a_program_has_a_kind_and_one_file_may_serve_both() {
        let m = Manifest::parse(&format!(
            "{GOOD}[[programs]]\nfile = \"programs/ui.wasm\"\napi = 1\nkind = \"interface\"\n\
             [[programs]]\nfile = \"programs/ui.wasm\"\napi = 1\nkind = \"course_builder\"\n"
        ))
        .unwrap();
        let kinds: Vec<_> = m.programs.iter().map(|p| p.kind).collect();
        assert_eq!(kinds, [Kind::Interface, Kind::CourseBuilder]);
        let twice = format!(
            "{GOOD}[[programs]]\nfile = \"a.wasm\"\napi = 1\nkind = \"interface\"\n\
             [[programs]]\nfile = \"A.wasm\"\napi = 1\nkind = \"interface\"\n"
        );
        assert!(Manifest::parse(&twice).unwrap_err().contains("twice"));
        let two = format!(
            "{GOOD}[[programs]]\nfile = \"a.wasm\"\napi = 1\nkind = \"interface\"\n\
             [[programs]]\nfile = \"b.wasm\"\napi = 1\nkind = \"interface\"\n"
        );
        assert!(Manifest::parse(&two).unwrap_err().contains("one interface"));
        let two = format!(
            "{GOOD}[[programs]]\nfile = \"a.wasm\"\napi = 1\n\
             [[programs]]\nfile = \"b.wasm\"\napi = 1\n"
        );
        assert!(
            Manifest::parse(&two)
                .unwrap_err()
                .contains("one course builder")
        );
    }

    #[test]
    fn a_program_that_is_not_one_this_game_runs_is_refused_with_its_file() {
        let program = |lines: &str| format!("{GOOD}[[programs]]\n{lines}\n");
        for (lines, word) in [
            (
                "file = \"p.wasm\"\napi = 2",
                "api 2 is newer than this game runs",
            ),
            ("file = \"p.wasm\"\napi = 2", "the mod needs a newer game"),
            ("file = \"p.wasm\"\napi = 0", "api 0"),
            ("file = \"p.wasm\"", "api"),
            ("api = 1", "file"),
            ("file = \"p.bin\"\napi = 1", "p.bin"),
            ("file = \"../p.wasm\"\napi = 1", "../p.wasm"),
            ("file = \"/p.wasm\"\napi = 1", "/p.wasm"),
            ("file = \"var/p.wasm\"\napi = 1", "var/p.wasm"),
            ("file = \"p.wasm\"\napi = 1\nkind = \"x\"", "kind"),
        ] {
            let e = Manifest::parse(&program(lines)).unwrap_err();
            assert!(e.contains(word), "{lines:?}: {e}");
        }
        let twice = format!(
            "{}[[programs]]\nfile = \"P.wasm\"\napi = 1\n",
            program("file = \"p.wasm\"\napi = 1")
        );
        assert!(Manifest::parse(&twice).unwrap_err().contains("twice"));
    }

    #[test]
    fn settings_and_the_files_that_depend_on_them_are_read() {
        let m = Manifest::parse(&format!(
            "{GOOD}\n[[settings]]\nid = \"night\"\nlabel = \"Night\"\nkind = \"switch\"\ndefault = false\n\
             [[files_if]]\nsetting = \"night\"\nvalue = true\nfolder = \"v/night\"\n"
        ))
        .unwrap();
        assert_eq!(m.settings.len(), 1);
        assert_eq!(m.variants[0].folder, "v/night");
        assert!(Manifest::parse(GOOD).unwrap().settings.is_empty());
        let e = Manifest::parse(&format!("{GOOD}\n[[settings]]\nid = \"n\"")).unwrap_err();
        assert!(e.starts_with("mod.toml:"), "{e}");
    }

    #[test]
    fn versions_are_three_plain_numbers() {
        assert_eq!(
            "0.10.7".parse::<Version>().unwrap(),
            Version {
                major: 0,
                minor: 10,
                patch: 7
            }
        );
        assert!("1.0.0".parse::<Version>().unwrap() < "1.0.10".parse().unwrap());
        for bad in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "1..3",
            "a.b.c",
            "1.2.-3",
            "+1.2.3",
            "1.2.3 ",
            "99999999999.0.0",
        ] {
            assert!(bad.parse::<Version>().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_id_and_the_texts_are_checked() {
        let with = |field: &str, value: &str| {
            GOOD.lines()
                .map(|l| {
                    if l.starts_with(field) {
                        format!("{field} = \"{value}\"")
                    } else {
                        l.to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        assert!(Manifest::parse(&with("id", "Night")).is_err());
        assert!(Manifest::parse(&with("name", " ")).is_err());
        assert!(Manifest::parse(&with("author", "a\\u0007b")).is_err());
        assert!(Manifest::parse(&with("name", &"n".repeat(MOST_TEXT_LEN + 1))).is_err());
        assert!(Manifest::parse(&with("version", "1.2")).is_err());
        assert!(Manifest::parse("not toml at all =").is_err());
    }

    fn version(text: &str) -> Version {
        text.parse().unwrap()
    }

    #[test]
    fn a_requirement_is_at_least_a_version() {
        let r: Requirement = ">= 1.2".parse().unwrap();
        assert_eq!(r.min, version("1.2.0"));
        assert_eq!(r.to_string(), ">= 1.2.0");
        assert_eq!(">=3".parse::<Requirement>().unwrap().min, version("3.0.0"));
        assert!(r.met_by(version("1.2.0")) && r.met_by(version("2.0.0")));
        assert!(!r.met_by(version("1.1.9")));
        for bad in [
            "",
            "1.2",
            "> 1.2",
            "= 1.2",
            ">= ",
            ">= a.b",
            ">= 1.2.3.4",
            "<= 1.0",
            "^1.0",
        ] {
            assert!(bad.parse::<Requirement>().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn game_and_depends_are_read_and_checked() {
        let m = Manifest::parse(&format!(
            "{GOOD}game = \">= 0.1\"\ndepends = {{ zeta = \">= 1.0\", alpha = \">= 2.1.3\" }}"
        ))
        .unwrap();
        assert_eq!(m.game.unwrap().min, version("0.1.0"));
        let ids: Vec<_> = m.depends.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids, ["alpha", "zeta"]);
        assert_eq!(m.depends[0].1.min, version("2.1.3"));
        assert_eq!(Manifest::parse(GOOD).unwrap().game, None);
        assert!(Manifest::parse(GOOD).unwrap().depends.is_empty());
        for bad in [
            "game = \"0.1\"",
            "depends = { night = \">= 1.0\" }",
            "depends = { Other = \">= 1.0\" }",
            "depends = { other = \"1.0\" }",
            "depends = { other = 1 }",
        ] {
            assert!(Manifest::parse(&format!("{GOOD}{bad}")).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_game_that_is_too_old_is_named_with_both_versions() {
        let text = format!("{GOOD}game = \">= 2.0\"");
        let why = needs_newer_game(&text, version("1.9.9")).unwrap();
        assert!(why.contains(">= 2.0.0") && why.contains("1.9.9"), "{why}");
        assert_eq!(needs_newer_game(&text, version("2.0.0")), None);
        assert_eq!(needs_newer_game(GOOD, version("0.0.1")), None);
    }

    #[test]
    fn what_a_later_game_knows_is_no_reason_before_the_games_version() {
        let later = format!(
            "{GOOD}game = \">= 2.0\"\nweather = \"wet\"\n[[programs]]\nfile = \"p.wasm\"\napi = 9\nkind = \"sound\"\n"
        );
        assert!(Manifest::parse(&later).is_err());
        assert!(needs_newer_game(&later, version("1.9.9")).is_some());
        // The parser tells what is wrong with a `game` that cannot be read.
        for unread in ["game = 2", "game = \"2\"", "game = "] {
            let text = format!("{GOOD}{unread}");
            assert_eq!(needs_newer_game(&text, version("1.0.0")), None);
            assert!(Manifest::parse(&text).is_err(), "{unread}");
        }
    }

    const UI: &str = "[[programs]]\nfile = \"ui.wasm\"\napi = 1\nkind = \"interface\"\n";

    #[test]
    fn hud_pieces_are_read_and_checked() {
        let m = Manifest::parse(&format!(
            "{GOOD}[[programs]]\nfile = \"ui.wasm\"\napi = 1\nkind = \"interface\"\n\
             [[hud_pieces]]\nid = \"damage\"\nname = \"Damage\"\nper_player = true\n\
             [[hud_pieces]]\nid = \"clock\"\nname = \"Clock\"\ndefault_on = false\n"
        ))
        .unwrap();
        let pieces: Vec<_> = m
            .hud_pieces
            .iter()
            .map(|p| (p.id.as_str(), p.per_player, p.default_on))
            .collect();
        assert_eq!(pieces, [("damage", true, true), ("clock", false, false)]);
        assert!(Manifest::parse(GOOD).unwrap().hud_pieces.is_empty());
    }

    #[test]
    fn a_piece_may_replace_one_of_the_games_and_no_two_the_same() {
        let piece = |id: &str, replaces: &str| {
            format!("[[hud_pieces]]\nid = \"{id}\"\nname = \"N\"\nreplaces = \"{replaces}\"\n")
        };
        let m = Manifest::parse(&format!("{GOOD}{UI}{}", piece("bar", "progress_bar"))).unwrap();
        assert_eq!(m.hud_pieces[0].replaces, Some(Replaceable::ProgressBar));
        assert_eq!(m.hud_pieces[0].races, PieceRaces::All);
        for piece_id in Replaceable::ALL {
            let m = Manifest::parse(&format!(
                "{GOOD}{UI}{}races = \"own\"\n",
                piece("bar", piece_id.id())
            ))
            .unwrap();
            assert_eq!(m.hud_pieces[0].replaces, Some(piece_id));
            assert_eq!(m.hud_pieces[0].races, PieceRaces::Own);
        }
        assert_eq!(
            Manifest::parse(&format!(
                "{GOOD}{UI}[[hud_pieces]]\nid = \"a\"\nname = \"N\"\n"
            ))
            .unwrap()
            .hud_pieces[0]
                .replaces,
            None
        );
        for bad in [
            piece("bar", "speedometer"),
            // The overview map is drawn once, in the quarter no player has.
            format!("{}per_player = true\n", piece("map", "overview_map")),
            format!(
                "{}{}",
                piece("a", "progress_bar"),
                piece("b", "progress_bar")
            ),
        ] {
            assert!(
                Manifest::parse(&format!("{GOOD}{UI}{bad}")).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn two_mods_that_replace_the_same_piece_everywhere_clash_and_the_later_is_named() {
        let pieces = |text: &str| {
            Manifest::parse(&format!("{GOOD}{UI}{text}"))
                .unwrap()
                .hud_pieces
        };
        let piece = |id: &str, replaces: &str, races: &str| {
            format!(
                "[[hud_pieces]]\nid = \"{id}\"\nname = \"N\"\nreplaces = \"{replaces}\"\nraces = \"{races}\"\n"
            )
        };
        let dial = pieces(&piece("dial", "rev_counter", "all"));
        let other_dial = pieces(&piece("tacho", "rev_counter", "all"));
        let own_dial = pieces(&piece("mine", "rev_counter", "own"));
        let map = pieces(&piece("map", "minimap", "all"));
        let plain = pieces("[[hud_pieces]]\nid = \"a\"\nname = \"N\"\n");
        assert_eq!(
            hud_clash(&[("a", &dial), ("b", &map), ("c", &plain), ("d", &own_dial)]),
            None
        );
        let (place, why) = hud_clash(&[("a", &dial), ("b", &map), ("c", &other_dial)]).unwrap();
        assert_eq!(place, 2);
        assert!(
            why.contains("`tacho`") && why.contains("`rev_counter`") && why.contains("mod a"),
            "{why}"
        );
        assert_eq!(hud_clash(&[]), None);
    }

    #[test]
    fn a_piece_offers_all_rows_or_those_it_lists_and_a_replacing_one_the_players_alone() {
        let rows = |extra: &str| {
            Manifest::parse(&format!(
                "{GOOD}{UI}[[hud_pieces]]\nid = \"a\"\nname = \"N\"\n{extra}"
            ))
            .map(|m| m.hud_pieces[0].options.clone())
        };
        assert_eq!(rows("").unwrap(), HudRow::ALL.to_vec());
        assert_eq!(
            rows("replaces = \"progress_bar\"\n").unwrap(),
            vec![HudRow::Players]
        );
        assert_eq!(
            rows("replaces = \"progress_bar\"\noptions = [\"y\", \"scale\"]\n").unwrap(),
            vec![HudRow::Scale, HudRow::Y]
        );
        for bad in [
            "options = []\n",
            "options = [\"size\"]\n",
            "options = [\"x\", \"x\"]\n",
        ] {
            assert!(rows(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn hud_pieces_need_an_interface_program_and_fit_the_pages() {
        let piece = |id: &str| format!("[[hud_pieces]]\nid = \"{id}\"\nname = \"N\"\n");
        for bad in [
            // No interface program.
            piece("a"),
            // Twice.
            format!("{UI}{}{}", piece("a"), piece("a")),
            // An id the game does not take.
            format!("{UI}{}", piece("A b")),
            // The inputs are the program's to say, not the manifest's.
            "[[programs]]\nfile = \"ui.wasm\"\napi = 1\nkind = \"interface\"\nhud_inputs = [\"speed\"]\n"
                .to_owned(),
            // Races that are neither.
            format!("{UI}{}races = \"some\"\n", piece("a")),
            // Four pieces of four rows do not fit the HUD page's twelve rows.
            format!(
                "{UI}{}{}{}{}",
                piece("a"),
                piece("b"),
                piece("c"),
                piece("d")
            ),
        ] {
            assert!(Manifest::parse(&format!("{GOOD}{bad}")).is_err(), "{bad}");
        }
        let few = |id: &str| format!("{}options = [\"players\"]\n", piece(id));
        let three = format!("{UI}{}{}{}", few("a"), few("b"), few("c"));
        assert_eq!(
            Manifest::parse(&format!("{GOOD}{three}"))
                .unwrap()
                .hud_pieces
                .len(),
            3
        );
        // A piece with one row leaves room for as many pieces as the page has rows; one more is
        // refused.
        let many = |count: usize| {
            let pieces: String = (0..count).map(|n| few(&format!("p{n}"))).collect();
            Manifest::parse(&format!("{GOOD}{UI}{pieces}"))
        };
        assert_eq!(many(12).unwrap().hud_pieces.len(), 12);
        assert!(many(13).is_err());
    }
}
