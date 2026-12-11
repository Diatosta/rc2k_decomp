//! "Measure with the game's driver" (the Stage details window): the stage driven by the game's own
//! computer driver, off screen and on a clock of its own (`measure`), to fill the class times, the
//! fastest rivals' times and the arcade's clock from what the driver took.
//!
//! The run is this program again (`--measure-stage`), twice: as a single rally drives the stage,
//! and as the arcade drives it (the other way round). Each run writes its times into a file the
//! editor reads when the program ends; the progress file says how far it has come. The stage must
//! be saved first (the run reads the mod's files, not the editor's memory), with only its own mod
//! in force (`--only-mod`). The two runs' times are kept in the stage's manifest (`[measured]`),
//! so that they are not made again, and "Measure again" makes them anew.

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

/// The car of every measured run: the first of the car list, so that the same stage always gives
/// the same times whatever car the player drives.
const CAR: &str = "1";
/// The gearbox of every measured run: the first of the three.
const GEARBOX: &str = "1";

/// The two runs a measure is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Run {
    /// As a single rally drives the stage.
    Simulation,
    /// As the arcade drives it.
    Arcade,
}

impl Run {
    fn name(self) -> &'static str {
        match self {
            Run::Simulation => "the single rally's run",
            Run::Arcade => "the arcade's run",
        }
    }

    /// The run's file, in the game's `var` folder.
    fn file(self) -> PathBuf {
        let name: &[u8] = match self {
            Run::Simulation => b"var\\measure_simulation.txt",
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
            CAR,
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

/// A measure being made.
struct Job {
    run: Run,
    child: Child,
    /// The first run's times and the checkpoints it got stuck at, once it is done.
    simulation: Option<(Vec<u32>, Vec<u32>)>,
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
        return Some("the base stage has no measured driver time".into());
    }
    None
}

fn start(editor: &mut Editor, run: Run, simulation: Option<(Vec<u32>, Vec<u32>)>) {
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
                simulation,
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
            None => start(editor, Run::Simulation, None),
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
        Ok(crate::measure::Outcome::Done { times, stuck }) => match job.run {
            Run::Simulation => start(editor, Run::Arcade, Some((times, stuck))),
            Run::Arcade => {
                let (simulation, first_stuck) = job.simulation.take().unwrap_or_default();
                finish(editor, simulation, times, [first_stuck, stuck]);
            }
        },
    }
}

fn remove_files() {
    for run in [Run::Simulation, Run::Arcade] {
        let file = run.file();
        let _ = std::fs::remove_file(crate::measure::progress_file(&file));
        let _ = std::fs::remove_file(&file);
    }
}

/// Both runs are done: the measure is the stage's, and the fields are filled from it.
fn finish(editor: &mut Editor, simulation: Vec<u32>, arcade: Vec<u32>, stuck: [Vec<u32>; 2]) {
    let measured = Measured {
        forward: simulation,
        arcade,
    };
    if let Some(why) = stage_measure::stuck_problem(&stuck[0], &stuck[1]) {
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
            if editor.details.fill_from_measure(&m, editor.stage) {
                // Kept at once: the measure is of the saved stage, and the details are saved with it.
                editor.details_save = true;
                editor.message = format!(
                    "measured: the computer driver took {}; the times are filled and saved",
                    rc2k_core::mods::stage_times::clock(m.finish())
                );
            } else {
                editor.measure.failed =
                    Some("the base stage has no measured driver time to fill from".into());
            }
        }
    }
}

/// What to tell of the checkpoints the driver got stuck at (the single rally's run, then the
/// arcade's), if it did.
fn stuck_warning(stuck: &[Vec<u32>; 2]) -> Option<String> {
    let at = |list: &[u32]| {
        list.iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut parts = Vec::new();
    for (list, run) in stuck.iter().zip([Run::Simulation, Run::Arcade]) {
        if !list.is_empty() {
            parts.push(format!("{}: at checkpoint {}", run.name(), at(list)));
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
        let (step, offset) = match job.run {
            Run::Simulation => (1, 0.0),
            Run::Arcade => (2, 0.5),
        };
        ui.text(format!(
            "Measuring, run {step} of 2 ({}), {} s",
            job.run.name(),
            job.began.elapsed().as_secs()
        ));
        ui.progress_bar(offset + done * 0.5).build();
        if ui.button("Cancel the measure##details_measure_cancel") {
            editor.measure.cancel = true;
        }
        return;
    }
    match &editor.details.measured {
        None => ui.text_colored(
            [1.0, 0.8, 0.4, 1.0],
            "These times are estimates, from the route's length and the base stage's pace. Measuring drives the stage once with the game's computer driver and makes them fit this road.",
        ),
        Some(m) => {
            ui.text(format!(
                "Measured with the game's driver: {} over the route, {} timed places.",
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
        ui.text_colored([1.0, 0.5, 0.4, 1.0], format!("Not measured: {why}"));
    }
    let reason = cannot(editor);
    let label = if editor.details.measured.is_some() {
        "Measure again with the game's driver##details_measure"
    } else {
        "Measure with the game's driver##details_measure"
    };
    if super::greyed::unless(ui, reason.as_deref(), || ui.button(label)) {
        editor.measure.ask = true;
    }
    if editor.details.measured.is_some()
        && ui.button("Fill the times from the measure##details_measure_fill")
        && let Some(m) = editor.details.measured.clone()
        && !editor.details.fill_from_measure(&m, editor.stage)
    {
        editor.measure.failed =
            Some("the base stage has no measured driver time to fill from".into());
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
            "measured: forward {:?} arcade {:?} stuck {:?} | class {:?} fastest {:?} gap {} arcade {:?}",
            m.forward, m.arcade, editor.measure.warning, d.class, d.fastest, d.gap, d.arcade
        ),
    }
}
