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
//! was built for), `kind` (`course_builder`, the default, or `interface`, which needs api 2) and, for an
//! interface program, `hud_inputs` (which parts of the race its HUD pieces are told of: `damage`,
//! `speed`, `times`, `position`, `course`). Its HUD pieces are `[[hud_pieces]]`: `id`, `name`, `per_player` (drawn
//! once for each player's view), `default_on` and `replaces` (the game's own piece of HUD it is drawn
//! instead of, `programs::hud::replace`). A field this program does not know is refused, so a
//! manifest written for a later program is not half understood.

use super::id::ModId;
use super::overlay::checked_key;
use super::setting_def::{self, Def, RawSetting, RawVariant, Variant};
use crate::programs::hud::options::Row as HudRow;
use crate::programs::hud::replace::Replaceable;
use rc2k_program::api::SUPPORTED_VERSIONS;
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
    #[serde(default)]
    hud_inputs: Vec<String>,
}

/// A `[[legacy_import]]` entry as the file has it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLegacyImport {
    from: String,
    #[serde(default)]
    targets: Vec<String>,
}

/// The most files a mod reads once from the player's old data, the most targets each is read for,
/// and the largest such file.
pub const MOST_LEGACY_IMPORTS: usize = 2;
pub const MOST_LEGACY_TARGETS: usize = 64;
pub const MOST_LEGACY_BYTES: u64 = 4 << 20;
/// The files of the game's `var` folder a mod may read once: the game's own older files whose
/// content moved into a mod. Only these, so that a mod cannot read the player's settings, records
/// or any other file of theirs.
pub const LEGACY_FILES: &[&str] = &["rc2k_joins.toml"];

/// An old file of the player's, a file of the game's `var` folder that an earlier version of the
/// mod's work kept (the connected rally's `rc2k_joins.toml`): the game reads it once for each of the
/// mod's editor `targets` and hands the text to the mod's own reader, which gives the entries of that
/// target's document. The mod never sees a path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LegacyImport {
    /// The file's name in `var` (lower case letters, digits, `_`, `-`, `.`, and `.toml`, `.txt` or
    /// `.json`).
    pub file: String,
    pub targets: Vec<String>,
}

impl RawLegacyImport {
    fn checked(self) -> Result<LegacyImport, String> {
        let bad = |why: &str| {
            format!(
                "mod.toml: legacy_import: `{}`: {why}",
                super::clip(&self.from)
            )
        };
        let Some(file) = self.from.strip_prefix("var/") else {
            return Err(bad(
                "the file is one of the game's `var` folder: `var/<name>`",
            ));
        };
        if !LEGACY_FILES.contains(&file) {
            return Err(bad(&format!(
                "the game's old files a mod may read are {}",
                LEGACY_FILES.join(", ")
            )));
        }
        if self.targets.is_empty() || self.targets.len() > MOST_LEGACY_TARGETS {
            return Err(bad(&format!(
                "`targets` lists 1 to {MOST_LEGACY_TARGETS} editor targets"
            )));
        }
        for target in &self.targets {
            crate::programs::editor::registration::check_target(target)
                .map_err(|e| bad(&format!("target `{target}`: {e}")))?;
        }
        Ok(LegacyImport {
            file: file.to_owned(),
            targets: self.targets,
        })
    }
}

/// A program of a mod: a WebAssembly module in the mod and the version of the API it was built for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramDef {
    /// The module's file, as the overlay keys it (lower case, `/`).
    pub file: String,
    pub api: u32,
    /// What the module is started for.
    pub kind: Kind,
    /// The parts of the race its HUD pieces are told of (`rc2k_program::hud::INPUT_*`).
    pub hud_inputs: u32,
}

/// The names `hud_inputs` takes and the part of the race each is.
const HUD_INPUTS: [(&str, u32); 5] = [
    ("damage", rc2k_program::hud::INPUT_DAMAGE),
    ("speed", rc2k_program::hud::INPUT_SPEED),
    ("times", rc2k_program::hud::INPUT_TIMES),
    ("position", rc2k_program::hud::INPUT_POSITION),
    ("course", rc2k_program::hud::INPUT_COURSE),
];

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
    /// The rows the piece has on the HUD page, in the page's order.
    pub options: Vec<HudRow>,
}

/// The longest piece id.
pub const MOST_PIECE_ID_BYTES: usize = 32;

/// The most rows a piece has on the mod's HUD page: its switch, its scale and its two offsets.
pub const HUD_ROWS_PER_PIECE: usize = 4;

/// The most pieces a mod has: the HUD page's rows hold this many.
pub const MOST_HUD_PIECES: usize = crate::options::advanced::ROW_SLOTS / HUD_ROWS_PER_PIECE;

