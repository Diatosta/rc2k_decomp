//! A program's call on a thread of its own: the game goes on (a loading screen with its bar and a
//! cancel) while the program runs, and nothing the program does can stop the game's thread. A panic
//! in the host or the interpreter stays in the thread and comes back as a refusal.

use super::runtime::{CallOutput, Limits, ProgramError, ProgramInstance, ProgramRuntime};
use rc2k_core::programs::control::Control;
use rc2k_core::programs::host::{Files, Host, LogLine};
use rc2k_core::programs::key::Digest;
#[cfg(test)]
use rc2k_core::programs::key::ModuleHash;
use rc2k_core::programs::output::builder_jobs_problem;
use rc2k_program::api::log_level;
use rc2k_program::kind::Kind;
use std::panic::AssertUnwindSafe;
use std::sync::Arc;
use std::thread::JoinHandle;

/// One call of one program, for the worker to make an instance for, run the set-up of and call.
pub struct Job {
    /// The mod the program belongs to: its lines in the log begin with it.
    pub mod_id: String,
    pub module: Vec<u8>,
    /// The API version the manifest says the module was built for.
    pub api: u32,
    /// The handler to call.
    pub handler: Kind,
    /// The input block.
    pub input: Vec<u8>,
    pub files: Box<dyn Files>,
    pub limits: Limits,
}

/// What a finished job gives.
#[derive(Debug)]
pub struct Finished {
    pub output: CallOutput,
    /// The handlers the program registered (what the tests check).
    #[cfg(test)]
    pub handlers: Vec<Kind>,
    /// The module's hash (what the tests check).
    #[cfg(test)]
    pub module: ModuleHash,
}

/// A job that is running.
pub struct Running {
    control: Arc<Control>,
    thread: JoinHandle<Result<Finished, ProgramError>>,
}

/// The program thread's own stack: the interpreter's dispatch is deep in builds whose code is not
/// inlined across crates (no link-time optimisation), more than the default 2 MiB; the guest's own
/// calls are bounded by the runtime's limits.
const PROGRAM_STACK_BYTES: usize = 64 << 20;

impl Running {
    /// Starts `job` on a thread with `runtime`.
    pub fn start(
        runtime: Arc<dyn ProgramRuntime + Send + Sync>,
        job: Job,
    ) -> Result<Self, ProgramError> {
        let control = Arc::new(Control::new());
        let shared = control.clone();
        let thread = std::thread::Builder::new()
            .name("program".into())
            .stack_size(PROGRAM_STACK_BYTES)
            .spawn(move || {
                let id = job.mod_id.clone();
                std::panic::catch_unwind(AssertUnwindSafe(|| run(&*runtime, job, shared)))
                    .unwrap_or_else(|panic| {
                        let what = panic
                            .downcast_ref::<&str>()
                            .map(|s| (*s).to_owned())
                            .or_else(|| panic.downcast_ref::<String>().cloned())
                            .unwrap_or_default();
                        let error = ProgramError::Internal(what);
                        crate::program_log::log(&format!("program of {id}: {error}"));
                        Err(error)
                    })
            })
            .map_err(|e| ProgramError::Internal(format!("no thread for the program: {e}")))?;
        Ok(Self { control, thread })
    }

    /// The player cancelled: the program's next call to the game, or the end of its slice of
    /// instructions, ends it.
    pub fn cancel(&self) {
        self.control.cancel();
    }

    /// How far the program says it is, from 0 to 1.
    pub fn progress(&self) -> f32 {
        self.control.fraction()
    }

    pub fn is_finished(&self) -> bool {
        self.thread.is_finished()
    }

    /// Waits for the end and gives what the program gave, or why it is refused.
    pub fn finish(self) -> Result<Finished, ProgramError> {
        self.thread.join().unwrap_or_else(|_| {
            Err(ProgramError::Internal(
                "the program's thread ended without an answer".into(),
            ))
        })
    }
}

fn level_name(level: u32) -> &'static str {
    match level {
        log_level::ERROR => "error",
        log_level::WARN => "warn",
        log_level::INFO => "info",
        _ => "debug",
    }
}

fn write_log(id: &str, lines: &[LogLine]) {
    for line in lines {
        crate::program_log::log(&format!(
            "program of {id} [{}]: {}",
            level_name(line.level),
            line.text
        ));
    }
}

/// The program's set-up, held to a course builder's one job, and then its handler.
fn steps(
    instance: &mut dyn ProgramInstance,
    handler: Kind,
    input: &[u8],
) -> Result<(CallOutput, Vec<Kind>), ProgramError> {
    let handlers = instance.init()?;
    if let Some(why) = builder_jobs_problem(&handlers) {
        return Err(ProgramError::Misbehaved(format!(
            "registered handlers {why}"
        )));
    }
    if !handlers.contains(&handler) {
        return Err(ProgramError::Misbehaved(format!(
            "did not register the handler {} that was asked for",
            handler.name()
        )));
    }
    Ok((instance.call(handler, input)?, handlers))
}

fn run(
    runtime: &dyn ProgramRuntime,
    job: Job,
    control: Arc<Control>,
) -> Result<Finished, ProgramError> {
    let Job {
        mod_id,
        module,
        api,
        handler,
        input,
        files,
        limits,
    } = job;
    let hash = Digest::of(&module);
    let mut instance = runtime.instantiate(&module, api, Host::new(files, control), limits)?;
    let result = steps(&mut *instance, handler, &input);
    write_log(&mod_id, &instance.host().take_log());
    let name = handler.name();
    let module_hash = hash.prefix(8);
    match result {
        Ok((output, handlers)) => {
            // Only the tests ask which handlers a program registered.
            #[cfg(not(test))]
            drop(handlers);
            let s = &output.stats;
            crate::program_log::log(&format!(
                "program of {mod_id} {module_hash} ran {name}: {} instructions, {} KB of memory, {} reads ({} KB), {} ms of processor time ({} ms by the clock)",
                s.fuel,
                s.memory >> 10,
                s.reads,
                s.bytes_read >> 10,
                s.cpu_millis,
                s.millis,
            ));
            Ok(Finished {
                output,
                #[cfg(test)]
                handlers,
                #[cfg(test)]
                module: hash,
            })
        }
        Err(e) => {
            crate::program_log::log(&format!(
                "program of {mod_id} {module_hash} refused {name}: {e}"
            ));
            Err(e)
        }
    }
}
