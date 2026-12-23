//! The suggested calls (`rc2k_core::race::pace_suggest`) run on the game's own 36 stages, both
//! ways, and set against the calls the stages have (read as a pace file, `race::pace_import`):
//! the shares of each kind of call, the game's corners the finder finds (the same side, where they
//! overlap) and the grades the game gives both. Needs a game install (`RC2K_GOLDEN_INSTALL`); the
//! table it prints is the one the finder's constants were tuned on.

use super::pace_notes_check::{OnFile, install, unpacked};
use rc2k_core::race::pace_file::CourseRoute;
use rc2k_core::race::pace_file::{Corner, Direction, Note, Phrase, Route, Side};
use rc2k_core::race::pace_import::notes_of;
use rc2k_core::race::pace_suggest::suggest;
use rc2k_core::stage_edit::image::CourseImage;

/// What a note is, for the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Head {
    Auto,
    Graded,
    Square,
    Hairpin,
    TightHairpin,
    Other,
}

/// A note on its route: the checkpoints it runs over, its head, its side and grade (an auto
/// corner's as the game grades it) and its words.
#[derive(Clone, Debug)]
struct Called {
    from: usize,
    to: usize,
    head: Head,
    side: Option<Side>,
    grade: Option<u8>,
    long: bool,
    words: Vec<Phrase>,
    /// The turn over the note (degrees, from the heading before its start to that after its end).
    turn: f64,
}

/// The codes of the words the table counts.
const FINISH: u8 = 0x2F;
const OPENS: u8 = 0x30;
const TIGHTENS: u8 = 0x32;
const CREST: u8 = 0x41;
const JUMP: u8 = 0x42;
const JUNCTION: u8 = 0x44;
const WATER: u8 = 0x45;
const BRIDGE: u8 = 0x47;

impl Called {
    fn says(&self, code: u8) -> bool {
        self.words.iter().any(|p| match *p {
            Phrase::Word(c) => c == code,
            Phrase::Before(_, noun) => noun == code,
            Phrase::Corner(_) => false,
        })
    }

    fn is_corner(&self) -> bool {
        self.head != Head::Other
    }
}

fn called(notes: &[Note], stage: &OnFile, route: &Route) -> Vec<Called> {
    let start = route.start.unwrap();
    let count = route.distances.len();
    let checkpoint_at = |m: f64| {
        let units = (m * 65536.0).round() as u64;
        (start..count)
            .find(|&k| u64::from(route.distances[k] - route.distances[start]) >= units)
            .unwrap_or(count - 1)
    };
    notes
        .iter()
        .map(|n| {
            let from = checkpoint_at(n.at);
            let to = n.to.map_or(from, checkpoint_at);
            let words: Vec<Phrase> = std::iter::once(n.call).chain(n.then.clone()).collect();
            let (head, side, grade, long) = match n.call {
                Phrase::Corner(Corner::Auto) => {
                    let length = stage.distances[to] - stage.distances[from];
                    let turn = stage.angles[to].wrapping_sub(stage.angles[from.saturating_sub(1)]);
                    let code = rc2k_core::race::pace::corner(length, turn).code;
                    let side = if code & 0x10 != 0 {
                        Side::Right
                    } else {
                        Side::Left
                    };
                    (
                        Head::Auto,
                        Some(side),
                        Some((code & 7) as u8),
                        code & 8 != 0,
                    )
                }
                Phrase::Corner(Corner::Graded { side, grade, long }) => {
                    (Head::Graded, Some(side), Some(grade), long)
                }
                Phrase::Corner(Corner::Square(side)) => (Head::Square, Some(side), None, false),
                Phrase::Corner(Corner::Hairpin(side)) => (Head::Hairpin, Some(side), None, false),
                Phrase::Corner(Corner::TightHairpin(side)) => {
                    (Head::TightHairpin, Some(side), None, false)
                }
                _ => (Head::Other, None, None, false),
            };
            let turn = f64::from(
                stage.angles[to].wrapping_sub(stage.angles[from.saturating_sub(1)]) as i32,
            ) * 360.0
                / 4_294_967_296.0;
            Called {
                from,
                to,
                head,
                side,
                grade,
                long,
                words,
                turn,
            }
        })
        .collect()
}

/// The counts the table adds up, for the game's calls or the suggested ones.
#[derive(Default)]
struct Tally {
    notes: usize,
    heads: [usize; 6],
    grades: [usize; 5],
    long: usize,
    tightens: usize,
    opens: usize,
    crest: usize,
    jump: usize,
    junction: usize,
    water: usize,
    bridge: usize,
    finish: usize,
    other: usize,
}

