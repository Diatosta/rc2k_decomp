//! The compiled engine for a mod's program: wasmtime, which turns the module into the machine's own
//! code (Cranelift) once, when it is first made, and runs that. Only in a build with the feature
//! `compiled-programs` (the 64-bit desktop machines); the interpreter (`interpreter`) runs programs
//! everywhere else, and is chosen there unless [`ENGINE_VARIABLE`](super::runtime::ENGINE_VARIABLE)
//! names this engine.
//!
//! The sandbox is the interpreter's, set here in this order:
//! - the feature set is the game's (`rc2k_core::programs::metering::features`), and the module's
//!   sections are bounded before it is compiled (`rc2k_core::programs::module_check`, the bounds the
//!   interpreter keeps while it reads a module, with no start function);
//! - the game gives nothing but the functions of the API (`rc2k_program::api`): a module that imports
//!   anything else is refused naming the import;
//! - memory and tables are bounded by the store's limiter, the depth of calls by the native stack the
//!   module's code may take ([`MAX_NATIVE_STACK_BYTES`]);
//! - the instructions of each call are counted either by the engine ([`Metering::Engine`]) or by the
//!   module itself, a count written into it when it is compiled ([`Metering::Counted`],
//!   `rc2k_core::programs::metering`); both count the module's operators (and the bytes, pages or
//!   elements of its bulk instructions), so the two give the same
//!   number for the same call (and another number than the interpreter, which counts its own
//!   internal instructions);
//! - the clock and the player's cancel are looked at whenever the engine's epoch has moved on, at
//!   the start of each function and the head of each loop: a thread moves it on every [`TICK`] while
//!   a call runs, and sleeps while none does.

use super::runtime::{
    CallOutput, CallOver, Limits, ProgramError, ProgramInstance, ProgramRuntime, Stats,
    UNREADABLE_FILE, check_input, output_refusal, over,
};
use rc2k_core::programs::host::{Host, guest_range, output_at};
#[cfg(test)]
use rc2k_core::programs::key::ReadFile;
use rc2k_core::programs::limits::{
    MAX_DECLARED_MEMORY, MAX_MEMORIES, MAX_MODULE_BYTES, MAX_TABLE_ELEMENTS, MAX_TABLES,
};
use rc2k_core::programs::metering::{self, FUEL_EXPORT};
use rc2k_core::programs::module_check;
use rc2k_core::programs::output::decode_jobs;
use rc2k_program::api::{
    self, EXPORT_ALLOC, EXPORT_API, EXPORT_CALL, EXPORT_FREE, EXPORT_INIT, EXPORT_MEMORY,
    HostError, IMPORT_MODULE, Import, STATUS_OK, Value,
};
use rc2k_program::kind::Kind;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};
use wasmtime::{
    Caller, Config, Engine, Error, ExternType, FuncType, Global, Linker, Memory, Module, OptLevel,
    Store, StoreLimits, StoreLimitsBuilder, Strategy, Trap, TypedFunc, UpdateDeadline, Val,
    ValType, WasmFeatures, WasmParams, WasmResults,
};

/// A WebAssembly page.
const PAGE: u64 = 1 << 16;

/// The native stack the module's own code may take below the call into it; past it the call traps
/// (a recursion that does not end). Under the smallest stack a program's call runs on (a test's
/// thread, 2 MiB), with room for the game's frames above it.
const MAX_NATIVE_STACK_BYTES: usize = 1 << 20;

/// How often the clock and the cancel are looked at while a call runs.
const TICK: Duration = Duration::from_millis(10);

/// How the instructions of a call are counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Metering {
    /// By the engine (its fuel): the compiled code keeps the count.
    Engine,
    /// By the module: a count written into it before it is compiled.
    Counted,
    /// Not at all (only the clock stops a call): what counting costs is measured against it.
    #[cfg(test)]
    Unmetered,
}

/// The compiled engine with one way of counting.
pub struct Compiled {
    metering: Metering,
}

impl Compiled {
    pub fn new(metering: Metering) -> Self {
        Self { metering }
    }
}

/// An engine of the process, with the thread that moves its epoch on.
#[derive(Clone)]
struct Shared {
    engine: Engine,
    clock: Arc<Clock>,
}

/// The process's engine for `metering` (each way of counting compiles its own code).
fn shared(metering: Metering) -> Result<Shared, ProgramError> {
    static ENGINE: OnceLock<Result<Shared, String>> = OnceLock::new();
    static COUNTED: OnceLock<Result<Shared, String>> = OnceLock::new();
    #[cfg(test)]
    static UNMETERED: OnceLock<Result<Shared, String>> = OnceLock::new();
    let cell = match metering {
        Metering::Engine => &ENGINE,
        Metering::Counted => &COUNTED,
        #[cfg(test)]
        Metering::Unmetered => &UNMETERED,
    };
    cell.get_or_init(|| {
        let engine = Engine::new(&engine_config(metering)).map_err(|e| format!("{e:#}"))?;
        let clock = Clock::start(engine.clone()).map_err(|e| e.to_string())?;
        Ok(Shared { engine, clock })
    })
    .clone()
    .map_err(ProgramError::Internal)
}

