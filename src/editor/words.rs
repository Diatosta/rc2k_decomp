//! Small helpers for the words of the editor's messages.

/// `n` and the noun in the right number: "1 face", "3 faces" (the noun's plural is made with an s).
pub(super) fn count(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

#[cfg(test)]
mod tests {
    use super::count;

    #[test]
    fn one_is_singular_the_rest_plural() {
        assert_eq!(count(1, "face"), "1 face");
        assert_eq!(count(0, "point"), "0 points");
        assert_eq!(count(12, "texture"), "12 textures");
    }
}
