//! The one-line build status at the top of the Item panel: what the line being edited (or, in a mode
//! whose course a program builds, the course) stands at against what is shown, as a tone and a short
//! text. The panel draws it in a place of its own that is always there, so the text is cut to the
//! window's width (`fit`) and the whole of it is in its hover.

use super::road_apply::settle::Step;

/// The kind of state a status tells; the panel colours it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// What is shown is what the settings make.
    Done,
    /// The settings changed: what is shown is older.
    Pending,
    /// A build is running.
    Working,
    /// Something cannot be built.
    Failed,
    /// A line is being laid: the next point is awaited (not a fault, said in the plain colour).
    Laying,
}

/// A state and its words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub tone: Tone,
    pub text: String,
}

impl Status {
    fn new(tone: Tone, text: impl Into<String>) -> Self {
        Self {
            tone,
            text: text.into(),
        }
    }
}

/// How the preview of the stage's roads stands; none for a line that has no preview (not a road, or
/// the preview is off).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewFacts<'a> {
    /// How far the preview's build is (0 to 1), when one is running.
    pub building: Option<f32>,
    /// Why the roads as they are now cannot be previewed.
    pub problem: Option<&'a str>,
    /// Whether the picture shown is of the roads as they are now.
    pub current: bool,
}

/// What the status of a line is made from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineFacts<'a> {
    /// Whether the line has fewer points than its kind is built from (it was just begun).
    pub begun: bool,
    /// Why the line cannot be built (the line's own check).
    pub problem: Option<&'a str>,
    /// Whether what the line made is of its present points and settings.
    pub built: bool,
    /// How far an Apply's build of the roads is (0 to 1) and what it makes of them, when one is
    /// running.
    pub applying: Option<(f32, Step)>,
    /// Why the last Apply was refused after it was asked (until the line changes or another Apply
    /// starts).
    pub refused: Option<&'a str>,
    pub preview: Option<PreviewFacts<'a>>,
}

/// A fraction of 0 to 1 as "42%".
fn percent(fraction: f32) -> String {
    format!("{:.0}%", fraction.clamp(0.0, 1.0) * 100.0)
}

/// What a line just begun says until it has the points its kind needs.
pub const NEXT_POINT: &str = "Click the ground for the next point";

/// The status of a line: a build that is running comes first, then an Apply that was refused, then
/// a line still being laid, then what cannot be built, then whether what is shown is of the line as it is.
pub fn line_status(facts: LineFacts) -> Status {
    if let Some((done, step)) = facts.applying {
        let doing = match step {
            Step::Waiting => percent(done),
            Step::Laying => "laying the stage on the new roads".to_owned(),
            Step::Finishing => "writing the new stage".to_owned(),
            Step::Lines { done, of } => format!("the other lines built again, {done} of {of}"),
        };
        return Status::new(Tone::Working, format!("Applying: {doing}"));
    }
    if let Some(why) = facts.refused {
        return Status::new(Tone::Failed, format!("Not applied: {why}"));
    }
    if facts.begun {
        return Status::new(Tone::Laying, NEXT_POINT);
    }
    if let Some(why) = facts.problem {
        return Status::new(Tone::Failed, format!("Cannot be built: {why}"));
    }
    match facts.preview {
        Some(PreviewFacts {
            building: Some(done),
            ..
        }) => Status::new(
            Tone::Working,
            format!("Building the preview: {}", percent(done)),
        ),
        Some(PreviewFacts {
            problem: Some(why), ..
        }) if !facts.built => Status::new(Tone::Failed, format!("Preview cannot be made: {why}")),
        Some(PreviewFacts { current, .. }) if !facts.built => Status::new(
            Tone::Pending,
            if current {
                "Changed, not applied: the preview shows it"
            } else {
                "Changed, not applied: the preview follows"
            },
        ),
        _ if !facts.built => Status::new(Tone::Pending, "Changed, not applied"),
        _ => Status::new(Tone::Done, "Up to date: applied"),
    }
}

/// How a program-built course stands against the document's entries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CourseFacts {
    /// Built for the entries as they are.
    Current,
    /// Entries changed since (how many changes, 0 when it was asked for).
    Changed(usize),
    /// Being built again: how far, in percent.
    Building(u32),
}

/// What a course that waits for its build shows.
const SHOWN_IS_OLD: &str = "the course shown is the one built before";

