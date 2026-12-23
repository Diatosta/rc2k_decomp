//! What a runtime for programs is, whatever interprets the module: the trait, the limits a call is
//! held to, what a call gives back and why one is refused.

use rc2k_core::programs::host::{Host, LogLine, OutputError};
#[cfg(test)]
use rc2k_core::programs::key::ReadFile;
use rc2k_core::programs::limits::{
    MAX_CALL_SECONDS, MAX_EDITOR_INPUT_BYTES, MAX_FUEL_PER_CALL, MAX_MEMORY, MAX_OUTPUT_BYTES,
};
use rc2k_program::api::API_VERSION;
use rc2k_program::kind::Kind;
use std::fmt;
use std::time::Duration;

/// What one call of a program (its set-up, or one handler) may use. A program cannot ask for more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Instructions, counted the same on every machine by one engine, in the game's units (the
    /// interpreter's own instructions; the compiled engine counts the module's operators and turns
    /// them into these at a fixed rate).
    pub fuel: u64,
    /// The processor time the thread that runs the call may give it (`call_clock`): the time the
    /// system gives other work while the call waits is not counted.
    pub time: Duration,
    /// The bytes the module's memory may grow to (fixed when the instance is made).
    pub memory: u64,
    /// The bytes an output block may be.
    pub output: usize,
}

impl Limits {
    /// The game's limits (`rc2k_core::programs::limits`).
    pub const fn standard() -> Self {
        Self {
            fuel: MAX_FUEL_PER_CALL,
            time: Duration::from_secs(MAX_CALL_SECONDS),
            memory: MAX_MEMORY,
            output: MAX_OUTPUT_BYTES,
        }
    }
}

/// What a call cost, for the log.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Instructions run, in the game's units (as [`Limits::fuel`]).
    pub fuel: u64,
    /// The module's memory at the end, in bytes.
    pub memory: u64,
    /// The clock's time from the call's start to its end, in milliseconds.
    pub millis: u64,
    /// The processor time the call ran (what its time limit holds), in milliseconds.
    pub cpu_millis: u64,
    /// `read` and `size` calls, and the bytes the reads copied.
    pub reads: u32,
    pub bytes_read: u64,
}

/// A call's time in whole milliseconds (none: 0, a call that has not begun).
pub(super) fn millis(time: Option<Duration>) -> u64 {
    time.map_or(0, |time| {
        u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
    })
}

/// What a handler gave back.
#[derive(Debug)]
pub struct CallOutput {
    /// The output block: not yet read by anything. The checks of its kind come next
    /// (`rc2k_core::programs::output`).
    pub bytes: Vec<u8>,
    /// The files the call read and their hashes (what the tests check; the cache's key is the
    /// session's own read log).
    #[cfg(test)]
    pub reads: Vec<ReadFile>,
    /// The lines the program wrote to the log during the call.
    pub log: Vec<LogLine>,
    pub stats: Stats,
}

/// Why a program or one of its calls is refused. The text says what happened to the player; the
/// game never replaces what the program was to make with something of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProgramError {
    /// The bytes are not a module this game takes (not WebAssembly, a feature it does not allow,
    /// too large or too many parts).
    InvalidModule(String),
    /// The module imports something outside the API (the import named).
    UnknownImport(String),
    /// The module's exports are not what the API says (the export named).
    BadExport(String),
    /// The module was built for another version of the API than the manifest says.
    WrongApi { module: u32, manifest: u32 },
    /// The manifest asks for a version of the API the game does not have.
    UnknownApi(u32),
    /// The module trapped (an `unreachable`, a bad access, a stack that ran out).
    Trap(String),
    /// More instructions than a call may run.
    OutOfFuel,
    /// A call that took longer than it may.
    TookTooLong(Duration),
    /// The module needs more memory than it may have.
    OutOfMemory(u64),
    /// The player cancelled.
    Cancelled,
    /// The module reported that it could not do what it was asked.
    Failed { status: i32, reason: Option<String> },
    /// A file the module asked for is there and could not be read (the file and the reason): the
    /// call ended there, so that the module never works on as if the file were missing.
    Unreadable(String),
    /// The module registered, asked for or gave what the API does not allow.
    Misbehaved(String),
    /// A bug in the host (a panic in the interpreter): the program's fault is not known.
    Internal(String),
}

/// What is said after the reason of a module refused for a WebAssembly feature the game does not
/// allow: a newer Rust switches features on that an older one left off.
const NEWER_RUST_HINT: &str = " (built with a newer Rust than the game takes? Use the version in the project's rust-toolchain.toml)";

/// Whether the reason a module was refused with names a WebAssembly feature that is switched off
/// (the reader's own words for every such feature).
fn names_a_feature_off(why: &str) -> bool {
    why.contains("not enabled")
}

