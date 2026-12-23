use super::*;
use crate::race::pace_file::Phrase;
use crate::stage_edit::look::Look;
use crate::stage_edit::road_line::build;
use crate::stage_edit::road_sections::RoadSection;

const FILE: &str = "\
# Calls for the hills.

# The first bend.
[[forward]]
at = 120.0   # its entry
call = \"auto\"

[[forward]]
at = 300.0
call = \"caution\"
then = [\"over crest\"]   # blind
";

fn read() -> PaceDoc {
    PaceDoc::read("hills", FILE).unwrap()
}

fn note(at: f64, call: &str) -> Note {
    Note {
        at,
        to: None,
        call: Phrase::parse(call).unwrap(),
        then: Vec::new(),
        apart: false,
        anchor: None,
    }
}

#[test]
fn each_change_is_one_step_and_the_save_keeps_the_files_comments() {
    let mut doc = read();
    assert!(doc.had_file() && !doc.is_changed() && doc.steps() == 0);
    assert_eq!(doc.text().text, FILE);
    let mut moved = doc.notes(Direction::Forward).unwrap()[0].note.clone();
    moved.at = 130.0;
    doc.set_note(Direction::Forward, 0, moved).unwrap();
    assert_eq!(doc.add(Direction::Forward, note(200.0, "left 2")), Ok(1));
    doc.set_listed(Direction::Backward, true).unwrap();
    assert_eq!(doc.steps(), 3);
    assert!(doc.is_changed());
    let written = doc.text();
    assert!(written.kept);
    assert_eq!(
        written.text,
        "# Calls for the hills.\nbackward = []\n\n# The first bend.\n[[forward]]\nat = 130.0   # its entry\ncall = \"auto\"\n\n[[forward]]\nat = 200.0\ncall = \"left 2\"\n\n[[forward]]\nat = 300.0\ncall = \"caution\"\nthen = [\"over crest\"]   # blind\n"
    );
    // Undo takes the steps back one by one; redo does them again.
    assert!(doc.undo());
    assert_eq!(doc.notes(Direction::Backward), None);
    assert!(doc.undo());
    assert_eq!(doc.notes(Direction::Forward).unwrap().len(), 2);
    assert!(doc.redo());
    assert_eq!(doc.notes(Direction::Forward).unwrap().len(), 3);
    // Saved: the next save is written over what was saved, its new note's comment kept.
    doc.mark_saved(
        doc.text()
            .text
            .replace("at = 200.0\n", "at = 200.0   # new\n"),
    );
    assert!(!doc.is_changed());
    doc.remove(Direction::Forward, 0).unwrap();
    let text = doc.text().text;
    assert!(text.contains("at = 200.0   # new\n"), "{text}");
    assert!(!text.contains("# The first bend."), "{text}");
    // A refused change changes nothing and is no step.
    let steps = doc.steps();
    let mut bad = note(10.0, "auto");
    bad.then = vec![Phrase::parse("left 3").unwrap()];
    assert!(doc.add(Direction::Forward, bad).is_err());
    assert!(doc.remove(Direction::Backward, 4).is_err());
    assert_eq!(doc.steps(), steps);
}

#[test]
fn notes_changed_while_a_save_was_written_stay_unsaved_over_what_it_wrote() {
    let mut doc = read();
    assert_eq!(doc.add(Direction::Forward, note(200.0, "left 2")), Ok(1));
    // The save takes a copy; a note is put in while it is written.
    let mut written = doc.clone();
    assert_eq!(doc.add(Direction::Forward, note(250.0, "right 4")), Ok(2));
    assert!(!doc.same_notes(&written));
    written.mark_saved(written.text().text);
    doc.saved_as_in(&written);
    assert!(doc.is_changed());
    // The next save is written over the file that save left, with the note it had not.
    assert_eq!(doc.text().text.matches("[[forward]]").count(), 4);
    // The later note taken back: the notes are the saved ones.
    assert!(doc.undo());
    assert!(doc.same_notes(&written));
    assert!(!doc.is_changed());
    assert_eq!(doc.text().text, written.text().text);
}

#[test]
fn swapping_and_importing_are_one_step_each() {
    let mut doc = read();
    doc.swap_directions().unwrap();
    assert_eq!(doc.notes(Direction::Forward), None);
    assert_eq!(doc.notes(Direction::Backward).unwrap().len(), 2);
    let text = doc.text().text;
    assert!(text.contains("at = 120.0   # its entry\n") && text.contains("[[backward]]"));
    assert!(!text.contains("[[forward]]"));
    let imported = PaceFile {
        forward: Some(vec![note(50.0, "square left")]),
        backward: None,
    };
    doc.replace(&imported).unwrap();
    assert_eq!(doc.file(), imported);
    assert_eq!(doc.steps(), 2);
    assert!(doc.undo());
    assert_eq!(doc.notes(Direction::Backward).unwrap().len(), 2);
    // A file with notes out of order is not taken.
    let mut wrong = imported.clone();
    wrong.forward.as_mut().unwrap().push(note(10.0, "auto"));
    assert!(doc.replace(&wrong).unwrap_err().contains("note 2"));
}

#[test]
fn a_note_that_does_not_fit_names_its_number() {
    let mut doc = PaceDoc::new();
    assert!(!doc.has_file());
    doc.add(Direction::Forward, note(30.0, "auto")).unwrap();
    doc.add(Direction::Forward, note(50.0, "auto")).unwrap();
    let mut long = doc.notes(Direction::Forward).unwrap()[0].note.clone();
    long.to = Some(60.0);
    doc.set_note(Direction::Forward, 0, long).unwrap();
    let problem = doc.problem(Direction::Forward).unwrap();
    assert_eq!(problem.note, Some(1));
    let made = build(&straight(&[0, 100, 200, 300]), &settings()).unwrap();
    let misfits = doc.misfits(&made.image);
    assert_eq!(misfits.len(), 1);
    assert_eq!(misfits[0].0, Direction::Forward);
    assert_eq!(misfits[0].1.note, Some(1));
    assert!(
        doc.fits("hills", &made.image)
            .unwrap_err()
            .starts_with("stages/hills/pacenotes.toml: forward note 2: `at` 50 m is inside note 1")
    );
    doc.remove(Direction::Forward, 1).unwrap();
    assert_eq!(doc.fits("hills", &made.image), Ok(()));
}

fn point(x: i32) -> LinePoint {
    LinePoint::new(x * 1000, 0)
}

#[test]
fn points_are_found_again_after_they_were_put_in_taken_away_moved_or_turned_round() {
    let old: Vec<LinePoint> = [0, 100, 200, 300].map(point).to_vec();
    // One put in before the second.
    let new: Vec<LinePoint> = [0, 50, 100, 200, 300].map(point).to_vec();
    let map = map_points(&old, &new);
    assert_eq!(map.to, [Some(0), Some(2), Some(3), Some(4)]);
    assert!(!map.reversed);
    // The second taken away.
    let new: Vec<LinePoint> = [0, 200, 300].map(point).to_vec();
    assert_eq!(map_points(&old, &new).to, [Some(0), None, Some(1), Some(2)]);
    // The second moved.
    let new: Vec<LinePoint> = [0, 120, 200, 300].map(point).to_vec();
    assert_eq!(
        map_points(&old, &new).to,
        [Some(0), Some(1), Some(2), Some(3)]
    );
    // Turned round, the last moved too.
    let new: Vec<LinePoint> = [310, 200, 100, 0].map(point).to_vec();
    let map = map_points(&old, &new);
    assert!(map.reversed);
    assert_eq!(map.to, [Some(3), Some(2), Some(1), Some(0)]);
    // Two put in where one was taken away: that point is gone.
    let new: Vec<LinePoint> = [0, 90, 110, 200, 300].map(point).to_vec();
    assert_eq!(map_points(&old, &new).to, [Some(0), None, Some(3), Some(4)]);
}

fn settings() -> Road {
    let look = |texture| Look {
        kind: 4,
        texture,
        ..Look::default()
    };
    Road {
        first: RoadSection {
            road: look(0x44),
            verge: look(0x50),
            ..RoadSection::default()
        },
        ground: look(0x57),
        ..Road::default()
    }
}

fn straight(xs: &[i32]) -> Line {
    let mut line = Line::new(1, Spec::Road(settings()));
    line.points = xs.iter().map(|&x| point(x)).collect();
    line
}

fn main_road(xs: &[i32]) -> (MainRoad, CourseImage) {
    let line = straight(xs);
    let image = build(&line, &settings()).unwrap().image;
    (
        MainRoad {
            line,
            road: settings(),
        },
        image,
    )
}

/// A file of two notes on the road of `xs`, anchored where they are.
fn anchored(road: &MainRoad, image: &CourseImage) -> PaceDoc {
    let text = "[[forward]]\nat = 150.0\nto = 170.0\ncall = \"auto\"\n\n[[forward]]\nat = 250.0\ncall = \"finish\"\n";
    let mut doc = PaceDoc::read("hills", text).unwrap();
    assert_eq!(doc.anchor_loose(road, image), Ok(2));
    // Anchoring is no change of the player's, but the file has them when it is saved.
    assert!(!doc.is_changed() && doc.steps() == 0);
    assert!(doc.text().text.contains("anchor = { point = "));
    doc
}

fn ats(doc: &PaceDoc, direction: Direction) -> Vec<f64> {
    doc.notes(direction)
        .unwrap_or_default()
        .iter()
        .map(|n| n.note.at)
        .collect()
}

#[test]
fn notes_follow_their_road_when_it_is_made_again() {
    let (before, old) = main_road(&[0, 100, 200, 300, 400]);
    let mut doc = anchored(&before, &old);
    let first = doc.notes(Direction::Forward).unwrap()[0]
        .note
        .anchor
        .unwrap();
    assert_eq!(first.point, 1);
    // A point put in before the road's start: 50 m more road before the notes.
    let (after, new) = main_road(&[-50, 0, 100, 200, 300, 400]);
    let followed = doc.follow_road(Some(&before), &after, &old, &new).unwrap();
    assert_eq!(followed.moved, 2);
    assert_eq!(followed.lost, 0);
    let now = ats(&doc, Direction::Forward);
    assert!(
        (now[0] - 200.0).abs() < 1.0 && (now[1] - 300.0).abs() < 1.0,
        "{now:?}"
    );
    let first_now = &doc.notes(Direction::Forward).unwrap()[0].note;
    assert_eq!(first_now.anchor.unwrap().point, 2);
    // Its end kept its length.
    assert!((first_now.to.unwrap() - first_now.at - 20.0).abs() < 1.0e-9);
    assert_eq!(doc.steps(), 1);
    assert!(doc.undo());
    assert_eq!(ats(&doc, Direction::Forward), [150.0, 250.0]);
    // The same road made again: nothing moves, no step.
    let same = doc.follow_road(Some(&before), &before, &old, &old).unwrap();
    assert_eq!(same, Followed::default());
    assert_eq!(doc.steps(), 0);
}

#[test]
fn a_note_whose_point_is_gone_keeps_its_place_and_is_lost() {
    let (before, old) = main_road(&[0, 100, 200, 300, 400]);
    let mut doc = anchored(&before, &old);
    // The first note's point (100 m) taken away: it is lost where it was, the other follows.
    let (after, new) = main_road(&[0, 200, 300, 400]);
    let followed = doc.follow_road(Some(&before), &after, &old, &new).unwrap();
    assert_eq!(followed.lost, 1);
    let notes = doc.notes(Direction::Forward).unwrap();
    assert!(notes[0].lost && notes[0].note.anchor.is_none());
    assert_eq!(notes[0].note.at, 150.0);
    assert!(!notes[1].lost && notes[1].note.anchor.is_some());
    // Lost, it is not anchored again on its own, nor moved by the next Apply.
    assert_eq!(doc.anchor_loose(&after, &new), Ok(0));
    let followed = doc.follow_road(Some(&after), &after, &new, &new).unwrap();
    assert_eq!(followed.lost, 0);
    assert!(doc.notes(Direction::Forward).unwrap()[0].lost);
    // Placed again by hand, it is no longer lost.
    let mut placed = doc.notes(Direction::Forward).unwrap()[0].note.clone();
    placed.anchor = Some(Anchor {
        point: 0,
        from: 150_000,
    });
    doc.set_note(Direction::Forward, 0, placed).unwrap();
    assert!(!doc.notes(Direction::Forward).unwrap()[0].lost);
}

#[test]
fn a_road_turned_round_swaps_the_directions_at_the_same_places() {
    let (before, old) = main_road(&[0, 100, 200, 300, 400]);
    let mut doc = anchored(&before, &old);
    let (after, new) = main_road(&[400, 300, 200, 100, 0]);
    let followed = doc.follow_road(Some(&before), &after, &old, &new).unwrap();
    assert!(followed.swapped);
    assert_eq!(doc.notes(Direction::Forward), None);
    // The same road the same way: the backward route of the turned road.
    let now = ats(&doc, Direction::Backward);
    assert!(
        (now[0] - 150.0).abs() < 1.0 && (now[1] - 250.0).abs() < 1.0,
        "{now:?}"
    );
    let text = doc.text().text;
    assert!(
        text.contains("[[backward]]") && !text.contains("[[forward]]"),
        "{text}"
    );
}

#[test]
fn a_place_on_the_route_is_anchored_where_the_file_would_anchor_it() {
    let (road, image) = main_road(&[0, 100, 200, 300, 400]);
    let doc = anchored(&road, &image);
    let first = doc.notes(Direction::Forward).unwrap()[0].note.anchor;
    assert_eq!(
        anchor_at(&road, &image, Direction::Forward, 150.0),
        Ok(first)
    );
    let later = anchor_at(&road, &image, Direction::Forward, 160.0)
        .unwrap()
        .unwrap();
    let first = first.unwrap();
    assert_eq!(later.point, first.point);
    assert!(later.from > first.from);
}

#[test]
fn a_note_moved_past_another_keeps_the_list_in_order() {
    let mut doc = read();
    let mut moved = doc.notes(Direction::Forward).unwrap()[0].note.clone();
    let id = doc.notes(Direction::Forward).unwrap()[0].id;
    moved.at = 350.0;
    assert_eq!(doc.put_note(Direction::Forward, 0, moved), Ok(1));
    assert_eq!(ats(&doc, Direction::Forward), [300.0, 350.0]);
    assert_eq!(doc.notes(Direction::Forward).unwrap()[1].id, id);
    assert_eq!(doc.problem(Direction::Forward), None);
    assert_eq!(doc.steps(), 1);
    assert!(doc.undo());
    assert_eq!(ats(&doc, Direction::Forward), [120.0, 300.0]);
    assert!(
        doc.put_note(Direction::Forward, 5, note(1.0, "auto"))
            .is_err()
    );
}

#[test]
fn suggestions_taken_are_one_step_among_the_notes_or_in_their_place() {
    let mut doc = read();
    let taken = [note(200.0, "right 2"), note(400.0, "finish")];
    doc.take(Direction::Forward, &taken, false).unwrap();
    assert_eq!(doc.steps(), 1);
    let ats: Vec<f64> = doc
        .notes(Direction::Forward)
        .unwrap()
        .iter()
        .map(|n| n.note.at)
        .collect();
    assert_eq!(ats, [120.0, 200.0, 300.0, 400.0]);
    // The notes there keep their own comments.
    assert!(doc.text().text.contains("# The first bend."));
    doc.take(Direction::Backward, &taken, true).unwrap();
    assert_eq!(doc.notes(Direction::Backward).unwrap().len(), 2);
    doc.take(Direction::Forward, &taken, true).unwrap();
    assert_eq!(doc.notes(Direction::Forward).unwrap().len(), 2);
    assert_eq!(doc.steps(), 3);
    // A list the file cannot hold (two notes at one place overlapping) changes nothing.
    let mut long = note(390.0, "auto");
    long.to = Some(420.0);
    assert!(doc.take(Direction::Forward, &[long], false).is_err());
    assert_eq!(doc.steps(), 3);
    assert!(doc.undo() && doc.undo() && doc.undo());
    assert_eq!(doc.notes(Direction::Forward).unwrap().len(), 2);
    assert!(doc.notes(Direction::Backward).is_none());
}

fn held(id: u32, at: f64, to: Option<f64>) -> DocNote {
    DocNote {
        id,
        note: Note {
            to,
            ..note(at, "auto")
        },
        lost: false,
    }
}

#[test]
fn a_note_run_into_the_next_by_following_ends_at_the_next_ones_start() {
    let mut list = vec![
        held(1, 100.0, Some(150.002)),
        held(2, 150.0, Some(170.0)),
        held(3, 170.0, None),
        held(4, 200.0, Some(260.0)),
        held(5, 250.0, None),
    ];
    // Note 4 ran into note 5 before the road was made again: that is the player's to put right.
    let shortened = end_at_next(&mut list, &[4].into());
    assert_eq!(shortened, 1);
    let ends: Vec<Option<f64>> = list.iter().map(|n| n.note.to).collect();
    assert_eq!(
        ends,
        [Some(150.0), Some(170.0), None, Some(260.0), None],
        "{ends:?}"
    );
}

#[test]
fn notes_a_moved_finish_leaves_past_the_routes_end_are_told_not_moved_away() {
    let (before, old) = main_road(&[0, 100, 200, 300, 400]);
    let text = "[[forward]]\nat = 150.0\ncall = \"auto\"\n\n[[forward]]\nat = 380.0\nto = 440.0\ncall = \"finish\"\n";
    let mut doc = PaceDoc::read("hills", text).unwrap();
    assert_eq!(doc.anchor_loose(&before, &old), Ok(2));
    assert!(doc.outside(&old).is_empty());
    // The same line with its road ending at its points: the finish comes 56 m back, and the
    // second note's end is now past the route's end.
    let mut line = before.line.clone();
    crate::stage_edit::line_tool::set_ends_at_points(&mut line, true);
    let Spec::Road(road) = line.spec else {
        unreachable!()
    };
    let new = build(&line, &road).unwrap().image;
    let after = MainRoad { line, road };
    doc.follow_road(Some(&before), &after, &old, &new).unwrap();
    let outside = doc.outside(&new);
    assert_eq!(outside.len(), 1, "{outside:?}");
    assert_eq!((outside[0].0, outside[0].1), (Direction::Forward, 1));
    assert!(
        outside[0].2.contains("past the route's end"),
        "{}",
        outside[0].2
    );
    // It stays where its road took it (its place on the ground), not moved inside the route.
    let to = doc.notes(Direction::Forward).unwrap()[1].note.to.unwrap();
    assert!(to > 340.0, "{to}");
}

#[test]
fn the_notes_before_the_start_are_deleted_in_one_step_that_undo_takes_back() {
    let mut doc = read();
    doc.set_listed(Direction::Backward, true).unwrap();
    assert_eq!(doc.before_start(), 0);
    assert_eq!(doc.remove_before_start(), Ok(0));
    // A start line moved along the road leaves notes behind it, as the road's follow does.
    for (direction, at) in [(Direction::Forward, -56.2), (Direction::Backward, -3.0)] {
        if let Some(list) = doc.lists.get_mut(direction) {
            list.insert(
                0,
                DocNote {
                    id: 90,
                    note: note(at, "auto"),
                    lost: false,
                },
            );
        }
    }
    let steps = doc.steps();
    assert_eq!(doc.before_start(), 2);
    assert_eq!(doc.remove_before_start(), Ok(2));
    assert_eq!(doc.steps(), steps + 1);
    assert_eq!(doc.before_start(), 0);
    // The notes on the route are as they were.
    assert_eq!(doc.notes(Direction::Forward).unwrap().len(), 2);
    assert_eq!(doc.notes(Direction::Backward).unwrap().len(), 0);
    assert!(doc.undo());
    assert_eq!(doc.before_start(), 2);
    assert!(doc.redo());
    assert_eq!(doc.before_start(), 0);
}