/// How the engine compiles and runs a module.
fn engine_config(metering: Metering) -> Config {
    let mut config = Config::new();
    config
        .strategy(Strategy::Cranelift)
        .cranelift_opt_level(OptLevel::Speed)
        // Only the game's set of WebAssembly: every other feature off. Without the engine's
        // garbage collector (not built in) the reference types are only functions' (`funcref`),
        // not the host's (`externref`), which the interpreter also takes: a module that uses
        // `externref` is refused here.
        .wasm_features(WasmFeatures::all(), false)
        .wasm_features(
            metering::features().difference(WasmFeatures::GC_TYPES),
            true,
        )
        .consume_fuel(metering == Metering::Engine)
        .epoch_interruption(true)
        .max_wasm_stack(MAX_NATIVE_STACK_BYTES);
    config
}

/// The thread that moves an engine's epoch on while calls run, so that a running call looks at
/// its clock and its cancel.
struct Clock {
    /// The calls running now.
    running: Mutex<usize>,
    wake: Condvar,
}

impl Clock {
    fn start(engine: Engine) -> std::io::Result<Arc<Self>> {
        let clock = Arc::new(Self {
            running: Mutex::new(0),
            wake: Condvar::new(),
        });
        let ticking = clock.clone();
        std::thread::Builder::new()
            .name("program clock".into())
            .spawn(move || {
                loop {
                    {
                        let mut running = ticking.lock();
                        while *running == 0 {
                            running = ticking
                                .wake
                                .wait(running)
                                .unwrap_or_else(PoisonError::into_inner);
                        }
                    }
                    std::thread::sleep(TICK);
                    engine.increment_epoch();
                }
            })?;
        Ok(clock)
    }

    fn lock(&self) -> MutexGuard<'_, usize> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A call runs until the guard is dropped.
    fn running(self: &Arc<Self>) -> Ticking {
        *self.lock() += 1;
        self.wake.notify_one();
        Ticking(self.clone())
    }
}

/// A call that is running, for the clock.
struct Ticking(Arc<Clock>);

impl Drop for Ticking {
    fn drop(&mut self) {
        *self.0.lock() -= 1;
    }
}

/// The modules the process compiled last, with the bytes and the counting they were made for (a
/// module is compiled whole when it is made, and an editor asks the same program for a course after
/// every edit).
static COMPILED: Mutex<Vec<KeptModule>> = Mutex::new(Vec::new());
/// A module kept compiled: the counting and the bytes it was made from, and the module.
type KeptModule = (Metering, Arc<[u8]>, Module);
/// How many modules are kept compiled.
const KEPT_MODULES: usize = 4;

/// The module `bytes` makes, compiled once for as long as the process keeps it.
fn compiled(shared: &Shared, metering: Metering, bytes: &[u8]) -> Result<Module, ProgramError> {
    let mut kept = COMPILED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(at) = kept
        .iter()
        .position(|(how, have, _)| *how == metering && **have == *bytes)
    {
        // The newest last: the oldest is the one let go.
        let found = kept.remove(at);
        let module = found.2.clone();
        kept.push(found);
        return Ok(module);
    }
    let module = compile(&shared.engine, metering, bytes)?;
    if kept.len() >= KEPT_MODULES {
        kept.remove(0);
    }
    kept.push((metering, Arc::from(bytes), module.clone()));
    Ok(module)
}

/// The module checked (and with its count written in, if it counts) and compiled.
fn compile(engine: &Engine, metering: Metering, bytes: &[u8]) -> Result<Module, ProgramError> {
    let shape = module_check::check(bytes).map_err(ProgramError::InvalidModule)?;
    let made = |code: &[u8]| {
        Module::new(engine, code).map_err(|e| ProgramError::InvalidModule(format!("{e:#}")))
    };
    if metering == Metering::Counted {
        let counted = metering::instrument(bytes, &shape).map_err(ProgramError::InvalidModule)?;
        return made(&counted);
    }
    made(bytes)
}

/// What the host functions find in the store.
struct State {
    host: Host,
    limits: StoreLimits,
    memory: Option<Memory>,
    /// When the call that runs must have ended (none before the first call).
    deadline: Option<Instant>,
}

impl State {
    /// Whether the call that runs is over already: cancelled by the player, or past its time.
    fn call_is_over(&self) -> bool {
        self.host.control().is_cancelled() || self.deadline.is_some_and(|end| Instant::now() >= end)
    }
}

