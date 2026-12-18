//! A stage's `pacenotes.toml` written again over the text it was read from, keeping what its writer
//! put around the values: comments, blank lines, the keys' order and spelling, a value written
//! another way that means the same (`at = 120.50`).
//!
//! The old text is read as a few parts: the lines before the first note (`forward = []` and
//! comments), then each note's table: the comment lines just above its `[[forward]]` line (no blank
//! line between), that line, and its keys with the comments and blank lines among and after them.
//! Each note of the new file says which note of the old one it is (`origin`), if any:
//!
//! - a note that was there keeps its part; a key whose value changed has the new value written in
//!   its place (the comment after it kept), a key it no longer has is taken out, a key it now has
//!   is put after its last key;
//! - a new note is written as `PaceFile::to_text` writes one;
//! - a note that is gone takes its part with it.
//!
//! The text made is read back: when it is not the new file exactly (a layout this does not follow,
//! such as dotted keys or values in triple quotes), the file
//! is written afresh, and `Written::kept` says so.

use super::pace_file::{
    Direction, NOTE_KEYS, Note, PaceFile, empty_list_line, note_field, read_unchecked, table_line,
};
use std::ops::Range;

/// Where a note was in the old file: its direction's table there, and its number in it (from 0).
pub type Origin = (Direction, usize);

/// The text to write, and whether the old file's layout and comments are kept in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    pub text: String,
    pub kept: bool,
}

/// The file `new` written over `old`, the text it was read from; `origin(direction, n)` is where
/// the note `n` of `new`'s `direction` was in `old` (`None`: a note that is new).
pub fn write_over(
    old: &str,
    new: &PaceFile,
    origin: impl Fn(Direction, usize) -> Option<Origin>,
) -> Written {
    let kept = read_unchecked(old).ok().and_then(|was| {
        let layout = Layout::read(old)?;
        let text = layout.write(&was, new, &origin);
        // The text says exactly the new file, or it is not used.
        (read_unchecked(&text).ok().as_ref() == Some(new)).then_some(text)
    });
    match kept {
        Some(text) => Written { text, kept: true },
        None => Written {
            text: new.to_text(),
            kept: false,
        },
    }
}

/// A line's kind as the layout reads it.
fn is_blank_or_comment(line: &str) -> bool {
    let t = line.trim_start();
    t.is_empty() || t.starts_with('#')
}

fn is_comment(line: &str) -> bool {
    line.trim_start().starts_with('#')
}

/// A part of the old text that is a key and its value: the whole lines it is on, and where its
/// value is in them.
#[derive(Clone, Debug)]
struct Entry {
    key: String,
    lines: Range<usize>,
    value: Range<usize>,
}

/// A run of the old text: lines kept as they are, or a key.
#[derive(Clone, Debug)]
enum Item {
    Lines(Range<usize>),
    Entry(Entry),
}

/// A note's table in the old text.
#[derive(Clone, Debug)]
struct Block {
    direction: Direction,
    /// Its number among its direction's notes.
    index: usize,
    /// The comment lines just above its first line.
    leading: Range<usize>,
    /// Its first line (`[[forward]]`), and where the direction's name ends in it.
    header: Range<usize>,
    name_end: usize,
    items: Vec<Item>,
}

/// The old text read into parts.
struct Layout<'a> {
    text: &'a str,
    preamble: Vec<Item>,
    blocks: Vec<Block>,
}

/// The text's lines, each a range with its line end.
fn lines_of(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        out.push(at..at + line.len());
        at += line.len();
    }
    out
}

/// A note table's first line: the direction and where its name ends; `Err` for a line that opens
/// any other table.
fn header_of(line: &str) -> Option<Result<(Direction, usize), ()>> {
    let indent = line.len() - line.trim_start().len();
    let t = line.trim_start();
    if !t.starts_with('[') {
        return None;
    }
    let Some(inner) = t.strip_prefix("[[") else {
        return Some(Err(()));
    };
    let Some(close) = inner.find("]]") else {
        return Some(Err(()));
    };
    let name = inner[..close].trim();
    let rest = &inner[close + 2..];
    if !is_blank_or_comment(rest) {
        return Some(Err(()));
    }
    let direction = Direction::ALL.into_iter().find(|d| d.key() == name);
    Some(direction.map(|d| (d, indent + 2 + close + 2)).ok_or(()))
}

