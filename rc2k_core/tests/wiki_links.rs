//! The wiki holds together: every link between its pages names a page and a heading that are
//! there, every command-line switch the program reads is on the players' page of switches, and an
//! example that says it is a file of the repository's sample mods is that file.
//!
//! A link is `[text](Page)`, `[text](Page#heading)` or `[text](#heading)`; a heading's anchor is
//! made as the wiki's site makes it (`anchor_of`), and a page may mark a place by hand
//! (`<a id="name"></a>`). Links to other sites are not followed.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use rc2k_core::cli::SWITCHES;

/// The page of the wiki that lists the command-line switches.
const SWITCHES_PAGE: &str = "Running-and-options";

/// The fence that opens and closes a block of code.
const FENCE: &str = "```";

/// What opens an anchor a page sets by hand, up to the anchor's name.
const ID_MARK: &str = "<a id=\"";

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// Every page of the wiki by its name (the file's, without `.md`), with its text.
fn pages() -> BTreeMap<String, String> {
    let (mut pages, mut folders) = (BTreeMap::new(), vec![repository().join("wiki")]);
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).expect("the wiki's folder is beside the crate") {
            let path = entry.expect("a folder entry").path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "md") {
                let name = path.file_stem().unwrap().to_string_lossy().into_owned();
                let text = fs::read_to_string(&path).expect("a page is text");
                assert!(
                    pages.insert(name.clone(), text).is_none(),
                    "two pages are named {name}"
                );
            }
        }
    }
    pages
}

/// The lines of a page that are not inside a block of code, each with its number from 1.
fn prose_lines(text: &str) -> Vec<(usize, &str)> {
    let mut fenced = false;
    let mut lines = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim_start().starts_with(FENCE) {
            fenced = !fenced;
        } else if !fenced {
            lines.push((index + 1, line));
        }
    }
    lines
}

/// `line` without its spans of code (the text between two backticks).
fn without_code_spans(line: &str) -> String {
    line.split('`').step_by(2).collect()
}

/// The text of a heading as a reader sees it: no backticks, a link as its words.
fn heading_text(heading: &str) -> String {
    let mut text = String::new();
    let mut rest = heading;
    while let Some(open) = rest.find('[') {
        let Some(middle) = rest[open..].find("](") else {
            break;
        };
        let Some(close) = rest[open + middle..].find(')') else {
            break;
        };
        text.push_str(&rest[..open]);
        text.push_str(&rest[open + 1..open + middle]);
        rest = &rest[open + middle + close + 1..];
    }
    text.push_str(rest);
    text.replace('`', "")
}

/// The anchor of a heading: lower case, letters, digits, `_` and `-` kept, each space a `-`,
/// everything else dropped.
fn anchor_of(heading: &str) -> String {
    heading_text(heading)
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '_' || c == '-' => Some(c),
            _ => None,
        })
        .collect()
}

/// The anchors of a page's headings; a heading that repeats an earlier one has `-1`, `-2` after it.
fn anchors_of(text: &str) -> BTreeSet<String> {
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    let mut anchors = BTreeSet::new();
    for (_, line) in prose_lines(text) {
        // A place marked by hand: `<a id="name"></a>`.
        for (at, _) in line.match_indices(ID_MARK) {
            if let Some(id) = line[at + ID_MARK.len()..].split('"').next() {
                anchors.insert(id.to_owned());
            }
        }
        let marks = line.chars().take_while(|&c| c == '#').count();
        if !(1..=6).contains(&marks) || !line[marks..].starts_with(' ') {
            continue;
        }
        let anchor = anchor_of(&line[marks..]);
        let seen = count.entry(anchor.clone()).or_default();
        anchors.insert(if *seen == 0 {
            anchor
        } else {
            format!("{anchor}-{seen}")
        });
        *seen += 1;
    }
    anchors
}

