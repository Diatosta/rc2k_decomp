//! "Time the stage" (the Stage details window): the stage driven by the game's own computer driver,
//! off screen and on a clock of its own (`measure`), to fill the class times, the fastest rivals'
//! times and the arcade's clock from what the driver took.
//!
//! The run is this program again (`--measure-stage`), five times: as a single rally drives the
//! stage, once in a car of each of the four classes (`CLASS_CARS`), and as the arcade drives it
//! (the other way round). Each run writes its times into a file the editor reads when the program
//! ends; the progress file says how far it has come. The stage must be saved first (the run reads
//! the mod's files, not the editor's memory), with only its own mod in force (`--only-mod`). The
//! runs' times are kept in the stage's manifest (`[measured]`), so that they are not made again,
//! and "Time the stage again" makes them anew.

use super::state::{Editor, Target};
use crate::platform::ffi::imgui::ui::Ui;
use rc2k_core::mods::stage_measure::{self, Measured};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

/// Whether the system lets the program start itself again (the phones and the web build do not).
const CAN_MEASURE: bool = !cfg!(any(web, target_os = "ios", target_os = "android"));

/// The place of the measured stage on the stage choice: the first stage of the first rally of the
/// mod (the program puts it there, `--stage-id`).
const MEASURE_STAGE: &str = "7-1";

/// The car each class's run is made in (A8, A7, A6, A5): the class's first car in the game's own
/// list, so that the same stage always gives the same times whatever car the player drives. The
/// arcade's run is made in the first class's.
const CLASS_CARS: [&str; 4] = [
    "Seat Cordoba WRC",
    "Renault Megane",
    "Peugeot 106 Maxi",
    "Nissan Micra Maxi",
];
/// The gearbox of every measured run: the first of the three.
const GEARBOX: &str = "1";

/// The runs a measure is made of, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Run {
    /// As a single rally drives the stage, in a car of the class (0: A8 .. 3: A5).
    Class(usize),
    /// As the arcade drives it.
    Arcade,
}

/// How many runs a measure is made of: one for each class, then the arcade's.
const RUNS: usize = 5;

impl Run {
    fn name(self) -> String {
        match self {
            Run::Class(k) => format!(
                "the single rally's run in the {} class's car",
                CLASS_NAMES[k]
            ),
            Run::Arcade => "the arcade's run".to_owned(),
        }
    }

    /// The run's place among the measure's runs (0 ..).
    fn step(self) -> usize {
        match self {
            Run::Class(k) => k,
            Run::Arcade => RUNS - 1,
        }
    }

    /// The run after this one, none after the last.
    fn next(self) -> Option<Run> {
        match self {
            Run::Class(k) if k + 1 < CLASS_CARS.len() => Some(Run::Class(k + 1)),
            Run::Class(_) => Some(Run::Arcade),
            Run::Arcade => None,
        }
    }

    /// The run's file, in the game's `var` folder.
    fn file(self) -> PathBuf {
        let name: &[u8] = match self {
            Run::Class(0) => b"var\\measure_class1.txt",
            Run::Class(1) => b"var\\measure_class2.txt",
            Run::Class(2) => b"var\\measure_class3.txt",
            Run::Class(_) => b"var\\measure_class4.txt",
            Run::Arcade => b"var\\measure_arcade.txt",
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
            match self {
                Run::Class(k) => CLASS_CARS[k],
                Run::Arcade => CLASS_CARS[0],
            },
            "--gearbox",
            GEARBOX,
            "--then",
            "quit",
        ]
        .map(String::from)
        .into();
        if self == Run::Arcade {
            args.extend(["--stage-set".into(), "arcade".into()]);
        }
        args
    }
}

/// The classes' names, A8 first.
const CLASS_NAMES: [&str; 4] = ["A8", "A7", "A6", "A5"];

/// What one run gave: the stage times at the places and the checkpoints it got stuck at.
#[derive(Clone, Debug, Default)]
struct Done {
    times: Vec<u32>,
    stuck: Vec<u32>,
}