impl fmt::Display for ProgramError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidModule(why) => {
                write!(f, "is not a module this game runs: {why}")?;
                if names_a_feature_off(why) {
                    f.write_str(NEWER_RUST_HINT)?;
                }
                Ok(())
            }
            Self::UnknownImport(name) => write!(
                f,
                "imports {name}, which this game does not give (it runs api {API_VERSION}; a program built for a later one needs a newer game)"
            ),
            Self::BadExport(name) => write!(f, "does not export {name} as the API says"),
            Self::WrongApi { module, manifest } => {
                write!(
                    f,
                    "was built for api {module} but the mod's manifest says api {manifest}"
                )?;
                if *module > API_VERSION {
                    write!(
                        f,
                        " (this game runs api {API_VERSION}: the program needs a newer game)"
                    )
                } else {
                    write!(f, " (write `api = {module}` for it in mod.toml)")
                }
            }
            Self::UnknownApi(api) if *api > API_VERSION => write!(
                f,
                "asks for api {api}, which is newer than this game runs (it runs {API_VERSION}): the mod needs a newer game"
            ),
            Self::UnknownApi(api) => {
                write!(
                    f,
                    "asks for api {api}, a version of the API the game does not have"
                )
            }
            Self::Trap(what) => write!(f, "stopped: {what}"),
            Self::OutOfFuel => f.write_str("ran more instructions than a call may"),
            Self::TookTooLong(limit) => write!(
                f,
                "took too long (limit {} ms of processor time)",
                limit.as_millis()
            ),
            Self::OutOfMemory(limit) => {
                write!(f, "needed more memory than the {} MB allowed", limit >> 20)
            }
            Self::Cancelled => f.write_str("was cancelled"),
            Self::Failed {
                status,
                reason: Some(reason),
            } => write!(f, "gave up ({status}): {reason}"),
            Self::Failed {
                status,
                reason: None,
            } => write!(f, "gave up ({status}) without a reason"),
            Self::Unreadable(what) => write!(f, "was stopped: {what}"),
            Self::Misbehaved(what) => write!(f, "{what}"),
            Self::Internal(what) => write!(f, "met an internal error of the program host: {what}"),
        }
    }
}

/// The refusal of an input larger than any call takes (the game's own fault, not the program's).
pub(super) fn check_input(input: &[u8]) -> Result<(), ProgramError> {
    if input.len() > MAX_EDITOR_INPUT_BYTES {
        return Err(ProgramError::Internal(format!(
            "an input of {} bytes, more than {MAX_EDITOR_INPUT_BYTES}",
            input.len()
        )));
    }
    Ok(())
}

/// The refusal of an output the program left where it may not (`most`: the bytes it may be).
pub(super) fn output_refusal(e: OutputError, most: usize) -> ProgramError {
    ProgramError::Misbehaved(match e {
        OutputError::NoAnswer => "did not say where its output is".into(),
        OutputError::OutsideMemory => "gave an output outside its own memory".into(),
        OutputError::TooLong(len) => {
            format!("gave an output of {len} bytes, more than {most}")
        }
    })
}

/// What the host functions say ends a call when the module asked for a file that is there and
/// could not be read; the reason stays in the host.
pub(super) const UNREADABLE_FILE: &str = "a file could not be read";

/// What a host function ends the program's call with when the call is over already (cancelled,
/// or past its time).
#[derive(Debug)]
pub(super) struct CallOver;

impl fmt::Display for CallOver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the call is over")
    }
}

impl std::error::Error for CallOver {}

/// The refusal of a call that a host function or the clock ended as over: the player's cancel, or
/// the call's time spent.
pub(super) fn over(host: &Host, limits: &Limits) -> ProgramError {
    if host.control().is_cancelled() {
        ProgramError::Cancelled
    } else {
        ProgramError::TookTooLong(limits.time)
    }
}

/// An instance of a program: the module made ready, alive until it is dropped.
pub trait ProgramInstance: Send {
    /// Runs `rc2k_init` with `input` and gives its output block as it is: the kind of program
    /// decides how it is read. The lines it wrote to the log stay in the host (`host().take_log()`).
    fn init_raw(&mut self, input: &[u8]) -> Result<CallOutput, ProgramError>;

    /// Runs the handler numbered `handler` of the program for the job `kind`, whatever the program
    /// registered: whoever calls checks the number against the registration.
    fn call_raw(
        &mut self,
        kind: Kind,
        handler: u32,
        input: &[u8],
    ) -> Result<CallOutput, ProgramError>;

    /// The limits of the calls that follow (the memory stays what the instance was made with).
    fn set_limits(&mut self, limits: Limits);