/// The targets of the links of a line: what stands between `](` and `)`.
fn targets_of(line: &str) -> Vec<String> {
    let line = without_code_spans(line);
    let mut targets = Vec::new();
    let mut rest = line.as_str();
    while let Some(open) = rest.find("](") {
        rest = &rest[open + 2..];
        let Some(close) = rest.find(')') else {
            break;
        };
        targets.push(rest[..close].to_owned());
        rest = &rest[close + 1..];
    }
    targets
}

/// Whether a link's target is outside the wiki: another site, or a file of the repository.
fn leaves_the_wiki(target: &str) -> bool {
    target.contains("://") || target.starts_with("mailto:") || target.contains('/')
}

/// What is wrong with the links of the wiki, a line each: `Page:line: reason`.
fn broken_links(pages: &BTreeMap<String, String>) -> Vec<String> {
    let anchors: BTreeMap<&String, BTreeSet<String>> = pages
        .iter()
        .map(|(name, text)| (name, anchors_of(text)))
        .collect();
    let mut broken = Vec::new();
    for (name, text) in pages {
        for (number, line) in prose_lines(text) {
            for target in targets_of(line) {
                if leaves_the_wiki(&target) {
                    continue;
                }
                let (page, anchor) = target.split_once('#').unwrap_or((&target, ""));
                let page = if page.is_empty() { name.as_str() } else { page };
                match anchors.get(&page.to_owned()) {
                    None => broken.push(format!("{name}:{number}: no page `{page}`")),
                    Some(known) if !anchor.is_empty() && !known.contains(anchor) => {
                        broken.push(format!(
                            "{name}:{number}: `{page}` has no heading `#{anchor}`"
                        ));
                    }
                    Some(_) => {}
                }
            }
        }
    }
    broken
}

/// The lines of a TOML text that say something: no comments, no empty lines, spaces as one.
fn toml_content(text: &str) -> Vec<String> {
    text.lines()
        .map(|line| {
            // A `#` after a space starts a comment unless it stands inside a quoted text.
            let comment = line
                .match_indices(" #")
                .map(|(at, _)| at)
                .find(|&at| line[..at].matches('"').count() % 2 == 0);
            comment.map_or(line, |at| &line[..at])
        })
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect()
}

/// The examples of a page that name a file of the sample mods in their first line
/// (`# mods/sample_car/cars/07.toml`): the line of the fence, the file's path and the example.
fn named_examples(text: &str) -> Vec<(usize, String, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        if lines[at].trim() == "```toml" {
            let end = (at + 1..lines.len())
                .find(|&i| lines[i].trim() == FENCE)
                .unwrap_or(lines.len());
            let named = lines.get(at + 1).and_then(|first| {
                let path = first.strip_prefix("# mods/")?;
                let path = path.split([' ', ':']).next()?;
                Some(format!("mods/{path}"))
            });
            if let Some(path) = named {
                found.push((at + 1, path, lines[at + 1..end].join("\n")));
            }
            at = end;
        }
        at += 1;
    }
    found
}

#[test]
fn every_link_of_the_wiki_names_a_page_and_a_heading_that_are_there() {
    let broken = broken_links(&pages());
    assert!(
        broken.is_empty(),
        "links of the wiki that lead nowhere:\n{}",
        broken.join("\n")
    );
}

#[test]
fn every_page_of_the_wiki_is_linked_from_the_sidebar() {
    let pages = pages();
    let sidebar: BTreeSet<String> = prose_lines(&pages["_Sidebar"])
        .into_iter()
        .flat_map(|(_, line)| targets_of(line))
        .collect();
    let missing: Vec<&String> = pages
        .keys()
        .filter(|name| name.as_str() != "_Sidebar" && !sidebar.contains(name.as_str()))
        .collect();
    assert!(
        missing.is_empty(),
        "pages the sidebar does not list: {missing:?}"
    );
}

/// The most entries the players' page of differences has under its "Highlights" heading.
const HIGHLIGHTS_MOST: usize = 15;

