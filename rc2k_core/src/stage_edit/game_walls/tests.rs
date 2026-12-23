use super::*;
use crate::stage_edit::build::TWO_SIDED;
use crate::stage_edit::image::HEADER;
use crate::stage_edit::look::AddedFace;
use crate::stage_edit::texture_sets::TextureId;

/// A course being built: points and faces.
struct Course {
    image: CourseImage,
}

impl Course {
    fn new() -> Self {
        Self {
            image: CourseImage {
                pictures: Default::default(),
                header: [0; HEADER],
                points: Vec::new(),
                faces: Vec::new(),
            },
        }
    }

    fn point(&mut self, x: f64, y: f64, z: f64) -> u32 {
        let fixed = |m: f64| (m * f64::from(UNIT)).round() as i32;
        let p = [fixed(x), fixed(y), fixed(z)];
        if let Some(n) = self.image.points.iter().position(|q| *q == p) {
            return n as u32;
        }
        self.image.points.push(p);
        (self.image.points.len() - 1) as u32
    }

    fn face(&mut self, kind: u8, texture: u16, corners: [u32; 4]) {
        let look = Look {
            kind,
            texture,
            ..Look::default()
        };
        self.image
            .faces
            .push(AddedFace::new(look, corners, None).to_bytes());
    }

    /// A wall along +x at `z`, from `x0`, of `pieces` pieces `length` long: piece k's layers from the
    /// ground up are `cells(k)` (texture, order, height), the corners listed as a wall line lists
    /// them (top left, top right, bottom left, bottom right walked along +x); `two_sided` draws them
    /// from both sides.
    fn wall(
        &mut self,
        x0: f64,
        z: f64,
        pieces: usize,
        length: f64,
        two_sided: bool,
        cells: impl Fn(usize) -> Vec<(u16, u8, f64)>,
    ) {
        for k in 0..pieces {
            let (a, b) = (x0 + k as f64 * length, x0 + (k + 1) as f64 * length);
            let mut y = 0.0;
            for (texture, order, height) in cells(k) {
                let corners = [
                    self.point(a, y + height, z),
                    self.point(b, y + height, z),
                    self.point(a, y, z),
                    self.point(b, y, z),
                ];
                let sides = if two_sided { TWO_SIDED } else { 0 };
                self.face(sides | order, texture, corners);
                y += height;
            }
        }
    }
}

/// A road along x at z = 0 from 0 to `to` metres, as places.
fn road(to: f64) -> Vec<[f64; 2]> {
    (0..=(to / 5.0) as usize)
        .map(|k| [k as f64 * 5.0, 0.0])
        .collect()
}

/// The walls along that road, every texture a picture of its own.
fn walls(image: &CourseImage, to: f64) -> StageWalls {
    scan_near(image, &road(to), &|t| t)
}

/// The stage's textures are the game's kinds 100 times their numbers.
fn game_picture(texture: u16) -> Result<Picture, String> {
    match texture {
        0 => Err("no texture".to_owned()),
        t => Ok(Picture::game(u32::from(t) * 100)),
    }
}

#[test]
fn a_fence_of_two_alternating_pictures_along_the_road_is_one_exact_kind() {
    let mut course = Course::new();
    course.wall(0.0, 6.0, 20, 8.0, true, |k| {
        vec![(1 + (k % 2) as u16, 0, 1.5)]
    });
    let found = walls(&course.image, 200.0);
    assert_eq!(found.kinds.len(), 1, "{found:?}");
    let kind = &found.kinds[0];
    assert_eq!(kind.round.len(), 2);
    assert_eq!((kind.pieces, kind.runs), (20, 1));
    assert_eq!(kind.heights, vec![1500]);
    assert_eq!(kind.spacing, 8000);
    assert_eq!(found.loose(), 0);
    assert_eq!(kind.at, [4.0, 0.0, 6.0]);
    let (preset, fit) = kind.preset("Test", &game_picture);
    assert_eq!(fit, Fit::Exact);
    let preset = preset.unwrap();
    assert_eq!(preset.layers.len(), 1);
    let kinds: Vec<Option<u32>> = preset.layers[0].columns.iter().map(Picture::kind).collect();
    assert_eq!(kinds, vec![Some(100), Some(200)]);
    assert_eq!(preset.spacing, 8000);
    assert_eq!(preset.thickness, 0);
}

