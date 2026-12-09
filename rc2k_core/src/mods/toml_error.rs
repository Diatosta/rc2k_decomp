//! A TOML parser's complaint as one line of a mod's refusal.

/// The first line of the parser's message. The whole error quotes the file's text under a line
/// number, which does not belong in a one-line refusal.
pub fn first_line(error: &toml::de::Error) -> String {
    let message = error.message();
    message.lines().next().unwrap_or(message).to_owned()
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
}