impl RawHudPiece {
    fn checked(self) -> Result<HudPieceDef, String> {
        let bad = |why: &str| format!("mod.toml: hud_pieces: `{}`: {why}", super::clip(&self.id));
        crate::programs::interface::text::check_id("piece id", &self.id, MOST_PIECE_ID_BYTES)
            .map_err(|e| bad(&e.to_string()))?;
        plain(&self.name, "hud_pieces name")?;
        let replaces = match &self.replaces {
            Some(id) => Some(Replaceable::from_id(id).map_err(|why| bad(&why))?),
            None => None,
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
        if !SUPPORTED_VERSIONS.contains(&self.api) {
            return Err(bad(&format!(
                "api {} is not one this game runs (it runs {}..={})",
                self.api,
                SUPPORTED_VERSIONS.start(),
                SUPPORTED_VERSIONS.end()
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
        if kind == Kind::Interface && self.api < 2 {
            return Err(bad("an interface program is built for api 2 or later"));
        }
        let mut hud_inputs = 0;
        for name in &self.hud_inputs {
            let (_, bit) = HUD_INPUTS
                .iter()
                .find(|(known, _)| known == name)
                .ok_or_else(|| {
                    bad(&format!(
                        "`hud_inputs` has `{name}`, which is none of damage, speed, times, position or course"
                    ))
                })?;
            hud_inputs |= bit;
        }
        if hud_inputs != 0 && kind != Kind::Interface {
            return Err(bad("only an interface program has `hud_inputs`"));
        }
        Ok(ProgramDef {
            file,
            api: self.api,
            kind,
            hud_inputs,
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
    /// The old files of the player's the mod reads once.
    #[serde(default)]
    legacy_import: Vec<RawLegacyImport>,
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
    /// The old files of the player's the mod reads once (`LegacyImport`).
    pub legacy_imports: Vec<LegacyImport>,
}

impl Manifest {
    /// The reason the program of version `game` is not what the mod needs, if so.
    pub fn game_problem(&self, game: Version) -> Option<String> {
        let need = self.game?;
        (!need.met_by(game))
            .then(|| format!("the mod needs the game {need}, this is the game {game}"))
    }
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
        let mut settings =
            setting_def::defs_of(raw.settings).map_err(|e| format!("mod.toml: {e}"))?;
        let variants = setting_def::variants_of(raw.files_if, &settings)
            .map_err(|e| format!("mod.toml: {e}"))?;
        setting_def::mark_unused_as_play(&mut settings, &variants);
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
            programs.push(program);
        }
        if raw.legacy_import.len() > MOST_LEGACY_IMPORTS {
            return Err(format!(
                "mod.toml: legacy_import: at most {MOST_LEGACY_IMPORTS} files"
            ));
        }
        let mut legacy_imports: Vec<LegacyImport> = Vec::new();
        for import in raw.legacy_import {
            let import = import.checked()?;
            if legacy_imports.iter().any(|i| i.file == import.file) {
                return Err(format!(
                    "mod.toml: legacy_import: `var/{}` is listed twice",
                    import.file
                ));
            }
            legacy_imports.push(import);
        }
        if !legacy_imports.is_empty() && !programs.iter().any(|p| p.kind == Kind::Interface) {
            return Err("mod.toml: legacy_import: the file is read by an interface program, which the mod has none of".to_owned());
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
            legacy_imports,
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
    fn a_legacy_import_names_a_file_of_var_and_its_targets() {
        let ui = "[[programs]]\nfile = \"a.wasm\"\napi = 2\nkind = \"interface\"\n";
        let import = |from: &str, targets: &str| {
            format!("{GOOD}{ui}[[legacy_import]]\nfrom = \"{from}\"\ntargets = {targets}\n")
        };
        let m = Manifest::parse(&import(
            "var/rc2k_joins.toml",
            "[\"wales_fwd\", \"manx_back\"]",
        ))
        .unwrap();
        assert_eq!(
            m.legacy_imports,
            [LegacyImport {
                file: "rc2k_joins.toml".into(),
                targets: vec!["wales_fwd".into(), "manx_back".into()]
            }]
        );
        for bad in [
            import("rc2k_joins.toml", "[\"a\"]"),
            import("var/../x.toml", "[\"a\"]"),
            import("var/sub/x.toml", "[\"a\"]"),
            import("var/.hidden.toml", "[\"a\"]"),
            import("var/x.exe", "[\"a\"]"),
            import("var/X.toml", "[\"a\"]"),
            // The player's own files are not the game's old files.
            import("var/rc2k.toml", "[\"a\"]"),
            import("var/rc2k_mods.toml", "[\"a\"]"),
            import("var/rc2k_joins.toml", "[]"),
            import("var/rc2k_joins.toml", "[\"../a\"]"),
        ] {
            assert!(Manifest::parse(&bad).is_err(), "{bad}");
        }
        // Read by an interface program.
        let no_program =
            format!("{GOOD}[[legacy_import]]\nfrom = \"var/rc2k_joins.toml\"\ntargets = [\"a\"]\n");
        assert!(Manifest::parse(&no_program).is_err());
        assert!(Manifest::parse(GOOD).unwrap().legacy_imports.is_empty());
    }

    #[test]
    fn programs_are_a_file_and_an_api() {
        let m = Manifest::parse(&format!(
            "{GOOD}[[programs]]\nfile = \"Programs/Build.wasm\"\napi = 1\n\
             [[programs]]\nfile = \"programs/other.wasm\"\napi = 1\n"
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
        assert!(m.programs.iter().all(|p| p.kind == Kind::CourseBuilder));
    }

    #[test]
    fn a_program_has_a_kind_and_one_file_may_serve_both() {
        let m = Manifest::parse(&format!(
            "{GOOD}[[programs]]\nfile = \"programs/ui.wasm\"\napi = 2\nkind = \"interface\"\n\
             [[programs]]\nfile = \"programs/ui.wasm\"\napi = 2\nkind = \"course_builder\"\n"
        ))
        .unwrap();
        let kinds: Vec<_> = m.programs.iter().map(|p| p.kind).collect();
        assert_eq!(kinds, [Kind::Interface, Kind::CourseBuilder]);
        let twice = format!(
            "{GOOD}[[programs]]\nfile = \"a.wasm\"\napi = 2\nkind = \"interface\"\n\
             [[programs]]\nfile = \"A.wasm\"\napi = 2\nkind = \"interface\"\n"
        );
        assert!(Manifest::parse(&twice).unwrap_err().contains("twice"));
        let two = format!(
            "{GOOD}[[programs]]\nfile = \"a.wasm\"\napi = 2\nkind = \"interface\"\n\
             [[programs]]\nfile = \"b.wasm\"\napi = 2\nkind = \"interface\"\n"
        );
        assert!(Manifest::parse(&two).unwrap_err().contains("one interface"));
    }

    #[test]
    fn a_program_that_is_not_one_this_game_runs_is_refused_with_its_file() {
        let program = |lines: &str| format!("{GOOD}[[programs]]\n{lines}\n");
        for (lines, word) in [
            ("file = \"p.wasm\"\napi = 3", "api 3"),
            ("file = \"p.wasm\"\napi = 0", "api 0"),
            ("file = \"p.wasm\"", "api"),
            ("api = 1", "file"),
            ("file = \"p.bin\"\napi = 1", "p.bin"),
            ("file = \"../p.wasm\"\napi = 1", "../p.wasm"),
            ("file = \"/p.wasm\"\napi = 1", "/p.wasm"),
            ("file = \"var/p.wasm\"\napi = 1", "var/p.wasm"),
            ("file = \"p.wasm\"\napi = 1\nkind = \"x\"", "kind"),
            ("file = \"p.wasm\"\napi = 1\nkind = \"interface\"", "api 2"),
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
        let m = Manifest::parse(&format!("{GOOD}game = \">= 2.0\"")).unwrap();
        let why = m.game_problem(version("1.9.9")).unwrap();
        assert!(why.contains(">= 2.0.0") && why.contains("1.9.9"), "{why}");
        assert_eq!(m.game_problem(version("2.0.0")), None);
        assert_eq!(
            Manifest::parse(GOOD)
                .unwrap()
                .game_problem(version("0.0.1")),
            None
        );
    }

    const UI: &str = "[[programs]]\nfile = \"ui.wasm\"\napi = 2\nkind = \"interface\"\n";

    #[test]
    fn hud_pieces_and_inputs_are_read_and_checked() {
        let m = Manifest::parse(&format!(
            "{GOOD}[[programs]]\nfile = \"ui.wasm\"\napi = 2\nkind = \"interface\"\n\
             hud_inputs = [\"damage\", \"speed\"]\n\
             [[hud_pieces]]\nid = \"damage\"\nname = \"Damage\"\nper_player = true\n\
             [[hud_pieces]]\nid = \"clock\"\nname = \"Clock\"\ndefault_on = false\n"
        ))
        .unwrap();
        assert_eq!(
            m.programs[0].hud_inputs,
            rc2k_program::hud::INPUT_DAMAGE | rc2k_program::hud::INPUT_SPEED
        );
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
            // An input that is none.
            "[[programs]]\nfile = \"ui.wasm\"\napi = 2\nkind = \"interface\"\nhud_inputs = [\"fuel\"]\n"
                .to_owned(),
            // Inputs of a course builder.
            "[[programs]]\nfile = \"b.wasm\"\napi = 1\nhud_inputs = [\"damage\"]\n".to_owned(),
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
    }
}