impl ProgramRuntime for Compiled {
    fn instantiate(
        &self,
        module: &[u8],
        api: u32,
        host: Host,
        limits: Limits,
    ) -> Result<Box<dyn ProgramInstance>, ProgramError> {
        if module.len() > MAX_MODULE_BYTES {
            return Err(ProgramError::InvalidModule(format!(
                "{} bytes, more than the {MAX_MODULE_BYTES} the game loads",
                module.len()
            )));
        }
        let wanted = api::imports_of(api).ok_or(ProgramError::UnknownApi(api))?;
        let shared = shared(self.metering)?;
        let module = compiled(&shared, self.metering, module)?;
        check_imports(&module, wanted)?;
        check_memory(&module, limits)?;
        let mut store = Store::new(
            &shared.engine,
            State {
                host,
                limits: StoreLimitsBuilder::new()
                    .memory_size(usize::try_from(limits.memory).unwrap_or(usize::MAX))
                    .table_elements(MAX_TABLE_ELEMENTS as usize)
                    .instances(1)
                    .tables(MAX_TABLES)
                    .memories(MAX_MEMORIES)
                    .trap_on_grow_failure(false)
                    .build(),
                memory: None,
                deadline: None,
            },
        );
        store.limiter(|state| &mut state.limits);
        // Each time the epoch moves on, a running call looks at its clock and its cancel.
        store.epoch_deadline_callback(|context| {
            if context.data().call_is_over() {
                return Err(Error::new(CallOver));
            }
            Ok(UpdateDeadline::Continue(1))
        });
        let mut linker = Linker::new(&shared.engine);
        define_imports(&mut linker)?;
        // No code of the module runs while it is made (it has no start function): nothing to count.
        let instance = linker
            .instantiate(&mut store, &module)
            .map_err(|e| ProgramError::InvalidModule(format!("{e:#}")))?;
        let memory = instance
            .get_memory(&mut store, EXPORT_MEMORY)
            .ok_or_else(|| ProgramError::BadExport(EXPORT_MEMORY.into()))?;
        store.data_mut().memory = Some(memory);
        let counter = match self.metering {
            Metering::Counted => Some(instance.get_global(&mut store, FUEL_EXPORT).ok_or_else(
                || ProgramError::Internal(format!("the counted module has no {FUEL_EXPORT}")),
            )?),
            _ => None,
        };
        let export = |name: &str| ProgramError::BadExport(name.to_owned());
        let mut running = Running {
            api_fn: instance
                .get_typed_func(&mut store, EXPORT_API)
                .map_err(|_| export(EXPORT_API))?,
            alloc: instance
                .get_typed_func(&mut store, EXPORT_ALLOC)
                .map_err(|_| export(EXPORT_ALLOC))?,
            free: instance
                .get_typed_func(&mut store, EXPORT_FREE)
                .map_err(|_| export(EXPORT_FREE))?,
            init: instance
                .get_typed_func(&mut store, EXPORT_INIT)
                .map_err(|_| export(EXPORT_INIT))?,
            call: instance
                .get_typed_func(&mut store, EXPORT_CALL)
                .map_err(|_| export(EXPORT_CALL))?,
            store,
            memory,
            metering: self.metering,
            counter,
            clock: shared.clock,
            limits,
            budget: Budget::default(),
            handlers: Vec::new(),
        };
        running.begin();
        let built_for = running.invoke_api()?;
        if built_for != api {
            return Err(ProgramError::WrongApi {
                module: built_for,
                manifest: api,
            });
        }
        Ok(Box::new(running))
    }
}

/// Whether the engine's value type is the API's.
fn is_value(have: &ValType, want: Value) -> bool {
    matches!(
        (have, want),
        (ValType::I32, Value::I32) | (ValType::I64, Value::I64)
    )
}

/// Whether the function type is the import's signature.
fn is_signature(ty: &FuncType, import: &Import) -> bool {
    ty.params().len() == import.params.len()
        && ty
            .params()
            .zip(import.params)
            .all(|(have, want)| is_value(&have, *want))
        && ty.results().len() == 1
        && ty.results().all(|have| is_value(&have, import.result))
}

/// Every import of the module is one of the game's functions of this API, with its signature.
fn check_imports(module: &Module, wanted: &[Import]) -> Result<(), ProgramError> {
    for import in module.imports() {
        let name = format!("{}::{}", import.module(), import.name());
        let known = (import.module() == IMPORT_MODULE)
            .then(|| wanted.iter().find(|w| w.name == import.name()))
            .flatten();
        let Some(known) = known else {
            return Err(ProgramError::UnknownImport(name));
        };
        match import.ty() {
            ExternType::Func(ty) if is_signature(&ty, known) => {}
            _ => {
                return Err(ProgramError::UnknownImport(format!(
                    "{name} (not with the signature the API gives it)"
                )));
            }
        }
    }
    Ok(())
}

/// The module's memory, as it declares it: one, exported, at most what a module may declare.
fn check_memory(module: &Module, limits: Limits) -> Result<(), ProgramError> {
    let Some(ExternType::Memory(memory)) = module.get_export(EXPORT_MEMORY) else {
        return Err(ProgramError::BadExport(EXPORT_MEMORY.into()));
    };
    if memory.minimum().saturating_mul(PAGE) > limits.memory {
        return Err(ProgramError::OutOfMemory(limits.memory));
    }
    if memory
        .maximum()
        .is_some_and(|max| max.saturating_mul(PAGE) > MAX_DECLARED_MEMORY)
    {
        return Err(ProgramError::InvalidModule(format!(
            "declares memory of more than {} MB",
            MAX_DECLARED_MEMORY >> 20
        )));
    }
    Ok(())
}

/// The program's memory and the host together, from inside a host function.
fn with_host<T>(
    caller: &mut Caller<'_, State>,
    no_memory: T,
    f: impl FnOnce(&mut Host, &mut [u8]) -> T,
) -> T {
    let Some(memory) = caller.data().memory else {
        return no_memory;
    };
    let (bytes, state) = memory.data_and_store_mut(&mut *caller);
    f(&mut state.host, bytes)
}

/// `answer` for the program, unless the host met a file that is there and could not be read: the
/// call then ends here (the reason is the host's), for the answer would say the file is missing.
fn unless_unreadable<T>(caller: &Caller<'_, State>, answer: T) -> wasmtime::Result<T> {
    if caller.data().host.met_unreadable() {
        return Err(Error::msg(UNREADABLE_FILE));
    }
    Ok(answer)
}

