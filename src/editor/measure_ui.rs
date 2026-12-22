//! "Time the stage" (the Stage details window): the stage driven by the game's own computer driver,
//! off screen and on a clock of its own (`measure`), to fill the class times, the fastest rivals'
//! times and the arcade's clock from what the driver took.
//!
//! The run is this program again (`--measure-stage`): as a single rally drives the stage, once in a
//! car of each of the four classes (`stage_measure::CLASS_CARS`), and as the arcade drives it (the
//! other way round, in an A8 car). A run the driver did not drive the whole stage in
//! (`stage_measure::run_check`: stuck for good somewhere, or a stretch far slower than its pace
//! elsewhere) is made again in the class's next car; a class none of whose cars drives it is
//! refused with the stretch, and then nothing is filled. Each run writes its times into a file the editor reads when the program
//! ends; the progress file says how far it has come. The stage must be saved first (the run reads
//! the mod's files, not the editor's memory), with only its own mod in force (`--only-mod`). The
//! runs' times are kept in the stage's manifest (`[measured]`), so that they are not made again,
//! and "Time the stage again" makes them anew.

use super::state::{Editor, Target};
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::mods::stage_measure::{self, CLASS_CARS, CLASS_NAMES, CLASSES, Measured};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

/// Whether the system lets the program start itself again (the phones and the web build do not).
const CAN_MEASURE: bool = !cfg!(any(web, target_os = "ios", target_os = "android"));

/// The place of the measured stage on the stage choice: the first stage of the first rally of the
/// mod (the program puts it there, `--stage-id`).
const MEASURE_STAGE: &str = "7-1";

/// The gearbox of every measured run: the first of the three.
const GEARBOX: &str = "1";

/// The runs a measure is made of, in order: each with the car it is made in (its place in the
/// class's `CLASS_CARS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Run {
    /// As a single rally drives the stage, in car `car` of class `class` (0: A8 .. 3: A5).
    Class { class: usize, car: usize },
    /// As the arcade drives it, in car `car` of the A8 class.
    Arcade { car: usize },
}

/// How many runs a measure is made of when every first run drives the whole stage: one for each
/// class, then the arcade's.
const RUNS: usize = CLASSES + 1;

impl Run {
    fn car_name(self) -> &'static str {
        match self {
            Run::Class { class, car } => CLASS_CARS[class][car],
            Run::Arcade { car } => CLASS_CARS[0][car],
        }
    }

    fn name(self) -> String {
        match self {
            Run::Class { class, .. } => format!(
                "the single rally's run in the {} car {}",
                CLASS_NAMES[class],
                self.car_name()
            ),
            Run::Arcade { .. } => format!("the arcade's run in the {}", self.car_name()),
        }
    }

    /// The run's place among the measure's runs (0 ..), whatever car it is made in.
    fn step(self) -> usize {
        match self {
            Run::Class { class, .. } => class,
            Run::Arcade { .. } => RUNS - 1,
        }
    }

    /// The next part of the measure: the next class's first run, then the arcade's.
    fn next(self) -> Option<Run> {
        match self {
            Run::Class { class, .. } if class + 1 < CLASSES => Some(Run::Class {
                class: class + 1,
                car: 0,
            }),
            Run::Class { .. } => Some(Run::Arcade { car: 0 }),
            Run::Arcade { .. } => None,
        }
    }

    /// The same part made again in the class's next car, none after its last.
    fn again(self) -> Option<Run> {
        match self {
            Run::Class { class, car } => {
                (car + 1 < CLASS_CARS[class].len()).then_some(Run::Class {
                    class,
                    car: car + 1,
                })
            }
            Run::Arcade { car } => {
                (car + 1 < CLASS_CARS[0].len()).then_some(Run::Arcade { car: car + 1 })
            }
        }
    }

    /// The run's file, in the game's `var` folder.
    fn file(self) -> PathBuf {
        let name: &[u8] = match self {
            Run::Class { class: 0, .. } => b"var\\measure_class1.txt",
            Run::Class { class: 1, .. } => b"var\\measure_class2.txt",
            Run::Class { class: 2, .. } => b"var\\measure_class3.txt",
            Run::Class { .. } => b"var\\measure_class4.txt",
            Run::Arcade { .. } => b"var\\measure_arcade.txt",
        };
        let path = crate::files::host_path(name);
        // The program is started in the same folder, but the file is named by its whole path.
        std::path::absolute(&path).unwrap_or(path)
    }

    /// The program's switches for the run of the stage `stage_id` of the mod `mod_id`.
    fn arguments(self, mod_id: &str, stage_id: &str) -> Vec<String> {
        let mut args: Vec<String> = [
            "--allow-another",
            "--only-mod",
            mod_id,
            "--stage-id",
            stage_id,
            "--measure-stage",
            &self.file().to_string_lossy(),
            "--mode",
            "single",
            "--stage",
            MEASURE_STAGE,
            "--car",
            self.car_name(),
            "--gearbox",
            GEARBOX,
            "--then",
            "quit",
        ]
        .map(String::from)
        .into();
        if matches!(self, Run::Arcade { .. }) {
            args.extend(["--stage-set".into(), "arcade".into()]);
        }
        args
    }
}

