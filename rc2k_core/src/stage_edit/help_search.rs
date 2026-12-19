//! The search of the editor's help: which topics, paragraphs and commands a typed query finds, and
//! where in a paragraph the typed words stand (to highlight them). Case and accents do not count:
//! "Pausa" finds "pausa", "PAUSA" and "pausa".

use std::ops::Range;

/// The letter without its accent (and in lower case), as one or two letters.
fn fold_char(c: char) -> String {
    let plain = match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'Ā' => {
            "a"
        }
        'ç' | 'ć' | 'č' | 'Ç' | 'Ć' | 'Č' => "c",
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ę' | 'ě' | 'È' | 'É' | 'Ê' | 'Ë' | 'Ē' | 'Ę' | 'Ě' => {
            "e"
        }
        'ì' | 'í' | 'î' | 'ï' | 'ī' | 'Ì' | 'Í' | 'Î' | 'Ï' | 'Ī' => "i",
        'ñ' | 'ń' | 'ň' | 'Ñ' | 'Ń' | 'Ň' => "n",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' | 'Ō' => {
            "o"
        }
        'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'Ù' | 'Ú' | 'Û' | 'Ü' | 'Ū' | 'Ů' => "u",
        'ý' | 'ÿ' | 'Ý' | 'Ÿ' => "y",
        'š' | 'ś' | 'Š' | 'Ś' => "s",
        'ž' | 'ź' | 'ż' | 'Ž' | 'Ź' | 'Ż' => "z",
        'ß' => "ss",
        'æ' | 'Æ' => "ae",
        'œ' | 'Œ' => "oe",
        _ => return c.to_lowercase().collect(),
    };
    plain.to_owned()
}

/// The text in lower case with its accents taken off, and for each byte of the result the byte range
/// of the letter of the original it came from (to map a find back).
fn fold_mapped(text: &str) -> (String, Vec<Range<usize>>) {
    let mut folded = String::with_capacity(text.len());
    let mut origin = Vec::with_capacity(text.len());
    for (at, c) in text.char_indices() {
        let part = fold_char(c);
        for _ in 0..part.len() {
            origin.push(at..at + c.len_utf8());
        }
        folded.push_str(&part);
    }
    (folded, origin)
}

/// The text in lower case with its accents taken off.
pub fn fold(text: &str) -> String {
    fold_mapped(text).0
}

/// The words of a query, folded; none when only blanks were typed.
pub fn query_words(query: &str) -> Vec<String> {
    query.split_whitespace().map(fold).collect()
}

/// Whether the text has every word.
pub fn has_all(text: &str, words: &[String]) -> bool {
    let folded = fold(text);
    words.iter().all(|w| folded.contains(w.as_str()))
}

/// Whether a topic is found: every word is in its title or its text (the words may be in different
/// paragraphs). Nothing is found by an empty query.
pub fn topic_matches(title: &str, paragraphs: &[&str], words: &[String]) -> bool {
    if words.is_empty() {
        return false;
    }
    let mut all = fold(title);
    for paragraph in paragraphs {
        all.push('\n');
        all.push_str(&fold(paragraph));
    }
    words.iter().all(|w| all.contains(w.as_str()))
}

/// The paragraphs to show for a found topic: the ones with at least one word, those with the most
/// different words first, then in the order of the topic.
pub fn paragraph_hits(paragraphs: &[&str], words: &[String]) -> Vec<usize> {
    let mut hits: Vec<(usize, usize)> = paragraphs
        .iter()
        .enumerate()
        .filter_map(|(n, p)| {
            let folded = fold(p);
            let count = words.iter().filter(|w| folded.contains(w.as_str())).count();
            (count > 0).then_some((n, count))
        })
        .collect();
    hits.sort_by_key(|&(n, count)| (std::cmp::Reverse(count), n));
    hits.into_iter().map(|(n, _)| n).collect()
}

/// The commands found, in order: `items` are each command's name with its key and its short help.
/// Every word must be in one of the two; the commands with every word in the name come first, then
/// the others, each in its own order.
pub fn command_hits(items: &[(String, String)], words: &[String]) -> Vec<usize> {
    if words.is_empty() {
        return Vec::new();
    }
    let mut by_name = Vec::new();
    let mut by_help = Vec::new();
    for (n, (name, help)) in items.iter().enumerate() {
        let name = fold(name);
        let both = format!("{name}\n{}", fold(help));
        if words.iter().all(|w| name.contains(w.as_str())) {
            by_name.push(n);
        } else if words.iter().all(|w| both.contains(w.as_str())) {
            by_help.push(n);
        }
    }
    by_name.extend(by_help);
    by_name
}

/// Where the words stand in the text: byte ranges of the original (on letter boundaries), in order,
/// touching or overlapping ones joined.
pub fn spans(text: &str, words: &[String]) -> Vec<Range<usize>> {
    let (folded, origin) = fold_mapped(text);
    let mut found: Vec<Range<usize>> = Vec::new();
    for word in words.iter().filter(|w| !w.is_empty()) {
        for (at, _) in folded.match_indices(word.as_str()) {
            let end = at + word.len();
            found.push(origin[at].start..origin[end - 1].end);
        }
    }
    found.sort_by_key(|r| (r.start, r.end));
    let mut joined: Vec<Range<usize>> = Vec::new();
    for r in found {
        match joined.last_mut() {
            Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
            _ => joined.push(r),
        }
    }
    joined
}