/// `with_host` for the functions that load the game's files, the one heavy thing the game does
/// for a program: a call that is over (cancelled, or past its time) ends here instead. The
/// functions that only take a few bytes stay answered to the call's end, so a call that was
/// merely slow is not cut off in its middle.
fn with_files<T>(
    caller: &mut Caller<'_, State>,
    no_memory: T,
    f: impl FnOnce(&mut Host, &mut [u8]) -> T,
) -> wasmtime::Result<T> {
    if caller.data().call_is_over() {
        return Err(Error::new(CallOver));
    }
    Ok(with_host(caller, no_memory, f))
}

fn define_imports(linker: &mut Linker<State>) -> Result<(), ProgramError> {
    let bad = |e: Error| ProgramError::Internal(format!("{e:#}"));
    let no_memory = HostError::BadRange.code();
    linker
        .func_wrap(
            IMPORT_MODULE,
            api::READ,
            move |mut caller: Caller<'_, State>,
                  path: u32,
                  path_len: u32,
                  offset: u64,
                  dst: u32,
                  dst_len: u32|
                  -> wasmtime::Result<i32> {
                let answer = with_files(&mut caller, no_memory, |host, memory| {
                    host.read(memory, (path, path_len), offset, (dst, dst_len))
                })?;
                unless_unreadable(&caller, answer)
            },
        )
        .map_err(bad)?;
    linker
        .func_wrap(
            IMPORT_MODULE,
            api::SIZE,
            move |mut caller: Caller<'_, State>,
                  path: u32,
                  path_len: u32|
                  -> wasmtime::Result<i64> {
                let answer = with_files(&mut caller, i64::from(no_memory), |host, memory| {
                    host.size(memory, (path, path_len))
                })?;
                unless_unreadable(&caller, answer)
            },
        )
        .map_err(bad)?;
    linker
        .func_wrap(
            IMPORT_MODULE,
            api::LOG,
            move |mut caller: Caller<'_, State>, level: u32, ptr: u32, len: u32| -> i32 {
                with_host(&mut caller, no_memory, |host, memory| {
                    host.log(memory, level, (ptr, len))
                })
            },
        )
        .map_err(bad)?;
    linker
        .func_wrap(
            IMPORT_MODULE,
            api::PROGRESS,
            move |mut caller: Caller<'_, State>, done: u32, total: u32| -> i32 {
                caller.data_mut().host.progress(done, total)
            },
        )
        .map_err(bad)?;
    linker
        .func_wrap(
            IMPORT_MODULE,
            api::QUERY,
            move |mut caller: Caller<'_, State>,
                  topic: u32,
                  version: u32,
                  args: u32,
                  args_len: u32,
                  dst: u32,
                  dst_len: u32|
                  -> i32 {
                with_host(&mut caller, no_memory, |host, memory| {
                    host.query(memory, topic, version, (args, args_len), (dst, dst_len))
                })
            },
        )
        .map_err(bad)?;
    linker
        .func_wrap(
            IMPORT_MODULE,
            api::STORE_GET,
            move |mut caller: Caller<'_, State>,
                  key: u32,
                  key_len: u32,
                  dst: u32,
                  dst_len: u32|
                  -> i32 {
                with_host(&mut caller, no_memory, |host, memory| {
                    host.store_get(memory, (key, key_len), (dst, dst_len))
                })
            },
        )
        .map_err(bad)?;
    linker
        .func_wrap(
            IMPORT_MODULE,
            api::STORE_PUT,
            move |mut caller: Caller<'_, State>,
                  key: u32,
                  key_len: u32,
                  value: u32,
                  value_len: u32|
                  -> i32 {
                with_host(&mut caller, no_memory, |host, memory| {
                    host.store_put(memory, (key, key_len), (value, value_len))
                })
            },
        )
        .map_err(bad)?;
    linker
        .func_wrap(
            IMPORT_MODULE,
            api::STORE_DELETE,
            move |mut caller: Caller<'_, State>, key: u32, key_len: u32| -> i32 {
                with_host(&mut caller, no_memory, |host, memory| {
                    host.store_delete(memory, (key, key_len))
                })
            },
        )
        .map_err(bad)?;
    linker
        .func_wrap(
            IMPORT_MODULE,
            api::SET_HANDLERS,
            move |mut caller: Caller<'_, State>, block: u32, block_len: u32| -> i32 {
                with_host(&mut caller, no_memory, |host, memory| {
                    host.set_handlers(memory, (block, block_len))
                })
            },
        )
        .map_err(bad)?;
    linker
        .func_wrap(
            IMPORT_MODULE,
            api::PICTURE_READ,
            move |mut caller: Caller<'_, State>,
                  path: u32,
                  path_len: u32,
                  dst: u32,
                  dst_len: u32|
                  -> wasmtime::Result<i32> {
                let answer = with_files(&mut caller, no_memory, |host, memory| {
                    host.picture_read(memory, (path, path_len), (dst, dst_len))
                })?;
                unless_unreadable(&caller, answer)
            },
        )
        .map_err(bad)?;
    linker
        .func_wrap(
            IMPORT_MODULE,
            api::TEXT_PIXELS,
            move |mut caller: Caller<'_, State>,
                  font: u32,
                  font_len: u32,
                  text: u32,
                  text_len: u32,
                  height: u32,
                  dst: u32,
                  dst_len: u32|
                  -> wasmtime::Result<i32> {
                let answer = with_files(&mut caller, no_memory, |host, memory| {
                    host.text_pixels(
                        memory,
                        (font, font_len),
                        (text, text_len),
                        height,
                        (dst, dst_len),
                    )
                })?;
                unless_unreadable(&caller, answer)
            },
        )
        .map_err(bad)?;
    linker
        .func_wrap(
            IMPORT_MODULE,
            api::TEXT_BOX,
            move |mut caller: Caller<'_, State>,
                  font: u32,
                  font_len: u32,
                  text: u32,
                  text_len: u32,
                  dst: u32,
                  dst_len: u32|
                  -> wasmtime::Result<i32> {
                let answer = with_files(&mut caller, no_memory, |host, memory| {
                    host.text_box(memory, (font, font_len), (text, text_len), (dst, dst_len))
                })?;
                unless_unreadable(&caller, answer)
            },
        )
        .map_err(bad)?;
    linker
        .func_wrap(
            IMPORT_MODULE,
            api::PICTURE_PUT,
            move |mut caller: Caller<'_, State>,
                  id: i32,
                  width: u32,
                  height: u32,
                  pixels: u32,
                  pixels_len: u32|
                  -> i32 {
                with_host(&mut caller, no_memory, |host, memory| {
                    host.picture_put(memory, id, (width, height), (pixels, pixels_len))
                })
            },
        )
        .map_err(bad)?;
    linker
        .func_wrap(
            IMPORT_MODULE,
            api::PICTURE_DROP,
            move |mut caller: Caller<'_, State>, id: i32| -> i32 {
                with_host(&mut caller, no_memory, |host, _memory| {
                    host.picture_drop(id)
                })
            },
        )
        .map_err(bad)?;
    linker
        .func_wrap(
            IMPORT_MODULE,
            api::FAIL,
            move |mut caller: Caller<'_, State>, ptr: u32, len: u32| -> i32 {
                with_host(&mut caller, no_memory, |host, memory| {
                    host.fail(memory, (ptr, len))
                })
            },
        )
        .map_err(bad)?;
    Ok(())
}

