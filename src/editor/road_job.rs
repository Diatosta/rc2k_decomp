//! Building the stage's roads without holding the editor: a build of a very long road runs on a
//! thread of its own, its progress is shown, and Cancel (or Escape) ends it. Two things ask for a
//! build: Apply (which waits for it behind a question window that shows how far it is) and the
//! road line's preview (which is built in the background, the last picture kept meanwhile).
//! Apply's thread goes on from the built roads to the whole new stage (`road_apply::settle`: the
//! stage laid on them, its course opened, the other lines built again), so the editor shows the
//! stage as it was, and answers the player, until it takes the new one in one step.
//! A finished build is kept until the one who asked for it takes it, found by its inputs.

use super::state::Editor;
use crate::platform::ffi::imgui::ui::{ItemFlags, Key, Ui, WindowFlags};
use rc2k_core::stage_edit::EditError;
use rc2k_core::stage_edit::image::CourseImage;
use rc2k_core::stage_edit::road_apply::settle::{Settle, Settled, Step, Watch, settle};
use rc2k_core::stage_edit::road_line::Built;
use rc2k_core::stage_edit::road_work::{RoadWork, was_cancelled};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Instant;

pub(super) use rc2k_core::stage_edit::road_apply::Inputs;

/// What asked for the build.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Purpose {
    Apply(u32),
    Preview,
}

/// What a finished build made.
pub(super) struct Output {
    pub built: Built,
    /// The course of the roads as they were (Apply's zero), when there were such roads.
    pub before: Option<CourseImage>,
    /// Why the roads as they were could not be built (hand work is then told without them).
    pub before_failed: Option<String>,
}

/// The stage an Apply's thread made of its built roads.
pub(super) struct Applied {
    pub settled: Settled,
    /// Why the roads as they were could not be built (hand work is then told without them).
    pub before_failed: Option<String>,
}

/// What a build thread answers: the built roads, or for an Apply the stage made of them.
enum Answer {
    Roads(Box<Output>),
    Stage(Box<Applied>),
}

struct Running {
    /// Asked to stop for the build that comes next (`RoadJobs::next`): its answer is not kept.
    superseded: bool,
    inputs: Inputs,
    purpose: Purpose,
    works: Vec<Arc<RoadWork>>,
    /// How far an Apply's thread is after the roads are built.
    watch: Option<Arc<Watch>>,
    result: Receiver<Result<Answer, EditError>>,
    started: Instant,
}

struct Ready {
    inputs: Inputs,
    purpose: Purpose,
    result: Result<Answer, EditError>,
}

/// The editor's road builds: the one running, the one that waits for it to end, and the one
/// finished, if any. One build thread runs at a time: a new ask stops the running build and
/// starts its own when that has ended.
#[derive(Default)]
pub struct RoadJobs {
    running: Option<Running>,
    next: Option<(Inputs, Purpose, Option<Box<Settle>>)>,
    ready: Option<Ready>,
}

impl RoadJobs {
    /// How far the running build is, from 0 to 1, when one is running for Apply.
    pub(super) fn apply_progress(&self) -> Option<f32> {
        if let Some((_, Purpose::Apply(_), _)) = &self.next {
            return Some(0.0);
        }
        let run = self.running.as_ref()?;
        (matches!(run.purpose, Purpose::Apply(_)) && !run.superseded).then(|| progress_of(run))
    }

    /// Where the running Apply is once its roads are built (`Step::Waiting` until then), when one
    /// is running.
    pub(super) fn apply_step(&self) -> Option<Step> {
        self.apply_progress()?;
        Some(
            self.running
                .as_ref()
                .filter(|run| !run.superseded)
                .and_then(|run| run.watch.as_ref())
                .map_or(Step::Waiting, |watch| watch.step()),
        )
    }

    /// How far the running preview build is, when one is.
    pub(super) fn preview_progress(&self) -> Option<f32> {
        let run = self.running.as_ref()?;
        (run.purpose == Purpose::Preview && !run.superseded && self.next.is_none())
            .then(|| progress_of(run))
    }

    /// Asks the running build to stop, and the build waiting for it is not started.
    pub(super) fn cancel(&mut self) {
        self.next = None;
        if let Some(run) = &self.running {
            for work in &run.works {
                work.cancel();
            }
            if let Some(watch) = &run.watch {
                watch.cancel();
            }
        }
    }

    /// The finished build of these inputs for Apply, if there is one: `Some(Err)` is why it was
    /// refused. A finished build of other inputs (the roads changed while it ran) is dropped and
    /// told as a refusal.
    pub(super) fn take_apply(&mut self, inputs: &Inputs) -> Option<Result<Applied, EditError>> {
        let ready = self
            .ready
            .take_if(|r| matches!(r.purpose, Purpose::Apply(_)))?;
        if ready.inputs != *inputs {
            return Some(Err(EditError::new(CHANGED_MEANWHILE)));
        }
        Some(match ready.result {
            Ok(Answer::Stage(applied)) => Ok(*applied),
            // An Apply's build is always asked for with its stage to make (`start_apply`).
            Ok(Answer::Roads(_)) => Err(EditError::ended_without_answer()),
            Err(why) => Err(why),
        })
    }

