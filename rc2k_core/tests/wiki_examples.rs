//! The wiki's example files are read by the game's own readers.
//!
//! A page of the wiki marks an example with a comment on the line before its fence:
//!
//! ```text
//! <!-- example: rally mod=sample_rally id=mixed -->
//! ```
//!
//! followed by a block fenced as `toml`. The word after `example:` is the kind of file (the table
//! in `KINDS`), the `key=value` pairs what its reader needs to know besides the text. Every block
//! fenced as `toml` in the wiki has a mark, so an example cannot be added without being read here;
//! a part of a file, which no reader would take alone, is marked `part` and only read as TOML is
//! where it can stand alone (`part` blocks may be cut off rows of a table).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use rc2k_core::mods::added::{Added, Assets};
use rc2k_core::mods::id::ModId;
use rc2k_core::mods::manifest::Manifest;
use rc2k_core::mods::rally::Rally;
use rc2k_core::mods::rally_records::RecordsFile;
use rc2k_core::mods::sections::SectionsDef;
use rc2k_core::mods::series_scores::ScoresFile;
use rc2k_core::mods::setting_values::ModValues;
use rc2k_core::mods::stage::StageDef;
use rc2k_core::race::car_def::CarFile;
use rc2k_core::race::pace_file::PaceFile;
use rc2k_core::stage_edit::edits::EditList;
use rc2k_core::stage_edit::mod_presets::ModPresets;
use rc2k_core::stage_edit::road_preset::RoadPresetFile;
use rc2k_core::stage_edit::stream_look::StreamLookFile;
use rc2k_core::stage_edit::ui_scale::UiSettings;
use rc2k_core::stage_edit::wall_preset::PresetFile;
use rc2k_core::stage_edit::workspaces::Workspaces;

/// The kinds of example a mark may name, with what each is read as.
const KINDS: &[(&str, &str)] = &[
    ("manifest", "a mod's `mod.toml`"),
    ("rally", "a mod's `rallies/<id>.toml` (`mod=`, `id=`)"),
    ("stage", "a mod's `stages/<id>/stage.toml` (`mod=`, `id=`)"),
    ("sections", "a stage's `sections.toml` (`id=`)"),
    ("pace_notes", "a stage's `pacenotes.toml` (`id=`)"),
    (
        "edits",
        "an edit list, `cdat00c.edit.toml` (`assets=` the mod of an `assets` example of the page)",
    ),
    (
        "assets",
        "a mod's `assets.toml` (`mod=`, `files=` its models and pictures, with commas)",
    ),
    (
        "car",
        "a mod's `cars/<name>.toml` (`name=` the file's name without `.toml`)",
    ),
    (
        "values",
        "a mod's settings as the player has them, `var/mods/<id>/settings.toml`",
    ),
    (
        "hud_choices",
        "a mod's HUD pieces as the player has them, `var/mods/<id>/hud.toml`",
    ),
    ("own_mods", "the game's `var/mods/own.toml`"),
    ("records", "the mods' records file, `var/mods/records.toml`"),
    (
        "wall_presets",
        "the stage editor's own wall presets, `var/rc2k_wall_presets.toml`",
    ),
    (
        "road_presets",
        "the stage editor's own road presets, `var/rc2k_road_presets.toml`",
    ),
    (
        "stream_presets",
        "the stage editor's own stream looks, `var/rc2k_stream_presets.toml`",
    ),
    (
        "mod_presets",
        "the wall, road and stream presets a mod ships, `presets.toml` in the mod",
    ),
    (
        "workspaces",
        "the stage editor's own workspaces, `var/rc2k_editor_workspaces.toml`",
    ),
    (
        "editor_ui",
        "the stage editor's own interface settings, `var/rc2k_editor_ui.toml`",
    ),
    (
        "toml",
        "a whole file no reader of `rc2k_core` owns: read as TOML",
    ),
    (
        "part",
        "a part of a file, shown beside the whole one: not read",
    ),
];

const MARK: &str = "<!-- example:";
const FENCE: &str = "```toml";

/// One marked block of a page.
struct Example {
    page: String,
    /// The line of the mark, from 1.
    line: usize,
    kind: String,
    args: BTreeMap<String, String>,
    text: String,
}

impl Example {
    fn at(&self) -> String {
        format!("{}:{} ({})", self.page, self.line, self.kind)
    }

    fn arg(&self, key: &str) -> Result<&str, String> {
        self.args
            .get(key)
            .map(String::as_str)
            .ok_or_else(|| format!("the mark has no `{key}=`"))
    }

    fn mod_id(&self) -> Result<ModId, String> {
        let text = self.arg("mod")?;
        ModId::new(text).map_err(|e| format!("`mod={text}`: {e:?}"))
    }
}

fn wiki_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../wiki")
}