#[test]
fn a_wall_far_from_the_road_is_not_one_of_its_walls() {
    let mut course = Course::new();
    course.wall(0.0, NEAR_ROAD + 30.0, 20, 8.0, true, |_| vec![(1, 0, 1.5)]);
    assert!(walls(&course.image, 200.0).kinds.is_empty());
}

#[test]
fn a_kerb_and_a_short_row_are_no_walls() {
    let mut course = Course::new();
    course.wall(0.0, 6.0, 20, 8.0, true, |_| vec![(1, 0, 0.2)]);
    course.wall(0.0, -6.0, LEAST_PIECES - 1, 8.0, true, |_| {
        vec![(2, 0, 1.5)]
    });
    let found = walls(&course.image, 200.0);
    assert!(found.kinds.is_empty());
    assert_eq!(found.left[&Left::Low], 20);
    assert_eq!(found.left[&Left::Mixed], LEAST_PIECES - 1);
}

#[test]
fn the_same_wall_walked_the_other_way_is_the_same_kind() {
    // The pattern met from its other end, each picture turned to look the same.
    let mut course = Course::new();
    course.wall(0.0, 6.0, 12, 8.0, true, |k| {
        vec![(1 + (k % 2) as u16, 0, 1.5)]
    });
    let first = walls(&course.image, 100.0).kinds[0].round.clone();
    let back: Vec<Column> = first
        .iter()
        .rev()
        .map(|c| c.iter().map(|&(t, o)| (t, walked_back(o))).collect())
        .collect();
    assert_eq!(first_turn(&back), first);
    // Started at its other column, too.
    let turned = vec![first[1].clone(), first[0].clone()];
    assert_eq!(first_turn(&turned), first);
}