    /// The finished preview build of these inputs, if there is one.
    pub(super) fn take_preview(&mut self, inputs: &Inputs) -> Option<Result<Output, EditError>> {
        let ready = self
            .ready
            .take_if(|r| r.purpose == Purpose::Preview && r.inputs == *inputs)?;
        Some(match ready.result {
            Ok(Answer::Roads(output)) => Ok(*output),
            // A preview is never asked for with a stage to make.
            Ok(Answer::Stage(_)) => Err(EditError::ended_without_answer()),
            Err(why) => Err(why),
        })
    }

    /// Whether a build of these inputs for this purpose is already running.
    pub(super) fn is_running(&self, inputs: &Inputs, purpose: Purpose) -> bool {
        match &self.next {
            Some((next, wanted, _)) => *wanted == purpose && next == inputs,
            None => self
                .running
                .as_ref()
                .is_some_and(|r| !r.superseded && r.purpose == purpose && r.inputs == *inputs),
        }
    }

    /// Asks for the build of `inputs` on a thread of its own. A build running for something else is
    /// stopped, and this one starts when it has ended (`poll`): two build threads never run at once.
    pub(super) fn start(&mut self, inputs: Inputs, purpose: Purpose) {
        self.start_with(inputs, purpose, None);
    }

    /// Asks for the Apply of road line `id`: the build of `inputs`, and the stage `stage` made of
    /// the built roads on the same thread.
    pub(super) fn start_apply(&mut self, inputs: Inputs, id: u32, stage: Settle) {
        self.start_with(inputs, Purpose::Apply(id), Some(Box::new(stage)));
    }

    fn start_with(&mut self, inputs: Inputs, purpose: Purpose, stage: Option<Box<Settle>>) {
        self.ready = None;
        if let Some(run) = &mut self.running {
            run.superseded = true;
            self.cancel();
            self.next = Some((inputs, purpose, stage));
            return;
        }
        self.spawn(inputs, purpose, stage);
    }

    /// Starts the build of `inputs` on a thread of its own (none is running).
    fn spawn(&mut self, inputs: Inputs, purpose: Purpose, stage: Option<Box<Settle>>) {
        let phases = 1 + usize::from(inputs.was.is_some());
        let works: Vec<Arc<RoadWork>> = (0..phases).map(|_| Arc::new(RoadWork::new())).collect();
        let watch = stage.as_ref().map(|_| Arc::new(Watch::default()));
        let (send, result) = std::sync::mpsc::channel();
        let job = (inputs.clone(), works.clone(), watch.clone());
        std::thread::spawn(move || {
            let (inputs, works, watch) = job;
            let step = super::step_time::StepTime::start();
            let output = inputs.build_now(&works[0]).and_then(|built| {
                // No build of the roads as they were (none yet), or one that cannot be made: no zero
                // then, and the reason goes to the player.
                let (before, before_failed) = match works.get(1).and_then(|w| inputs.build_was(w)) {
                    Some(Ok(b)) => (Some(b.image), None),
                    Some(Err(why)) if was_cancelled(&why) => return Err(why),
                    Some(Err(why)) => (None, Some(why.0)),
                    None => (None, None),
                };
                Ok(Output {
                    built,
                    before,
                    before_failed,
                })
            });
            step.log("the roads built on their thread");
            let answer = match (output, stage.zip(watch)) {
                (Ok(output), Some((stage, watch))) => {
                    let step = super::step_time::StepTime::start();
                    let before_failed = output.before_failed;
                    let settled = settle(*stage, output.built, output.before, &watch);
                    step.log("the new stage made of the built roads on their thread");
                    settled.map(|settled| {
                        Answer::Stage(Box::new(Applied {
                            settled,
                            before_failed,
                        }))
                    })
                }
                (Ok(output), None) => Ok(Answer::Roads(Box::new(output))),
                (Err(why), _) => Err(why),
            };
            // The editor may have gone on without waiting: nobody to tell is no fault.
            let _ = send.send(answer);
        });
        self.running = Some(Running {
            superseded: false,
            inputs,
            purpose,
            works,
            watch,
            result,
            started: Instant::now(),
        });
    }
}

/// What an Apply is refused with when the roads are not the ones its build was asked for.
const CHANGED_MEANWHILE: &str = "the roads changed while they were being built: Apply again";

fn progress_of(run: &Running) -> f32 {
    run.works.iter().map(|w| w.progress()).sum::<f32>() / run.works.len() as f32
}