/// What a class's runs gave: the run taken (its car and its times at the places), or why none was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassRun {
    pub class: usize,
    pub outcome: Result<(usize, Vec<u32>), String>,
}

/// A measure being made.
struct Job {
    run: Run,
    child: Child,
    /// What the classes before this one gave, in order.
    done: Vec<ClassRun>,
    began: std::time::Instant,
}

impl Drop for Job {
    /// A measure that is left (the editor closed, a new one started) does not run on unseen.
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The measure in an editor: the run going on, and what the last one said.
#[derive(Default)]
pub struct State {
    /// A button asked for a measure: the run loop starts it.
    pub ask: bool,
    /// The run going on is to be stopped.
    pub cancel: bool,
    job: Option<Job>,
    /// How the last measure ended, when it did not give times.
    failed: Option<String>,
    /// What each class's runs gave in the last timing (shown beside the route's estimate), with
    /// the arcade's run.
    classes: Vec<ClassRun>,
    arcade: Option<Result<(usize, Vec<u32>), String>>,
    /// A timing in which a class came out slower than the next one, with what is told of each:
    /// its times are filled only when the player says so.
    held: Option<(Measured, Vec<String>)>,
}

/// Why the stage cannot be measured now, if it cannot.
pub(super) fn cannot(editor: &Editor) -> Option<String> {
    if !CAN_MEASURE {
        return Some("this build cannot start the program again".into());
    }
    if !matches!(editor.target, Target::Stage(_)) {
        return Some("only a stage of a mod can be measured".into());
    }
    if editor.blank {
        return Some("the stage is not saved yet: save it first".into());
    }
    if editor.unsaved() {
        return Some(
            "the stage has changes that are not saved: the run drives the saved stage".into(),
        );
    }
    if rc2k_core::stage_edit::check::timing(&editor.image).is_none() {
        return Some("the course has no route with a finish yet".into());
    }
    if editor.details.base.is_none() {
        return Some("the Stage details window has not read the base stage yet".into());
    }
    if stage_measure::base_drivers(editor.stage).is_none() {
        return Some("the base stage has no driver times to fill from".into());
    }
    None
}

fn start(editor: &mut Editor, run: Run, done: Vec<ClassRun>) {
    let Target::Stage(stage) = &editor.target else {
        return;
    };
    let file = run.file();
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(crate::measure::progress_file(&file));
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => {
            editor.measure.failed = Some(format!("the program's file: {e}"));
            return;
        }
    };
    let args = run.arguments(&editor.mod_id, &stage.name);
    crate::program_log::log(&format!("measure: {} {}", exe.display(), args.join(" ")));
    let child = Command::new(exe)
        .args(args)
        .env("SDL_VIDEODRIVER", "offscreen")
        .env("SDL_AUDIODRIVER", "dummy")
        .env("RC2K_STEAM_OFF", "1")
        .env("RC2K_NO_ERROR_DIALOG", "1")
        // A test driver's folder belongs to the program that was started for it.
        .env_remove("RC2K_REMOTE")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    match child {
        Ok(child) => {
            editor.measure.failed = None;
            editor.measure.job = Some(Job {
                run,
                child,
                done,
                began: std::time::Instant::now(),
            });
        }
        Err(e) => editor.measure.failed = Some(format!("the program did not start: {e}")),
    }
}