/// The highlights are a short list for a player: a new difference goes into its topic's section
/// of the page (or, for mod makers, onto `Mod-changes`), and into the highlights only in the
/// place of another.
#[test]
fn the_highlights_of_the_differences_are_a_short_list() {
    let pages = pages();
    let page = &pages["Differences-from-the-original"];
    let entries = page
        .lines()
        .skip_while(|line| *line != "## Highlights")
        .skip(1)
        .take_while(|line| !line.starts_with("## "))
        .filter(|line| line.starts_with("- "))
        .count();
    assert!(
        (1..=HIGHLIGHTS_MOST).contains(&entries),
        "the highlights have {entries} entries; at most {HIGHLIGHTS_MOST}"
    );
}

/// The folder of the wiki's pictures, and how a page names one of them.
const PICTURES: &str = "images";

/// The pictures a line shows: the words for those who cannot see it and the file, of each
/// `![words](images/file)`.
fn pictures_of(line: &str) -> Vec<(String, String)> {
    let line = without_code_spans(line);
    let mut pictures = Vec::new();
    let mut rest = line.as_str();
    while let Some(open) = rest.find("![") {
        rest = &rest[open + 2..];
        let Some((words, after)) = rest.split_once("](") else {
            break;
        };
        let Some((target, after)) = after.split_once(')') else {
            break;
        };
        pictures.push((words.to_owned(), target.to_owned()));
        rest = after;
    }
    pictures
}

