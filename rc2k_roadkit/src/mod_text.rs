//! The text files of a mod as a parser takes them: how long one may be, and how a message quotes
//! the mod's own words.

/// The most bytes of a mod's text file (a rally, a stage, its sections, its pace notes, the added
/// assets) other than its manifest: a parser is not given more.
pub const MOST_TEXT_BYTES: usize = 1 << 20;

/// The most characters of a mod's own text a message quotes.
const MOST_QUOTED: usize = 64;

/// Refuses `text` longer than `most` bytes, with `what` it is.
pub fn check_text_size(text: &str, most: usize, what: &str) -> Result<(), String> {
    if text.len() > most {
        return Err(format!("{what} is longer than {most} bytes"));
    }
    Ok(())
}

/// A text from a mod's file as a message may quote it: control characters escaped, long text
/// cut. A mod's own words are never put in a message or a log raw.
pub fn clip(text: &str) -> String {
    clip_to(text, MOST_QUOTED)
}

/// `clip`, at most `most` characters of the text.
pub fn clip_to(text: &str, most: usize) -> String {
    let mut out: String = text
        .chars()
        .take(most)
        .flat_map(char::escape_debug)
        .collect();
    if text.chars().count() > most {
        out.push_str("...");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quote_is_escaped_and_cut() {
        assert_eq!(clip("a\nb"), "a\\nb");
        let long = "x".repeat(MOST_QUOTED + 1);
        assert_eq!(clip(&long), format!("{}...", "x".repeat(MOST_QUOTED)));
        assert!(check_text_size("abc", 2, "the file").is_err());
        assert!(check_text_size("ab", 2, "the file").is_ok());
    }
}
