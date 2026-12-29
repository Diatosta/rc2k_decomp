//! A course builder run to its checked result: the program's job on the worker's thread, its
//! output block read and every part of it checked (`rc2k_core::programs::output`) before anything
//! of the game sees a byte of it. A program that stops, runs too long or returns what does not
//! check is refused with its reason; nothing is substituted for it.

use super::runtime::{Limits, ProgramError, Stats};
use super::worker::{Finished, Job, Running};
use rc2k_core::programs::course::CourseContext;
use rc2k_core::programs::host::Files;
use rc2k_core::programs::output::{
    CourseResult, ResultContext, builder_jobs_problem, decode_course_result,
};
use rc2k_program::kind::Kind;
use std::sync::Arc;

/// What the game knows when it checks a course builder's result.
pub const RESULT_CONTEXT: ResultContext<'static> = ResultContext {
    course: CourseContext::GAME,
};

/// A course builder's checked result and what the run cost.
#[derive(Debug)]
pub struct Built {
    pub result: CourseResult,
    pub stats: Stats,
    /// The program's output block as it was given (what the cache keeps and the hash is of).
    pub output: Vec<u8>,
}

/// A course builder that is running: it can be watched, cancelled and waited for.
pub struct Building {
    mod_id: String,
    running: Running,
}

impl Building {
    /// How far the program says it is, from 0 to 1.
    pub fn progress(&self) -> f32 {
        self.running.progress()
    }

    /// The player cancelled: the program ends at its next call to the game.
    pub fn cancel(&self) {
        self.running.cancel();
    }

    pub fn is_finished(&self) -> bool {
        self.running.is_finished()
    }

    /// Waits for the end and gives the program's output block as it is, unchecked (an answer that
    /// is not a course, such as a plan).
    pub fn finish_raw(self) -> Result<(Vec<u8>, Stats), ProgramError> {
        let Finished { output, .. } = self.running.finish()?;
        Ok((output.bytes, output.stats))
    }

    /// Waits for the end and checks what the program gave.
    pub fn finish(self) -> Result<Built, ProgramError> {
        let Finished { output, .. } = self.running.finish()?;
        let mut built = from_output(&self.mod_id, output.bytes)?;
        built.stats = output.stats;
        Ok(built)
    }
}

/// The checked result of a program's output block (as the program gave it, or as a kept build
/// holds it). Refused with the reason, which is also in the log.
pub fn from_output(mod_id: &str, output: Vec<u8>) -> Result<Built, ProgramError> {
    let result = decode_course_result(&output, &RESULT_CONTEXT).map_err(|refusal| {
        let error = ProgramError::Misbehaved(format!(
            "returned something the game refuses: it {}",
            refusal.0
        ));
        crate::program_log::log(&format!("program of {mod_id} refused: {error}"));
        error
    })?;
    Ok(Built {
        result,
        stats: Stats::default(),
        output,
    })
}

/// Loads the course builder `module` and runs its set-up, building nothing (a check of the mod):
/// the module is one the game runs, it was built for `api`, and it registers the course builder's
/// handler.
pub fn load(module: &[u8], api: u32, files: Box<dyn Files>) -> Result<(), ProgramError> {
    let host = rc2k_core::programs::host::Host::new(
        files,
        Arc::new(rc2k_core::programs::control::Control::new()),
    );
    let mut instance =
        crate::programs::runtime::standard().instantiate(module, api, host, limits_of_a_load())?;
    let handlers = instance.init()?;
    match builder_jobs_problem(&handlers) {
        Some(why) => Err(ProgramError::Misbehaved(format!(
            "registered handlers {why}"
        ))),
        None => Ok(()),
    }
}

/// What a load may use: what any call of a course builder may.
fn limits_of_a_load() -> Limits {
    Limits::standard()
}

/// Starts the course builder `module` of mod `mod_id` on `input` (`course_builder_input`), reading
/// files through `files`.
pub fn start(
    mod_id: &str,
    module: Vec<u8>,
    api: u32,
    input: Vec<u8>,
    files: Box<dyn Files>,
    limits: Limits,
) -> Result<Building, ProgramError> {
    start_on(
        crate::programs::runtime::standard(),
        mod_id,
        module,
        api,
        input,
        files,
        limits,
    )
}

/// `start` on the engine `engine` (the game's own, or one a test compares with another).
fn start_on(
    engine: Arc<dyn crate::programs::runtime::ProgramRuntime + Send + Sync>,
    mod_id: &str,
    module: Vec<u8>,
    api: u32,
    input: Vec<u8>,
    files: Box<dyn Files>,
    limits: Limits,
) -> Result<Building, ProgramError> {
    let running = Running::start(
        engine,
        Job {
            mod_id: mod_id.to_owned(),
            module,
            api,
            handler: Kind::CourseBuilder,
            input,
            files,
            limits,
        },
    )?;
    Ok(Building {
        mod_id: mod_id.to_owned(),
        running,
    })
}

/// `run` on the engine `engine`.
#[cfg(test)]
pub fn run_on(
    engine: Arc<dyn crate::programs::runtime::ProgramRuntime + Send + Sync>,
    mod_id: &str,
    module: Vec<u8>,
    api: u32,
    input: Vec<u8>,
    files: Box<dyn Files>,
    limits: Limits,
) -> Result<Built, ProgramError> {
    start_on(engine, mod_id, module, api, input, files, limits)?.finish()
}

/// Runs the course builder to its end and checks what it returns (`start`, waited for): the tests'
/// way of building a course.
#[cfg(test)]
pub fn run(
    mod_id: &str,
    module: Vec<u8>,
    api: u32,
    input: Vec<u8>,
    files: Box<dyn Files>,
    limits: Limits,
) -> Result<Built, ProgramError> {
    start(mod_id, module, api, input, files, limits)?.finish()
}
