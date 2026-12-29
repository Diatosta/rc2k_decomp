//! A stage measured with the game's computer driver (`--measure-stage <file>`, with the launch
//! switches that choose the stage: `--stage <name> --mode single`).
//!
//! The race is the game's own, driven by the computer at the player's wheel (`drive::pilot`, which
//! takes the wheel when the start count is over, as a player does), but with nothing drawn or heard
//! and on a clock of its own: every frame of the race loop is one tick
//! of a hundredth of a second, so the run goes as fast as the physics can step and gives the same
//! times every time it is made on the same stage. Each split the car crosses, and the finish, is
//! noted with the stage time; when the car has finished the times are written into the file as
//! `ok <time> <time> ..` (hundredths of a second, the splits first and the finish last), and a
//! second line `stuck <checkpoint>@<stretch> ..` naming the checkpoints the driver got stuck at for
//! good, each with the stretch of the stage it was in (how many timed places the car had crossed:
//! 0 is the start to the first split). The game's driver then puts the car on a checkpoint further
//! on, so the run's times say nothing of that stretch. A run that did not finish within
//! `LONGEST` hundredths of a second writes `failed <why>` instead. The file `<file>.progress` holds the percent of the checkpoints passed, about twice a
//! second, for the program that started this one.
//!
//! The run saves nothing: the records, the options and the game's data are left as they were.

use crate::errors::Refused;
use crate::race::owner::Race;
use rc2k_core::system::program_switches::Switches;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

/// The longest a measured stage may take, in hundredths of a second (three hours: the game's
/// longest stages take the driver about 40 minutes): a driver that has not finished by then is
/// lost on the course.
pub const LONGEST: u32 = 1_080_000;

/// The measure's own clock starts here: later than any the menus before it read (the game's clock
/// starts at 0x10000), so the clock never runs backwards.
const CLOCK_START: u32 = 0x0100_0000;

/// A race frame is this many milliseconds of the clock (the physics' tick).
const TICK_MS: u32 = 10;

/// Whether this run measures a stage.
static ACTIVE: AtomicBool = AtomicBool::new(false);

/// The frames of the race loop so far, plus one while the clock runs (0: it does not).
static FRAMES: AtomicU32 = AtomicU32::new(0);

/// The file the result goes into.
static OUT: OnceLock<PathBuf> = OnceLock::new();

/// What the race has given so far: the stage times at the places crossed, in order.
static PLACES: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// The checkpoints the driver got stuck at for good, in order, each with the stretch it was in.
static STUCK: Mutex<Vec<Stuck>> = Mutex::new(Vec::new());

/// A place the driver got stuck at for good.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stuck {
    pub checkpoint: u32,
    /// The stretch of the stage: how many timed places the car had crossed (0: none yet).
    pub stretch: u32,
}

/// When the progress was last written.
static PROGRESS_AT: Mutex<Option<std::time::Instant>> = Mutex::new(None);

/// The pace a measuring run of a test build asks of the computer driver round the bends, in
/// per cent of the game's own (`RC2K_MEASURE_PACE`; none: the game's). The game's driver takes
/// every bend at a speed its tables set, whatever the car: a run at a higher pace shows what the
/// car itself can hold.
#[cfg(feature = "remote")]
static PACE: OnceLock<Option<u32>> = OnceLock::new();

/// The paces a measuring run may ask for, in per cent.
#[cfg(feature = "remote")]
const PACES: std::ops::RangeInclusive<u32> = 50..=400;

/// The speed the computer driver wants, at the pace the measuring run asked for.
#[cfg(feature = "remote")]
pub fn paced(want: u32) -> u32 {
    let pace = PACE.get_or_init(|| {
        let asked = std::env::var("RC2K_MEASURE_PACE").ok()?;
        match asked.parse::<u32>() {
            Ok(pace) if PACES.contains(&pace) => Some(pace),
            _ => crate::standalone::finish(
                "RC2K_MEASURE_PACE is a whole number of per cent, 50 to 400",
                1,
            ),
        }
    });
    match pace {
        Some(pace) if active() => want * pace / 100,
        _ => want,
    }
}

