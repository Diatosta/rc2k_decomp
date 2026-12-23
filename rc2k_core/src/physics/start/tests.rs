use super::*;

#[test]
fn counted_and_started() {
    let mut c = CarStart {
        timer: START,
        ..Default::default()
    };
    assert_eq!(c.count_start_second(), Some(0));
    assert_eq!(c.time, 1);
    c.finished = true;
    assert_eq!(c.count_start_second(), Some(0));
    assert_eq!(c.time, 1);
    c.timer = 0;
    c.finished = false;
    assert_eq!(c.count_start_second(), Some(START.wrapping_neg()));
    assert_eq!(c.time, 1);
    c.state = 3;
    assert_eq!(c.count_start_second(), None);
    c.mark_started();
    assert_eq!(c.started, 0);
    c.moving = true;
    c.mark_started();
    assert_eq!(c.started, 1);
}

#[test]
fn count_down() {
    let mut c = CarStart {
        timer: START,
        countdown: 801,
        ..Default::default()
    };
    assert_eq!(
        c.count_down_start(),
        StartCount::Counted {
            hundreds: 8,
            rest: 0,
            beep: true
        }
    );
    assert_eq!(
        c.count_down_start(),
        StartCount::Counted {
            hundreds: 7,
            rest: 99,
            beep: false
        }
    );
    c.countdown = 0;
    assert_eq!(c.count_down_start(), StartCount::Waiting(0));
    c.finished = true;
    assert_eq!(c.count_down_start(), StartCount::Stopped);
    let mut s = 698;
    assert!(!stuck_tick(DriverKind::Player, &mut s));
    assert!(stuck_tick(DriverKind::Player, &mut s));
    assert!(!stuck_tick(DriverKind::Computer, &mut s));
    assert_eq!(s, 0);
}

#[test]
fn jump_start() {
    let mut c = CarStart {
        timer: 5,
        ..Default::default()
    };
    let mut n = Notice::default();
    let d = c.false_start(2, &mut n);
    assert_eq!(
        d,
        FalseStart {
            timer: Some(5),
            put_back: false
        }
    );
    assert_eq!(
        (c.held, c.count, n.id, n.time),
        (true, 499, JUMP_START_NOTICE, u32::MAX)
    );
    c.count = 1;
    let d = c.false_start(2, &mut n);
    assert_eq!(
        d,
        FalseStart {
            timer: None,
            put_back: true
        }
    );
    assert_eq!(
        (c.held, c.timer, c.time, n.id, n.time),
        (false, 0, PENALTY, PUT_BACK_NOTICE, 300)
    );
    let mut late = CarStart {
        timer: START,
        held: true,
        ..Default::default()
    };
    let d = late.false_start(0, &mut n);
    assert_eq!(
        d,
        FalseStart {
            timer: Some(START),
            put_back: false
        }
    );
    assert_eq!(late.count, 0);
}

fn bot(wheels_off: bool, speed: f32) -> BotStep {
    BotStep {
        running: true,
        finished: false,
        wheels_off,
        speed,
    }
}

/// Steps until the car is to be put back, or none.
fn steps_until_put_back(step: BotStep) -> Option<u32> {
    let mut stuck = 0;
    (1..=2 * STUCK_LIMIT).find(|_| bot_stuck_tick(&mut stuck, step))
}

#[test]
fn a_bot_pushing_against_something_is_put_back_at_the_limit() {
    assert_eq!(steps_until_put_back(bot(false, 0.0)), Some(STUCK_LIMIT));
    assert_eq!(steps_until_put_back(bot(false, 1.9)), Some(STUCK_LIMIT));
}

#[test]
fn a_bot_that_rolled_over_is_put_back_at_the_limit_at_any_speed() {
    assert_eq!(steps_until_put_back(bot(true, 0.0)), Some(STUCK_LIMIT));
    assert_eq!(steps_until_put_back(bot(true, 30.0)), Some(STUCK_LIMIT));
}

#[test]
fn a_slow_bot_that_moves_on_is_never_put_back() {
    assert_eq!(steps_until_put_back(bot(false, BOT_STUCK_SPEED)), None);
    assert_eq!(steps_until_put_back(bot(false, 5.0)), None);
}

#[test]
fn a_bot_that_gets_going_again_starts_the_count_afresh() {
    let mut stuck = 0;
    for _ in 1..STUCK_LIMIT {
        assert!(!bot_stuck_tick(&mut stuck, bot(false, 0.0)));
    }
    assert!(!bot_stuck_tick(&mut stuck, bot(false, 20.0)));
    assert_eq!(stuck, 0);
    assert!(!bot_stuck_tick(&mut stuck, bot(false, 0.0)));
    assert_eq!(stuck, 1);
}

#[test]
fn a_bot_is_not_counted_before_the_run_nor_after_its_finish() {
    let before = BotStep {
        running: false,
        ..bot(true, 0.0)
    };
    let after = BotStep {
        finished: true,
        ..bot(true, 0.0)
    };
    assert_eq!(steps_until_put_back(before), None);
    assert_eq!(steps_until_put_back(after), None);
}

#[test]
fn a_speed_that_is_not_a_number_counts_as_not_moving() {
    let mut stuck = 0;
    bot_stuck_tick(&mut stuck, bot(false, f32::NAN));
    assert_eq!(stuck, 1);
}