/// Takes in a finished build, once a frame; Apply's is carried on at once (the apply asks for
/// its build again and finds it).
pub(super) fn poll(editor: &mut Editor) {
    let jobs = &mut editor.lines.jobs;
    let Some(run) = &jobs.running else { return };
    let finished = match run.result.try_recv() {
        Ok(result) => Some(result),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err(EditError::ended_without_answer())),
    };
    let Some(result) = finished else { return };
    let Some(run) = jobs.running.take() else {
        return;
    };
    crate::program_log::log(&format!(
        "editor: road build for {:?} took {} ms",
        run.purpose,
        run.started.elapsed().as_millis()
    ));
    // A build that was stopped for the next one: its answer is not wanted, and the next starts.
    if run.superseded {
        if let Some((inputs, purpose, stage)) = jobs.next.take() {
            jobs.spawn(inputs, purpose, stage);
        }
        return;
    }
    if let Err(why) = &result
        && was_cancelled(why)
    {
        if matches!(run.purpose, Purpose::Apply(_)) {
            editor.message = "the road build was cancelled; nothing was applied".to_owned();
            // A cancelled laying from the lines alone is over: the next Apply is a plain one.
            editor.lines.bare = super::lines::Bare::Off;
        }
        return;
    }
    jobs.ready = Some(Ready {
        inputs: run.inputs,
        purpose: run.purpose,
        result,
    });
    if let Purpose::Apply(id) = run.purpose {
        super::lines::apply(editor, id);
    }
}

/// The window that shows how far Apply's build is and lets it be cancelled (Escape cancels too).
pub(super) fn question(ui: &Ui, editor: &mut Editor) {
    const TITLE: &str = "Building the road";
    let progress = editor.lines.jobs.apply_progress();
    if progress.is_some() && !ui.is_popup_open(TITLE) {
        ui.open_popup(TITLE);
    }
    let flags = WindowFlags::NO_SAVED_SETTINGS | WindowFlags::ALWAYS_AUTO_RESIZE;
    // Only Cancel and Escape cancel: a window that went away for another reason (a window taking
    // the focus closes it) is opened again while the build runs.
    let mut cancelled = false;
    if let Some(_open) = ui.begin_modal_popup_config(TITLE).flags(flags).begin() {
        let Some(progress) = progress else {
            ui.close_current_popup();
            return;
        };
        ui.text(applying_text(
            progress,
            editor.lines.jobs.apply_step().unwrap_or(Step::Waiting),
        ));
        // The Enter that started the build must not press Cancel: the button is for the mouse (and
        // Escape is the key).
        let no_nav = ui.push_item_flag(ItemFlags::NO_NAV, true);
        let pressed = ui.button("Cancel");
        drop(no_nav);
        if pressed || ui.is_key_pressed(Key::Escape) {
            cancelled = true;
            ui.close_current_popup();
        }
    }
    if cancelled {
        editor.lines.jobs.cancel();
        editor.escape_eaten = true;
    }
}

/// What the player is told while an Apply runs: how far the roads are, then what is made of them.
pub(super) fn applying_text(progress: f32, step: Step) -> String {
    match step {
        Step::Waiting => format!("The stage's roads are being laid: {:.0}%", progress * 100.0),
        Step::Laying => "The stage is being laid on the new roads".to_owned(),
        Step::Finishing => "The new stage is being written".to_owned(),
        Step::Lines { done, of } => {
            format!("The stage's other lines are being built again: {done} of {of}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_wait_says_what_the_apply_is_doing() {
        assert_eq!(
            applying_text(0.42, Step::Waiting),
            "The stage's roads are being laid: 42%"
        );
        assert_eq!(
            applying_text(1.0, Step::Lines { done: 3, of: 7 }),
            "The stage's other lines are being built again: 3 of 7"
        );
    }

    /// A build with no earlier roads to compare (the usual first Apply) answers, and does not end
    /// the build thread without an answer.
    #[test]
    fn a_build_with_no_earlier_roads_answers() {
        let mut jobs = RoadJobs::default();
        let inputs = Inputs {
            now: Vec::new(),
            was: None,
            gates: None,
            pictures: Default::default(),
            told: Vec::new(),
        };
        jobs.start(inputs, Purpose::Apply(1));
        let run = jobs.running.as_ref().expect("the build is running");
        let answer = run
            .result
            .recv_timeout(Duration::from_secs(30))
            .expect("the build thread answered");
        if let Ok(Answer::Roads(output)) = answer {
            assert!(output.before.is_none());
        }
    }

    /// A build asked for while one runs waits for it: one thread at a time, and the waiting build
    /// is the one `is_running` and the progress speak of.
    #[test]
    fn a_build_asked_while_one_runs_waits_for_it() {
        let inputs = || Inputs {
            now: Vec::new(),
            was: None,
            gates: None,
            pictures: Default::default(),
            told: Vec::new(),
        };
        let mut jobs = RoadJobs::default();
        jobs.start(inputs(), Purpose::Preview);
        jobs.start(inputs(), Purpose::Apply(1));
        assert!(jobs.running.as_ref().is_some_and(|r| r.superseded));
        assert!(jobs.is_running(&inputs(), Purpose::Apply(1)));
        assert!(!jobs.is_running(&inputs(), Purpose::Preview));
        assert_eq!(jobs.apply_progress(), Some(0.0));
        assert_eq!(jobs.preview_progress(), None);
        jobs.cancel();
        assert!(jobs.next.is_none());
        assert_eq!(jobs.apply_progress(), None);
    }
}