/// The trace a measuring run of a test build writes (`RC2K_MEASURE_TRACE`, a file): a line for
/// each step of the stage, with the stage time, the car's place (x and z, in metres), its speed
/// along and across itself (metres a second), the throttle and brake words, the gear, the kind of
/// surface under its first wheel and its checkpoint.
#[cfg(feature = "remote")]
static TRACE: Mutex<Option<std::io::BufWriter<std::fs::File>>> = Mutex::new(None);

#[cfg(feature = "remote")]
fn trace() -> std::sync::MutexGuard<'static, Option<std::io::BufWriter<std::fs::File>>> {
    TRACE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The trace's file opened, when the run asks for one.
#[cfg(feature = "remote")]
fn open_trace() -> Result<(), String> {
    let Some(file) = std::env::var_os("RC2K_MEASURE_TRACE") else {
        return Ok(());
    };
    let file = std::fs::File::create(&file)
        .map_err(|e| format!("RC2K_MEASURE_TRACE: {}: {e}", file.to_string_lossy()))?;
    *trace() = Some(std::io::BufWriter::new(file));
    Ok(())
}

/// The step's line of the trace.
#[cfg(feature = "remote")]
fn trace_step(car: &crate::physics::car_store::Car) {
    use std::io::Write;
    let mut trace = trace();
    let Some(out) = trace.as_mut() else { return };
    if car.stage_time == 0 {
        return;
    }
    let metres = |k: usize| {
        f64::from(car.position[k].to_bits() as i32) / f64::from(rc2k_core::stage_edit::image::UNIT)
    };
    let line = writeln!(
        out,
        "{} {:.3} {:.3} {:.4} {:.4} {} {} {} {} {}",
        car.stage_time,
        metres(0),
        metres(2),
        car.local_velocity[2],
        car.local_velocity[0],
        car.throttle,
        car.brake,
        car.gear,
        car.wheel_surface_a[0],
        car.checkpoint
    );
    if let Err(e) = line {
        crate::program_log::log(&format!("measure: the trace: {e}"));
        *trace = None;
    }
}

/// The trace written out to its end.
#[cfg(feature = "remote")]
fn close_trace() {
    use std::io::Write;
    if let Some(mut out) = trace().take()
        && let Err(e) = out.flush()
    {
        crate::program_log::log(&format!("measure: the trace: {e}"));
    }
}

/// The program's switches read: whether a stage is to be measured. `Err`: why it cannot be.
pub fn begin(switches: &Switches, args: &[String]) -> Result<(), String> {
    let Some(out) = switches.measure_stage.as_deref() else {
        return Ok(());
    };
    if !args
        .iter()
        .any(|a| a == "--stage" || a.starts_with("--stage="))
    {
        return Err("--measure-stage needs --stage <name> (and --mode single)".into());
    }
    if switches.stage_id.is_some() && switches.only_mod.is_none() {
        return Err("--stage-id goes with --only-mod".into());
    }
    if switches.render_replay.is_some() {
        return Err("--measure-stage does not go with --render-replay".into());
    }
    #[cfg(feature = "remote")]
    open_trace()?;
    let _ = OUT.set(PathBuf::from(out));
    ACTIVE.store(true, Relaxed);
    // No window on the screen and no sound device for a run that makes a file.
    if std::env::var_os("SDL_VIDEODRIVER").is_none() {
        crate::platform::ffi::sdl::use_offscreen_video();
    }
    if std::env::var_os("SDL_AUDIODRIVER").is_none() {
        crate::platform::ffi::sdl::use_dummy_audio();
    }
    Ok(())
}

/// A stage is being measured.
pub fn active() -> bool {
    ACTIVE.load(Relaxed)
}

/// The game's clock in milliseconds while a stage is measured and its race loop has begun.
pub fn clock() -> Option<u32> {
    let frames = FRAMES.load(Relaxed);
    (frames != 0).then(|| CLOCK_START.wrapping_add((frames - 1).wrapping_mul(TICK_MS)))
}

