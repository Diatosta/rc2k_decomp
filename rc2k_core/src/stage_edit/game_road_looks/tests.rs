use super::*;

fn steps(kinds: &[u32], order: u8) -> Vec<Step> {
    kinds
        .iter()
        .map(|&kind| Step {
            kind,
            order: Some(order),
        })
        .collect()
}

/// Kinds 100.. are gravel, 200.. tarmac, 300.. mud and grass (the surfaces of a picture's cells,
/// each once).
fn surfaces(kind: u32) -> Vec<u8> {
    match kind / 100 {
        1 => vec![2],
        2 => vec![1],
        3 => vec![3, 7],
        _ => vec![0],
    }
}

fn name(course: u32) -> String {
    format!("Stage {course}")
}

#[test]
fn a_pattern_and_a_long_stretch_of_one_picture_are_looks_and_short_ones_are_not() {
    let mut road = vec![100; LEAST_PLAIN_FACES];
    road.extend([101, 102].repeat(LEAST_ROUNDS));
    road.extend(vec![200; LEAST_PLAIN_FACES - 1]);
    let looks = gather(
        &[StageRoute {
            course: 41,
            steps: steps(&road, 3),
        }],
        &surfaces,
    );
    let rounds: Vec<&[u32]> = looks.iter().map(|l| l.kinds.as_slice()).collect();
    assert_eq!(rounds, vec![&[100][..], &[101, 102][..]]);
    assert_eq!(looks[0].faces, LEAST_PLAIN_FACES);
    assert_eq!(looks[1].faces, 2 * LEAST_ROUNDS);
    assert!(looks.iter().all(|l| l.order == Some(3)));
}

#[test]
fn the_same_round_in_two_stages_is_one_look_naming_both_and_met_at_any_piece() {
    let looks = gather(
        &[
            // Given out of the table's order: the list follows the table (41 before 61).
            StageRoute {
                course: 61,
                steps: steps(&[102, 100, 101].repeat(4), 5),
            },
            StageRoute {
                course: 41,
                steps: steps(&[100, 101, 102].repeat(3), 2),
            },
        ],
        &surfaces,
    );
    assert_eq!(looks.len(), 1);
    assert_eq!(looks[0].kinds, vec![100, 101, 102]);
    assert_eq!(looks[0].courses, vec![41, 61]);
    assert_eq!(looks[0].faces, 21);
    // Stage 61's twelve faces outnumber 41's nine: its turn is the look's.
    assert_eq!(looks[0].order, Some(5));
    // Another order of the same pictures is another look.
    let two = gather(
        &[StageRoute {
            course: 41,
            steps: [steps(&[100, 101, 102].repeat(3), 0), {
                let mut s = steps(&[7; 2], 0);
                s.extend(steps(&[100, 102, 101].repeat(3), 0));
                s
            }]
            .concat(),
        }],
        &surfaces,
    );
    assert_eq!(two.len(), 2);
}

#[test]
fn within_a_stage_the_longest_look_comes_first() {
    let mut road = vec![100; LEAST_PLAIN_FACES];
    road.push(9);
    road.extend(vec![200; LEAST_PLAIN_FACES * 2]);
    let looks = gather(
        &[StageRoute {
            course: 42,
            steps: steps(&road, 1),
        }],
        &surfaces,
    );
    assert_eq!(looks[0].kinds, vec![200]);
    assert_eq!(looks[1].kinds, vec![100]);
}

#[test]
fn the_surface_is_named_by_the_most_cells_and_a_good_second_share() {
    assert_eq!(
        surface_words(&surface_counts(&[100, 101], &surfaces)),
        "gravel"
    );
    assert_eq!(
        surface_words(&surface_counts(&[300], &surfaces)),
        "mud and grass"
    );
    // A small share is not named, and no surface is "unknown".
    assert_eq!(surface_words(&[(2, 7), (7, 1)]), "gravel");
    assert_eq!(surface_words(&surface_counts(&[900], &surfaces)), "unknown");
}