#[test]
fn every_picture_of_the_wiki_is_a_file_with_words_and_every_file_is_shown() {
    let folder = repository().join("wiki").join(PICTURES);
    let mut files: BTreeSet<String> = fs::read_dir(&folder)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default();
    let mut wrong = Vec::new();
    for (name, text) in &pages() {
        for (number, line) in prose_lines(text) {
            for (words, target) in pictures_of(line) {
                let file = target.strip_prefix(&format!("{PICTURES}/"));
                match file {
                    Some(file) if folder.join(file).is_file() => {
                        files.remove(file);
                    }
                    _ => wrong.push(format!(
                        "{name}:{number}: no picture `{target}` in wiki/{PICTURES}"
                    )),
                }
                if words.trim().is_empty() {
                    wrong.push(format!("{name}:{number}: `{target}` has no words"));
                }
            }
        }
    }
    wrong.extend(
        files
            .iter()
            .map(|file| format!("wiki/{PICTURES}/{file} is shown by no page")),
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_lines_pictures_are_read_with_their_words() {
    assert_eq!(
        pictures_of("See ![A T junction](images/t.png) and `![not](this)`, [a link](Page)."),
        [("A T junction".to_owned(), "images/t.png".to_owned())]
    );
}

/// The players' list of fixed bugs and the page of their full entries.
const BUGS_PAGE: &str = "Fixed-bugs";
const BUGS_DETAIL_PAGE: &str = "Fixed-bugs-in-detail";

#[test]
fn every_fixed_bug_has_one_row_for_players_and_one_full_entry() {
    let pages = pages();
    let link_start = format!("]({BUGS_DETAIL_PAGE}#");
    // The anchors of the rows: a row is `| [name](detail#anchor) | what was seen |`.
    let rows: Vec<&str> = pages[BUGS_PAGE]
        .lines()
        .filter(|line| line.starts_with("| ["))
        .filter_map(|line| line.split_once(link_start.as_str()))
        .filter_map(|(_, rest)| rest.split_once(')'))
        .map(|(anchor, _)| anchor)
        .collect();
    let entries: Vec<String> = pages[BUGS_DETAIL_PAGE]
        .lines()
        .filter_map(|line| line.strip_prefix("## "))
        .map(anchor_of)
        .collect();
    let listed: BTreeSet<&str> = rows.iter().copied().collect();
    assert_eq!(listed.len(), rows.len(), "a bug has two rows");
    let without_row: Vec<&String> = entries
        .iter()
        .filter(|entry| !listed.contains(entry.as_str()))
        .collect();
    assert!(
        without_row.is_empty(),
        "full entries with no row on the players' page: {without_row:?}"
    );
    assert_eq!(rows.len(), entries.len(), "a row names no full entry");
}

#[test]
fn every_switch_the_program_reads_is_on_the_switches_page() {
    let pages = pages();
    let page = &pages[SWITCHES_PAGE];
    let missing: Vec<&str> = SWITCHES
        .iter()
        // A row of the table may hold two switches that do one thing (`-p, -i`).
        .flat_map(|switch| switch.name.split(", "))
        .filter(|name| {
            // The name as a whole word: `--stage` is not found in `--stage-set`.
            !page.match_indices(name).any(|(at, _)| {
                !page[at + name.len()..]
                    .starts_with(|c: char| c.is_ascii_alphanumeric() || c == '-')
            })
        })
        .collect();
    assert!(
        missing.is_empty(),
        "switches that {SWITCHES_PAGE} does not describe: {missing:?}"
    );
}

#[test]
fn an_example_named_after_a_sample_mods_file_is_that_file() {
    let mut differing = Vec::new();
    for (name, text) in pages() {
        for (line, path, example) in named_examples(&text) {
            let file = fs::read_to_string(repository().join(&path))
                .unwrap_or_else(|e| panic!("{name}:{line}: the example names {path}: {e}"));
            if toml_content(&example) != toml_content(&file) {
                differing.push(format!("{name}:{line}: not what {path} holds"));
            }
        }
    }
    assert!(
        differing.is_empty(),
        "examples that differ from the files they name (comments apart):\n{}",
        differing.join("\n")
    );
}

#[test]
fn an_anchor_is_made_as_the_wikis_site_makes_it() {
    assert_eq!(anchor_of(" The road line"), "the-road-line");
    assert_eq!(
        anchor_of(" `mod.toml`: the manifest's keys"),
        "modtoml-the-manifests-keys"
    );
    assert_eq!(anchor_of(" 1. A track mod"), "1-a-track-mod");
    assert_eq!(anchor_of(" See [Mods](Mods) first"), "see-mods-first");
    let anchors = anchors_of("# A\n## Keys\n```\n# not a heading\n```\n## Keys\n");
    assert_eq!(
        anchors.into_iter().collect::<Vec<_>>(),
        ["a", "keys", "keys-1"]
    );
    let marked = anchors_of("**Lead.** <a id=\"by-hand\"></a>text\n");
    assert!(marked.contains("by-hand"));
}

#[test]
fn a_link_to_a_missing_page_or_heading_is_reported_and_code_is_not_read() {
    let pages: BTreeMap<String, String> = [
        (
            "Home",
            "# Home\n[a](Other#part) [b](Other#gone) [c](Nowhere) [d](#home)\n",
        ),
        (
            "Other",
            "## Part\n`[x](Nowhere)` [site](https://example.org/a#b)\n```\n[y](Nowhere)\n```\n",
        ),
    ]
    .into_iter()
    .map(|(name, text)| (name.to_owned(), text.to_owned()))
    .collect();
    assert_eq!(
        broken_links(&pages),
        [
            "Home:2: `Other` has no heading `#gone`",
            "Home:2: no page `Nowhere`"
        ]
    );
}

#[test]
fn comments_and_spacing_of_an_example_do_not_count() {
    let example = "# mods/a/mod.toml\nid = \"a\"   # the folder's name\n\nname = \"A # B\"\n";
    let file = "id = \"a\"\nname = \"A # B\"\n";
    assert_eq!(toml_content(example), toml_content(file));
    let found = named_examples(&format!("text\n```toml\n{example}```\n"));
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].0, found[0].1.as_str()), (2, "mods/a/mod.toml"));
}
