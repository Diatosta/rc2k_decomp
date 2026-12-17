//! Making a new mod: the one rule that says which files a new mod folder holds, for every way of
//! making one (the program's `--new-mod`, the Mods page's "new mod" row and the stage editor).
//!
//! A mod is made of text files written from the templates of the repository's `templates/`
//! folder. A data mod is its folder alone: the manifest, the notes (`README.md`) and the mark that
//! says the mod was made on this machine (`OWN_MARK`). A program mod has the same folder, with the
//! program and a piece of HUD listed in its manifest, and a Rust project in a folder of its own
//! (beside the mods folder unless another place is chosen) that builds the program into it.
//!
//! Nothing is written here: the files come back as data, and the program writes them.

use super::id::ModId;
use super::manifest::Manifest;

/// The file in a mod's folder that says the mod was made on this machine. Its name begins with a
/// dot, so it is litter to everything that reads, packs, copies or sends a mod
/// (`assess::is_clutter`): it never leaves the machine and never refuses a mod.
pub const OWN_MARK: &str = ".rc2k-own";

/// What the mark holds, for whoever opens it.
const OWN_MARK_TEXT: &str = "This mod was made on this machine (by the game's new-mod command or page, or by its stage\n\
     editor). The game does not read this file as a file of the mod, and never packs, copies or\n\
     sends it.\n";

/// The folder, beside the mods folder, the projects of program mods are made in.
pub const SOURCES_FOLDER: &str = "mod_sources";

/// The file of a project that holds the path of this machine's mods folder, in one line: what
/// the project's build script copies the program into.
pub const MODS_FOLDER_FILE: &str = "rc2k_mods_folder.txt";

/// The variable that names the mods folder instead of `MODS_FOLDER_FILE`, when it is set.
pub const MODS_FOLDER_VARIABLE: &str = "RC2K_MOD_DIR";

/// The author of a mod made with none given.
pub const DEFAULT_AUTHOR: &str = "Unknown";

/// The description of a mod made with none given: a line for its author to replace.
pub const DEFAULT_DESCRIPTION: &str = "A new mod.";

/// The author line of the mods the stage editor made before the mark was written: such a mod is
/// taken as made on this machine too.
const OLD_EDITOR_AUTHOR: &str = "the stage editor";

/// The piece of HUD a new program mod's program draws.
pub const FIRST_PIECE: &str = "speed_line";

/// The API version a new program is written for.
const PROGRAM_API: u32 = rc2k_program::api::API_VERSION;

/// What is asked for: the id, and what the manifest says of the mod (none: the default).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Request<'a> {
    pub id: &'a str,
    pub name: Option<&'a str>,
    pub author: Option<&'a str>,
    pub description: Option<&'a str>,
    /// Whether the mod has a program (and so a project).
    pub program: bool,
}

/// A mod to make, checked: the game accepts its manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewMod {
    pub id: ModId,
    pub name: String,
    pub author: String,
    pub description: String,
    pub program: bool,
}

/// One file to write: its path from the folder it goes into (`/` between its parts) and its bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub path: String,
    pub bytes: Vec<u8>,
    /// Whether it is a script to be run (its mode says so where files have one).
    pub executable: bool,
}

/// The data mod's templates.
mod data {
    pub const MANIFEST: &str = include_str!("../../../templates/data_mod/mod.toml");
    pub const NOTES: &str = include_str!("../../../templates/data_mod/README.md");
}