/// The percent the running child has come, if it has said.
fn progress(job: &Job) -> Option<f32> {
    std::fs::read_to_string(crate::measure::progress_file(&job.run.file()))
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// The run loop's turn: a measure asked for is started, one going on is looked at, and when it
/// ends its times are taken (the second run follows the first; both done fill the fields).
pub(super) fn tick(editor: &mut Editor) {
    if std::mem::take(&mut editor.measure.ask) && editor.measure.job.is_none() {
        match cannot(editor) {
            Some(why) => editor.measure.failed = Some(why),
            None => {
                editor.measure.classes.clear();
                editor.measure.arcade = None;
                editor.measure.held = None;
                start(editor, Run::Class { class: 0, car: 0 }, Vec::new());
            }
        }
    }
    if std::mem::take(&mut editor.measure.cancel) && editor.measure.job.take().is_some() {
        // The job's end stops the program it started.
        remove_files();
        editor.message = "measure stopped".to_owned();
        return;
    }
    let Some(job) = editor.measure.job.as_mut() else {
        return;
    };
    let status = match job.child.try_wait() {
        Ok(None) => return,
        Ok(Some(status)) => status,
        Err(e) => {
            editor.measure.job = None;
            editor.measure.failed = Some(format!("the program's end: {e}"));
            return;
        }
    };
    let mut job = editor.measure.job.take().expect("a job was there");
    let text = std::fs::read_to_string(job.run.file());
    remove_files();
    let outcome = match text {
        Ok(text) => crate::measure::parse_result(&text),
        Err(_) => Err(format!(
            "the program ended ({status}) without a result: see its log, rc2k.log and the numbered ones beside it, for why the stage did not start"
        )),
    };
    // A run that did not finish (the program gave no times, the arcade's clock ran out) and a run
    // that did not drive every stretch are alike: neither is taken.
    let result = match outcome {
        Err(why) | Ok(crate::measure::Outcome::Failed(why)) => Err(why),
        Ok(crate::measure::Outcome::Done { times, stuck }) => {
            let stretches: Vec<u32> = stuck.iter().map(|s| s.stretch).collect();
            // The route's pace at each place tells a stretch the driver stalled on; the arcade
            // drives the route the other way round, so only where it got stuck counts there.
            let pace = match job.run {
                Run::Class { .. } => super::details_ui::route_pace(editor)
                    .map(|p| p.shares.iter().map(|&t| f64::from(t)).collect::<Vec<f64>>()),
                Run::Arcade { .. } => None,
            };
            match stage_measure::run_check(&times, &stretches, pace.as_deref()) {
                Some((_, why)) => Err(why),
                None => Ok(times),
            }
        }
    };
    let mut done = std::mem::take(&mut job.done);
    if let Err(why) = &result {
        crate::program_log::log(&format!("measure: {}: {why}", job.run.name()));
        if let Some(again) = job.run.again() {
            start(editor, again, done);
            return;
        }
    }
    match job.run {
        Run::Class { class, car } => {
            let outcome = result
                .map(|times| (car, times))
                .map_err(|why| stage_measure::class_refusal(class, &why));
            done.push(ClassRun { class, outcome });
        }
        Run::Arcade { car } => {
            editor.measure.arcade = Some(result.map(|times| (car, times)).map_err(|why| {
                format!(
                    "the arcade's run: none of the A8 cars ({}) drove the whole stage; in the last, {why}",
                    CLASS_CARS[0].join(", ")
                )
            }));
        }
    }
    match job.run.next() {
        Some(next) => start(editor, next, done),
        None => finish(editor, done),
    }
}

fn remove_files() {
    let runs = (0..CLASSES).map(|class| Run::Class { class, car: 0 });
    for run in runs.chain([Run::Arcade { car: 0 }]) {
        let file = run.file();
        let _ = std::fs::remove_file(crate::measure::progress_file(&file));
        let _ = std::fs::remove_file(&file);
    }
}

/// Every run is done (`done`: each class's, in order; the arcade's in the state): when every class
/// and the arcade drove the whole stage the timing is the stage's and the fields are filled from
/// it, else nothing is filled and the refusals are told.
fn finish(editor: &mut Editor, done: Vec<ClassRun>) {
    editor.measure.classes.clone_from(&done);
    let mut refused: Vec<String> = done
        .iter()
        .filter_map(|c| c.outcome.as_ref().err().cloned())
        .collect();
    let arcade = match editor.measure.arcade.clone() {
        Some(Ok((_, times))) => Some(times),
        Some(Err(why)) => {
            refused.push(why);
            None
        }
        None => None,
    };
    if !refused.is_empty() {
        editor.measure.failed = Some(format!("nothing is filled: {}", refused.join(". ")));
        return;
    }
    let taken: Vec<(usize, Vec<u32>)> = done.into_iter().filter_map(|c| c.outcome.ok()).collect();
    let measured = Measured {
        class: taken.iter().map(|(_, t)| t.clone()).collect(),
        cars: taken.iter().map(|&(car, _)| car as u32).collect(),
        arcade: arcade.unwrap_or_default(),
    };
    let made =
        measured.clone().checked().and_then(|m| {
            match rc2k_core::stage_edit::check::timing(&editor.image) {
                Some(ways) => stage_measure::fits(&m, ways.len()).map(|()| m),
                None => Err("the course has no route with a finish".to_owned()),
            }
        });
    match made {
        Err(why) => editor.measure.failed = Some(why),
        Ok(m) => {
            // A class slower than the next one lost time the slower car did not: the driver left
            // the road in it. Such times are the stage's only when the player takes them.
            let slower: Vec<String> = stage_measure::slower_than_next(&m.class)
                .iter()
                .map(|s| s.text(m.places()))
                .collect();
            if slower.is_empty() {
                take(editor, &m);
            } else {
                editor.message = format!(
                    "timed, but nothing is filled yet: {} (Stage details: keep the times or time the stage again)",
                    slower.join("; ")
                );
                editor.measure.held = Some((m, slower));
            }
        }
    }
}

/// The timing `m` is the stage's: the fields are filled from it and saved with the details (the
/// measure is of the saved stage).
fn take(editor: &mut Editor, m: &Measured) {
    match editor.details.fill_from_measure(m, editor.stage) {
        Ok(()) => {
            editor.details_save = true;
            editor.message = format!(
                "timed: the computer driver took {} in the A8 car; the times are filled and saved",
                rc2k_core::mods::stage_times::clock(m.finish())
            );
        }
        Err(why) => editor.measure.failed = Some(why),
    }
}

/// Each class's line: the driver's time in the class's car and the class time it gives, or why the
/// class was refused; beside it the estimate from the route's pace (what the times are while the
/// stage is not timed), so the spread between the two is seen.
fn class_lines(ui: &Ui, editor: &mut Editor) {
    let estimate = super::details_ui::route_estimate(editor);
    let base = editor.details.base.as_ref().map(|(_, b)| b.class);
    let clock = rc2k_core::mods::stage_times::clock;
    let from_timing: Vec<ClassRun> = if editor.measure.classes.is_empty() {
        match &editor.details.measured {
            Some(m) if m.by_class() => (0..CLASSES)
                .map(|class| ClassRun {
                    class,
                    outcome: Ok((m.cars[class] as usize, m.class[class].clone())),
                })
                .collect(),
            _ => Vec::new(),
        }
    } else {
        editor.measure.classes.clone()
    };
    for run in &from_timing {
        let k = run.class;
        let route = estimate.map_or_else(String::new, |e| {
            format!("; the route's estimate {}", clock(e[k]))
        });
        match &run.outcome {
            Ok((car, times)) => {
                let finish = times.last().copied().unwrap_or(0);
                let class = match (base, stage_measure::base_driver(editor.stage, k, *car)) {
                    (Some(b), Some(d)) => format!(
                        ", class time {}",
                        clock(stage_measure::class_time(finish, b[k], d))
                    ),
                    _ => String::new(),
                };
                ui.text(format!(
                    "{}: the driver {} in the {}{class}{route}",
                    CLASS_NAMES[k],
                    clock(finish),
                    CLASS_CARS[k][*car]
                ));
            }
            Err(why) => ui.text_colored([1.0, 0.5, 0.4, 1.0], format!("{why}{route}")),
        }
    }
}

/// A timing held back because a class came out slower than the next: what was found, and the
/// player's say whether its times are the stage's all the same.
fn held_lines(ui: &Ui, editor: &mut Editor) {
    let Some((_, slower)) = &editor.measure.held else {
        return;
    };
    let _wrap = ui.push_text_wrap_pos(0.0);
    for line in slower {
        ui.text_colored([1.0, 0.8, 0.4, 1.0], format!("Not filled: {line}."));
    }
    ui.text(
        "Ease that stretch and time the stage again, or keep the times as the driver drove them.",
    );
    if ui.button("Keep these times##details_measure_keep")
        && let Some((m, _)) = editor.measure.held.take()
    {
        take(editor, &m);
    }
    ui.same_line();
    if ui.button("Leave them##details_measure_leave") {
        editor.measure.held = None;
        editor.message = "the timing was left: the times are as they were".to_owned();
    }
}

/// The window's part: the state of the times and the buttons.
pub(super) fn section(ui: &Ui, editor: &mut Editor) {
    let ways = rc2k_core::stage_edit::check::timing(&editor.image).map_or(0, |w| w.len());
    if let Some(job) = &editor.measure.job {
        let done = progress(job).unwrap_or(0.0) / 100.0;
        let step = job.run.step();
        ui.text(format!(
            "Timing, run {} of {RUNS} ({}), {} s",
            step + 1,
            job.run.name(),
            job.began.elapsed().as_secs()
        ));
        ui.progress_bar((step as f32 + done) / RUNS as f32).build();
        if ui.button("Cancel the timing##details_measure_cancel") {
            editor.measure.cancel = true;
        }
        return;
    }
    match &editor.details.measured {
        None => ui.text_colored(
            [1.0, 0.8, 0.4, 1.0],
            "These times are estimates from the base stage's pace over this route. Timing the stage drives it with the game's computer driver in each class and fits them to this road.",
        ),
        Some(m) if !m.by_class() => ui.text_colored(
            [1.0, 0.8, 0.4, 1.0],
            "The stage was measured by an older editor, in one car: time it again to fill the times from a run in each class's car.",
        ),
        Some(m) => {
            ui.text(format!(
                "Timed with the game's driver: {} over the route in the A8 car, {} timed places.",
                rc2k_core::mods::stage_times::clock(m.finish()),
                m.places()
            ));
            if let Err(why) = stage_measure::fits(m, ways) {
                ui.text_colored([1.0, 0.5, 0.4, 1.0], why);
            }
        }
    }
    class_lines(ui, editor);
    if let Some(why) = &editor.measure.failed {
        ui.text_colored([1.0, 0.5, 0.4, 1.0], format!("Not timed: {why}"));
    }
    held_lines(ui, editor);
    let reason = cannot(editor);
    let label = if editor.details.measured.is_some() {
        "Time the stage again##details_measure"
    } else {
        "Time the stage##details_measure"
    };
    if super::greyed::unless(ui, reason.as_deref(), || ui.button(label)) {
        editor.measure.ask = true;
    }
    if editor
        .details
        .measured
        .as_ref()
        .is_some_and(Measured::by_class)
        && ui.button("Fill the times from the timing##details_measure_fill")
        && let Some(m) = editor.details.measured.clone()
        && let Err(why) = editor.details.fill_from_measure(&m, editor.stage)
    {
        editor.measure.failed = Some(why);
    }
}

/// What the remote driver asks of the measure.
#[cfg(feature = "remote")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Status,
    Start,
    Cancel,
}

