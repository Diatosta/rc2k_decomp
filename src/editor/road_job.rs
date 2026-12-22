//! Building the stage's roads without holding the editor: a build of a very long road runs on a
//! thread of its own, its progress is shown, and Cancel (or Escape) ends it. Two things ask for a
//! build: Apply (which waits for it behind a question window that shows how far it is) and the
//! road line's preview (which is built in the background, the last picture kept meanwhile).
//! A finished build is kept until the one who asked for it takes it, found by its inputs.

use super::state::Editor;
use crate::platform::ffi::imgui::ui::{ItemFlags, Key, Ui, WindowFlags};
use rc2k_core::stage_edit::EditError;
use rc2k_core::stage_edit::image::CourseImage;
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

struct Running {
    /// Asked to stop for the build that comes next (`RoadJobs::next`): its answer is not kept.
    superseded: bool,
    inputs: Inputs,
    purpose: Purpose,
    works: Vec<Arc<RoadWork>>,
    result: Receiver<Result<Output, EditError>>,
    started: Instant,
}

struct Ready {
    inputs: Inputs,
    purpose: Purpose,
    result: Result<Output, EditError>,
}

/// The editor's road builds: the one running, the one that waits for it to end, and the one
/// finished, if any. One build thread runs at a time: a new ask stops the running build and
/// starts its own when that has ended.
#[derive(Default)]
pub struct RoadJobs {
    running: Option<Running>,
    next: Option<(Inputs, Purpose)>,
    ready: Option<Ready>,
}

impl RoadJobs {
    /// How far the running build is, from 0 to 1, when one is running for Apply.
    pub(super) fn apply_progress(&self) -> Option<f32> {
        if let Some((_, Purpose::Apply(_))) = &self.next {
            return Some(0.0);
        }
        let run = self.running.as_ref()?;
        (matches!(run.purpose, Purpose::Apply(_)) && !run.superseded).then(|| progress_of(run))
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
        }
    }

    /// The finished build of these inputs for Apply, if there is one: `Some(Err)` is why it was
    /// refused. A finished build of other inputs (the roads changed while it ran) is dropped and
    /// told as a refusal.
    pub(super) fn take_apply(&mut self, inputs: &Inputs) -> Option<Result<Output, EditError>> {
        let ready = self
            .ready
            .take_if(|r| matches!(r.purpose, Purpose::Apply(_)))?;
        if ready.inputs == *inputs {
            Some(ready.result)
        } else {
            Some(Err(EditError::new(
                "the roads changed while they were being built: Apply again",
            )))
        }
    }

    /// The finished preview build of these inputs, if there is one.
    pub(super) fn take_preview(&mut self, inputs: &Inputs) -> Option<Result<Output, EditError>> {
        let ready = self
            .ready
            .take_if(|r| r.purpose == Purpose::Preview && r.inputs == *inputs)?;
        Some(ready.result)
    }

    /// Whether a build of these inputs for this purpose is already running.
    pub(super) fn is_running(&self, inputs: &Inputs, purpose: Purpose) -> bool {
        match &self.next {
            Some((next, wanted)) => *wanted == purpose && next == inputs,
            None => self
                .running
                .as_ref()
                .is_some_and(|r| !r.superseded && r.purpose == purpose && r.inputs == *inputs),
        }
    }

    /// Asks for the build of `inputs` on a thread of its own. A build running for something else is
    /// stopped, and this one starts when it has ended (`poll`): two build threads never run at once.
    pub(super) fn start(&mut self, inputs: Inputs, purpose: Purpose) {
        self.ready = None;
        if let Some(run) = &mut self.running {
            run.superseded = true;
            self.cancel();
            self.next = Some((inputs, purpose));
            return;
        }
        self.spawn(inputs, purpose);
    }

    /// Starts the build of `inputs` on a thread of its own (none is running).
    fn spawn(&mut self, inputs: Inputs, purpose: Purpose) {
        let phases = 1 + usize::from(inputs.was.is_some());
        let works: Vec<Arc<RoadWork>> = (0..phases).map(|_| Arc::new(RoadWork::new())).collect();
        let (send, result) = std::sync::mpsc::channel();
        let job = (inputs.clone(), works.clone());
        std::thread::spawn(move || {
            let (inputs, works) = job;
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
            // The editor may have gone on without waiting: nobody to tell is no fault.
            let _ = send.send(output);
        });
        self.running = Some(Running {
            superseded: false,
            inputs,
            purpose,
            works,
            result,
            started: Instant::now(),
        });
    }
}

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
        if let Some((inputs, purpose)) = jobs.next.take() {
            jobs.spawn(inputs, purpose);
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
        ui.text(format!(
            "The stage's roads are being laid: {:.0}%",
            progress * 100.0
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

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
        if let Ok(output) = answer {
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