/// The race's loop is about to run: the clock starts, with nothing noted yet.
pub fn race_loop_begins() {
    if active() {
        places().clear();
        FRAMES.store(1, Relaxed);
    }
}

fn places() -> std::sync::MutexGuard<'static, Vec<u32>> {
    PLACES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The first player's car has crossed a split or the finish at stage time `time`.
pub fn note_place(time: u32) {
    if active() {
        places().push(time);
    }
}

/// The driver got stuck at `checkpoint` for good: it is put on checkpoint `on`, and the result
/// says so.
pub fn stalled(checkpoint: u32, on: u32) {
    if active() {
        crate::program_log::log(&format!(
            "measure: the driver is stuck at checkpoint {checkpoint} and moved to {on}"
        ));
        STUCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(Stuck {
                checkpoint,
                stretch: places().len() as u32,
            });
    }
}

/// The race loop's frame, in place of the drawn one: the clock moves on a tick, the progress is
/// written, and when the car has finished (or the driver is lost) the result is written and the
/// program ends.
pub fn frame(race: &Race, o: crate::owners::Owners<'static>) -> Result<(), Refused> {
    if o.system.session.flags.quitting.is_set() {
        crate::standalone::leave_on_close(o);
    }
    FRAMES.fetch_add(1, Relaxed);
    let (finished, checkpoint, time) = {
        let car = race.shared.race_car(0)?;
        #[cfg(feature = "remote")]
        trace_step(&car);
        (car.finish_flag != 0, car.checkpoint, car.stage_time)
    };
    // The computer takes the wheel when the start is behind (the stage's time runs): a car that
    // moved during the start count would have the jump start's ten seconds on its time.
    if time > 0 && !crate::drive::pilot::on() {
        crate::drive::pilot::set_on(true);
    }
    let total = race.shared.vars().checkpoint_count;
    note_progress(checkpoint, total);
    if finished {
        let places = places().clone();
        if places.is_empty() {
            end_with_failure("the car finished and no split or finish time was noted");
        }
        let stuck = STUCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let stuck: Vec<String> = stuck
            .iter()
            .map(|s| format!("{}@{}", s.checkpoint, s.stretch))
            .collect();
        write_result(&format!("ok {}\nstuck {}", join(&places), stuck.join(" ")));
        crate::program_log::log(&format!(
            "measure: finished in {} hundredths of a second, {} places",
            places.last().copied().unwrap_or(0),
            places.len()
        ));
        crate::standalone::leave_on_close(o);
    }
    if time > LONGEST {
        write_result(&format!(
            "failed the computer driver had not finished after {} minutes of the stage (it is at checkpoint {checkpoint} of {total})",
            LONGEST / 6000
        ));
        crate::standalone::leave_on_close(o);
    }
    Ok(())
}

fn join(places: &[u32]) -> String {
    places
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The run ends with the reason written for the program that asked.
fn end_with_failure(why: &str) -> ! {
    crate::program_log::log(&format!("measure: failed: {why}"));
    write_result(&format!("failed {why}"));
    crate::standalone::finish("the stage could not be measured", 0)
}

/// `text` is the result file, written whole or not at all.
fn write_result(text: &str) {
    #[cfg(feature = "remote")]
    close_trace();
    let Some(out) = OUT.get() else { return };
    if let Err(e) = crate::files::write_file::write_whole_atomic(out, text.as_bytes()) {
        crate::program_log::log(&format!("measure: {}: {e}", out.display()));
    }
}

/// How far the car has come, as a line "percent" in `<file>.progress`, about every half second.
fn note_progress(checkpoint: u32, total: u32) {
    let Some(out) = OUT.get() else { return };
    let mut at = PROGRESS_AT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if at.is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(500)) {
        return;
    }
    *at = Some(std::time::Instant::now());
    let percent = if total == 0 {
        0.0
    } else {
        (f64::from(checkpoint) * 100.0 / f64::from(total)).clamp(0.0, 100.0)
    };
    // Written to a name of its own and renamed, so that a reader never sees half a line.
    let file = progress_file(out);
    let mut temp = file.clone().into_os_string();
    temp.push(".new");
    let temp = PathBuf::from(temp);
    if std::fs::write(&temp, format!("{percent:.1}\n")).is_ok() {
        let _ = std::fs::rename(&temp, &file);
    }
}