/// Where a value that begins at `from` in `text` ends (just after its last character), following
/// strings and brackets over lines; `None` for what this does not follow (triple quotes) or a value
/// that does not end.
fn value_end(text: &str, from: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let (mut depth, mut i, mut started) = (0usize, from, false);
    while i < bytes.len() {
        let c = bytes[i];
        match c {
            b'"' | b'\'' => {
                if bytes[i..].starts_with(b"\"\"\"") || bytes[i..].starts_with(b"'''") {
                    return None;
                }
                // To the closing quote (a basic string's `\"` does not close it).
                let mut j = i + 1;
                loop {
                    let d = *bytes.get(j)?;
                    if d == b'\n' {
                        return None;
                    }
                    if c == b'"' && d == b'\\' {
                        j += 2;
                        continue;
                    }
                    if d == c {
                        break;
                    }
                    j += 1;
                }
                i = j + 1;
                started = true;
                if depth == 0 {
                    return Some(i);
                }
                continue;
            }
            b'[' | b'{' => {
                depth += 1;
                started = true;
            }
            b']' | b'}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            b'#' if depth > 0 => {
                // A comment inside an array runs to its line's end.
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            b' ' | b'\t' | b'\r' | b'\n' | b'#' if depth == 0 => {
                if started {
                    return Some(i);
                }
                if c != b' ' && c != b'\t' {
                    return None;
                }
            }
            _ => started = true,
        }
        i += 1;
    }
    (started && depth == 0).then_some(i)
}

/// The keys and kept lines of the lines `lines` of `text`; `None` for what this does not follow (a
/// dotted or quoted key, a value it cannot find the end of).
fn items_of(text: &str, lines: &[Range<usize>]) -> Option<Vec<Item>> {
    let mut items = Vec::new();
    let mut k = 0;
    while k < lines.len() {
        let line = &text[lines[k].clone()];
        if is_blank_or_comment(line) {
            items.push(Item::Lines(lines[k].clone()));
            k += 1;
            continue;
        }
        let (key, _) = line.split_once('=')?;
        let key = key.trim();
        if key.is_empty()
            || !key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return None;
        }
        let eq = lines[k].start + line.find('=')?;
        let after = &text[eq + 1..];
        let from = eq + 1 + (after.len() - after.trim_start_matches([' ', '\t']).len());
        let end = value_end(text, from)?;
        // The entry runs to the end of the line its value ends on.
        let last = (k..lines.len()).find(|&j| lines[j].end > end || lines[j].end == text.len())?;
        let rest = &text[end..lines[last].end];
        if !is_blank_or_comment(rest) {
            return None;
        }
        items.push(Item::Entry(Entry {
            key: key.to_owned(),
            lines: lines[k].start..lines[last].end,
            value: from..end,
        }));
        k = last + 1;
    }
    Some(items)
}

