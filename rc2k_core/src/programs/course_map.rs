//! Whether a course a program built has a map of its own, and what the player is told when the
//! program says it should have one and has none: the stage page then shows the first stage's
//! picture and the race the first stage's map, which do not show the course, so the game says so
//! (a mod's notice naming the mod, the course and the program's reason) rather than leave it
//! unexplained. A course with no map and no reason lies on its first stage's ground, whose map is
//! its own.

use rc2k_program::built::Parts;

/// The map a built course is raced with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CourseMap<'a> {
    /// The course's own, which the program made.
    Own,
    /// The first stage's, which the course's is (the program made none and gave no reason).
    FirstStage,
    /// The first stage's in place of the course's own, which the program could not make: why.
    Missing { reason: &'a str },
}

/// The map the course of these parts is raced with.
pub fn of(parts: &Parts) -> CourseMap<'_> {
    match (&parts.map, &parts.no_map) {
        (Some(_), _) => CourseMap::Own,
        (None, Some(reason)) => CourseMap::Missing { reason },
        (None, None) => CourseMap::FirstStage,
    }
}

/// What goes in the notice of a course with no map of its own: the mod, the course and why.
pub fn missing_detail(mod_id: &str, course: &str, reason: &str) -> String {
    format!("mod {mod_id}, {course}: {reason}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_course_without_its_map_is_told_only_when_the_program_gives_why() {
        let mut parts = Parts::default();
        assert_eq!(of(&parts), CourseMap::FirstStage);
        parts.no_map = Some("the stages' maps cannot be joined".to_owned());
        assert_eq!(
            of(&parts),
            CourseMap::Missing {
                reason: "the stages' maps cannot be joined"
            }
        );
        parts.map = Some(rc2k_program::built::Map::default());
        assert_eq!(of(&parts), CourseMap::Own);
        assert_eq!(
            missing_detail("connected", "connected:connected stage 2", "no land"),
            "mod connected, connected:connected stage 2: no land"
        );
    }
}