    /// Runs `rc2k_init` for a course builder: the handlers (kinds) the program registers.
    fn init(&mut self) -> Result<Vec<Kind>, ProgramError>;

    /// Runs the handler of `handler` (which `init` registered) with the input block.
    fn call(&mut self, handler: Kind, input: &[u8]) -> Result<CallOutput, ProgramError>;

    /// The host behind the program's calls (its files, its failure text, its log).
    fn host(&mut self) -> &mut Host;
}

/// Something that makes instances of programs. The interpreter (`interpreter`) ships on every
/// platform; the 64-bit desktop machines (the cfg `compiled_programs`) have a compiling engine
/// beside it (`compiled`), their engine unless [`ENGINE_VARIABLE`] names the interpreter.
pub trait ProgramRuntime {
    /// Checks the module (`InvalidModule`, `UnknownImport`, `BadExport`) and makes an instance for
    /// the API `api` the manifest says it was built for, with `host` behind its calls and `limits`
    /// for each call. The module's `rc2k_api` must answer `api`.
    fn instantiate(
        &self,
        module: &[u8],
        api: u32,
        host: Host,
        limits: Limits,
    ) -> Result<Box<dyn ProgramInstance>, ProgramError>;
}

/// The environment variable that chooses the engine programs run on, for tests and measurements:
/// `interpreter` or, on the machines that have it, `compiled`; the tests also take
/// `compiled-unmetered` (no count at all, to measure what counting costs). Not set, programs run
/// on the build's own engine ([`standard`]).
pub const ENGINE_VARIABLE: &str = "RC2K_PROGRAM_ENGINE";

/// The engines' names, for the refusal of another.
const ENGINE_NAMES: &str = if cfg!(compiled_programs) {
    "interpreter, compiled"
} else {
    "interpreter (this build has no compiled engine)"
};

/// The engine that programs run on: the one [`ENGINE_VARIABLE`] names, else the compiled engine
/// where the build has it, the interpreter everywhere else.
pub fn standard() -> std::sync::Arc<dyn ProgramRuntime + Send + Sync> {
    use std::sync::Arc;
    let named = std::env::var(ENGINE_VARIABLE).unwrap_or_default();
    match named.as_str() {
        #[cfg(compiled_programs)]
        "" | "compiled" => Arc::new(super::compiled::Compiled::new(
            super::compiled::Metering::Engine,
        )),
        #[cfg(not(compiled_programs))]
        "" => Arc::new(super::interpreter::Interpreter::new()),
        "interpreter" => Arc::new(super::interpreter::Interpreter::new()),
        #[cfg(all(test, compiled_programs))]
        "compiled-unmetered" => Arc::new(super::compiled::Compiled::new(
            super::compiled::Metering::Unmetered,
        )),
        other => Arc::new(NoEngine(other.to_owned())),
    }
}

/// The engine of a name no engine of this build has: every program is refused with the name.
struct NoEngine(String);

impl ProgramRuntime for NoEngine {
    fn instantiate(
        &self,
        _module: &[u8],
        _api: u32,
        _host: Host,
        _limits: Limits,
    ) -> Result<Box<dyn ProgramInstance>, ProgramError> {
        Err(ProgramError::Internal(format!(
            "{ENGINE_VARIABLE} names the engine `{}`, which this build does not have (it has {ENGINE_NAMES})",
            self.0
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_module_refused_for_a_feature_that_is_off_hints_at_the_rust_version() {
        let off = ProgramError::InvalidModule(
            "bulk memory support is not enabled (at offset 0x52)".to_owned(),
        )
        .to_string();
        assert!(off.contains("bulk memory support is not enabled"), "{off}");
        assert!(off.ends_with(NEWER_RUST_HINT), "{off}");
        let other = ProgramError::InvalidModule("magic header not detected".to_owned()).to_string();
        assert!(!other.contains("Rust"), "{other}");
    }

    #[test]
    fn an_api_larger_than_the_games_asks_for_a_newer_game() {
        let newer = API_VERSION + 1;
        let unknown = ProgramError::UnknownApi(newer).to_string();
        assert!(unknown.contains("the mod needs a newer game"), "{unknown}");
        assert!(!ProgramError::UnknownApi(0).to_string().contains("newer"));
        let built = ProgramError::WrongApi {
            module: newer,
            manifest: API_VERSION,
        }
        .to_string();
        assert!(built.contains("the program needs a newer game"), "{built}");
        let older = ProgramError::WrongApi {
            module: API_VERSION,
            manifest: newer,
        }
        .to_string();
        assert!(
            older.contains(&format!("write `api = {API_VERSION}`")),
            "{older}"
        );
    }
}