/// Every page of the wiki: the `.md` files of its folder and of the folders under it (the pages
/// are sorted into folders by reader), in name order.
fn wiki_pages() -> Vec<PathBuf> {
    let (mut pages, mut folders) = (Vec::new(), vec![wiki_folder()]);
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).expect("the wiki's folder is beside the crate") {
            let path = entry.expect("a folder entry").path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "md") {
                pages.push(path);
            }
        }
    }
    pages.sort();
    pages
}

/// The page named `name` (`Stage-editor.md`), in whichever folder of the wiki it is.
fn wiki_page(name: &str) -> PathBuf {
    let found: Vec<PathBuf> = wiki_pages()
        .into_iter()
        .filter(|path| path.file_name().is_some_and(|n| n == name))
        .collect();
    assert_eq!(found.len(), 1, "the wiki has one page {name}: {found:?}");
    found.into_iter().next().unwrap()
}

/// The marked examples of `text`, the page `page`, and the lines of the `toml` fences that have no
/// mark.
fn examples_of(page: &str, text: &str) -> (Vec<Example>, Vec<usize>) {
    let lines: Vec<&str> = text.lines().collect();
    let (mut found, mut unmarked) = (Vec::new(), Vec::new());
    let mut pending: Option<(usize, String, BTreeMap<String, String>)> = None;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim();
        if let Some(rest) = line.strip_prefix(MARK) {
            let rest = rest.trim_end_matches("-->").trim();
            let mut words = rest.split_whitespace();
            let kind = words.next().unwrap_or_default().to_owned();
            let args = words
                .filter_map(|w| w.split_once('='))
                .map(|(k, v)| (k.to_owned(), v.to_owned()))
                .collect();
            pending = Some((i + 1, kind, args));
        } else if line == FENCE {
            let start = i + 1;
            let mut end = start;
            while end < lines.len() && lines[end].trim() != "```" {
                end += 1;
            }
            // A block inside a list is indented: the indent of the fence is taken off each line.
            let indent = lines[i].len() - lines[i].trim_start().len();
            let body: Vec<&str> = lines[start..end]
                .iter()
                .map(|l| l.get(indent..).unwrap_or(l.trim_start()))
                .collect();
            match pending.take() {
                Some((line, kind, args)) => found.push(Example {
                    page: page.to_owned(),
                    line,
                    kind,
                    args,
                    text: body.join("\n") + "\n",
                }),
                None => unmarked.push(i + 1),
            }
            i = end;
        } else if !line.is_empty() {
            // A mark belongs to the fence right after it (blank lines apart).
            pending = None;
        }
        i += 1;
    }
    (found, unmarked)
}

/// Reads `example` with its reader; the reason when the reader refuses it or the mark is wrong.
fn check(example: &Example, assets_of_page: &BTreeMap<String, Assets>) -> Result<(), String> {
    let text = example.text.as_str();
    match example.kind.as_str() {
        "manifest" => Manifest::parse(text).map(drop),
        "rally" => Rally::parse(&example.mod_id()?, example.arg("id")?, text).map(drop),
        "stage" => StageDef::parse(&example.mod_id()?, example.arg("id")?, text).map(drop),
        "sections" => SectionsDef::parse(example.arg("id")?, text).map(drop),
        "pace_notes" => PaceFile::parse(example.arg("id")?, text).map(drop),
        "edits" => {
            let assets = match example.args.get("assets") {
                None => Assets::default(),
                Some(owner) => assets_of_page.get(owner).cloned().ok_or_else(|| {
                    format!("`assets={owner}`: the page has no `assets` example with `mod={owner}`")
                })?,
            };
            EditList::parse_with(text, &assets)
                .map(drop)
                .map_err(|e| e.to_string())
        }
        "assets" => assets_example(example).map(drop),
        "car" => CarFile::parse(example.arg("name")?, text).map(drop),
        "values" => ModValues::parse(text).map(drop),
        "hud_choices" => rc2k_core::programs::hud::options::ModPieces::parse(text).map(drop),
        "own_mods" => rc2k_core::mods::own_list::OwnMods::parse(text).map(drop),
        "records" => RecordsFile::parse(text).map(drop),
        "series_scores" => ScoresFile::parse(text).map(drop),
        "wall_presets" => PresetFile::parse(text).map(drop).map_err(|e| e.to_string()),
        "road_presets" => RoadPresetFile::parse(text)
            .map(drop)
            .map_err(|e| e.to_string()),
        "stream_presets" => StreamLookFile::parse(text)
            .map(drop)
            .map_err(|e| e.to_string()),
        "mod_presets" => ModPresets::parse(text).map(drop).map_err(|e| e.to_string()),
        "workspaces" => Workspaces::parse(text).map(drop).map_err(|e| e.to_string()),
        "editor_ui" => UiSettings::parse(text).map(drop).map_err(|e| e.to_string()),
        "toml" => text
            .parse::<toml::Table>()
            .map(drop)
            .map_err(|e| e.to_string()),
        "part" => Ok(()),
        other => {
            let known: Vec<&str> = KINDS.iter().map(|(name, _)| *name).collect();
            Err(format!(
                "`{other}` is not a kind of example ({})",
                known.join(", ")
            ))
        }
    }
}

