//! A TOML parser's complaint as one line of a mod's refusal.

/// The most characters of the parser's message a refusal holds: the message names what it met in
/// the file (a key, a value), which can be as long as the file.
const MOST_MESSAGE: usize = 200;

/// The first line of the parser's message, cut to `MOST_MESSAGE` characters, a control character
/// shown as `?`. The whole error quotes the file's text under a line number, which does not
/// belong in a one-line refusal (and is the mod's text, as long as its author made the line).
pub fn first_line(error: &toml::de::Error) -> String {
    let line = error.message().lines().next().unwrap_or_default();
    let mut out: String = line
        .chars()
        .take(MOST_MESSAGE)
        .map(|c| if c.is_control() { '?' } else { c })
        .collect();
    if line.chars().count() > MOST_MESSAGE {
        out.push_str("...");
    }
    out
}

/// `first_line` with the line of `text` (the file the error is of) it was met on, when the
/// parser says where: `line 12: expected ...`.
pub fn located(error: &toml::de::Error, text: &str) -> String {
    let message = first_line(error);
    match error.span().and_then(|span| text.get(..span.start)) {
        Some(before) => format!("line {}: {message}", before.matches('\n').count() + 1),
        None => message,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_has_one_line() {
        let error = toml::from_str::<toml::Table>("name = \nx = 1\n").unwrap_err();
        assert!(error.to_string().lines().count() > 1);
        assert!(!first_line(&error).contains('\n'));
    }

    #[test]
    fn a_long_or_many_lined_complaint_is_one_short_line_with_its_place() {
        let text = format!("a = 1\nb = 2\n{} = [\n", "k".repeat(5000));
        let error = toml::from_str::<toml::Table>(&text).unwrap_err();
        let line = located(&error, &text);
        assert!(line.starts_with("line "), "{line}");
        assert!(line.len() < 300 && !line.contains('\n'), "{line}");
        #[derive(Debug, serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Strict {}
        let text = format!("\"{}\\u001b\" = 1\n", "k".repeat(5000));
        let line = first_line(&toml::from_str::<Strict>(&text).unwrap_err());
        assert!(
            line.len() < 300 && !line.chars().any(char::is_control),
            "{line}"
        );
    }
}
