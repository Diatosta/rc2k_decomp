//! The nearest known name to one that is not known: what a file's refusal suggests.

/// The name among `known` that takes the fewest letters added, left out or changed (two
/// neighbours swapped counts once) to get from `given`, whatever the case; the first of equals.
/// None when nothing is known.
pub fn nearest<'a>(given: &str, known: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let given: Vec<char> = given.to_lowercase().chars().collect();
    known.into_iter().min_by_key(|name| {
        let name: Vec<char> = name.to_lowercase().chars().collect();
        changes(&given, &name)
    })
}

/// `nearest`, only when it is near enough to be what was meant: a third of its letters may be
/// wrong.
pub fn close<'a>(given: &str, known: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let name = nearest(given, known)?;
    let letters = |text: &str| text.to_lowercase().chars().collect::<Vec<char>>();
    let (given, near) = (letters(given), letters(name));
    (changes(&given, &near) * 3 <= near.len()).then_some(name)
}

/// `names` as a list in quotes (`` `a`, `b` ``).
pub fn listed<'a>(names: impl IntoIterator<Item = &'a str>) -> String {
    let names: Vec<String> = names.into_iter().map(|n| format!("`{n}`")).collect();
    names.join(", ")
}

/// How many letters are added, left out, changed or swapped with their neighbour from `a` to `b`.
fn changes(a: &[char], b: &[char]) -> usize {
    // `rows[i][j]`: from the first `i` letters of `a` to the first `j` of `b`.
    let mut rows = vec![vec![0; b.len() + 1]; a.len() + 1];
    for i in 0..=a.len() {
        for j in 0..=b.len() {
            if i == 0 || j == 0 {
                rows[i][j] = i + j;
                continue;
            }
            let changed = usize::from(a[i - 1] != b[j - 1]);
            let mut least = (rows[i - 1][j] + 1)
                .min(rows[i][j - 1] + 1)
                .min(rows[i - 1][j - 1] + changed);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                least = least.min(rows[i - 2][j - 2] + 1);
            }
            rows[i][j] = least;
        }
    }
    rows[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_too_far_from_every_known_one_is_not_close() {
        assert_eq!(close("myherrin", ["Fogo", "Myherin"]), Some("Myherin"));
        assert_eq!(close("night", ["Fogo", "Myherin"]), None);
    }

    #[test]
    fn the_nearest_name_is_the_one_with_the_fewest_changes() {
        let known = ["time", "fog", "rain", "snow"];
        for (given, wanted) in [
            ("tiem", "time"),
            ("Fogg", "fog"),
            ("rian", "rain"),
            ("snw", "snow"),
        ] {
            assert_eq!(nearest(given, known), Some(wanted));
        }
        assert_eq!(nearest("x", []), None);
        assert_eq!(listed(["a", "b"]), "`a`, `b`");
    }
}