#[test]
fn looks_are_named_by_stage_and_surface_and_grouped_by_the_rallys_region() {
    let looks = gather(
        &[
            StageRoute {
                course: 23,
                steps: steps(&[100, 101].repeat(3), 0),
            },
            StageRoute {
                course: 41,
                steps: [
                    steps(&[200; LEAST_PLAIN_FACES], 0),
                    steps(&[9], 0),
                    steps(&[201; LEAST_PLAIN_FACES], 0),
                ]
                .concat(),
            },
        ],
        &surfaces,
    );
    let groups = grouped(&looks, &name, &[]);
    let regions: Vec<&str> = groups.iter().map(|g| g.region).collect();
    assert_eq!(regions, vec!["Wales", "Isle of Man"]);
    let names: Vec<&str> = groups[0]
        .looks
        .iter()
        .map(|l| l.preset.name.as_str())
        .collect();
    assert_eq!(names, vec!["Stage 41, tarmac", "Stage 41, tarmac 2"]);
    assert_eq!(groups[1].looks[0].preset.name, "Stage 23, gravel, 2 pieces");
    let laid = &groups[1].looks[0].preset;
    assert_eq!(laid.pictures, vec![Picture::game(100), Picture::game(101)]);
    assert_eq!(laid.order, Some(0));
    laid.check().unwrap();
}

#[test]
fn a_look_the_list_has_already_is_left_out_whichever_piece_it_starts_at() {
    let looks = gather(
        &[StageRoute {
            course: 41,
            steps: steps(&[100, 101, 102].repeat(3), 0),
        }],
        &surfaces,
    );
    let favourite = RoadPreset {
        name: "Mine".to_owned(),
        order: Some(1),
        pictures: [101, 102, 100].into_iter().map(Picture::game).collect(),
    };
    assert!(grouped(&looks, &name, &[favourite]).is_empty());
    assert_eq!(grouped(&looks, &name, &[]).len(), 1);
}

#[test]
fn a_stage_that_is_no_game_stage_has_no_region() {
    assert_eq!(region_of(41), Some("Wales"));
    assert_eq!(region_of(76), Some("Scottish Borders"));
    assert_eq!(region_of(47), None);
    assert_eq!(region_of(9), None);
}

#[test]
fn the_cache_reads_back_only_for_the_same_files() {
    let looks = gather(
        &[StageRoute {
            course: 41,
            steps: steps(&[100, 101].repeat(3), 4),
        }],
        &surfaces,
    );
    let files = vec![
        ("files/levels/level41/cdat00c.sq".to_owned(), Some((10, 20))),
        ("files/a/textinfo".to_owned(), None),
    ];
    let key = install_key(&files);
    let text = cache_text(key, &looks).unwrap();
    assert_eq!(read_cache(&text, key).unwrap(), Some(looks));
    // A file changed (its time, its length, or there now) is another install.
    for changed in [Some((10, 21)), Some((11, 20))] {
        let mut other = files.clone();
        other[0].1 = changed;
        assert_eq!(read_cache(&text, install_key(&other)).unwrap(), None);
    }
    let mut other = files.clone();
    other[1].1 = Some((0, 0));
    assert_ne!(install_key(&other), key);
    // Another format is made again; a damaged file or a look that is none is refused.
    assert_eq!(
        read_cache(&text.replace("format = 1", "format = 2"), key).unwrap(),
        None
    );
    assert!(read_cache("not toml [", key).is_err());
    assert!(read_cache(&text.replace("kinds = [100, 101]", "kinds = []"), key).is_err());
    assert!(read_cache(&text.replace("order = 4", "order = 4\nodd = 1"), key).is_err());
    assert!(read_cache(&text.replace("order = 4", "order = 8"), key).is_err());
    assert!(read_cache(&text.replace("kinds = [100, 101]", "kinds = [0, 101]"), key).is_err());
    let big = format!("{text}# {}\n", "x".repeat(MOST_BYTES));
    assert!(read_cache(&big, key).is_err());
}

#[test]
fn the_first_turn_is_the_same_wherever_the_round_is_met() {
    assert_eq!(first_turn(&[3, 1, 2]), vec![1, 2, 3]);
    assert_eq!(first_turn(&[2, 1, 1]), vec![1, 1, 2]);
    assert_eq!(first_turn(&[5]), vec![5]);
    assert!(first_turn(&[]).is_empty());
}

#[test]
fn a_name_too_long_is_cut_to_a_presets_and_keeps_its_number() {
    let looks = gather(
        &[StageRoute {
            course: 41,
            steps: [
                steps(&[200; LEAST_PLAIN_FACES], 0),
                steps(&[9], 0),
                steps(&[201; LEAST_PLAIN_FACES], 0),
            ]
            .concat(),
        }],
        &surfaces,
    );
    let long = |_| "A stage with a very long name indeed, longer".to_owned();
    let groups = grouped(&looks, &long, &[]);
    let names: Vec<&str> = groups[0]
        .looks
        .iter()
        .map(|l| l.preset.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "A stage with a very long name indeed, lo",
            "A stage with a very long name indeed, 2"
        ]
    );
    for look in &groups[0].looks {
        look.preset.check().unwrap();
    }
}
