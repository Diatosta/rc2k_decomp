//! The kinds of job a program is started for: a closed list, each with its own input and output
//! records (`tags`) and its own limits.

/// The job a program does. The codes are part of the API and never change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u32)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Kind {
    /// Builds the course a race is driven on, from stages' files: one stage chosen by an
    /// argument, several in a row, parts of each, a route decided by a seed. The program is one
    /// function ([`course_builder!`](crate::course_builder)).
    CourseBuilder = 1,
    /// Menus, pages and the HUD: one instance that lives as long as the mod set does. The
    /// program's [`Handlers`](crate::handlers::Handlers) say which of its functions the game
    /// calls.
    Interface = 2,
}

impl Kind {
    /// Every kind.
    pub const ALL: [Kind; 2] = [Kind::CourseBuilder, Kind::Interface];

    /// The code the program is started with.
    pub const fn code(self) -> u32 {
        self as u32
    }

    /// The kind a code names.
    pub const fn from_code(code: u32) -> Option<Kind> {
        match code {
            1 => Some(Kind::CourseBuilder),
            2 => Some(Kind::Interface),
            _ => None,
        }
    }

    /// The name a mod's manifest gives the kind.
    pub const fn name(self) -> &'static str {
        match self {
            Kind::CourseBuilder => "course_builder",
            Kind::Interface => "interface",
        }
    }

    /// The kind a manifest's name stands for.
    pub fn from_name(name: &str) -> Option<Kind> {
        Self::ALL.into_iter().find(|k| k.name() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_and_names_round_trip() {
        for kind in Kind::ALL {
            assert_eq!(Kind::from_code(kind.code()), Some(kind));
            assert_eq!(Kind::from_name(kind.name()), Some(kind));
        }
        assert_eq!(Kind::from_code(0), None);
        assert_eq!(Kind::from_code(3), None);
        assert_eq!(Kind::from_name("Course_Builder"), None);
        assert_eq!(Kind::from_name(""), None);
    }
}
