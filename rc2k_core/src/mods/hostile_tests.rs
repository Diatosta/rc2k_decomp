//! Hostile text against every parser of a mod's text files (and of the editor's own that a mod's
//! data reaches): text made to overflow the stack, to take the machine's memory or time, or to put
//! its own words into what the player is shown. Each parser gives a value or a reason; a reason is
//! short and holds no control character.

use super::MOST_MANIFEST_BYTES;
use super::added::Added;
use super::id::ModId;
use super::manifest::Manifest;
use super::rally::Rally;
use super::rally_records::RecordsFile;
use super::sections::SectionsDef;
use super::stage::StageDef;
use crate::race::car_def::{CarFile, CarPatch, NewCar};
use crate::stage_edit::edits::EditList;
use crate::stage_edit::lines_file;
use crate::stage_edit::references::References;
use crate::stage_edit::texture_sets::TextureSets;
use crate::stage_edit::wall_preset::PresetFile;

/// The longest reason a parser gives: a line or two of words, with a clipped quote of the file.
const MOST_REASON_BYTES: usize = 1024;

/// A parser by its name: the reason it refuses a text with, if it does.
type Parser = (&'static str, fn(&str) -> Option<String>);

/// Every parser of text a mod brings, or that the editor keeps beside a mod's.
fn parsers() -> Vec<Parser> {
    fn id() -> ModId {
        ModId::new("hostile").unwrap()
    }
    vec![
        ("mod.toml", |t| Manifest::parse(t).err()),
        ("a rally", |t| Rally::parse(&id(), "r", t).err()),
        ("a stage", |t| StageDef::parse(&id(), "s", t).err()),
        ("a stage's sections", |t| SectionsDef::parse("s", t).err()),
        ("assets.toml", |t| {
            Added::parse(&id(), t, &["models/a.ro3", "pictures/a.pcx"]).err()
        }),
        ("a rally's records", |t| RecordsFile::parse(t).err()),
        ("a car's changes", |t| CarPatch::parse("01", t).err()),
        ("a car's file", |t| CarFile::parse("01", t).err()),
        ("a new car", |t| NewCar::parse("fast", t).err()),
        ("a mod's saved settings", |t| {
            super::setting_values::Saved::parse(t).err()
        }),
        ("the saved HUD options", |t| {
            crate::programs::hud::options::Saved::parse(t).err()
        }),
        ("an edit list", |t| EditList::parse(t).err().map(|e| e.0)),
        ("reference pictures", |t| {
            References::parse(t).err().map(|e| e.0)
        }),
        ("a lines file", |t| {
            lines_file::read(t, &Default::default()).err().map(|e| e.0)
        }),
        ("wall presets", |t| PresetFile::parse(t).err().map(|e| e.0)),
        ("road presets", |t| {
            crate::stage_edit::road_preset::RoadPresetFile::parse(t)
                .err()
                .map(|e| e.0)
        }),
        ("a mod's presets", |t| {
            crate::stage_edit::mod_presets::ModPresets::parse(t)
                .err()
                .map(|e| e.0)
        }),
        ("texture sets", |t| TextureSets::parse(t).err().map(|e| e.0)),
    ]
}

/// Texts no author writes by accident, each at most `MOST_MANIFEST_BYTES` (what the smallest
/// parser's limit lets through to the TOML reader).
fn hostile_texts() -> Vec<(&'static str, String)> {
    let most = MOST_MANIFEST_BYTES;
    let deep = most / 2 - 8;
    vec![
        (
            "arrays nested as deep as the file is long",
            format!("x = {}{}", "[".repeat(deep), "]".repeat(deep)),
        ),
        (
            "arrays opened and never closed",
            format!("x = {}", "[".repeat(most - 4)),
        ),
        (
            "inline tables nested deep",
            format!("x = {}1{}", "{a = ".repeat(most / 8), "}".repeat(most / 8)),
        ),
        (
            "a key of very many parts",
            format!("{}a = 1", "a.".repeat(most / 2 - 8)),
        ),
        (
            "a table of very many parts",
            format!("[{}a]", "a.".repeat(most / 2 - 8)),
        ),
        ("very many tables", "[[x]]\n".repeat(most / 6)),
        (
            "very many keys",
            (0..most / 12).map(|n| format!("k{n} = 1\n")).collect(),
        ),
        (
            "one very long line of text",
            format!("id = \"{}\"", "A".repeat(most - 16)),
        ),
        (
            "a very long line that is not TOML",
            format!("{} \u{1b}[31m ??", "B".repeat(most - 16)),
        ),
        (
            "control characters in a key and a value",
            "\"a\\u001b[2J\\nb\" = \"x\\u0000\\r\\ny\\u0007\"\n".to_owned(),
        ),
        (
            "numbers past any range",
            "format = 99999999999999999999999999999999\nx = 1e999\ny = -9223372036854775808\n\
             z = nan\nw = -inf\nv = 0x7FFFFFFFFFFFFFFF\n"
                .to_owned(),
        ),
        (
            "a string never closed",
            format!("x = \"\"\"{}", "\\\n".repeat(most / 4)),
        ),
        ("no text at all", String::new()),
        ("a byte order mark and nothing", "\u{feff}".to_owned()),
    ]
}

/// Whether a reason is one the player can be shown: short, and no control character of the
/// file's in it.
fn is_plain(reason: &str) -> bool {
    reason.len() <= MOST_REASON_BYTES && !reason.chars().any(char::is_control)
}

#[test]
fn every_parser_of_a_mods_text_refuses_hostile_text_in_few_plain_words() {
    // On a stack as small as a Windows program's first thread has: text nested deep must not be
    // read by a function calling itself as deep.
    let run = std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(|| {
            for (what, text) in hostile_texts() {
                assert!(text.len() <= MOST_MANIFEST_BYTES, "{what}");
                for (parser, parse) in parsers() {
                    let started = std::time::Instant::now();
                    if let Some(reason) = parse(&text) {
                        assert!(
                            is_plain(&reason),
                            "{parser}, {what}: {} bytes: {:?}",
                            reason.len(),
                            reason.chars().take(300).collect::<String>()
                        );
                    }
                    assert!(
                        started.elapsed() < std::time::Duration::from_secs(20),
                        "{parser}, {what}: {:?}",
                        started.elapsed()
                    );
                }
            }
        })
        .unwrap();
    run.join().unwrap();
}

/// A manifest with these lines after the four every mod has.
fn manifest_with(more: &str) -> String {
    format!("id = \"m\"\nname = \"N\"\nversion = \"1.0.0\"\nauthor = \"A\"\n{more}")
}

#[test]
fn a_manifest_with_extreme_values_is_refused_with_its_reason() {
    assert!(Manifest::parse(&manifest_with("")).is_ok());
    let many = |line: &str, count: usize| line.repeat(count);
    let long = "x".repeat(5000);
    for more in [
        // Versions that are no three small numbers.
        "game = \"99999999999999999999.0.0\"".to_owned(),
        "game = \"1.0.0.0.0.0.0.0\"".to_owned(),
        "game = \"-1.0.0\"".to_owned(),
        // Lists far past what a mod has.
        format!("depends = [{}]", many("\"a\", ", 5000)),
        many("[[programs]]\nfile = \"programs/a.wasm\"\napi = 1\n", 2000),
        many("[[files_if]]\n", 5000),
        many("[[hud_pieces]]\nid = \"a\"\nname = \"A\"\n", 2000),
        many(
            "[[legacy_import]]\nfrom = \"var/rc2k_joins.toml\"\ntargets = [\"a\"]\n",
            50,
        ),
        // A program that is no file of the mod's, an API no game has.
        "[[programs]]\nfile = \"../../other/programs/a.wasm\"\napi = 1\n".to_owned(),
        "[[programs]]\nfile = \"C:\\\\Windows\\\\a.wasm\"\napi = 1\n".to_owned(),
        "[[programs]]\nfile = \"programs/a.wasm\"\napi = 4294967295\n".to_owned(),
        "[[programs]]\nfile = \"programs/a.wasm\"\napi = 99999999999\n".to_owned(),
        // The player's own files, by any spelling.
        "[[legacy_import]]\nfrom = \"var/rc2k.toml\"\ntargets = [\"a\"]\n".to_owned(),
        "[[legacy_import]]\nfrom = \"var/../var/rc2k_joins.toml\"\ntargets = [\"a\"]\n".to_owned(),
        "[[legacy_import]]\nfrom = \"VAR/RC2K_JOINS.TOML\"\ntargets = [\"a\"]\n".to_owned(),
        "[[legacy_import]]\nfrom = \"/etc/passwd\"\ntargets = [\"a\"]\n".to_owned(),
        "[[legacy_import]]\nfrom = \"var/rc2k_joins.toml\\u0000.png\"\ntargets = [\"a\"]\n"
            .to_owned(),
        // Words of the mod's that are no words.
        format!("description = \"{long}\\u001b[2J\"\nunknown_{long} = 1"),
    ] {
        let Err(reason) = Manifest::parse(&manifest_with(&more)) else {
            panic!("accepted: {}", more.chars().take(80).collect::<String>())
        };
        assert!(is_plain(&reason), "{reason:?}");
    }
    // An id or a name that is no plain text.
    for (id, name) in [
        ("../m", "N"),
        ("con", "N"),
        ("m/..", "N"),
        ("M", "N"),
        ("", "N"),
        (long.as_str(), "N"),
        ("m", "N\\u001b[2J"),
        ("m", "N\\nsecond line"),
        ("m", long.as_str()),
    ] {
        let text =
            format!("id = \"{id}\"\nname = \"{name}\"\nversion = \"1.0.0\"\nauthor = \"A\"\n");
        let Err(reason) = Manifest::parse(&text) else {
            panic!("accepted: {id:?} {name:?}")
        };
        assert!(is_plain(&reason), "{reason:?}");
    }
}