/// What one call of the program has left to spend.
#[derive(Default)]
struct Budget {
    started: Option<Instant>,
    /// Instructions the call may still run.
    left: u64,
    used: u64,
}

/// A made instance of a program.
struct Running {
    store: Store<State>,
    memory: Memory,
    api_fn: TypedFunc<(), u32>,
    alloc: TypedFunc<u32, u32>,
    free: TypedFunc<(u32, u32), ()>,
    init: TypedFunc<(u32, u32, u32), i32>,
    call: TypedFunc<(u32, u32, u32, u32), i32>,
    metering: Metering,
    /// The module's own count of the instructions it has left ([`Metering::Counted`]).
    counter: Option<Global>,
    clock: Arc<Clock>,
    limits: Limits,
    budget: Budget,
    /// The handlers `init` registered.
    handlers: Vec<Kind>,
}

impl Running {
    /// A call starts: its fuel and its clock are the limits'.
    fn begin(&mut self) {
        let now = Instant::now();
        self.store.data_mut().deadline = now.checked_add(self.limits.time);
        self.budget = Budget {
            started: Some(now),
            left: self.limits.fuel,
            used: 0,
        };
    }

    fn elapsed(&self) -> Duration {
        self.budget.started.map_or(Duration::ZERO, |s| s.elapsed())
    }

    /// Puts what the call has left into the count, before the module runs.
    fn fill(&mut self) -> Result<(), ProgramError> {
        let left = self.budget.left;
        match (self.metering, self.counter) {
            (Metering::Engine, _) => self.store.set_fuel(left).map_err(internal),
            (Metering::Counted, Some(counter)) => {
                // The count is signed in the module: an allowance past its range is as good as
                // no end.
                let left = i64::try_from(left).unwrap_or(i64::MAX);
                counter
                    .set(&mut self.store, Val::I64(left))
                    .map_err(internal)
            }
            _ => Ok(()),
        }
    }

    /// What the count has left after the module ran (below zero: it ran past its allowance).
    fn remaining(&mut self) -> Result<i64, ProgramError> {
        match (self.metering, self.counter) {
            (Metering::Engine, _) => {
                let left = self.store.get_fuel().map_err(internal)?;
                Ok(i64::try_from(left).unwrap_or(i64::MAX))
            }
            (Metering::Counted, Some(counter)) => match counter.get(&mut self.store) {
                Val::I64(left) => Ok(left),
                _ => Err(ProgramError::Internal(format!(
                    "{FUEL_EXPORT} is not a 64-bit count"
                ))),
            },
            _ => Ok(i64::try_from(self.budget.left).unwrap_or(i64::MAX)),
        }
    }

    /// What the module ran is counted; `false` when it ran past what the call has.
    fn settle(&mut self) -> Result<bool, ProgramError> {
        let remaining = self.remaining()?;
        let left = u64::try_from(remaining).unwrap_or(0);
        self.budget.used += self.budget.left.saturating_sub(left);
        self.budget.left = left;
        Ok(remaining >= 0)
    }