/// The status of a program-built course; `refused` is why the last build was refused (until the
/// entries change or another build starts).
pub fn course_status(facts: CourseFacts, refused: Option<&str>) -> Status {
    if let (Some(why), false) = (refused, matches!(facts, CourseFacts::Building(_))) {
        return Status::new(Tone::Failed, format!("Not built: {why}"));
    }
    match facts {
        CourseFacts::Building(done) => Status::new(
            Tone::Working,
            format!("Building the course again: {}%", done.min(100)),
        ),
        CourseFacts::Changed(0) => {
            Status::new(Tone::Pending, format!("To be built again: {SHOWN_IS_OLD}"))
        }
        CourseFacts::Changed(1) => Status::new(
            Tone::Pending,
            format!("1 change is not built yet: {SHOWN_IS_OLD}"),
        ),
        CourseFacts::Changed(n) => Status::new(
            Tone::Pending,
            format!("{n} changes are not built yet: {SHOWN_IS_OLD}"),
        ),
        CourseFacts::Current => Status::new(Tone::Done, "Up to date: built"),
    }
}

/// What a cut text ends with.
const CUT: &str = "...";

/// `text` cut to what `width_of` measures as at most `room`, ending with "..." when it was cut (the
/// whole text when it fits; empty when not even the dots do). Cuts at a character, never inside one.
pub fn fit(text: &str, room: f32, width_of: impl Fn(&str) -> f32) -> String {
    if width_of(text) <= room {
        return text.to_owned();
    }
    if text.is_empty() {
        return String::new();
    }
    let ends: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
    let cut_at = |kept: usize| format!("{}{CUT}", text[..ends[kept]].trim_end());
    // The most characters that still fit with the dots: the width grows with the characters kept
    // (all of them cannot fit: the whole text did not).
    let (mut low, mut high) = (0, ends.len() - 1);
    while low < high {
        let middle = (low + high).div_ceil(2);
        if width_of(&cut_at(middle)) <= room {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    let cut = cut_at(low);
    if width_of(&cut) <= room {
        cut
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(problem: Option<&str>, built: bool) -> LineFacts<'_> {
        LineFacts {
            begun: false,
            problem,
            built,
            applying: None,
            refused: None,
            preview: None,
        }
    }

    fn preview(
        building: Option<f32>,
        problem: Option<&str>,
        current: bool,
    ) -> Option<PreviewFacts<'_>> {
        Some(PreviewFacts {
            building,
            problem,
            current,
        })
    }

    #[test]
    fn a_built_line_is_up_to_date() {
        let status = line_status(line(None, true));
        assert_eq!(status.tone, Tone::Done);
        assert_eq!(status.text, "Up to date: applied");
    }

    #[test]
    fn a_changed_line_is_not_applied() {
        let status = line_status(line(None, false));
        assert_eq!(status.tone, Tone::Pending);
        assert_eq!(status.text, "Changed, not applied");
    }

    #[test]
    fn a_problem_fails_and_says_why() {
        let status = line_status(line(Some("it has 1 point(s), it needs two"), false));
        assert_eq!(status.tone, Tone::Failed);
        assert_eq!(
            status.text,
            "Cannot be built: it has 1 point(s), it needs two"
        );
    }

    #[test]
    fn a_line_just_begun_asks_for_its_next_point_and_is_not_a_fault() {
        let facts = LineFacts {
            begun: true,
            preview: preview(None, Some("no road yet"), false),
            ..line(Some("it has 1 point(s), it needs 2"), false)
        };
        let status = line_status(facts);
        assert_eq!(status.tone, Tone::Laying);
        assert_eq!(status.text, NEXT_POINT);
    }

    #[test]
    fn an_apply_that_runs_comes_first_with_its_progress() {
        let facts = LineFacts {
            applying: Some((0.426, Step::Waiting)),
            preview: preview(Some(0.1), Some("x"), false),
            ..line(Some("y"), false)
        };
        let status = line_status(facts);
        assert_eq!(status.tone, Tone::Working);
        assert_eq!(status.text, "Applying: 43%");
        // Once the roads are built the line says what is made of them.
        let later = LineFacts {
            applying: Some((1.0, Step::Lines { done: 2, of: 5 })),
            ..line(None, false)
        };
        assert_eq!(
            line_status(later).text,
            "Applying: the other lines built again, 2 of 5"
        );
    }

    #[test]
    fn a_preview_build_shows_how_far_it_is() {
        let facts = LineFacts {
            preview: preview(Some(0.5), None, false),
            ..line(None, false)
        };
        let status = line_status(facts);
        assert_eq!(status.tone, Tone::Working);
        assert_eq!(status.text, "Building the preview: 50%");
    }

    #[test]
    fn progress_stays_within_zero_and_a_hundred() {
        let facts = |done| LineFacts {
            preview: preview(Some(done), None, false),
            ..line(None, false)
        };
        assert_eq!(line_status(facts(1.7)).text, "Building the preview: 100%");
        assert_eq!(line_status(facts(-0.2)).text, "Building the preview: 0%");
    }

    #[test]
    fn a_refused_preview_fails_with_its_reason() {
        let facts = LineFacts {
            preview: preview(None, Some("a bend is too tight"), false),
            ..line(None, false)
        };
        let status = line_status(facts);
        assert_eq!(status.tone, Tone::Failed);
        assert_eq!(status.text, "Preview cannot be made: a bend is too tight");
    }

    #[test]
    fn a_refused_preview_of_a_built_line_is_not_news() {
        // Another road is what changed: this line is as applied.
        let facts = LineFacts {
            preview: preview(None, Some("a bend is too tight"), false),
            ..line(None, true)
        };
        assert_eq!(line_status(facts).tone, Tone::Done);
    }

    #[test]
    fn a_changed_line_says_whether_the_preview_has_caught_up() {
        let status = |current| {
            line_status(LineFacts {
                preview: preview(None, None, current),
                ..line(None, false)
            })
        };
        assert_eq!(
            status(true).text,
            "Changed, not applied: the preview shows it"
        );
        assert_eq!(
            status(false).text,
            "Changed, not applied: the preview follows"
        );
        assert_eq!(status(true).tone, Tone::Pending);
    }

    #[test]
    fn a_course_says_what_it_stands_at() {
        assert_eq!(course_status(CourseFacts::Current, None).tone, Tone::Done);
        assert_eq!(
            course_status(CourseFacts::Changed(1), None).text,
            "1 change is not built yet: the course shown is the one built before"
        );
        assert_eq!(
            course_status(CourseFacts::Changed(3), None).text,
            "3 changes are not built yet: the course shown is the one built before"
        );
        assert_eq!(
            course_status(CourseFacts::Changed(0), None).text,
            "To be built again: the course shown is the one built before"
        );
        let building = course_status(CourseFacts::Building(250), None);
        assert_eq!(building.tone, Tone::Working);
        assert_eq!(building.text, "Building the course again: 100%");
    }

    #[test]
    fn a_refused_apply_fails_with_its_reason_until_the_line_changes() {
        let facts = LineFacts {
            refused: Some("the gates' posts: none"),
            ..line(None, false)
        };
        let status = line_status(facts);
        assert_eq!(status.tone, Tone::Failed);
        assert_eq!(status.text, "Not applied: the gates' posts: none");
        // An Apply that runs again comes first.
        let again = LineFacts {
            applying: Some((0.0, Step::Waiting)),
            ..facts
        };
        assert_eq!(line_status(again).tone, Tone::Working);
    }

    #[test]
    fn a_refused_course_build_fails_unless_one_runs() {
        let refused = course_status(CourseFacts::Changed(2), Some("the program failed"));
        assert_eq!(refused.tone, Tone::Failed);
        assert_eq!(refused.text, "Not built: the program failed");
        let running = course_status(CourseFacts::Building(10), Some("old"));
        assert_eq!(running.tone, Tone::Working);
    }

    /// One unit a character, as a test font.
    fn chars(text: &str) -> f32 {
        text.chars().count() as f32
    }

    #[test]
    fn a_text_that_fits_is_kept() {
        assert_eq!(fit("short", 5.0, chars), "short");
    }

    #[test]
    fn a_long_text_is_cut_with_dots_within_the_room() {
        let cut = fit("a long text that does not fit", 12.0, chars);
        assert_eq!(cut, "a long te...");
        assert!(chars(&cut) <= 12.0);
    }

    #[test]
    fn a_cut_does_not_leave_a_space_before_the_dots() {
        assert_eq!(fit("one two three", 10.0, chars), "one two...");
    }

    #[test]
    fn a_text_is_cut_at_a_character() {
        let cut = fit("ééééééééé", 6.0, chars);
        assert_eq!(cut, "ééé...");
    }

    #[test]
    fn no_room_for_the_dots_leaves_nothing() {
        assert_eq!(fit("anything", 2.0, chars), "");
        assert_eq!(fit("anything", 0.0, chars), "");
    }

    #[test]
    fn wide_characters_count_by_their_width() {
        let wide = |text: &str| text.chars().map(|c| if c == 'W' { 3.0 } else { 1.0 }).sum();
        let cut = fit("WWWWWWWW", 10.0, wide);
        assert_eq!(cut, "WW...");
        assert!(wide(&cut) <= 10.0);
    }
}
