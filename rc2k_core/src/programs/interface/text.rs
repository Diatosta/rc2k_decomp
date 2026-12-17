//! The checks on text a program gives: labels, messages, ids, names. A text with anything a screen
//! could be fooled by is refused, not cleaned: control characters, bidirectional overrides,
//! invisible separators, private-use and non-characters.

use crate::programs::Refusal;

/// Whether the character may not be in shown text.
fn forbidden(c: char, newline_ok: bool) -> bool {
    if c == '\n' {
        return !newline_ok;
    }
    if c.is_control() {
        return true;
    }
    matches!(
        u32::from(c),
        0x061C // Arabic letter mark
        | 0x200B..=0x200F // zero-width spaces, joiners, direction marks
        | 0x2028..=0x202E // line and paragraph separators, embeddings, overrides
        | 0x2060..=0x206F // word joiner, invisible operators, isolates
        | 0xFEFF // byte order mark
        | 0xFFF9..=0xFFFB // interlinear annotation
        | 0xE000..=0xF8FF // private use
        | 0xFDD0..=0xFDEF // non-characters
        | 0xE0000..=0xE007F // tags
        | 0xF0000..=0x10FFFF // private use planes
    ) || u32::from(c) & 0xFFFE == 0xFFFE
}

/// Checks shown text: not empty (unless `may_be_empty`), at most `most_chars` characters, nothing
/// forbidden. `what` names it in the reason.
pub fn check_text(
    what: &str,
    text: &str,
    most_chars: usize,
    newline_ok: bool,
    may_be_empty: bool,
) -> Result<(), Refusal> {
    if text.is_empty() && !may_be_empty {
        return Err(Refusal::new(format!("has an empty {what}")));
    }
    let chars = text.chars().count();
    if chars > most_chars {
        return Err(Refusal::new(format!(
            "has a {what} of {chars} characters, more than the {most_chars} allowed"
        )));
    }
    if let Some(c) = text.chars().find(|c| forbidden(*c, newline_ok)) {
        return Err(Refusal::new(format!(
            "has a {what} with the character U+{:04X}, which may not be shown",
            u32::from(c)
        )));
    }
    Ok(())
}

/// Checks an id or a key: lowercase letters, digits and `_ . : / -`, at most `most_bytes`.
pub fn check_id(what: &str, id: &str, most_bytes: usize) -> Result<(), Refusal> {
    let plain = |c: char| matches!(c, 'a'..='z' | '0'..='9' | '_' | '.' | ':' | '/' | '-');
    if id.is_empty() || id.len() > most_bytes || !id.chars().all(plain) {
        return Err(Refusal::new(format!(
            "has {what} {id:?}, which is not a plain name of 1 to {most_bytes} lowercase letters, digits and _ . : / -"
        )));
    }
    Ok(())
}

/// The longest id of a HUD piece.
pub const MOST_PIECE_ID_BYTES: usize = rc2k_program::limits::MAX_PIECE_ID_BYTES;

/// Checks the id of a HUD piece, the one rule for the manifest that lists the piece and the
/// program that registers its handler: an id (`check_id`) of at most `MOST_PIECE_ID_BYTES`.
pub fn check_piece_id(what: &str, id: &str) -> Result<(), Refusal> {
    check_id(what, id, MOST_PIECE_ID_BYTES)
}

/// Checks a short name (a setting's): letters, digits, `_` and `-`, at most
/// `MAX_NAME_BYTES`.
pub fn check_name(what: &str, name: &str) -> Result<(), Refusal> {
    let most = rc2k_program::limits::MAX_NAME_BYTES;
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    if name.is_empty() || name.len() > most || !name.chars().all(plain) {
        return Err(Refusal::new(format!(
            "has {what} {name:?}, which is not a name of 1 to {most} letters, digits, _ and -"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_passes_and_the_tricks_are_refused() {
        assert!(check_text("label", "Finland (joined)", 64, false, false).is_ok());
        assert!(check_text("label", "Ünïcode ✓", 64, false, false).is_ok());
        assert!(check_text("label", "", 64, false, true).is_ok());
        for bad in [
            "",
            "a\u{0}b",
            "a\nb",
            "a\u{202E}b",
            "a\u{2066}b",
            "a\u{200B}b",
            "a\u{E000}b",
            "a\u{FEFF}b",
            "a\u{FFFF}b",
            "a\u{1FFFE}b",
            "a\u{FDD0}b",
            "a\u{F0000}b",
            "a\u{7F}b",
            "a\u{85}b",
        ] {
            assert!(
                check_text("label", bad, 64, false, false).is_err(),
                "{bad:?}"
            );
        }
        assert!(check_text("text", "a\nb", 64, true, false).is_ok());
        assert!(check_text("label", &"x".repeat(65), 64, false, false).is_err());
        assert!(check_text("label", &"é".repeat(64), 64, false, false).is_ok());
    }

    #[test]
    fn ids_and_names_are_plain() {
        assert!(check_id("a key", "joined:game:3", 48).is_ok());
        assert!(check_id("a key", "connected/finland-2", 48).is_ok());
        for bad in ["", "Upper", "a b", "a\u{e9}", "a;b", &"a".repeat(49)] {
            assert!(check_id("a key", bad, 48).is_err(), "{bad:?}");
        }
        assert!(check_name("a name", "damage_panel-2").is_ok());
        let long = "a".repeat(rc2k_program::limits::MAX_NAME_BYTES + 1);
        for bad in ["", "a b", "a:b", &long] {
            assert!(check_name("a name", bad).is_err(), "{bad:?}");
        }
    }
}
