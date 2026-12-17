//! The kinds of program.
//!
//! A mod's manifest (`mod.toml`) names the kind of each program, and the kind decides
//! everything else about it: which macro makes it, which events it is called for, what it may
//! read and ask, and its limits. The [front page](crate#the-two-kinds-of-program) has the table.
//!
//! ```toml
//! [[programs]]
//! file = "programs/joined.wasm"
//! api = 1
//! kind = "course_builder"
//! ```

/// The kind of a program: the job it is started for. A mod's manifest names it with
/// [`Kind::name`]; the codes ([`Kind::code`]) never change, and a code is never given to
/// another kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u32)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum Kind {
    /// `course_builder`: builds the course a race is driven on, from stages' files: one stage
    /// chosen by an argument, several in a row, parts of each. The program is one function
    /// ([`course_builder!`](crate::course_builder)), called for
    /// [`Event::CourseBuild`](crate::event::Event::CourseBuild). It reads the game's stage files
    /// and its own `programs/` folder, has no queries, no store and no pictures, and a fresh
    /// instance is made for each build.
    CourseBuilder = 1,
    /// `interface`: menu entries, pages, HUD pieces, races and modes of the stage editor. The
    /// program is made with [`interface_program!`](crate::interface_program), and its
    /// [`Handlers`](crate::handlers::Handlers) say which of its functions the game calls. One
    /// instance lives for the whole session (see *session* in the
    /// [glossary](crate::docs::glossary)), so its memory stays from one call to the next. It
    /// reads only its own `programs/` folder, and has queries, a store and pictures.
    Interface = 2,
}

impl Kind {
    /// Every kind, in the order of their codes.
    pub const ALL: [Kind; 2] = [Kind::CourseBuilder, Kind::Interface];

    /// The kind's code: 1 for a course builder, 2 for an interface program. A course builder's
    /// one handler is registered and called by this number.
    pub const fn code(self) -> u32 {
        self as u32
    }

    /// The kind a code names.
    #[doc(hidden)]
    pub const fn from_code(code: u32) -> Option<Kind> {
        match code {
            1 => Some(Kind::CourseBuilder),
            2 => Some(Kind::Interface),
            _ => None,
        }
    }

    /// The name a mod's manifest gives the kind: `course_builder` or `interface`.
    pub const fn name(self) -> &'static str {
        match self {
            Kind::CourseBuilder => "course_builder",
            Kind::Interface => "interface",
        }
    }

    /// The kind a manifest's name stands for.
    #[doc(hidden)]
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