/// The `assets.toml` of an `assets` example, read for the mod and the files its mark names.
fn assets_example(example: &Example) -> Result<(ModId, Added), String> {
    let id = example.mod_id()?;
    let files: Vec<&str> = example.arg("files")?.split(',').collect();
    let added = Added::parse(&id, &example.text, &files)?;
    Ok((id, added))
}

/// The numbered assets each `assets` example of a page gives, by its mod: what an edit list of the
/// page that names `mod/id` is read against.
fn assets_by_mod(examples: &[Example]) -> BTreeMap<String, Assets> {
    let mut by_mod = BTreeMap::new();
    for example in examples.iter().filter(|e| e.kind == "assets") {
        // A refused example is reported by `check`.
        if let Ok((id, added)) = assets_example(example)
            && let Ok(assets) = Assets::build(&[(&id, &added)])
        {
            by_mod.insert(id.as_str().to_owned(), assets);
        }
    }
    by_mod
}

#[test]
fn every_example_of_the_wiki_is_read_by_its_reader() {
    let pages = wiki_pages();

    let (mut problems, mut read, mut by_kind) = (Vec::new(), 0usize, BTreeMap::new());
    for path in &pages {
        let page = path.file_name().unwrap().to_string_lossy().into_owned();
        let text = fs::read_to_string(path).expect("a page is text");
        let (examples, unmarked) = examples_of(&page, &text);
        for line in unmarked {
            problems.push(format!(
                "{page}:{line}: a `toml` block with no `{MARK} <kind> -->` mark before it"
            ));
        }
        let assets = assets_by_mod(&examples);
        for example in &examples {
            match check(example, &assets) {
                Ok(()) => {
                    read += 1;
                    *by_kind.entry(example.kind.clone()).or_insert(0usize) += 1;
                }
                Err(why) => problems.push(format!("{}: {why}", example.at())),
            }
        }
    }
    assert!(
        problems.is_empty(),
        "{} of the wiki's examples are not what the game reads:\n{}",
        problems.len(),
        problems.join("\n")
    );
    // The pages of the modding section hold far more than this; a count this low means the marks
    // were not found at all.
    assert!(read >= 20, "only {read} examples were found: {by_kind:?}");
    for kind in [
        "manifest",
        "rally",
        "stage",
        "sections",
        "pace_notes",
        "edits",
        "assets",
        "car",
    ] {
        assert!(
            by_kind.contains_key(kind),
            "the wiki has no example of the kind `{kind}`: {by_kind:?}"
        );
    }
}

#[test]
fn a_mark_and_its_block_are_found_and_an_unmarked_block_is_named() {
    let page = "text\n<!-- example: rally mod=m id=r -->\n\n```toml\nname = \"x\"\n```\n\n- item\n  ```toml\n  a = 1\n  ```\n";
    let (examples, unmarked) = examples_of("Page.md", page);
    assert_eq!(examples.len(), 1);
    assert_eq!(examples[0].kind, "rally");
    assert_eq!(examples[0].line, 2);
    assert_eq!(examples[0].arg("id"), Ok("r"));
    assert_eq!(examples[0].text, "name = \"x\"\n");
    assert_eq!(unmarked, vec![9]);
}

#[test]
fn an_example_the_reader_refuses_is_reported_with_its_reason() {
    let page = "<!-- example: rally mod=m id=r -->\n```toml\nname = \"No stage\"\n```\n";
    let (examples, _) = examples_of("Page.md", page);
    let why = check(&examples[0], &BTreeMap::new()).expect_err("a rally of no stage is refused");
    assert!(why.contains("1 to 6 stages"), "{why}");
}

#[test]
fn every_command_of_the_editors_table_is_in_the_wiki_with_its_key() {
    use rc2k_core::stage_edit::commands::Cmd;
    let text = fs::read_to_string(wiki_page("Stage-editor-windows.md")).expect("the page");
    for cmd in Cmd::all() {
        let row = format!("| {} | {} |", cmd.label(), cmd.key_name());
        assert!(
            text.contains(&row),
            "Stage-editor-windows.md lacks the row {row:?}"
        );
    }
}

/// The published wiki is one flat set of pages and links name a page without its folder, so a name
/// may be in only one folder.
#[test]
fn every_page_name_of_the_wiki_is_in_one_folder() {
    let mut seen: BTreeMap<String, PathBuf> = BTreeMap::new();
    for path in wiki_pages() {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if let Some(first) = seen.insert(name.clone(), path.clone()) {
            panic!("the page {name} is in two folders: {first:?} and {path:?}");
        }
    }
    assert!(seen.len() >= 100, "only {} pages were found", seen.len());
}