/// The part of a long paragraph to show for a find: at most `max` bytes (cut on letter boundaries,
/// at blanks where there are any) holding the first find, or the whole text when it is short.
pub fn snippet(text: &str, found: &[Range<usize>], max: usize) -> Range<usize> {
    if text.len() <= max {
        return 0..text.len();
    }
    let first = found.first().map_or(0, |r| r.start);
    // A little of what comes before the find, the rest after it.
    let mut start = first.saturating_sub(max / 4);
    let mut end = (start + max).min(text.len());
    start = end.saturating_sub(max).min(start);
    while !text.is_char_boundary(start) {
        start -= 1;
    }
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    // From a whole word to a whole word, unless that loses the find.
    if start > 0
        && let Some(blank) = text[start..first.max(start)].find(char::is_whitespace)
    {
        start += blank + 1;
    }
    if end < text.len() {
        let from = first.clamp(start, end);
        if let Some(blank) = text[from..end].rfind(char::is_whitespace) {
            end = from + blank;
        }
    }
    start..end
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(q: &str) -> Vec<String> {
        query_words(q)
    }

    #[test]
    fn case_and_accents_do_not_count() {
        assert_eq!(fold("Extrúde ÇÃO Straße"), "extrude cao strasse");
        assert!(has_all("Extrude an edge (Ctrl+E)", &words("EXTRUDE")));
        assert!(has_all("Pausa à direita", &words("direita pausa")));
        assert!(has_all("Pausa à direita", &words("a")));
        assert!(!has_all("Extrude an edge", &words("extrude knife")));
    }

    #[test]
    fn a_blank_query_finds_nothing() {
        assert!(words("   ").is_empty());
        assert!(!topic_matches("Pick", &["click a face"], &[]));
        assert!(command_hits(&[("Knife".into(), String::new())], &[]).is_empty());
    }

    #[test]
    fn a_topic_has_its_words_anywhere() {
        let paragraphs = ["Shift+K starts the knife.", "Click the second point."];
        assert!(topic_matches("Cut", &paragraphs, &words("knife point")));
        assert!(topic_matches("Cut", &paragraphs, &words("cut knife")));
        assert!(!topic_matches("Cut", &paragraphs, &words("knife sculpt")));
    }

    #[test]
    fn paragraphs_with_more_words_come_first() {
        let paragraphs = [
            "knife alone",
            "nothing",
            "a knife and a point",
            "point alone",
        ];
        assert_eq!(
            paragraph_hits(&paragraphs, &words("knife point")),
            vec![2, 0, 3]
        );
    }

    #[test]
    fn commands_found_by_name_before_by_help() {
        let items = vec![
            (
                "Hide (H)".to_owned(),
                "puts the face out of sight".to_owned(),
            ),
            (
                "Extrude an edge (Ctrl+E)".to_owned(),
                "pulls a new face out".to_owned(),
            ),
            (
                "Knife (Shift+K)".to_owned(),
                "cuts a face, not extrude".to_owned(),
            ),
        ];
        assert_eq!(command_hits(&items, &words("extrude")), vec![1, 2]);
        assert_eq!(command_hits(&items, &words("ctrl+e")), vec![1]);
        assert_eq!(command_hits(&items, &words("face extrude")), vec![1, 2]);
        assert!(command_hits(&items, &words("sculpt")).is_empty());
    }

    #[test]
    fn spans_are_in_the_original_text() {
        let text = "Ação: Extrude, then extrude again";
        let found = spans(text, &words("extrude"));
        let shown: Vec<&str> = found.iter().map(|r| &text[r.clone()]).collect();
        assert_eq!(shown, ["Extrude", "extrude"]);
        let found = spans(text, &words("acao"));
        assert_eq!(&text[found[0].clone()], "Ação");
    }

    #[test]
    fn overlapping_spans_are_joined() {
        let found = spans("abcdef", &words("abcd cdef"));
        assert_eq!(found, vec![0..6]);
        let found = spans("Straße", &words("ss"));
        assert_eq!(found, vec![4..6]);
    }

    #[test]
    fn a_snippet_holds_the_find() {
        let short = "Knife cuts faces.";
        assert_eq!(snippet(short, &[], 100), 0..short.len());
        let text = format!("{} extrude {}", "word ".repeat(60), "more ".repeat(60));
        let found = spans(&text, &words("extrude"));
        let range = snippet(&text, &found, 80);
        let shown = &text[range.clone()];
        assert!(range.len() <= 80);
        assert!(shown.contains("extrude"));
        assert!(!shown.starts_with(char::is_whitespace));
        assert!(!shown.ends_with(char::is_whitespace));
        let accents = "ção ".repeat(50);
        let range = snippet(&accents, std::slice::from_ref(&(0..2)), 33);
        assert!(accents.is_char_boundary(range.start) && accents.is_char_boundary(range.end));
    }
}