/// The program mod's templates: its folder's and its project's.
mod program {
    pub const MANIFEST: &str = include_str!("../../../templates/program_mod/mod/mod.toml");
    pub const NOTES: &str = include_str!("../../../templates/program_mod/mod/README.md");
    /// The project's files, each with whether it is a script to be run.
    pub const PROJECT: &[(&str, &str, bool)] = &[
        (
            "Cargo.toml",
            include_str!("../../../templates/program_mod/project/Cargo.toml"),
            false,
        ),
        (
            ".cargo/config.toml",
            include_str!("../../../templates/program_mod/project/.cargo/config.toml"),
            false,
        ),
        (
            "rust-toolchain.toml",
            include_str!("../../../templates/program_mod/project/rust-toolchain.toml"),
            false,
        ),
        (
            ".gitignore",
            include_str!("../../../templates/program_mod/project/.gitignore"),
            false,
        ),
        (
            "README.md",
            include_str!("../../../templates/program_mod/project/README.md"),
            false,
        ),
        (
            "build.sh",
            include_str!("../../../templates/program_mod/project/build.sh"),
            true,
        ),
        (
            "build.cmd",
            include_str!("../../../templates/program_mod/project/build.cmd"),
            false,
        ),
        (
            "src/lib.rs",
            include_str!("../../../templates/program_mod/project/src/lib.rs"),
            false,
        ),
    ];
}

/// `text` as the inside of a TOML basic string.
fn toml_escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            c => out.push(c),
        }
    }
    out
}

/// `text` with one kind of line end: the Windows one for a Windows script (`windows`), the plain
/// one for every other file, whatever the template's own was when the game was built.
fn with_line_ends(text: &str, windows: bool) -> String {
    let plain = text.replace("\r\n", "\n");
    if windows {
        plain.replace('\n', "\r\n")
    } else {
        plain
    }
}

/// Whether a file of this name is a Windows script.
fn is_windows_script(path: &str) -> bool {
    path.ends_with(".cmd")
}

impl NewMod {
    /// The mod `request` asks for. Refused, in words: an id that is not one, or a name, author or
    /// description the manifest's rules do not take.
    pub fn checked(request: &Request<'_>) -> Result<NewMod, String> {
        let id = ModId::new(request.id)
            .map_err(|e| format!("`{}` cannot be a mod's id: {e}", super::clip(request.id)))?;
        let given = |text: Option<&str>, default: &str| {
            text.map(str::trim)
                .filter(|text| !text.is_empty())
                .unwrap_or(default)
                .to_owned()
        };
        let new = NewMod {
            name: given(request.name, id.as_str()),
            author: given(request.author, DEFAULT_AUTHOR),
            description: given(request.description, DEFAULT_DESCRIPTION),
            program: request.program,
            id,
        };
        for (text, field) in [
            (&new.name, "name"),
            (&new.author, "author"),
            (&new.description, "description"),
        ] {
            super::manifest::plain(text, field)?;
        }
        // The manifest the mod gets is one the game reads, or the mod is not made.
        Manifest::parse(&new.manifest_text())
            .map_err(|why| why.trim_start_matches("mod.toml: ").to_owned())?;
        Ok(new)
    }

    /// The name of the program's crate and of its built file: the id as Rust takes a name (no `-`,
    /// a letter first).
    pub fn program_name(&self) -> String {
        let name = self.id.as_str().replace('-', "_");
        if name.starts_with(|c: char| c.is_ascii_alphabetic()) {
            name
        } else {
            format!("mod_{name}")
        }
    }

    /// The program's file in the mod, when the mod has a program.
    pub fn program_file(&self) -> Option<String> {
        self.program
            .then(|| format!("programs/{}.wasm", self.program_name()))
    }

    /// `template` with its `{{names}}` filled in. `in_toml`: the mod's texts are put in as the
    /// inside of TOML strings.
    fn filled(&self, template: &str, in_toml: bool) -> String {
        let text = |value: &str| {
            if in_toml {
                toml_escaped(value)
            } else {
                value.to_owned()
            }
        };
        template
            .replace("{{id}}", self.id.as_str())
            .replace("{{program}}", &self.program_name())
            .replace("{{api}}", &PROGRAM_API.to_string())
            .replace("{{crate_version}}", rc2k_program::CRATE_VERSION)
            .replace("{{name}}", &text(&self.name))
            .replace("{{title}}", &self.name)
            .replace("{{author}}", &text(&self.author))
            .replace("{{description}}", &text(&self.description))
    }

