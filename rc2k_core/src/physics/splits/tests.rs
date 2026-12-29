use super::*;

#[test]
fn figures() {
    assert_eq!(split_figure(2), SplitFigure::Place);
    assert_eq!(split_figure(1), SplitFigure::Rank);
    assert_eq!(split_figure(3), SplitFigure::Compare);
    assert_eq!(split_figure(0), SplitFigure::Nothing);
}

#[test]
fn ranked() {
    assert_eq!(default_rival(3), (15000, 3, 0x5A8));
    assert_eq!(split_scale(5, 2), Ok((2500, 0)));
    assert!(split_scale(5, 0).is_err());
    assert!(scaled_time(u32::MAX, u32::MAX).is_err());
    assert_eq!(scaled_time(12345, 500), Ok((6172, 500)));
    let t = |c: usize| 100 * c as u32;
    assert_eq!(rank(250, t), (4, 300));
    assert_eq!(rank(0, t), (1, 0));
    assert_eq!(rank(100_000, t), (90, 8800));
    assert_eq!(gap(300, 250), (-500i32) as u32);
}

#[test]
fn compared() {
    let kept = [100, 200, 300, 400, 500, 600, 700, 800, 900, 1000];
    let c = compare_split(450, &kept, |c| 0x100 + c as u32);
    assert_eq!(
        c.figures,
        SplitFigures {
            place: 5,
            gap_ahead: (-500i32) as u32,
            gap_behind: (-500i32) as u32,
            name_ahead: 0x103,
            name_behind: 0x104,
        }
    );
    assert_eq!(c.last, (-5500i32) as u32);
    let slow = compare_split(5000, &kept, |_| 7);
    assert_eq!(
        (slow.figures.place, slow.figures.name_behind),
        (u32::MAX, u32::MAX)
    );
    let fast = compare_split(0, &kept, |_| 7);
    assert_eq!((fast.figures.place, fast.figures.name_ahead), (1, u32::MAX));
    assert_eq!(fast.figures.gap_ahead, (-999_999i32) as u32);
}

#[test]
fn compared_with_the_times_there_are() {
    let mut kept = [None; 10];
    kept[1] = Some(200);
    kept[4] = Some(500);
    kept[7] = Some(800);
    // Beating one of the three is the second place of the three there are, not the tenth.
    let c = compare_known(300, &kept, |c| 0x100 + c as u32);
    assert_eq!(c.figures.place, 2);
    assert_eq!(
        (c.figures.name_ahead, c.figures.name_behind),
        (0x101, 0x104)
    );
    // Behind all three is the fourth of them; a car alone against none is the first.
    assert_eq!(compare_known(900, &kept, |_| 0).figures.place, 4);
    assert_eq!(compare_known(900, &[None; 10], |_| 0).figures.place, 1);
    // All ten known is the game's comparison.
    let all = [100, 200, 300, 400, 500, 600, 700, 800, 900, 1000];
    assert_eq!(
        compare_known(450, &all.map(Some), |c| c as u32),
        compare_split(450, &all, |c| c as u32)
    );
}

#[test]
fn tracked() {
    assert!(check_tracked(LAST_CHECKPOINT, 0x40).is_ok());
    assert!(check_tracked(LAST_CHECKPOINT + 1, 0).is_err());
    assert!(check_tracked(0, 0x41).is_err());
    assert!(check_tracked_within(0, 0x41, 0xFF).is_ok());
    assert!(check_tracked_within(0, 0x100, 0xFF).is_err());
    assert!(at_split_end(3, 2) && !at_split_end(0, 0));
    assert!(split_ahead(1, 2) && !split_ahead(2, 2));
}

#[test]
fn timers() {
    assert_eq!(timer_run(2), TimerRun::Start);
    assert_eq!(timer_run(3), TimerRun::Race);
    assert_eq!(timer_run(4), TimerRun::None);
    assert_eq!(timer_rate(false, 0.5), 1.0);
    assert_eq!(timer_rate(true, 0.5), 0.5);
}

#[test]
fn a_programs_field_is_ranked_against_in_every_mode_but_the_arcade() {
    use super::split_figure_with_field as with_field;
    for mode in [0, 1, 3] {
        assert_eq!(with_field(mode, true), SplitFigure::Rank, "mode {mode}");
    }
    assert_eq!(with_field(2, true), SplitFigure::Place);
    for mode in 0..4 {
        assert_eq!(with_field(mode, false), split_figure(mode), "mode {mode}");
    }
}

#[test]
fn a_car_is_compared_with_the_drives_of_its_own_class() {
    let mut kept = [Some(100u32); 10];
    // Drives 0 .. 4 of class 0, 5 .. 8 of class 1, drive 9's car unknown.
    let class = |k: usize| match k {
        0..=4 => Some(0),
        5..=8 => Some(1),
        _ => None,
    };
    keep_class(&mut kept, &1, class);
    let left: Vec<usize> = (0..10).filter(|&k| kept[k].is_some()).collect();
    assert_eq!(left, vec![5, 6, 7, 8]);
    // Its place counts only the drives of its class.
    let c = compare_known(150, &kept, |k| k as u32);
    assert_eq!(c.figures.place, 5);
}