/// The file the progress of the measure that writes `result` is in.
pub fn progress_file(result: &Path) -> PathBuf {
    let mut name = result.as_os_str().to_owned();
    name.push(".progress");
    PathBuf::from(name)
}

/// What a result file says.
#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(
    not(debug_ui),
    allow(dead_code, reason = "only the stage editor reads a result")
)]
pub enum Outcome {
    /// The stage times at the splits and the finish, in hundredths of a second, and the
    /// places the driver got stuck at for good (it was moved on from each).
    Done { times: Vec<u32>, stuck: Vec<Stuck> },
    /// The run could not measure the stage (why).
    Failed(String),
}

/// The result file's text read.
#[cfg_attr(
    not(debug_ui),
    allow(dead_code, reason = "only the stage editor reads a result")
)]
pub fn parse_result(text: &str) -> std::result::Result<Outcome, String> {
    let text = text.trim();
    if let Some(why) = text.strip_prefix("failed ") {
        return Ok(Outcome::Failed(why.to_owned()));
    }
    let Some(rest) = text.strip_prefix("ok ") else {
        return Err(format!("the measure's file says \"{text}\""));
    };
    let (times, stuck) = rest.split_once('\n').unwrap_or((rest, ""));
    let numbers = |line: &str, what: &str| {
        line.split_whitespace()
            .map(|t| {
                t.parse::<u32>()
                    .map_err(|_| format!("the measure's file has \"{t}\" for {what}"))
            })
            .collect::<std::result::Result<Vec<_>, _>>()
    };
    let stuck = stuck
        .trim()
        .strip_prefix("stuck")
        .unwrap_or("")
        .split_whitespace()
        .map(|t| {
            let (checkpoint, stretch) = t.split_once('@').unwrap_or((t, ""));
            match (checkpoint.parse(), stretch.parse()) {
                (Ok(checkpoint), Ok(stretch)) => Ok(Stuck {
                    checkpoint,
                    stretch,
                }),
                _ => Err(format!(
                    "the measure's file has \"{t}\" for a place the driver got stuck at"
                )),
            }
        })
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(Outcome::Done {
        times: numbers(times, "a time")?,
        stuck,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_result_file_is_read() {
        assert_eq!(
            parse_result("ok 1500 3100 5400\nstuck \n"),
            Ok(Outcome::Done {
                times: vec![1500, 3100, 5400],
                stuck: vec![]
            })
        );
        assert_eq!(
            parse_result("ok 1500 3100\nstuck 1589@0 2001@1"),
            Ok(Outcome::Done {
                times: vec![1500, 3100],
                stuck: vec![
                    Stuck {
                        checkpoint: 1589,
                        stretch: 0
                    },
                    Stuck {
                        checkpoint: 2001,
                        stretch: 1
                    }
                ]
            })
        );
        assert!(parse_result("ok 1500\nstuck 1589").is_err());
        assert_eq!(
            parse_result("failed stuck at 3"),
            Ok(Outcome::Failed("stuck at 3".into()))
        );
        assert!(parse_result("").is_err());
        assert!(parse_result("ok 15x0").is_err());
    }

    #[test]
    fn the_clock_runs_a_tick_a_frame_once_the_loop_has_begun() {
        FRAMES.store(0, Relaxed);
        assert_eq!(clock(), None);
        FRAMES.store(1, Relaxed);
        assert_eq!(clock(), Some(CLOCK_START));
        FRAMES.store(101, Relaxed);
        assert_eq!(clock(), Some(CLOCK_START + 1000));
        FRAMES.store(0, Relaxed);
    }
}