/// The remote driver's way of pressing the buttons and reading the window: the answer says what
/// the measure is doing or has given (the filled fields as the window holds them).
#[cfg(feature = "remote")]
pub(super) fn remote(editor: &mut Editor, ask: Ask) -> String {
    match ask {
        Ask::Start => match cannot(editor) {
            // The window reads the base stage when it is open (a frame after it opens).
            Some(_) if !editor.details.open => {
                editor.details.open = true;
                return "the Stage details window opened: ask again".to_owned();
            }
            Some(why) => return format!("not started: {why}"),
            None => editor.measure.ask = true,
        },
        Ask::Cancel => editor.measure.cancel = true,
        Ask::Status => {}
    }
    if let Some(job) = &editor.measure.job {
        return format!(
            "running: {} {:.1}%",
            job.run.name(),
            progress(job).unwrap_or(0.0)
        );
    }
    if let Some(why) = &editor.measure.failed {
        return format!("failed: {why}");
    }
    if let Some((m, slower)) = &editor.measure.held {
        return format!("held: class {:?}: {}", m.class, slower.join("; "));
    }
    let d = &editor.details;
    match &d.measured {
        None => "idle: not measured".to_owned(),
        Some(m) => format!(
            "measured: class {:?} cars {:?} arcade {:?} | class {:?} fastest {:?} gap {} arcade {:?}",
            m.class, m.cars, m.arcade, d.class, d.fastest, d.gap, d.arcade
        ),
    }
}
