//! A car's class as the menus write it: the mark after a car's name, "Seat Cordoba WRC (A8)".

/// The class of the A8 championship's cars, as a car's description has it.
pub const A8: u32 = 0;
/// The names of the classes, by number.
const NAMES: [&str; 4] = ["A8", "A7", "A6", "A5"];
/// The longest name of a category: with a car's name it fits the title of the car choice.
pub const CATEGORY_LENGTH: usize = 10;

/// A category a car says it races in that is none of the game's classes ("N2000"). Two categories
/// whose names differ only in the size of their letters are the same one, whichever mods they
/// are of.
#[derive(Clone, Debug)]
pub struct Category(String);

impl Category {
    /// The name as the car's file writes it.
    pub fn name(&self) -> &str {
        &self.0
    }

    /// The name all writings of the category share.
    fn key(&self) -> String {
        self.0.to_ascii_lowercase()
    }
}

impl PartialEq for Category {
    fn eq(&self, other: &Self) -> bool {
        self.0.eq_ignore_ascii_case(&other.0)
    }
}

impl Eq for Category {}

impl PartialOrd for Category {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Category {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.key().cmp(&other.key())
    }
}

/// What a car races in: one of the game's classes, or a category of its own.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    /// A class of the game (0 the A8).
    Class(u32),
    Category(Category),
}

impl Group {
    /// The group a car's file names: the game's class for the name of one, else the category; or
    /// the reason the name is none.
    pub fn parse(name: &str) -> Result<Group, String> {
        if name.is_empty()
            || name.len() > CATEGORY_LENGTH
            || !name.bytes().all(|b| (b' '..=b'~').contains(&b))
            || name.contains(['(', ')'])
            || name.starts_with(' ')
            || name.ends_with(' ')
        {
            return Err(format!(
                "1 to {CATEGORY_LENGTH} printable ASCII characters, no brackets, no space at \
                 either end"
            ));
        }
        let class = NAMES.iter().position(|n| n.eq_ignore_ascii_case(name));
        Ok(class.map_or_else(
            || Group::Category(Category(name.to_owned())),
            |class| Group::Class(class as u32),
        ))
    }

    /// The name the menus show; none for a number that is no class.
    pub fn name(&self) -> Option<&str> {
        match self {
            Group::Class(class) => NAMES.get(*class as usize).copied(),
            Group::Category(category) => Some(category.name()),
        }
    }

    /// The category, when it is none of the game's classes.
    pub fn category(&self) -> Option<&Category> {
        match self {
            Group::Class(_) => None,
            Group::Category(category) => Some(category),
        }
    }

    /// `name` with the group's mark, in place of a class's or the same mark it ends with
    /// already. A number that is no class has no mark.
    pub fn mark(&self, name: &str) -> String {
        match self.name() {
            Some(own) => format!(
                "{} ({own})",
                without(name, own).unwrap_or(without_mark(name))
            ),
            None => name.to_owned(),
        }
    }
}

/// `name` without " (`group`)" at its end, in letters of either size; none when it has not that end.
fn without<'a>(name: &'a str, group: &str) -> Option<&'a str> {
    let mark = format!(" ({group})");
    let (before, end) = name.split_at_checked(name.len().checked_sub(mark.len())?)?;
    end.eq_ignore_ascii_case(&mark).then_some(before)
}

/// `name` without the class's mark at its end, in letters of either size.
pub fn without_mark(name: &str) -> &str {
    NAMES
        .iter()
        .find_map(|class| without(name, class))
        .unwrap_or(name)
}

/// `name` with the mark of its `class`, in place of one it ends with already. A number that is no
/// class has no mark.
pub fn with_mark(name: &str, class: u32) -> String {
    Group::Class(class).mark(name)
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

    #[test]
    fn a_category_is_a_class_of_the_game_or_its_own() {
        assert_eq!(Group::parse("a7"), Ok(Group::Class(1)));
        assert_eq!(Group::parse("A8"), Ok(Group::Class(A8)));
        let n2000 = Group::parse("N2000").unwrap();
        assert_eq!(n2000, Group::parse("n2000").unwrap());
        assert_eq!(
            n2000.cmp(&Group::parse("n2000").unwrap()),
            std::cmp::Ordering::Equal
        );
        assert_ne!(n2000, Group::parse("N2001").unwrap());
        assert_eq!(n2000.name(), Some("N2000"));
        for wrong in ["", " A", "A ", "N(1)", "elevenchars", "Caf\u{e9}", "a\tb"] {
            assert!(Group::parse(wrong).is_err(), "{wrong:?}");
        }
        assert!(Group::parse("Super 1600").is_ok());
    }

    #[test]
    fn a_name_has_its_categorys_mark_once() {
        let group = Group::parse("N2000").unwrap();
        assert_eq!(group.mark("Sunrise"), "Sunrise (N2000)");
        assert_eq!(group.mark("Sunrise (n2000)"), "Sunrise (N2000)");
        assert_eq!(group.mark("Sunrise (A7)"), "Sunrise (N2000)");
        assert_eq!(group.mark("Sunrise (WRC)"), "Sunrise (WRC) (N2000)");
    }
}