    /// The text of the mod's `mod.toml`.
    pub fn manifest_text(&self) -> String {
        let template = if self.program {
            program::MANIFEST
        } else {
            data::MANIFEST
        };
        with_line_ends(&self.filled(template, true), false)
    }

    /// The files of the mod's folder: the manifest, the notes and the mark.
    pub fn mod_files(&self) -> Vec<File> {
        let notes = if self.program {
            program::NOTES
        } else {
            data::NOTES
        };
        let file = |path: &str, text: String| File {
            path: path.to_owned(),
            bytes: text.into_bytes(),
            executable: false,
        };
        vec![
            file("mod.toml", self.manifest_text()),
            file(
                "README.md",
                with_line_ends(&self.filled(notes, false), false),
            ),
            file(OWN_MARK, OWN_MARK_TEXT.to_owned()),
        ]
    }

    /// The files of the program's project (none for a data mod). `mods_folder` is the path of
    /// this machine's mods folder, which the project's build script copies the program into.
    pub fn project_files(&self, mods_folder: &str) -> Vec<File> {
        if !self.program {
            return Vec::new();
        }
        let mut files: Vec<File> = program::PROJECT
            .iter()
            .map(|&(path, template, executable)| File {
                path: path.to_owned(),
                bytes: with_line_ends(
                    &self.filled(template, path.ends_with(".toml")),
                    is_windows_script(path),
                )
                .into_bytes(),
                executable,
            })
            .collect();
        files.push(File {
            path: MODS_FOLDER_FILE.to_owned(),
            bytes: format!("{mods_folder}\n").into_bytes(),
            executable: false,
        });
        files
    }

    /// What the maker is told when the mod is made: where it is and what to do next.
    /// `mod_folder` and `project_folder` are the folders as the maker's system writes them.
    pub fn made_text(&self, mod_folder: &str, project_folder: Option<&str>) -> String {
        let id = &self.id;
        let mut text = format!("Made the mod {id} in {mod_folder}\n");
        match project_folder {
            Some(project) => {
                text.push_str(&format!(
                    "Made its program's project in {project}\n\n\
                     Next:\n\
                     1. Install Rust with rustup (https://rustup.rs) if it is not there.\n\
                     2. In the project's folder run build.cmd (Windows) or ./build.sh: it builds the\n   \
                        program, copies it into the mod and checks the mod.\n\
                     3. Start the game and switch the mod on at options, mods.\n\
                     The project's README.md explains each file. The project may be moved anywhere.\n"
                ));
            }
            None => text.push_str(
                "\nNext:\n\
                 1. Put the mod's files into that folder (its README.md lists what a mod can hold).\n\
                 2. Start the game and switch the mod on at options, mods.\n",
            ),
        }
        text
    }
}

/// Whether a mod was made on this machine: its folder has the mark (`has_mark`), or its manifest
/// (`manifest_text`) has the author line of a stage editor mod with no mark.
pub fn is_own(has_mark: bool, manifest_text: &str) -> bool {
    has_mark || Manifest::parse(manifest_text).is_ok_and(|m| m.author == OLD_EDITOR_AUTHOR)
}

/// Which of the two folders a new mod writes could not be written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The mod's folder, in the game's mods folder.
    Mod,
    /// The program's project folder.
    Project,
}

/// Why a new mod cannot be made where a mod of its id is already: nothing is ever written over.
pub fn exists_text(place: Place, folder: &str) -> String {
    match place {
        Place::Mod => format!(
            "{folder} is there already: a new mod is never written over another. Choose another id, or remove that mod first."
        ),
        Place::Project => format!(
            "the project folder {folder} is there already: nothing is written over it. Choose another id, remove it, or name another folder with --project-dir."
        ),
    }
}