impl<'a> Layout<'a> {
    fn read(text: &'a str) -> Option<Layout<'a>> {
        let lines = lines_of(text);
        let mut headers: Vec<(usize, Direction, usize)> = Vec::new();
        for (k, line) in lines.iter().enumerate() {
            match header_of(&text[line.clone()]) {
                None => {}
                Some(Ok((direction, name_end))) => headers.push((k, direction, name_end)),
                Some(Err(())) => return None,
            }
        }
        // The comment lines just above line `k`, as the first of them.
        let leading_from = |k: usize, floor: usize| {
            let mut first = k;
            while first > floor && is_comment(&text[lines[first - 1].clone()]) {
                first -= 1;
            }
            first
        };
        let first_header = headers.first().map_or(lines.len(), |h| h.0);
        let preamble_end = if headers.is_empty() {
            lines.len()
        } else {
            leading_from(first_header, 0)
        };
        let preamble = items_of(text, &lines[..preamble_end])?;
        let mut blocks = Vec::new();
        let mut counts = [0usize; 2];
        for (n, &(k, direction, name_end)) in headers.iter().enumerate() {
            let next = headers.get(n + 1).map_or(lines.len(), |h| h.0);
            let body_end = if n + 1 < headers.len() {
                leading_from(next, k + 1)
            } else {
                next
            };
            let lead = if n == 0 {
                preamble_end
            } else {
                leading_from(k, headers[n - 1].0 + 1)
            };
            let span = |a: usize, b: usize| {
                if a < b {
                    lines[a].start..lines[b - 1].end
                } else {
                    let at = lines.get(a).map_or(text.len(), |l| l.start);
                    at..at
                }
            };
            let slot = usize::from(direction == Direction::Backward);
            blocks.push(Block {
                direction,
                index: counts[slot],
                leading: span(lead, k),
                header: lines[k].clone(),
                name_end: lines[k].start + name_end,
                items: items_of(text, &lines[k + 1..body_end])?,
            });
            counts[slot] += 1;
        }
        // Only `forward` and `backward` may stand before the tables.
        for item in &preamble {
            if let Item::Entry(e) = item
                && !Direction::ALL.iter().any(|d| d.key() == e.key)
            {
                return None;
            }
        }
        Some(Layout {
            text,
            preamble,
            blocks,
        })
    }

    fn write(
        &self,
        was: &PaceFile,
        new: &PaceFile,
        origin: &impl Fn(Direction, usize) -> Option<Origin>,
    ) -> String {
        let mut out = String::new();
        self.write_preamble(&mut out, new);
        // The block written last (in the old file's order), to tell whether a block follows it
        // there.
        let mut last: Option<usize> = None;
        for direction in Direction::ALL {
            for (n, note) in new.notes(direction).unwrap_or_default().iter().enumerate() {
                let found = origin(direction, n).and_then(|(d, i)| {
                    let b = self
                        .blocks
                        .iter()
                        .position(|b| b.direction == d && b.index == i)?;
                    let old = was.notes(d)?.get(i)?;
                    Some((b, old))
                });
                match found {
                    Some((b, old)) => {
                        let follows = match last {
                            Some(l) => l + 1 == b,
                            None => b == 0,
                        };
                        if !follows {
                            separate(&mut out);
                        }
                        self.write_block(&mut out, &self.blocks[b], direction, old, note);
                        last = Some(b);
                    }
                    None => {
                        separate(&mut out);
                        push_line(&mut out, &table_line(direction));
                        for key in NOTE_KEYS {
                            if let Some(value) = note_field(note, key) {
                                push_line(&mut out, &format!("{key} = {value}\n"));
                            }
                        }
                        last = None;
                    }
                }
            }
        }
        out
    }

    /// The lines before the first note: a direction listed with no note keeps (or gains) its
    /// `forward = []`, one that has notes or is not listed loses it.
    fn write_preamble(&self, out: &mut String, new: &PaceFile) {
        let empty = |d: Direction| new.notes(d).is_some_and(<[Note]>::is_empty);
        let mut missing: Vec<Direction> = Direction::ALL
            .into_iter()
            .filter(|&d| empty(d))
            .filter(|d| {
                !self
                    .preamble
                    .iter()
                    .any(|i| matches!(i, Item::Entry(e) if e.key == d.key()))
            })
            .collect();
        // Added after the last key there, or after the last line that is not blank.
        let after = self
            .preamble
            .iter()
            .rposition(|i| matches!(i, Item::Entry(_)))
            .or_else(|| {
                self.preamble.iter().rposition(
                    |i| matches!(i, Item::Lines(r) if !self.text[r.clone()].trim().is_empty()),
                )
            });
        if after.is_none() {
            for d in missing.drain(..) {
                push_line(out, &empty_list_line(d));
            }
        }
        for (k, item) in self.preamble.iter().enumerate() {
            match item {
                Item::Lines(r) => push_line(out, &self.text[r.clone()]),
                Item::Entry(e) => {
                    let listed = Direction::ALL
                        .into_iter()
                        .any(|d| d.key() == e.key && empty(d));
                    if listed {
                        push_line(out, &self.text[e.lines.clone()]);
                    }
                }
            }
            if Some(k) == after {
                for d in missing.drain(..) {
                    push_line(out, &empty_list_line(d));
                }
            }
        }
    }

    /// A note that was in the old file, with its keys as `note` has them now (`old` is what it
    /// was), in the table of `direction`.
    fn write_block(
        &self,
        out: &mut String,
        block: &Block,
        direction: Direction,
        old: &Note,
        note: &Note,
    ) {
        let text = self.text;
        push_line(out, &text[block.leading.clone()]);
        if direction == block.direction {
            push_line(out, &text[block.header.clone()]);
        } else {
            // The other direction's table now: its name changed, the rest of the line kept.
            push_line(
                out,
                &format!(
                    "{}{}",
                    table_line(direction).trim_end(),
                    &text[block.name_end..block.header.end]
                ),
            );
        }
        let last_entry = block
            .items
            .iter()
            .rposition(|i| matches!(i, Item::Entry(_)));
        let missing: Vec<&str> = NOTE_KEYS
            .into_iter()
            .filter(|key| {
                !block
                    .items
                    .iter()
                    .any(|i| matches!(i, Item::Entry(e) if e.key == *key))
            })
            .collect();
        let add_missing = |out: &mut String| {
            for key in &missing {
                if let Some(value) = note_field(note, key) {
                    push_line(out, &format!("{key} = {value}\n"));
                }
            }
        };
        if last_entry.is_none() {
            add_missing(out);
        }
        for (k, item) in block.items.iter().enumerate() {
            match item {
                Item::Lines(r) => push_line(out, &text[r.clone()]),
                Item::Entry(e) => {
                    let now = note_field(note, &e.key);
                    if now == note_field(old, &e.key) {
                        push_line(out, &text[e.lines.clone()]);
                    } else if let Some(value) = now {
                        let after = in_column(
                            &text[e.value.end..e.lines.end],
                            &text[e.value.clone()],
                            &value,
                        );
                        push_line(
                            out,
                            &format!("{}{value}{after}", &text[e.lines.start..e.value.start]),
                        );
                    }
                }
            }
            if Some(k) == last_entry {
                add_missing(out);
            }
        }
    }
}

/// What follows the value `old` on its line, `after`, for the value `value` in its place: the
/// spaces before a comment on the same line widened or narrowed (one at least) so that the comment
/// stays in its column.
fn in_column(after: &str, old: &str, value: &str) -> String {
    let spaces = after.len() - after.trim_start_matches(' ').len();
    if spaces == 0 || !after[spaces..].starts_with('#') || old.contains('\n') {
        return after.to_owned();
    }
    let wanted = (spaces + old.chars().count())
        .saturating_sub(value.chars().count())
        .max(1);
    format!("{}{}", " ".repeat(wanted), &after[spaces..])
}

/// `line` put after what is written, on a line of its own.
fn push_line(out: &mut String, line: &str) {
    if line.is_empty() {
        return;
    }
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(line);
}

/// A blank line after what is written, unless it ends with one (or nothing is written).
fn separate(out: &mut String) {
    if out.is_empty() {
        return;
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    let last_line = out[..out.len() - 1].rsplit('\n').next().unwrap_or_default();
    if !last_line.trim().is_empty() {
        out.push('\n');
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::pace_file::{Anchor, Phrase};

    const FILE: &str = "\
# The stage's calls, by hand.
backward = []   # the reversed race is silent

# The first bend.
[[forward]]
at = 120.50     # where the bend begins
call = \"auto\"
then = [
    \"tightens\",  # it does
]

# A crest.
[[forward]]
at = 300.0
call = \"caution\"
then = [\"over crest\"]
apart = false

[[forward]]   # the end
at = 960.0
call = \"finish\"
# after the finish
";

    fn read(text: &str) -> PaceFile {
        PaceFile::parse("hills", text).unwrap()
    }

    /// Each note where it was.
    fn same(d: Direction, n: usize) -> Option<Origin> {
        Some((d, n))
    }

    #[test]
    fn an_unchanged_file_is_written_as_it_was() {
        let file = read(FILE);
        let w = write_over(FILE, &file, same);
        assert!(w.kept);
        assert_eq!(w.text, FILE);
        // Without its last line's end too.
        let cut = FILE.trim_end();
        assert_eq!(write_over(cut, &read(cut), same).text, cut);
    }

    #[test]
    fn a_changed_value_keeps_its_comment_and_the_rest_of_the_file() {
        let mut file = read(FILE);
        let notes = file.forward.as_mut().unwrap();
        notes[0].at = 125.0;
        notes[1].then.clear();
        notes[1].apart = true;
        notes[2].anchor = Some(Anchor {
            point: 4,
            from: 1500,
        });
        let w = write_over(FILE, &file, same);
        assert!(w.kept, "{}", w.text);
        assert!(
            w.text.contains("at = 125.0      # where the bend begins\n"),
            "{}",
            w.text
        );
        assert!(!w.text.contains("over crest"));
        assert!(w.text.contains("apart = true\n"));
        assert!(w.text.contains(
            "call = \"finish\"\nanchor = { point = 4, from = 1500 }\n# after the finish\n"
        ));
        for kept in [
            "# The stage's calls, by hand.\n",
            "backward = []   # the reversed race is silent\n",
            "    \"tightens\",  # it does\n",
            "# A crest.\n",
            "[[forward]]   # the end\n",
        ] {
            assert!(w.text.contains(kept), "{kept}: {}", w.text);
        }
        assert_eq!(read(&w.text), file);
    }

    #[test]
    fn notes_taken_away_take_their_comments_and_new_ones_are_written_afresh() {
        let mut file = read(FILE);
        let notes = file.forward.as_mut().unwrap();
        notes.remove(1);
        let mut new = notes[0].clone();
        new.at = 500.0;
        new.call = Phrase::parse("left 2").unwrap();
        new.then.clear();
        notes.insert(1, new);
        // Note 1 is new; note 2 was the old third.
        let w = write_over(FILE, &file, |d, n| match n {
            0 => Some((d, 0)),
            1 => None,
            _ => Some((d, 2)),
        });
        assert!(w.kept, "{}", w.text);
        assert!(!w.text.contains("# A crest."));
        assert!(
            w.text.contains(
                "]\n\n[[forward]]\nat = 500.0\ncall = \"left 2\"\n\n[[forward]]   # the end\n"
            ),
            "{}",
            w.text
        );
        assert_eq!(read(&w.text), file);
    }

    #[test]
    fn the_directions_swapped_rename_the_tables_and_the_empty_list() {
        let mut file = read(FILE);
        std::mem::swap(&mut file.forward, &mut file.backward);
        let w = write_over(FILE, &file, |d, n| Some((d.other(), n)));
        assert!(w.kept, "{}", w.text);
        assert!(
            w.text
                .starts_with("# The stage's calls, by hand.\nforward = []\n"),
            "{}",
            w.text
        );
        assert!(w.text.contains("[[backward]]   # the end\n"));
        assert!(!w.text.contains("[[forward]]"));
        assert_eq!(read(&w.text), file);
        // Both listed with notes: the empty list goes.
        let mut both = read(FILE);
        both.backward = both.forward.clone();
        let w = write_over(FILE, &both, |_, n| Some((Direction::Forward, n)));
        assert!(w.kept);
        assert!(!w.text.contains("= []"));
        assert_eq!(read(&w.text), both);
    }

    #[test]
    fn a_layout_it_does_not_follow_is_written_afresh() {
        let dotted =
            "# notes\n[[forward]]\nat = 20.0\ncall = \"auto\"\nanchor.point = 1\nanchor.from = 0\n";
        let file = read(dotted);
        let w = write_over(dotted, &file, same);
        assert!(!w.kept);
        assert_eq!(w.text, file.to_text());
        // A text that is not a file at all.
        let w = write_over("[[forward]\n", &file, same);
        assert!(!w.kept);
        // Notes written inline before the tables are written as tables, the rest kept.
        let inline = "# notes\nforward = [{ at = 20.0, call = \"auto\" }]\n";
        let file = read(inline);
        let w = write_over(inline, &file, same);
        assert!(w.kept);
        assert_eq!(
            w.text,
            "# notes\n\n[[forward]]\nat = 20.0\ncall = \"auto\"\n"
        );
    }

    #[test]
    fn a_first_list_is_put_before_the_tables() {
        let text = "# notes\n\n[[forward]]\nat = 20.0\ncall = \"auto\"\n";
        let mut file = read(text);
        file.backward = Some(Vec::new());
        let w = write_over(text, &file, same);
        assert!(w.kept, "{}", w.text);
        assert_eq!(
            w.text,
            "# notes\nbackward = []\n\n[[forward]]\nat = 20.0\ncall = \"auto\"\n"
        );
    }

    #[test]
    fn value_ends_follow_strings_and_brackets() {
        assert_eq!(value_end("x = 12.5 # c", 4), Some(8));
        assert_eq!(value_end("x = \"a # b\" # c", 4), Some(11));
        assert_eq!(value_end("x = \"a \\\" b\"", 4), Some(12));
        assert_eq!(value_end("x = [\"a\", # c\n \"b\"]  ", 4), Some(19));
        assert_eq!(value_end("x = { a = 1, b = \"}\" }", 4), Some(22));
        assert_eq!(value_end("x = \"\"\"long\"\"\"", 4), None);
        assert_eq!(value_end("x = [1, 2", 4), None);
    }
}