    /// The refusal of a call the host ended for a file that is there and could not be read.
    fn unreadable(&mut self) -> Option<ProgramError> {
        let why = self.store.data_mut().host.take_unreadable()?;
        Some(ProgramError::Unreadable(why))
    }

    /// Why a call that did not finish stopped: the unreadable file the host ended it for, the
    /// call's end (cancelled, or past its time), its instructions spent, else the module's own
    /// trap. A module that counts itself traps at `unreachable` when its count runs out, so any
    /// trap with the count below zero is that (the module ran past its allowance in any case).
    fn stopped(&mut self, e: &Error) -> ProgramError {
        if let Some(unreadable) = self.unreadable() {
            return unreadable;
        }
        if e.is::<CallOver>() {
            return over(&self.store.data().host, &self.limits);
        }
        let spent = matches!(self.settle(), Ok(false));
        match e.downcast_ref::<Trap>() {
            Some(Trap::OutOfFuel) => ProgramError::OutOfFuel,
            Some(_) if spent && self.metering == Metering::Counted => ProgramError::OutOfFuel,
            Some(trap) => ProgramError::Trap(trap.to_string()),
            None => ProgramError::Trap(format!("{e:#}")),
        }
    }

    /// Runs `func` to its end within the call's budget.
    fn invoke<P, R>(&mut self, func: &TypedFunc<P, R>, params: P) -> Result<R, ProgramError>
    where
        P: WasmParams,
        R: WasmResults,
    {
        if self.store.data().host.control().is_cancelled() {
            return Err(ProgramError::Cancelled);
        }
        if self.elapsed() > self.limits.time {
            return Err(ProgramError::TookTooLong(self.limits.time));
        }
        if self.budget.left == 0 {
            return Err(ProgramError::OutOfFuel);
        }
        self.fill()?;
        // The clock is looked at from the first tick on.
        self.store.set_epoch_deadline(1);
        let result = {
            let _ticking = self.clock.running();
            func.call(&mut self.store, params)
        };
        match result {
            Ok(result) => {
                if !self.settle()? {
                    return Err(ProgramError::OutOfFuel);
                }
                Ok(result)
            }
            Err(e) => Err(self.stopped(&e)),
        }
    }

    fn invoke_api(&mut self) -> Result<u32, ProgramError> {
        let f = self.api_fn.clone();
        self.invoke(&f, ())
    }

    fn alloc(&mut self, len: u32) -> Result<u32, ProgramError> {
        let f = self.alloc.clone();
        let ptr = self.invoke(&f, len)?;
        if ptr == 0 {
            return Err(ProgramError::Misbehaved(
                "could not make room for what the game gave it".into(),
            ));
        }
        guest_range(self.memory.data_size(&self.store), ptr, len)
            .map_err(|_| ProgramError::Misbehaved("made room outside its own memory".into()))?;
        Ok(ptr)
    }

    fn free(&mut self, ptr: u32, len: u32) -> Result<(), ProgramError> {
        if ptr == 0 || len == 0 {
            return Ok(());
        }
        let f = self.free.clone();
        self.invoke(&f, (ptr, len))
    }

    /// The input in the program's memory: its place and length (none: nothing).
    fn put(&mut self, input: &[u8]) -> Result<(u32, u32), ProgramError> {
        let Ok(len) = u32::try_from(input.len()) else {
            return Err(ProgramError::Internal("input too long".into()));
        };
        if len == 0 {
            return Ok((0, 0));
        }
        let ptr = self.alloc(len)?;
        self.memory
            .write(&mut self.store, ptr as usize, input)
            .map_err(|e| ProgramError::Misbehaved(e.to_string()))?;
        Ok((ptr, len))
    }

    /// The output the call left at `slot`: copied out and given back to the program.
    fn take_output(&mut self, slot: u32) -> Result<Vec<u8>, ProgramError> {
        let memory = self.memory.data(&self.store);
        let most = self.limits.output;
        let (range, (ptr, len)) =
            output_at(memory, slot, most).map_err(|e| output_refusal(e, most))?;
        let bytes = memory[range].to_vec();
        self.free(ptr, len)?;
        Ok(bytes)
    }

    /// What a finished call gives: the output with the files read, the log lines and the cost.
    fn finish_call(&mut self, bytes: Vec<u8>) -> CallOutput {
        let stats = self.stats();
        let host = &mut self.store.data_mut().host;
        #[cfg(test)]
        let reads: Vec<ReadFile> = host.reads().to_vec();
        let log = host.take_log();
        CallOutput {
            bytes,
            #[cfg(test)]
            reads,
            log,
            stats,
        }
    }

    /// The status of a call: a failure is the program's with the reason it gave.
    fn check_status(&mut self, status: i32) -> Result<(), ProgramError> {
        if status == STATUS_OK {
            return Ok(());
        }
        Err(ProgramError::Failed {
            status,
            reason: self.store.data_mut().host.take_failure(),
        })
    }

    fn stats(&self) -> Stats {
        let (reads, bytes_read) = self.store.data().host.read_counts();
        Stats {
            fuel: self.budget.used,
            memory: self.memory.data_size(&self.store) as u64,
            millis: u64::try_from(self.elapsed().as_millis()).unwrap_or(u64::MAX),
            reads,
            bytes_read,
        }
    }
}

fn internal(e: Error) -> ProgramError {
    ProgramError::Internal(format!("{e:#}"))
}