#[test]
fn a_hedge_whose_crowns_come_and_go_is_laid_whole_and_told_so() {
    let mut course = Course::new();
    // A hedge 1.5 m high with a crown 0.8 m high on two pieces of three.
    course.wall(0.0, 6.0, 24, 8.0, true, |k| {
        let mut cells = vec![(1, 0, 1.5)];
        if k % 3 != 0 {
            cells.push((2, 0, 0.8));
        }
        cells
    });
    let found = walls(&course.image, 200.0);
    assert_eq!(found.kinds.len(), 1, "{found:?}");
    let kind = &found.kinds[0];
    assert_eq!(kind.round, vec![vec![(1, 0), (2, 0)]]);
    assert_eq!(kind.heights, vec![1500, 813]);
    assert_eq!(kind.lacking, 33);
    let (preset, fit) = kind.preset("Hedge", &game_picture);
    assert_eq!(preset.unwrap().layers.len(), 2);
    match fit {
        Fit::Near(why) => assert!(why[0].contains("33%"), "{why:?}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_whole_round_takes_the_most_common_pictures_and_needs_each_column_whole_once() {
    let c = |cells: &[(u16, u8)]| Some(cells.to_vec());
    let columns = vec![
        c(&[(1, 0), (5, 0)]),
        c(&[(2, 0)]),
        c(&[(1, 0), (5, 0)]),
        c(&[(2, 0), (6, 0)]),
        c(&[(1, 0), (7, 0)]),
        c(&[(2, 0), (6, 0)]),
    ];
    let whole = whole_round(&columns, 2).unwrap();
    assert_eq!(
        whole.round,
        vec![vec![(1, 0), (5, 0)], vec![(2, 0), (6, 0)]]
    );
    assert_eq!((whole.lacking, whole.varied), (1, 1));
    // The second column never has its crown: no whole round.
    let bare = vec![
        c(&[(1, 0), (5, 0)]),
        c(&[(2, 0)]),
        c(&[(1, 0), (5, 0)]),
        c(&[(2, 0)]),
    ];
    assert_eq!(whole_round(&bare, 2), None);
}

#[test]
fn a_wall_drawn_from_one_side_is_near_and_two_faces_back_to_back_are_both_sides() {
    let mut one = Course::new();
    one.wall(0.0, 6.0, 12, 8.0, false, |_| vec![(1, 0, 1.5)]);
    let kind = walls(&one.image, 100.0).kinds[0].clone();
    assert_eq!(kind.one_sided, 100);
    // Laid as the game has it: one side only, which is exact.
    let (preset, fit) = kind.preset("A", &game_picture);
    assert!(preset.unwrap().one_sided);
    assert_eq!(fit, Fit::Exact);
    // Most of a kind one-sided is laid one-sided, the rest told; most of it two-sided is laid
    // two-sided, the one-sided rest told.
    let mut mostly = kind.clone();
    mostly.one_sided = 75;
    let (preset, fit) = mostly.preset("A", &game_picture);
    assert!(preset.unwrap().one_sided);
    assert!(matches!(&fit, Fit::Near(w) if w[0].contains("25% of it is drawn from both sides")));
    mostly.one_sided = 20;
    let (preset, fit) = mostly.preset("A", &game_picture);
    assert!(!preset.unwrap().one_sided);
    assert!(matches!(&fit, Fit::Near(w) if w[0].contains("20% of it is drawn from one side")));
    // The same faces again with their corners listed the other way round: the back of each.
    let mut both = Course::new();
    both.wall(0.0, 6.0, 12, 8.0, false, |_| vec![(1, 0, 1.5)]);
    let fronts = both.image.faces.len();
    for f in 0..fronts {
        let mut corners = crate::stage_edit::look::corner_points(&both.image.faces[f]);
        corners.swap(0, 1);
        corners.swap(2, 3);
        both.face(0, 1, corners);
    }
    let found = walls(&both.image, 100.0);
    assert_eq!(found.kinds.len(), 1, "{found:?}");
    assert_eq!(found.kinds[0].one_sided, 0);
    assert_eq!(found.kinds[0].pieces, 12);
    let (preset, fit) = found.kinds[0].preset("A", &game_picture);
    assert!(!preset.unwrap().one_sided);
    assert_eq!(fit, Fit::Exact);
}

#[test]
fn a_wall_whose_foot_is_a_walled_border_of_the_ground_is_solid() {
    let walled = |border: bool| {
        let mut course = Course::new();
        course.wall(0.0, 6.0, 12, 8.0, true, |_| vec![(1, 0, 1.5)]);
        // The ground on both sides of the foot, in faces of their own points at the same places.
        for k in 0..12 {
            let (a, b) = (k as f64 * 8.0, (k + 1) as f64 * 8.0);
            for (near, far, bit) in [(2.0, 6.0, WALL_A), (10.0, 6.0, WALL_B)] {
                let mut fresh = |x: f64, z: f64| {
                    course.image.points.push([
                        (x * f64::from(UNIT)) as i32,
                        0,
                        (z * f64::from(UNIT)) as i32,
                    ]);
                    (course.image.points.len() - 1) as u32
                };
                let corners = [fresh(a, near), fresh(b, near), fresh(a, far), fresh(b, far)];
                let look = Look {
                    kind: 0,
                    texture: 9,
                    switches: if border { bit } else { 0 },
                    ..Look::default()
                };
                course
                    .image
                    .faces
                    .push(AddedFace::new(look, corners, None).to_bytes());
            }
        }
        walls(&course.image, 100.0).kinds[0].solid
    };
    assert!(walled(true));
    assert!(!walled(false));
}

#[test]
fn a_pattern_longer_than_a_wall_line_makes_is_laid_near_in_its_shares() {
    let mut course = Course::new();
    // Four of one picture to one of another.
    course.wall(0.0, 6.0, 30, 8.0, true, |k| {
        vec![(if k % 5 == 0 { 1 } else { 2 }, 0, 1.5)]
    });
    let kind = walls(&course.image, 250.0).kinds[0].clone();
    assert_eq!(kind.round.len(), 5);
    let (preset, fit) = kind.preset("Five", &game_picture);
    let laid: Vec<Option<u32>> = preset.unwrap().layers[0]
        .columns
        .iter()
        .map(Picture::kind)
        .collect();
    assert_eq!(laid.len(), MOST_COLUMNS);
    assert_eq!(laid.iter().filter(|k| **k == Some(200)).count(), 3);
    assert!(
        matches!(&fit, Fit::Near(why) if why[0].contains("5 columns")),
        "{fit:?}"
    );
    // More different ones than places: the first of them, each once.
    let round: Vec<Column> = (1..=6).map(|t| vec![(t, 0)]).collect();
    assert_eq!(columns_laid(&round), round[..MOST_COLUMNS]);
}

#[test]
fn a_wall_with_a_picture_no_preset_names_is_refused() {
    // A picture of the stage's own.
    let mut course = Course::new();
    course.wall(0.0, 6.0, 12, 8.0, true, |_| vec![(1, 0, 1.5)]);
    let kind = walls(&course.image, 100.0).kinds[0].clone();
    let (preset, fit) = kind.preset("Own", &|_| Err("a picture of the stage's own".to_owned()));
    assert!(preset.is_none());
    assert_eq!(fit, Fit::No("a picture of the stage's own".to_owned()));
}

#[test]
fn a_wall_goes_straight_on_where_another_goes_off() {
    let mut course = Course::new();
    course.wall(0.0, 6.0, 12, 8.0, true, |_| vec![(1, 0, 1.5)]);
    // A wall of another picture going off from x = 40, slowly away from the first.
    for k in 0..14 {
        let (x, z) = (40.0 + k as f64 * 8.0, 6.0 + k as f64);
        let corners = [
            course.point(x, 1.5, z),
            course.point(x + 8.0, 1.5, z + 1.0),
            course.point(x, 0.0, z),
            course.point(x + 8.0, 0.0, z + 1.0),
        ];
        course.face(TWO_SIDED, 2, corners);
    }
    let found = walls(&course.image, 200.0);
    let mut kinds: Vec<(u16, usize, usize)> = found
        .kinds
        .iter()
        .map(|k| (k.round[0][0].0, k.pieces, k.runs))
        .collect();
    kinds.sort_unstable();
    assert_eq!(kinds, vec![(1, 12, 1), (2, 14, 1)]);
}

/// Trees 10 m high with a hedge at their feet, drawn from one side, and single trees standing across
/// them at every post, drawn from both.
fn trees_with_a_hedge(course: &mut Course) {
    course.wall(0.0, 6.0, 20, 8.0, false, |k| {
        vec![(1 + (k % 4) as u16, 0, 10.0)]
    });
    course.wall(0.0, 6.0, 20, 8.0, false, |_| vec![(8, 0, 2.0)]);
    for k in 0..=20 {
        let x = f64::from(k) * 8.0;
        let corners = [
            course.point(x, 9.0, 6.0),
            course.point(x + 1.0, 9.0, 12.0),
            course.point(x, 0.0, 6.0),
            course.point(x + 1.0, 0.0, 12.0),
        ];
        course.face(TWO_SIDED, 9, corners);
    }
}

#[test]
fn each_wall_goes_on_as_itself_where_walls_and_single_trees_share_their_feet() {
    let mut course = Course::new();
    trees_with_a_hedge(&mut course);
    let found = walls(&course.image, 200.0);
    let mut kinds: Vec<(usize, i32, usize)> = found
        .kinds
        .iter()
        .map(|k| (k.round.len(), k.heights[0], k.pieces))
        .collect();
    kinds.sort_unstable();
    assert_eq!(kinds, vec![(1, 2000, 20), (4, 10000, 20)], "{found:?}");
    assert_eq!(found.left[&Left::Alone], 21);
}

#[test]
fn walls_that_look_the_same_are_one_look_told_by_its_heights() {
    let mut course = Course::new();
    // One hedge at 1.5 m and, less of it, at 1.8 m and starting at its other picture.
    course.wall(0.0, 6.0, 20, 8.0, true, |k| {
        vec![(1 + (k % 2) as u16, 0, 1.5)]
    });
    course.wall(0.0, 16.0, 12, 8.0, true, |k| {
        vec![(2 - (k % 2) as u16, 0, 1.8125)]
    });
    // The same pictures twice as high are another look.
    course.wall(0.0, 26.0, 12, 8.0, true, |k| {
        vec![(1 + (k % 2) as u16, 0, 3.0)]
    });
    let found = walls(&course.image, 200.0);
    assert_eq!(found.kinds.len(), 2, "{found:?}");
    let kind = &found.kinds[0];
    assert_eq!((kind.pieces, kind.runs), (32, 2));
    // Laid as most of it stands.
    assert_eq!(kind.heights, vec![1500]);
    assert_eq!(kind.reach, vec![[1500, 1813]]);
    assert_eq!(
        names(&found.kinds, &|t| Some(u32::from(t) * 100)),
        vec!["Wall 1.5 to 1.8 m", "Wall 3 m"]
    );
    let (_, fit) = kind.preset("Hedge", &game_picture);
    assert!(
        matches!(&fit, Fit::Near(why) if why[0].contains("1.5 to 1.8 m high, laid 1.5 m")),
        "{fit:?}"
    );
}

#[test]
fn a_stretch_with_the_columns_out_of_order_is_the_look_it_is_of() {
    let mut course = Course::new();
    course.wall(0.0, 6.0, 64, 8.0, true, |k| {
        vec![(1 + (k % 4) as u16, 0, 9.0)]
    });
    // Twelve pieces of only two of its four columns.
    course.wall(0.0, 26.0, 12, 8.0, true, |k| {
        vec![(1 + 2 * (k % 2) as u16, 0, 9.0)]
    });
    let found = walls(&course.image, 550.0);
    assert_eq!(found.kinds.len(), 1, "{found:?}");
    assert_eq!(found.kinds[0].pieces, 76);
    assert_eq!(found.kinds[0].round.len(), 4);
    assert_eq!(found.kinds[0].broken, 15);
}

#[test]
fn one_picture_under_two_numbers_is_one_picture() {
    let mut course = Course::new();
    course.wall(0.0, 6.0, 12, 8.0, true, |k| {
        vec![(if k < 5 { 1 } else { 7 }, 0, 1.5)]
    });
    let found = scan_near(&course.image, &road(100.0), &|t| if t == 7 { 1 } else { t });
    assert_eq!(found.kinds.len(), 1, "{found:?}");
    assert_eq!((found.kinds[0].pieces, found.kinds[0].runs), (12, 1));
    assert_eq!(found.kinds[0].round, vec![vec![(1, 0)]]);
}

#[test]
fn a_look_of_short_rows_only_needs_more_of_them_to_be_listed() {
    let rows = |count: usize| {
        let mut course = Course::new();
        for r in 0..count {
            course.wall(r as f64 * 40.0, 6.0, 3, 8.0, true, |_| vec![(1, 0, 1.5)]);
        }
        walls(&course.image, 400.0)
    };
    assert!(rows(7).kinds.is_empty());
    assert_eq!(rows(7).left[&Left::Few], 21);
    assert_eq!(rows(8).kinds.len(), 1);
}

#[test]
fn a_low_wall_on_a_steep_slope_stands_on_its_foot() {
    // 0.6 m high and 8 m long on ground that rises 4 m a piece: its low end's top is under its high
    // end's foot.
    let mut course = Course::new();
    for k in 0..12 {
        let (x, y) = (f64::from(k) * 8.0, f64::from(k) * 4.0);
        let corners = [
            course.point(x, y + 0.625, 6.0),
            course.point(x + 8.0, y + 4.625, 6.0),
            course.point(x, y, 6.0),
            course.point(x + 8.0, y + 4.0, 6.0),
        ];
        course.face(TWO_SIDED, 1, corners);
    }
    let found = walls(&course.image, 100.0);
    assert_eq!(found.kinds.len(), 1, "{found:?}");
    assert_eq!(found.kinds[0].heights, vec![625]);
    assert_eq!(found.kinds[0].spacing, 8000);
    assert_eq!(found.kinds[0].round, vec![vec![(1, 0)]]);
}

#[test]
fn the_entries_name_each_kind_once_and_count_the_fits() {
    let mut course = Course::new();
    course.wall(0.0, 6.0, 12, 8.0, true, |_| vec![(1, 0, 1.5)]);
    // The same picture laid in another order (not the first's met from its other end).
    let other = (1..8u8)
        .find(|&o| first_turn(&[vec![(1, o)]]) != first_turn(&[vec![(1, 0)]]))
        .unwrap();
    course.wall(0.0, -6.0, 12, 8.0, true, move |_| vec![(1, other, 1.5)]);
    course.wall(0.0, 20.0, 12, 8.0, false, |_| vec![(2, 0, 3.0)]);
    let found = walls(&course.image, 100.0);
    let entry = StageEntry::of(41, &found, &game_picture);
    let words: Vec<&str> = entry.walls.iter().map(|e| e.words.as_str()).collect();
    assert_eq!(words.len(), 3, "{words:?}");
    assert!(words.contains(&"Wall 1.5 m"), "{words:?}");
    assert!(
        words.contains(&"Wall 1.5 m mirrored") || words.contains(&"Wall 1.5 m turned"),
        "{words:?}"
    );
    assert!(words.contains(&"Wall 3 m"), "{words:?}");
    assert_eq!(entry.counts(), [3, 0, 0]);
}

#[test]
fn looks_of_two_parts_of_one_picture_are_told_apart_by_the_part() {
    let mut course = Course::new();
    course.wall(0.0, 6.0, 14, 8.0, true, |_| vec![(1, 0, 1.5)]);
    course.wall(0.0, 16.0, 13, 8.0, true, |_| vec![(2, 0, 1.5)]);
    course.wall(0.0, 26.0, 12, 8.0, true, |_| vec![(3, 0, 1.5)]);
    let found = walls(&course.image, 200.0);
    // Two parts of the wire fence's sheet, and a stone wall.
    let kind = |t: u16| Some([0, 2896, 2897, 2928][usize::from(t)]);
    assert_eq!(
        names(&found.kinds, &kind),
        vec![
            "Fence 1.5 m, pic 181a",
            "Fence 1.5 m, pic 181b",
            "Stone wall 1.5 m"
        ]
    );
}

#[test]
fn a_name_keeps_its_words_and_cuts_the_stage() {
    let name = fit_name(
        "A stage with a very long name indeed",
        "10.0+4.2 m wall, picture 127 x2",
        3,
    );
    assert!(name.chars().count() <= MOST_NAME, "{name}");
    assert!(
        name.ends_with(": 10.0+4.2 m wall, picture 127 x2 3"),
        "{name}"
    );
    // Words with no room left for a number are cut, so that numbered names stay apart.
    let long = "w".repeat(2 * MOST_NAME);
    assert_ne!(fit_name("A", &long, 1), fit_name("A", &long, 2));
    assert!(fit_name("A", &long, 2).chars().count() <= MOST_NAME);
    assert_eq!(fit_name("Short", "1.5 m wall", 1), "Short: 1.5 m wall");
}

#[test]
fn the_cache_keeps_the_entries_for_its_files_only() {
    let mut course = Course::new();
    course.wall(0.0, 6.0, 12, 8.0, true, |k| {
        vec![(1 + (k % 2) as u16, 0, 1.5)]
    });
    course.wall(0.0, -6.0, 30, 8.0, true, |k| {
        vec![(1 + (k % 5) as u16, 0, 1.5)]
    });
    let found = walls(&course.image, 250.0);
    let stages = vec![StageEntry::of(41, &found, &game_picture)];
    assert_eq!(stages[0].counts(), [1, 1, 0]);
    let text = cache_text(7, &stages).unwrap();
    assert_eq!(read_cache(&text, 7).unwrap(), Some(stages));
    assert_eq!(read_cache(&text, 8).unwrap(), None);
    assert!(read_cache("format = 1\nnonsense = 2\n", 7).is_err());
    // A preset that does not check is refused, not listed.
    let bad = text.replace("spacing = 8000", "spacing = 1");
    assert!(read_cache(&bad, 7).is_err());
}

#[test]
fn a_mod_pictures_id_is_kept_by_the_preset() {
    let mut course = Course::new();
    course.wall(0.0, 6.0, 12, 8.0, true, |_| vec![(1, 0, 1.5)]);
    let kind = walls(&course.image, 100.0).kinds[0].clone();
    let (preset, _) = kind.preset("Mod", &|_| Ok(Picture::added("sample/bark")));
    assert_eq!(
        preset.unwrap().layers[0].columns[0].texture,
        TextureId::Added("sample/bark".to_owned())
    );
}