/// Why a new mod cannot be made when `folder` cannot be written (`error` is the system's reason;
/// `denied`: the system refused the right to write there), with what to do about it.
pub fn cannot_write_text(place: Place, folder: &str, error: &str, denied: bool) -> String {
    let what = match place {
        Place::Mod => "the mod's folder",
        Place::Project => "the project's folder",
    };
    let mut text = format!("{what} {folder} cannot be written: {error}.");
    if denied {
        text.push_str(match place {
            Place::Mod => {
                " The game is in a folder this account may not write to (such as C:\\Program Files): move or install the game into a folder of your own, where it can keep its mods."
            }
            Place::Project => {
                " This account may not write there (the game may be in a folder such as C:\\Program Files): name a folder of your own with --project-dir <folder>."
            }
        });
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::assess::{is_clutter, is_notes};

    fn data(id: &str) -> NewMod {
        NewMod::checked(&Request {
            id,
            ..Request::default()
        })
        .unwrap()
    }

    fn with_program(id: &str) -> NewMod {
        NewMod::checked(&Request {
            id,
            name: Some("Night \"Stages\""),
            author: Some("A. Driver"),
            description: None,
            program: true,
        })
        .unwrap()
    }

    fn text_of<'a>(files: &'a [File], path: &str) -> &'a str {
        let file = files
            .iter()
            .find(|f| f.path == path)
            .unwrap_or_else(|| panic!("no {path}"));
        std::str::from_utf8(&file.bytes).unwrap()
    }

    #[test]
    fn a_data_mod_is_its_manifest_its_notes_and_the_mark() {
        let new = data("my-mod");
        let files = new.mod_files();
        let paths: Vec<&str> = files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["mod.toml", "README.md", OWN_MARK]);
        assert!(new.project_files("/game/mods").is_empty());
        assert_eq!(new.program_file(), None);
        let manifest = Manifest::parse(text_of(&files, "mod.toml")).unwrap();
        assert_eq!(manifest.id.as_str(), "my-mod");
        // With nothing given: the id as the name, and the defaults.
        assert_eq!(manifest.name, "my-mod");
        assert_eq!(manifest.author, DEFAULT_AUTHOR);
        assert_eq!(manifest.description, DEFAULT_DESCRIPTION);
        assert_eq!(manifest.version.to_string(), "0.1.0");
        assert!(manifest.programs.is_empty());
        assert!(text_of(&files, "README.md").contains("mods/my-mod/"));
    }

    #[test]
    fn the_scan_sees_only_the_manifest_of_a_new_mod() {
        // The notes and the mark are not files of the mod: the new mod holds none.
        for file in data("my-mod").mod_files() {
            assert!(
                file.path == "mod.toml" || is_notes(&file.path) || is_clutter(&file.path),
                "{}",
                file.path
            );
        }
        assert!(is_clutter(OWN_MARK));
    }

    #[test]
    fn a_program_mod_lists_its_program_and_has_a_project() {
        let new = with_program("night-hud");
        assert_eq!(new.program_name(), "night_hud");
        assert_eq!(
            new.program_file().as_deref(),
            Some("programs/night_hud.wasm")
        );
        let files = new.mod_files();
        let manifest = Manifest::parse(text_of(&files, "mod.toml")).unwrap();
        // The quotes of the name went through the TOML.
        assert_eq!(manifest.name, "Night \"Stages\"");
        assert_eq!(manifest.author, "A. Driver");
        assert_eq!(manifest.programs.len(), 1);
        assert_eq!(manifest.programs[0].file, "programs/night_hud.wasm");
        assert_eq!(manifest.programs[0].api, PROGRAM_API);
        assert_eq!(
            manifest.programs[0].kind,
            rc2k_program::kind::Kind::Interface
        );
        assert_eq!(manifest.hud_pieces.len(), 1);
        assert_eq!(manifest.hud_pieces[0].id, FIRST_PIECE);

        let project = new.project_files("/home/a b/game/mods");
        let paths: Vec<&str> = project.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "Cargo.toml",
                ".cargo/config.toml",
                "rust-toolchain.toml",
                ".gitignore",
                "README.md",
                "build.sh",
                "build.cmd",
                "src/lib.rs",
                MODS_FOLDER_FILE,
            ]
        );
        // Nothing is left to fill in.
        for file in files.iter().chain(&project) {
            let text = std::str::from_utf8(&file.bytes).unwrap();
            assert!(!text.contains("{{"), "{}", file.path);
        }
        assert_eq!(text_of(&project, MODS_FOLDER_FILE), "/home/a b/game/mods\n");
        // The program registers the piece the manifest lists.
        assert!(text_of(&project, "src/lib.rs").contains(&format!("\"{FIRST_PIECE}\"")));
    }

    #[test]
    fn the_project_names_the_crate_by_its_version_and_nothing_else() {
        let project = with_program("night").project_files("/g/mods");
        let cargo: toml::Table = toml::from_str(text_of(&project, "Cargo.toml")).unwrap();
        assert_eq!(cargo["package"]["name"].as_str(), Some("night"));
        // No build script and no dependency but the API crate: nothing needs this machine's
        // linker.
        assert!(cargo["package"].get("build").is_none());
        assert!(cargo.get("build-dependencies").is_none());
        let dependencies = cargo["dependencies"].as_table().unwrap();
        assert_eq!(dependencies.len(), 1);
        // The crate by its version alone: no path, and no feature to remember.
        assert_eq!(
            dependencies["rc2k_program"].as_str(),
            Some(rc2k_program::CRATE_VERSION)
        );
        assert_eq!(cargo["lib"]["crate-type"][0].as_str(), Some("cdylib"));
        assert!(!project.iter().any(|f| f.path == "build.rs"));

        let config: toml::Table = toml::from_str(text_of(&project, ".cargo/config.toml")).unwrap();
        assert_eq!(
            config["build"]["target"].as_str(),
            Some("wasm32-unknown-unknown")
        );
    }

    #[test]
    fn the_project_builds_with_the_games_own_rust() {
        let game: toml::Table =
            toml::from_str(include_str!("../../../rust-toolchain.toml")).unwrap();
        let project = with_program("night").project_files("/g/mods");
        let ours: toml::Table = toml::from_str(text_of(&project, "rust-toolchain.toml")).unwrap();
        assert_eq!(ours["toolchain"]["channel"], game["toolchain"]["channel"]);
        assert_eq!(
            ours["toolchain"]["targets"][0].as_str(),
            Some("wasm32-unknown-unknown")
        );
    }

    #[test]
    fn the_scripts_have_their_systems_line_ends_and_quote_their_paths() {
        let project = with_program("night").project_files("/g/mods");
        let cmd = text_of(&project, "build.cmd");
        assert!(cmd.contains("\r\n"));
        assert!(!cmd.replace("\r\n", "").contains(['\r', '\n']));
        // Every use of a path of the machine is inside quotes.
        for line in cmd.lines().filter(|l| !l.starts_with("rem ")) {
            for name in ["%MODS%", "%GAME_DIR%", "%TARGET_DIR%"] {
                for (at, _) in line.match_indices(name) {
                    let quotes = line[..at].matches('"').count();
                    assert_eq!(quotes % 2, 1, "{name} outside quotes in: {line}");
                }
            }
        }
        let sh = project.iter().find(|f| f.path == "build.sh").unwrap();
        assert!(sh.executable);
        let sh = std::str::from_utf8(&sh.bytes).unwrap();
        assert!(sh.starts_with("#!/bin/sh\n"));
        assert!(!sh.contains('\r'));
        // Both read the machine's file and let the variable win, and both ask the game to check.
        for script in [cmd, sh] {
            assert!(script.contains(MODS_FOLDER_FILE));
            assert!(script.contains(MODS_FOLDER_VARIABLE));
            assert!(script.contains("--check-mod night"));
            assert!(script.contains("programs"));
            assert!(script.contains("night.wasm"));
        }
        // The machine's file is not for git.
        assert!(text_of(&project, ".gitignore").contains(MODS_FOLDER_FILE));
    }

    #[test]
    fn an_id_that_is_no_rust_name_gets_one() {
        assert_eq!(data("4x4-pack").program_name(), "mod_4x4_pack");
        assert_eq!(data("_x").program_name(), "mod__x");
        assert_eq!(data("wales").program_name(), "wales");
    }

    #[test]
    fn what_the_game_would_refuse_is_refused_before_anything_is_made() {
        let refused = |request: Request<'_>| NewMod::checked(&request).unwrap_err();
        let why = refused(Request {
            id: "My Mod",
            ..Request::default()
        });
        assert!(why.contains("`My Mod` cannot be a mod's id"), "{why}");
        let why = refused(Request {
            id: "",
            ..Request::default()
        });
        assert!(why.contains("empty"), "{why}");
        let long = "x".repeat(crate::mods::manifest::MOST_TEXT_LEN + 1);
        let why = refused(Request {
            id: "ok",
            name: Some(&long),
            ..Request::default()
        });
        assert!(why.contains("`name` is longer"), "{why}");
        let why = refused(Request {
            id: "ok",
            author: Some("a\u{7}b"),
            ..Request::default()
        });
        assert!(why.contains("`author` holds a control character"), "{why}");
        // A blank text is the default, not a refusal.
        let new = NewMod::checked(&Request {
            id: "ok",
            name: Some("  "),
            ..Request::default()
        })
        .unwrap();
        assert_eq!(new.name, "ok");
    }

    #[test]
    fn a_backslash_in_a_text_stays_one() {
        let new = NewMod::checked(&Request {
            id: "ok",
            name: Some("C:\\mods \"x\""),
            ..Request::default()
        })
        .unwrap();
        let manifest = Manifest::parse(&new.manifest_text()).unwrap();
        assert_eq!(manifest.name, "C:\\mods \"x\"");
    }

    #[test]
    fn a_mod_is_the_makers_own_by_the_mark_or_the_old_author_line() {
        let new = data("my-edits");
        // A new mod's manifest does not say whose it is: the mark does.
        assert!(!is_own(false, &new.manifest_text()));
        assert!(is_own(true, &new.manifest_text()));
        assert!(is_own(true, "not a manifest"));
        let old = "id = \"e\"\nname = \"e\"\nversion = \"0.1.0\"\nauthor = \"the stage editor\"\n";
        assert!(is_own(false, old));
        let other = "id = \"e\"\nname = \"e\"\nversion = \"0.1.0\"\nauthor = \"someone\"\n";
        assert!(!is_own(false, other));
        assert!(!is_own(false, "not a manifest"));
    }

    #[test]
    fn the_maker_is_told_what_was_made_and_what_comes_next() {
        let text = data("my-mod").made_text("/game/mods/my-mod", None);
        assert!(text.starts_with("Made the mod my-mod in /game/mods/my-mod\n"));
        assert!(text.contains("options, mods"));
        assert!(!text.contains("rustup"));
        let text = with_program("night").made_text("/g/mods/night", Some("/g/mod_sources/night"));
        assert!(text.contains("Made its program's project in /g/mod_sources/night\n"));
        assert!(text.contains("rustup"));
        assert!(text.contains("build.cmd"));
        assert!(text.contains("./build.sh"));
    }

    #[test]
    fn a_folder_that_cannot_be_written_says_what_to_do() {
        let text = cannot_write_text(
            Place::Mod,
            "C:\\Program Files\\Rally\\mods\\x",
            "Access is denied",
            true,
        );
        assert!(
            text.contains("C:\\Program Files\\Rally\\mods\\x cannot be written: Access is denied.")
        );
        assert!(text.contains("install the game into a folder of your own"));
        let text = cannot_write_text(Place::Project, "/g/mod_sources/x", "denied", true);
        assert!(text.contains("--project-dir"));
        // Any other failure is told as it is, with no advice that would not help.
        let text = cannot_write_text(
            Place::Project,
            "/g/mod_sources/x",
            "the disk is full",
            false,
        );
        assert_eq!(
            text,
            "the project's folder /g/mod_sources/x cannot be written: the disk is full."
        );
        assert!(exists_text(Place::Mod, "mods/x").contains("never written over"));
        assert!(exists_text(Place::Project, "p").contains("--project-dir"));
    }
}