impl ProgramInstance for Running {
    fn init_raw(&mut self, input: &[u8]) -> Result<CallOutput, ProgramError> {
        check_input(input)?;
        self.store.data_mut().host.begin_call(None);
        self.begin();
        let (in_ptr, in_len) = self.put(input)?;
        let slot = self.alloc(8)?;
        let f = self.init.clone();
        let status = self.invoke(&f, (in_ptr, in_len, slot))?;
        self.check_status(status)?;
        let bytes = self.take_output(slot)?;
        self.free(slot, 8)?;
        self.free(in_ptr, in_len)?;
        // The set-up's log lines stay in the host for whoever runs it to take.
        let mut output = self.finish_call(bytes);
        let lines = std::mem::take(&mut output.log);
        self.store.data_mut().host.keep_log(lines);
        Ok(output)
    }

    fn call_raw(
        &mut self,
        kind: Kind,
        handler: u32,
        input: &[u8],
    ) -> Result<CallOutput, ProgramError> {
        check_input(input)?;
        self.store.data_mut().host.begin_call(Some(kind));
        self.begin();
        let (in_ptr, in_len) = self.put(input)?;
        let slot = self.alloc(8)?;
        let f = self.call.clone();
        let status = self.invoke(&f, (handler, in_ptr, in_len, slot))?;
        self.check_status(status)?;
        let bytes = self.take_output(slot)?;
        self.free(slot, 8)?;
        self.free(in_ptr, in_len)?;
        Ok(self.finish_call(bytes))
    }

    fn set_limits(&mut self, limits: Limits) {
        self.limits = Limits {
            memory: self.limits.memory,
            ..limits
        };
    }

    fn init(&mut self) -> Result<Vec<Kind>, ProgramError> {
        let output = self.init_raw(&[])?;
        let handlers = decode_jobs(&output.bytes)
            .map_err(|why| ProgramError::Misbehaved(format!("registered handlers {why}")))?;
        self.handlers.clone_from(&handlers);
        Ok(handlers)
    }

    fn call(&mut self, handler: Kind, input: &[u8]) -> Result<CallOutput, ProgramError> {
        if !self.handlers.contains(&handler) {
            return Err(ProgramError::Internal(format!(
                "asked for the handler {}, which the program did not register",
                handler.name()
            )));
        }
        self.call_raw(handler, handler.code(), input)
    }

    fn host(&mut self) -> &mut Host {
        &mut self.store.data_mut().host
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::tests::{CALL_OK, INIT_OK, host_with, module, quick};
    use rc2k_core::programs::control::Control;

    /// A call that runs a loop `$len` times over (the input's length) and calls a function in it.
    const LOOPING: &str = "(local $n i32)
        (local.set $n (i32.mul (local.get $len) (i32.const 1000)))
        (block $done (loop $again
            (br_if $done (i32.eqz (local.get $n)))
            (local.set $n (call $less (local.get $n)))
            (br $again)))
        (i32.store (local.get $out) (i32.const 2048))
        (i32.store offset=4 (local.get $out) (i32.const 18))
        (i32.const 0)";
    const LESS: &str = "(func $less (param i32) (result i32)
        (if (result i32) (i32.eqz (local.get 0))
            (then (i32.const 0))
            (else (i32.sub (local.get 0) (i32.const 1)))))";

    fn made(
        metering: Metering,
        wasm: &[u8],
        limits: Limits,
        control: Arc<Control>,
    ) -> Result<Box<dyn ProgramInstance>, ProgramError> {
        let mut instance =
            Compiled::new(metering).instantiate(wasm, 1, host_with(control), limits)?;
        instance.init()?;
        Ok(instance)
    }

    fn fuel_of(metering: Metering, call: &str, extra: &str, input: &[u8]) -> u64 {
        let wasm = module(INIT_OK, call, extra);
        let mut instance = made(metering, &wasm, quick(), Arc::new(Control::new())).unwrap();
        instance
            .call(Kind::CourseBuilder, input)
            .unwrap()
            .stats
            .fuel
    }

    #[test]
    fn the_engine_and_the_modules_own_count_are_the_same_number() {
        let plain = LOOPING.replace(
            "(call $less (local.get $n))",
            "(i32.sub (local.get $n) (i32.const 1))",
        );
        let called = LOOPING.replace(
            "(call $less (local.get $n))",
            "(call $minus (local.get $n))",
        );
        let minus = "(func $minus (param i32) (result i32) (i32.sub (local.get 0) (i32.const 1)))";
        let copying = LOOPING.replace(
            "(local.set $n (call $less (local.get $n)))",
            "(memory.copy (i32.const 8192) (i32.const 4096) (i32.const 1000)) (local.set $n (call $less (local.get $n)))",
        );
        // A length only known as the call runs, and a memory that grows by nothing.
        let filling = LOOPING.replace(
            "(local.set $n (call $less (local.get $n)))",
            "(memory.fill (i32.const 8192) (i32.const 7) (local.get $n)) (drop (memory.grow (i32.const 0))) (local.set $n (call $less (local.get $n)))",
        );
        let mut differ = Vec::new();
        for (name, call, extra) in [
            ("plain loop", plain.as_str(), ""),
            ("a call", called.as_str(), minus),
            ("a call with if/else", LOOPING, LESS),
            ("memory.copy", copying.as_str(), LESS),
            ("memory.fill and memory.grow", filling.as_str(), LESS),
        ] {
            for input in [&b"a"[..], b"abc"] {
                let engine = fuel_of(Metering::Engine, call, extra, input);
                let counted = fuel_of(Metering::Counted, call, extra, input);
                println!(
                    "{name}, {} bytes: engine {engine}, counted {counted}",
                    input.len()
                );
                assert!(engine > 1000 * input.len() as u64, "{engine}");
                if engine != counted {
                    differ.push(name);
                }
            }
        }
        assert_eq!(fuel_of(Metering::Unmetered, LOOPING, LESS, b"abc"), 0);
        assert!(differ.is_empty(), "the counts differ: {differ:?}");
    }

