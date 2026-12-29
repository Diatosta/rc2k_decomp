//! A car's class as the menus write it: the mark after a car's name, "Seat Cordoba WRC (A8)".

/// The class of the A8 championship's cars, as a car's description has it.
pub const A8: u32 = 0;
/// The marks of the classes, by number.
const MARKS: [&str; 4] = ["(A8)", "(A7)", "(A6)", "(A5)"];

/// `name` without the class's mark at its end, in letters of either size.
pub fn without_mark(name: &str) -> &str {
    MARKS
        .iter()
        .find_map(|mark| {
            let (before, end) = name.split_at_checked(name.len().checked_sub(mark.len())?)?;
            let is_marked = end.eq_ignore_ascii_case(mark);
            is_marked.then(|| before.strip_suffix(' '))?
        })
        .unwrap_or(name)
}

/// `name` with the mark of its `class`, in place of one it ends with already. A number that is no
/// class has no mark.
pub fn with_mark(name: &str, class: u32) -> String {
    match MARKS.get(class as usize) {
        Some(mark) => format!("{} {mark}", without_mark(name)),
        None => name.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_has_its_classs_mark_once() {
        assert_eq!(with_mark("Box Racer", 1), "Box Racer (A7)");
        assert_eq!(with_mark("Box Racer (A5)", A8), "Box Racer (A8)");
        assert_eq!(with_mark("box racer (a8)", A8), "box racer (A8)");
        assert_eq!(without_mark("Caf\u{e9}s"), "Caf\u{e9}s");
        assert_eq!(with_mark("Box Racer (II)", 3), "Box Racer (II) (A5)");
        assert_eq!(with_mark("Box Racer", 4), "Box Racer");
        assert_eq!(without_mark("Box (A8)Racer"), "Box (A8)Racer");
        assert_eq!(without_mark("(A8)"), "(A8)");
    }
}