/// A measure being made.
struct Job {
    run: Run,
    child: Child,
    /// What the runs before this one gave, in order.
    done: Vec<Done>,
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
    /// What the last measure that gave times says is wrong with them (places the driver got stuck
    /// at, where it was put on further).
    warning: Option<String>,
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
    if stage_measure::base_driver(editor.stage).is_none() {
        return Some("the base stage has no driver times to fill from".into());
    }
    None
}

fn start(editor: &mut Editor, run: Run, done: Vec<Done>) {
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
            None => start(editor, Run::Class(0), Vec::new()),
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
    match outcome {
        Err(why) => editor.measure.failed = Some(format!("{}: {why}", job.run.name())),
        Ok(crate::measure::Outcome::Failed(why)) => {
            editor.measure.failed = Some(format!("{}: {why}", job.run.name()));
        }
        Ok(crate::measure::Outcome::Done { times, stuck }) => {
            let mut done = std::mem::take(&mut job.done);
            done.push(Done { times, stuck });
            match job.run.next() {
                Some(next) => start(editor, next, done),
                None => finish(editor, done),
            }
        }
    }
}

fn remove_files() {
    for run in (0..CLASS_CARS.len()).map(Run::Class).chain([Run::Arcade]) {
        let file = run.file();
        let _ = std::fs::remove_file(crate::measure::progress_file(&file));
        let _ = std::fs::remove_file(&file);
    }
}

/// Every run is done (`done`, in the order of `Run`): the measure is the stage's, and the fields
/// are filled from it.
fn finish(editor: &mut Editor, done: Vec<Done>) {
    let runs: Vec<Run> = (0..CLASS_CARS.len())
        .map(Run::Class)
        .chain([Run::Arcade])
        .collect();
    let stuck: Vec<(String, Vec<u32>)> = runs
        .iter()
        .zip(&done)
        .map(|(run, d)| (run.name(), d.stuck.clone()))
        .collect();
    let (classes, arcade) = done.split_at(CLASS_CARS.len().min(done.len()));
    let measured = Measured {
        class: classes.iter().map(|d| d.times.clone()).collect(),
        arcade: arcade.first().map(|d| d.times.clone()).unwrap_or_default(),
    };
    if let Some(why) = stage_measure::stuck_problem(&stuck) {
        editor.measure.failed = Some(why);
        editor.measure.warning = None;
        return;
    }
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
            editor.measure.warning = stuck_warning(&stuck);
            match editor.details.fill_from_measure(&m, editor.stage) {
                Ok(()) => {
                    // Kept at once: the measure is of the saved stage, and the details are saved
                    // with it.
                    editor.details_save = true;
                    editor.message = format!(
                        "timed: the computer driver took {} in the A8 car; the times are filled and saved",
                        rc2k_core::mods::stage_times::clock(m.finish())
                    );
                }
                Err(why) => editor.measure.failed = Some(why),
            }
        }
    }
}

/// What to tell of the checkpoints the driver got stuck at (each run's name and its list), if it
/// did.
fn stuck_warning(stuck: &[(String, Vec<u32>)]) -> Option<String> {
    let at = |list: &[u32]| {
        list.iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut parts = Vec::new();
    for (run, list) in stuck {
        if !list.is_empty() {
            parts.push(format!("{run}: at checkpoint {}", at(list)));
        }
    }
    (!parts.is_empty()).then(|| {
        format!(
            "The computer driver got stuck and was put on further along ({}): the times are a little shorter than a driver that did not stick would take. Look at those places on the road.",
            parts.join("; ")
        )
    })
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
            "These times are estimates, from the base stage's pace over this route's bends and straights. Timing the stage drives it with the game's computer driver in a car of each class and makes them fit this road.",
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
    if let Some(warning) = &editor.measure.warning {
        ui.text_colored([1.0, 0.8, 0.4, 1.0], warning);
    }
    if let Some(why) = &editor.measure.failed {
        ui.text_colored([1.0, 0.5, 0.4, 1.0], format!("Not timed: {why}"));
    }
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
    let d = &editor.details;
    match &d.measured {
        None => "idle: not measured".to_owned(),
        Some(m) => format!(
            "measured: class {:?} arcade {:?} stuck {:?} | class {:?} fastest {:?} gap {} arcade {:?}",
            m.class, m.arcade, editor.measure.warning, d.class, d.fastest, d.gap, d.arcade
        ),
    }
}