    #[test]
    fn a_call_past_its_instructions_is_refused_by_either_count() {
        for metering in [Metering::Engine, Metering::Counted] {
            let wasm = module(INIT_OK, LOOPING, LESS);
            let limits = Limits {
                fuel: 50_000,
                ..quick()
            };
            let mut instance = made(metering, &wasm, limits, Arc::new(Control::new())).unwrap();
            let refused = instance.call(Kind::CourseBuilder, &[0; 100]).unwrap_err();
            assert_eq!(refused, ProgramError::OutOfFuel, "{metering:?}");
            // The next call has its own allowance.
            instance.call(Kind::CourseBuilder, b"a").unwrap();
        }
    }

    #[test]
    fn a_call_past_its_time_is_stopped_by_the_clock() {
        for metering in [Metering::Engine, Metering::Counted, Metering::Unmetered] {
            let wasm = module(INIT_OK, "(loop $ever (br $ever)) (i32.const 0)", "");
            let limits = Limits {
                fuel: u64::MAX / 2,
                time: Duration::from_millis(100),
                ..quick()
            };
            let mut instance = made(metering, &wasm, limits, Arc::new(Control::new())).unwrap();
            let begun = Instant::now();
            let refused = instance.call(Kind::CourseBuilder, b"").unwrap_err();
            assert_eq!(
                refused,
                ProgramError::TookTooLong(limits.time),
                "{metering:?}"
            );
            assert!(begun.elapsed() < Duration::from_secs(2), "{metering:?}");
        }
    }

    #[test]
    fn a_cancel_stops_a_running_call() {
        let wasm = module(INIT_OK, "(loop $ever (br $ever)) (i32.const 0)", "");
        let control = Arc::new(Control::new());
        let limits = Limits {
            fuel: u64::MAX / 2,
            ..quick()
        };
        let mut instance = made(Metering::Engine, &wasm, limits, control.clone()).unwrap();
        let cancelling = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            control.cancel();
        });
        assert_eq!(
            instance.call(Kind::CourseBuilder, b"").unwrap_err(),
            ProgramError::Cancelled
        );
        cancelling.join().unwrap();
    }

    #[test]
    fn a_module_the_interpreter_refuses_for_its_shape_is_refused_here_too() {
        let with_start = module(INIT_OK, CALL_OK, "(func $s) (start $s)");
        for metering in [Metering::Engine, Metering::Counted] {
            let refused = Compiled::new(metering)
                .instantiate(&with_start, 1, host_with(Arc::new(Control::new())), quick())
                .err()
                .expect("refused");
            assert!(
                matches!(&refused, ProgramError::InvalidModule(why) if why.contains("start function")),
                "{refused:?}"
            );
        }
    }

    #[test]
    fn a_runaway_recursion_traps_on_the_stack() {
        let wasm = module(
            INIT_OK,
            "(drop (call $deep (i32.const 0))) (i32.const 0)",
            "(func $deep (param i32) (result i32) (call $deep (i32.add (local.get 0) (i32.const 1))))",
        );
        for metering in [Metering::Engine, Metering::Counted] {
            let mut instance = made(metering, &wasm, quick(), Arc::new(Control::new())).unwrap();
            let refused = instance.call(Kind::CourseBuilder, b"").unwrap_err();
            assert!(
                matches!(&refused, ProgramError::Trap(what) if what.contains("stack")),
                "{metering:?}: {refused:?}"
            );
        }
    }

    /// How long a module (`RC2K_CONNECTED_WASM`) takes to be compiled with each way of counting,
    /// and to have its count written in.
    #[test]
    #[ignore = "needs a built program (RC2K_CONNECTED_WASM)"]
    fn the_time_a_large_module_takes_to_compile() {
        let path = std::env::var("RC2K_CONNECTED_WASM").expect("RC2K_CONNECTED_WASM is not set");
        let bytes = std::fs::read(path).unwrap();
        let shape = module_check::check(&bytes).unwrap();
        let begun = Instant::now();
        let counted = metering::instrument(&bytes, &shape).unwrap();
        println!(
            "module {} bytes; count written in {:.3} s ({} bytes)",
            bytes.len(),
            begun.elapsed().as_secs_f64(),
            counted.len()
        );
        for metering in [Metering::Unmetered, Metering::Engine, Metering::Counted] {
            let shared = shared(metering).unwrap();
            let begun = Instant::now();
            compile(&shared.engine, metering, &bytes).unwrap();
            println!(
                "{metering:?}: compiled in {:.3} s",
                begun.elapsed().as_secs_f64()
            );
        }
    }
}