impl Tally {
    fn add(&mut self, notes: &[Called]) {
        for n in notes {
            self.notes += 1;
            self.heads[n.head as usize] += 1;
            if n.head == Head::Auto {
                self.grades[usize::from(n.grade.unwrap()) - 1] += 1;
            }
            self.long += usize::from(n.long);
            self.tightens += usize::from(n.says(TIGHTENS));
            self.opens += usize::from(n.says(OPENS));
            self.crest += usize::from(n.says(CREST));
            self.jump += usize::from(n.says(JUMP));
            self.junction += usize::from(n.says(JUNCTION));
            self.water += usize::from(n.says(WATER));
            self.bridge += usize::from(n.says(BRIDGE));
            self.finish += usize::from(n.says(FINISH));
            let counted = [FINISH, CREST, JUMP, JUNCTION, WATER, BRIDGE];
            if n.head == Head::Other && !counted.iter().any(|&c| n.says(c)) {
                self.other += 1;
            }
        }
    }
}

/// A row of the table: its name and the count it reads.
type Field = (&'static str, fn(&Tally) -> usize);

/// How the suggested corners meet the game's.
#[derive(Default)]
struct Matching {
    game_corners: usize,
    ours: usize,
    found: usize,
    same_head: usize,
    /// Auto against auto: the same grade, one apart.
    graded_pairs: usize,
    same_grade: usize,
    grade_near: usize,
    /// |our start - the game's start| in metres, of every pair.
    offsets: Vec<f64>,
    /// Our start less the game's, our end less the game's, in metres, of every pair.
    starts: Vec<f64>,
    ends: Vec<f64>,
    /// The pairs by the game's head (rows) and ours (columns).
    kinds: [[usize; 6]; 6],
    /// The turn (degrees) and length (metres) of our note, for each of the game's heads.
    shapes: [Vec<(f64, f64)>; 6],
    crests_game: usize,
    crests_found: usize,
    crests_ours: usize,
    /// At each of the game's crests and jumps: the sharpest top near it (the grade's fall) and
    /// where it is from the note's start (checkpoints); and the fall at every checkpoint.
    crest_falls: Vec<(f64, f64, bool)>,
    all_falls: Vec<f64>,
}

/// The suggested corners paired with the game's: each game corner with the suggested one of the
/// same side that overlaps it most (one each).
fn pair(game: &[Called], ours: &[Called], route: &Route, heights: &[f64], m: &mut Matching) {
    let metres = |k: usize| f64::from(route.distances[k]) / 65536.0;
    let mut used = vec![false; ours.len()];
    for g in game.iter().filter(|c| c.is_corner()) {
        m.game_corners += 1;
        let overlap = |o: &Called| {
            let lo = g.from.max(o.from) as i64;
            let hi = g.to.min(o.to) as i64;
            hi - lo + 1
        };
        let best = ours
            .iter()
            .enumerate()
            .filter(|(i, o)| !used[*i] && o.is_corner() && o.side == g.side && overlap(o) >= 0)
            .max_by_key(|(_, o)| overlap(o));
        let Some((i, o)) = best else { continue };
        used[i] = true;
        m.found += 1;
        m.same_head += usize::from(o.head == g.head);
        m.offsets.push((metres(o.from) - metres(g.from)).abs());
        m.starts.push(metres(o.from) - metres(g.from));
        m.ends.push(metres(o.to) - metres(g.to));
        m.kinds[g.head as usize][o.head as usize] += 1;
        m.shapes[g.head as usize].push((o.turn, metres(o.to) - metres(o.from)));
        if g.head == Head::Auto && o.head == Head::Auto {
            m.graded_pairs += 1;
            let (a, b) = (g.grade.unwrap(), o.grade.unwrap());
            m.same_grade += usize::from(a == b);
            m.grade_near += usize::from(a.abs_diff(b) <= 1);
        }
    }
    m.ours += ours.iter().filter(|c| c.is_corner()).count();
    // Crests and jumps: within 4 checkpoints (about 30 m).
    let tops = |list: &[Called]| -> Vec<usize> {
        list.iter()
            .filter(|c| c.says(CREST) || c.says(JUMP))
            .map(|c| c.from)
            .collect()
    };
    let (g, o) = (tops(game), tops(ours));
    let fall = |k: usize| -> f64 {
        let reach = 20.0;
        let n = route.distances.len();
        let d = |a: usize, b: usize| f64::from(route.distances[b] - route.distances[a]) / 65536.0;
        let before = (0..k).rev().find(|&j| d(j, k) >= reach);
        let after = (k + 1..n).find(|&j| d(k, j) >= reach);
        match (before, after) {
            (Some(b), Some(a)) => {
                (heights[k] - heights[b]) / d(b, k) + (heights[k] - heights[a]) / d(k, a)
            }
            _ => 0.0,
        }
    };
    for k in 0..route.distances.len() {
        m.all_falls.push(fall(k));
    }
    for c in game.iter().filter(|c| c.says(CREST) || c.says(JUMP)) {
        let lo = c.from.saturating_sub(6);
        let hi = (c.to + 6).min(route.distances.len() - 1);
        let best = (lo..=hi)
            .max_by(|&a, &b| fall(a).total_cmp(&fall(b)))
            .unwrap();
        m.crest_falls
            .push((fall(best), best as f64 - c.from as f64, c.says(JUMP)));
    }
    m.crests_game += g.len();
    m.crests_ours += o.len();
    m.crests_found += g
        .iter()
        .filter(|&&k| o.iter().any(|&j| j.abs_diff(k) <= 4))
        .count();
}

fn share(n: usize, of: usize) -> String {
    if of == 0 {
        "-".to_owned()
    } else {
        format!("{:.1} %", n as f64 * 100.0 / of as f64)
    }
}

/// The table: the finder on every route of the game's stages against the stages' own calls.
#[test]
#[ignore = "needs a game install (RC2K_GOLDEN_INSTALL)"]
fn suggested_calls_against_the_game_stages_calls() {
    let mut levels: Vec<_> = std::fs::read_dir(install().join("files/levels"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    levels.sort();
    let (mut game, mut ours) = (Tally::default(), Tally::default());
    let mut m = Matching::default();
    let (mut routes, mut left_out) = (0, 0);
    for level in levels {
        let stage = level
            .file_name()
            .and_then(|n| n.to_str()?.strip_prefix("LEVEL")?.parse::<u32>().ok());
        if stage.is_none_or(|n| n < 21) {
            continue;
        }
        let file = std::fs::read(level.join("CDAT00C.SQ")).unwrap();
        let image = CourseImage::parse(&unpacked(&file)).unwrap();
        for direction in Direction::ALL {
            let on_file = OnFile::new(&image, direction.marker_kind());
            let route = Route::of_course(&image, direction);
            let (real, _) = notes_of(&image, direction);
            let suggested = suggest(&image, direction, &[]);
            left_out += suggested.left_out.len();
            for line in &suggested.left_out {
                println!("LEFT OUT {}: {line}", level.display());
            }
            let real = called(&real, &on_file, &route);
            let mine = called(&suggested.notes(), &on_file, &route);
            game.add(&real);
            ours.add(&mine);
            let heights: Vec<f64> = rc2k_core::race::pace_suggest::route_points(&image, direction)
                .0
                .iter()
                .map(|p| f64::from(p[1]) / 65536.0)
                .collect();
            pair(&real, &mine, &route, &heights, &mut m);
            routes += 1;
            println!(
                "ROUTE {} {}: {} game notes ({} corners), {} suggested ({} corners)",
                level.display(),
                direction.key(),
                real.len(),
                real.iter().filter(|c| c.is_corner()).count(),
                mine.len(),
                mine.iter().filter(|c| c.is_corner()).count()
            );
        }
    }
    assert_eq!(routes, 72);
    let row = |what: &str, g: usize, gof: usize, o: usize, oof: usize| {
        println!(
            "| {what} | {g} | {} | {o} | {} |",
            share(g, gof),
            share(o, oof)
        );
    };
    println!("| Call | Game | Game share | Suggested | Suggested share |");
    println!("| --- | --- | --- | --- | --- |");
    row("notes", game.notes, game.notes, ours.notes, ours.notes);
    let names = [
        "auto corner",
        "graded corner",
        "square",
        "hairpin",
        "tight hairpin",
        "no corner",
    ];
    for (k, name) in names.iter().enumerate() {
        row(name, game.heads[k], game.notes, ours.heads[k], ours.notes);
    }
    let autos = |t: &Tally| t.heads[Head::Auto as usize];
    for g in 0..5 {
        row(
            &format!("auto graded {}", g + 1),
            game.grades[g],
            autos(&game),
            ours.grades[g],
            autos(&ours),
        );
    }
    let fields: [Field; 11] = [
        ("long", |t| t.long),
        ("tightens", |t| t.tightens),
        ("opens", |t| t.opens),
        ("crest", |t| t.crest),
        ("jump", |t| t.jump),
        ("junction", |t| t.junction),
        ("water", |t| t.water),
        ("bridge", |t| t.bridge),
        ("finish", |t| t.finish),
        ("other words alone", |t| t.other),
        ("all notes", |t| t.notes),
    ];
    for (name, f) in fields {
        row(name, f(&game), game.notes, f(&ours), ours.notes);
    }
    let mut offsets = m.offsets.clone();
    offsets.sort_by(f64::total_cmp);
    let median = offsets.get(offsets.len() / 2).copied().unwrap_or(0.0);
    let within = |d: f64| offsets.iter().filter(|&&o| o <= d).count();
    println!(
        "MATCH: {} of the game's {} corners found ({}); {} of our {} corners are the game's ({}); the same kind of corner {} of {}",
        m.found,
        m.game_corners,
        share(m.found, m.game_corners),
        m.found,
        m.ours,
        share(m.found, m.ours),
        m.same_head,
        m.found
    );
    println!(
        "GRADES: auto against auto {} pairs, the same grade {} ({}), within one {} ({})",
        m.graded_pairs,
        m.same_grade,
        share(m.same_grade, m.graded_pairs),
        m.grade_near,
        share(m.grade_near, m.graded_pairs)
    );
    println!(
        "PLACES: start apart median {median:.1} m; within 8 m {} ({}), within 16 m {} ({})",
        within(8.0),
        share(within(8.0), offsets.len()),
        within(16.0),
        share(within(16.0), offsets.len())
    );
    println!(
        "CRESTS: the game's {} crests and jumps, {} found within 4 checkpoints; {} suggested",
        m.crests_game, m.crests_found, m.crests_ours
    );
    println!("LEFT OUT: {left_out} suggestions the routes could not take");
    // What the constants were tuned to (2026-12-18: 80.9 % found, 80.8 % of ours the game's, the
    // same grade 73.9 %, within one 98.5 %): a change of the finder that loses much of it shows.
    assert!(
        m.found * 100 >= m.game_corners * 75,
        "found {} of {}",
        m.found,
        m.game_corners
    );
    assert!(
        m.found * 100 >= m.ours * 75,
        "{} of our {} found",
        m.found,
        m.ours
    );
    assert!(
        m.grade_near * 100 >= m.graded_pairs * 95,
        "graded within one {}",
        m.grade_near
    );
    assert_eq!(left_out, 0);
    let quantiles = |mut v: Vec<f64>| -> String {
        v.sort_by(f64::total_cmp);
        if v.is_empty() {
            return "-".to_owned();
        }
        [0.1, 0.25, 0.5, 0.75, 0.9]
            .map(|q| format!("{:.0}", v[((v.len() - 1) as f64 * q) as usize]))
            .join(" / ")
    };
    println!(
        "OFFSETS (ours less the game's, metres, 10/25/50/75/90 %): start {}; end {}",
        quantiles(m.starts.clone()),
        quantiles(m.ends.clone())
    );
    println!(
        "CREST FALLS at the game's crests: {}; jumps: {}; where (checkpoints from the note's start): {}; every checkpoint 50/90/99/99.9 %: {}",
        quantiles(
            m.crest_falls
                .iter()
                .filter(|c| !c.2)
                .map(|c| c.0 * 100.0)
                .collect()
        ),
        quantiles(
            m.crest_falls
                .iter()
                .filter(|c| c.2)
                .map(|c| c.0 * 100.0)
                .collect()
        ),
        quantiles(m.crest_falls.iter().map(|c| c.1).collect()),
        {
            let mut v = m.all_falls.clone();
            v.sort_by(f64::total_cmp);
            [0.5, 0.9, 0.99, 0.999]
                .map(|q| format!("{:.1}", v[((v.len() - 1) as f64 * q) as usize] * 100.0))
                .join(" / ")
        }
    );
    for (g, row) in m.kinds.iter().enumerate() {
        println!("KINDS game {}: ours {:?}", names[g], row);
    }
    for (g, shapes) in m.shapes.iter().enumerate() {
        println!(
            "SHAPE game {} ({}): our turn {} degrees; our length {} m",
            names[g],
            shapes.len(),
            quantiles(shapes.iter().map(|s| s.0.abs()).collect()),
            quantiles(shapes.iter().map(|s| s.1).collect())
        );
    }
}
