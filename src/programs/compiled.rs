//! The compiled engine for a mod's program: wasmtime, which turns the module into the machine's own
//! code (Cranelift) once, when it is first made, and runs that. The engine of the 64-bit desktop
//! machines (the cfg `compiled_programs`), unless [`ENGINE_VARIABLE`](super::runtime::ENGINE_VARIABLE)
//! names the interpreter (`interpreter`), which runs programs everywhere else.
//!
//! The sandbox is the interpreter's, set here in this order:
//! - the feature set is the game's (`rc2k_core::programs::module_check::features`), and the module's
//!   sections are bounded before it is compiled (`rc2k_core::programs::module_check`, the bounds the
//!   interpreter keeps while it reads a module, with no start function);
//! - the game gives nothing but the functions of the API (`rc2k_program::api`): a module that imports
//!   anything else is refused naming the import;
//! - memory and tables are bounded by the store's limiter, the depth of calls by the native stack the
//!   module's code may take ([`MAX_NATIVE_STACK_BYTES`]);
//! - the instructions of each call are counted by the engine (its fuel: the module's operators, one
//!   more for each function that runs, and the bytes, pages or elements of its bulk instructions),
//!   another count than the interpreter's (its own internal instructions); allowances and costs are
//!   the interpreter's units, turned into the engine's and back at a measured rate
//!   ([`GAME_UNITS_PER_OPERATORS`]);
//! - a float result that is not a number is the canonical one, whatever the processor makes of it,
//!   so that a program's output is the same bytes on every machine and on both engines;
//! - the call's time and the player's cancel are looked at whenever the engine's epoch has moved
//!   on, at the start of each function and the head of each loop: a thread moves it on every
//!   [`TICK`] of the clock while a call runs, and sleeps while none does. The tick only wakes the
//!   look; what is compared with the limit is the processor time the call's thread ran
//!   (`call_clock`), so a call the system set aside while the clock ran on is not stopped for it.

use super::call_clock::CallClock;
use super::runtime::{
    CallOutput, CallOver, Limits, ProgramError, ProgramInstance, ProgramRuntime, Stats,
    UNREADABLE_FILE, check_input, millis, output_refusal, over,
};
use rc2k_core::programs::host::{Host, guest_range, output_at};
#[cfg(test)]
use rc2k_core::programs::key::ReadFile;
use rc2k_core::programs::limits::{
    MAX_DECLARED_MEMORY, MAX_MEMORIES, MAX_MODULE_BYTES, MAX_TABLE_ELEMENTS, MAX_TABLES,
};
use rc2k_core::programs::module_check;
use rc2k_core::programs::output::decode_jobs;
use rc2k_program::api::{
    self, EXPORT_ALLOC, EXPORT_API, EXPORT_CALL, EXPORT_FREE, EXPORT_INIT, EXPORT_MEMORY,
    HostError, IMPORT_MODULE, Import, STATUS_OK, Value,
};
use rc2k_program::kind::Kind;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;
use wasmtime::{
    Caller, Config, Engine, Error, ExternType, FuncType, Linker, Memory, Module, OptLevel, Store,
    StoreLimits, StoreLimitsBuilder, Strategy, Trap, TypedFunc, UpdateDeadline, ValType,
    WasmFeatures, WasmParams, WasmResults,
};

/// A WebAssembly page.
const PAGE: u64 = 1 << 16;

/// The native stack the module's own code may take below the call into it; past it the call traps
/// (a recursion that does not end). Under the smallest stack a program's call runs on (a test's
/// thread, 2 MiB), with room for the game's frames above it.
const MAX_NATIVE_STACK_BYTES: usize = 1 << 20;

/// How often a running call looks at its time (its processor time) and the cancel.
const TICK: Duration = Duration::from_millis(10);

/// What this engine's units (its fuel) are worth in the game's, the interpreter's instructions:
/// `GAME_UNITS_PER_OPERATORS.0` of the game's for `.1` of the engine's. Every allowance is given in
/// the game's units (`rc2k_program::limits`) and every call's cost is reported in them, so the
/// HUD's reserves and the log read alike on either engine. The two counts differ by program: the
/// connected rally's builder runs 3.3 to 4.1 of the interpreter's instructions for one of this
/// engine's units on a full build and 1.3 to 3.1 on an edit, its editor's overlay 1.7 to 1.9 and
/// the sample HUD pieces 1.4 to 2.9; painting a picture with bulk memory instructions (the sample
/// dial's 1.4 million of the interpreter's) only 0.85, since this engine counts each byte they
/// touch. The rate is that lowest one, rounded down: no program the game ships has less room
/// here than in the interpreter, and most have more.
const GAME_UNITS_PER_OPERATORS: (u64, u64) = (4, 5);

/// An allowance in the game's units, in the engine's (rounded down).
fn to_operators(game: u64) -> u64 {
    let (units, operators) = GAME_UNITS_PER_OPERATORS;
    let scaled = u128::from(game) * u128::from(operators) / u128::from(units);
    u64::try_from(scaled).unwrap_or(u64::MAX)
}

/// The engine's units a call ran, in the game's (rounded down).
fn to_game_units(operators: u64) -> u64 {
    let (units, per) = GAME_UNITS_PER_OPERATORS;
    let scaled = u128::from(operators) * u128::from(units) / u128::from(per);
    u64::try_from(scaled).unwrap_or(u64::MAX)
}

/// How the instructions of a call are counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Metering {
    /// By the engine (its fuel): the compiled code keeps the count.
    Engine,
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
    #[cfg(test)]
    static UNMETERED: OnceLock<Result<Shared, String>> = OnceLock::new();
    let cell = match metering {
        Metering::Engine => &ENGINE,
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
            module_check::features().difference(WasmFeatures::GC_TYPES),
            true,
        )
        .consume_fuel(metering == Metering::Engine)
        // A float result that is not a number is the one canonical value, as the interpreter
        // gives it: processors differ in its sign and payload, which a program can read.
        .cranelift_nan_canonicalization(true)
        // The module's data is copied into its memory by the engine's start-up code, which counts
        // as the module's own code does, on every system: a copy-on-write image of the data,
        // which Linux alone has, would leave the start-up code out there and make a module's
        // making cost differ by system.
        .memory_init_cow(false)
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
    let module = compile(&shared.engine, bytes)?;
    if kept.len() >= KEPT_MODULES {
        kept.remove(0);
    }
    kept.push((metering, Arc::from(bytes), module.clone()));
    Ok(module)
}

/// The module checked and compiled.
fn compile(engine: &Engine, bytes: &[u8]) -> Result<Module, ProgramError> {
    module_check::check(bytes).map_err(ProgramError::InvalidModule)?;
    Module::new(engine, bytes).map_err(|e| ProgramError::InvalidModule(format!("{e:#}")))
}

/// What the host functions find in the store.
struct State {
    host: Host,
    limits: StoreLimits,
    memory: Option<Memory>,
    /// The clock of the call that runs (none before the first call).
    clock: Option<CallClock>,
}

impl State {
    /// Whether the call that runs is over already: cancelled by the player, or past its time.
    fn call_is_over(&self) -> bool {
        self.host.control().is_cancelled() || self.clock.is_some_and(|clock| clock.is_over())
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
                clock: None,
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
        // The module has no start function, but the engine's start-up code copies its data into its
        // memory while it is made: that is counted too, held to one call's allowance.
        if self.metering == Metering::Engine {
            store
                .set_fuel(to_operators(limits.fuel))
                .map_err(internal)?;
        }
        // The start-up code looks at the player's cancel as a call does.
        let instance = linker.instantiate(&mut store, &module).map_err(|e| {
            if e.is::<CallOver>() {
                over(&store.data().host, &limits)
            } else if let Some(Trap::OutOfFuel) = e.downcast_ref::<Trap>() {
                ProgramError::OutOfFuel
            } else {
                ProgramError::InvalidModule(format!("{e:#}"))
            }
        })?;
        let memory = instance
            .get_memory(&mut store, EXPORT_MEMORY)
            .ok_or_else(|| ProgramError::BadExport(EXPORT_MEMORY.into()))?;
        store.data_mut().memory = Some(memory);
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

/// What one call of the program has left to spend, in the engine's units.
#[derive(Default)]
struct Budget {
    /// Units the call may still run.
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
    clock: Arc<Clock>,
    limits: Limits,
    budget: Budget,
    /// The handlers `init` registered.
    handlers: Vec<Kind>,
}

impl Running {
    /// A call starts: its fuel and its clock are the limits'.
    fn begin(&mut self) {
        self.store.data_mut().clock = Some(CallClock::start(self.limits.time));
        self.budget = Budget {
            left: to_operators(self.limits.fuel),
            used: 0,
        };
    }

    /// The call's clock (none before the first call).
    fn clock(&self) -> Option<CallClock> {
        self.store.data().clock
    }

    /// Puts what the call has left into the engine's count, before the module runs.
    fn fill(&mut self) -> Result<(), ProgramError> {
        match self.metering {
            Metering::Engine => self.store.set_fuel(self.budget.left).map_err(internal),
            #[cfg(test)]
            Metering::Unmetered => Ok(()),
        }
    }

    /// What the module ran is counted, from what the engine's count has left.
    fn settle(&mut self) -> Result<(), ProgramError> {
        let left = match self.metering {
            Metering::Engine => self.store.get_fuel().map_err(internal)?,
            #[cfg(test)]
            Metering::Unmetered => self.budget.left,
        };
        self.budget.used += self.budget.left.saturating_sub(left);
        self.budget.left = left;
        Ok(())
    }

    /// The refusal of a call the host ended for a file that is there and could not be read.
    fn unreadable(&mut self) -> Option<ProgramError> {
        let why = self.store.data_mut().host.take_unreadable()?;
        Some(ProgramError::Unreadable(why))
    }

    /// Why a call that did not finish stopped: the unreadable file the host ended it for, the
    /// call's end (cancelled, or past its time), its instructions spent, else the module's own
    /// trap.
    fn stopped(&mut self, e: &Error) -> ProgramError {
        if let Some(unreadable) = self.unreadable() {
            return unreadable;
        }
        if e.is::<CallOver>() {
            return over(&self.store.data().host, &self.limits);
        }
        if let Err(e) = self.settle() {
            return e;
        }
        match e.downcast_ref::<Trap>() {
            Some(Trap::OutOfFuel) => ProgramError::OutOfFuel,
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
        if self.clock().is_some_and(|clock| clock.is_over()) {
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
                self.settle()?;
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
            fuel: to_game_units(self.budget.used),
            memory: self.memory.data_size(&self.store) as u64,
            millis: millis(self.clock().map(|clock| clock.wall())),
            cpu_millis: millis(self.clock().map(|clock| clock.used())),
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
    use std::time::Instant;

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
    fn a_calls_cost_is_the_engines_count_in_the_games_units() {
        for input in [&b"a"[..], b"abc"] {
            let cost = fuel_of(Metering::Engine, LOOPING, LESS, input);
            // Each time round the loop runs a dozen operators or more.
            let operators = 1000 * input.len() as u64 * 12;
            assert!(cost >= to_game_units(operators), "{cost}");
        }
        assert_eq!(fuel_of(Metering::Unmetered, LOOPING, LESS, b"abc"), 0);
    }

    #[test]
    fn the_games_units_turn_into_the_engines_and_back() {
        let (units, operators) = GAME_UNITS_PER_OPERATORS;
        assert_eq!(to_operators(units * 1000), operators * 1000);
        assert_eq!(to_game_units(operators * 1000), units * 1000);
        // Rounded down both ways: what a call reports never exceeds the allowance it was given.
        for allowance in [1, 399_999, 400_000, u64::MAX / 2, u64::MAX] {
            assert!(
                to_game_units(to_operators(allowance)) <= allowance,
                "{allowance}"
            );
        }
    }

    /// A module with `bytes` of data past the test modules' own (from 64 KiB on).
    fn with_data(bytes: usize) -> Vec<u8> {
        let pages = 2 + bytes.div_ceil(PAGE as usize);
        let data = "a".repeat(bytes);
        crate::programs::tests::module_with(
            1,
            &format!("(memory (export \"memory\") {pages})"),
            INIT_OK,
            CALL_OK,
            &format!("(data (i32.const 65536) \"{data}\")"),
        )
    }

    #[test]
    fn a_modules_data_is_counted_while_it_is_made_and_costs_little() {
        let roomy = Limits {
            memory: 4 << 20,
            ..quick()
        };
        let made_within = |wasm: &[u8], fuel: u64| {
            let limits = Limits { fuel, ..roomy };
            Compiled::new(Metering::Engine)
                .instantiate(wasm, 1, host_with(Arc::new(Control::new())), limits)
                .map(|_| ())
        };
        // Copying the data is the engine's code, counted as the module's: it has to have room.
        let big = with_data(1 << 20);
        assert_eq!(made_within(&big, 1_000), Err(ProgramError::OutOfFuel));
        // A mebibyte of data, ten times the most a program the game ships has (the connected
        // rally's builder, 95 KB), is made within a tenth of the smallest allowance a menu's call
        // has; a module is made with the allowance of its first call (its `init`'s or more).
        let tenth = rc2k_program::limits::INTERFACE_FUEL_PER_CALL / 10;
        made_within(&big, tenth).unwrap();
        // The player's cancel while it is made is a cancel, not a module the game refuses.
        let control = Arc::new(Control::new());
        control.cancel();
        let cancelled = Compiled::new(Metering::Engine)
            .instantiate(&big, 1, host_with(control), roomy)
            .map(|_| ());
        assert_eq!(cancelled, Err(ProgramError::Cancelled));
        // Made under the engine's count, a module with data runs on.
        let mut instance = made(Metering::Engine, &big, roomy, Arc::new(Control::new())).unwrap();
        instance.call(Kind::CourseBuilder, b"a").unwrap();
    }

    #[test]
    fn a_call_past_its_instructions_is_refused() {
        let wasm = module(INIT_OK, LOOPING, LESS);
        let limits = Limits {
            fuel: 50_000,
            ..quick()
        };
        let mut instance = made(Metering::Engine, &wasm, limits, Arc::new(Control::new())).unwrap();
        let refused = instance.call(Kind::CourseBuilder, &[0; 100]).unwrap_err();
        assert_eq!(refused, ProgramError::OutOfFuel);
        // The next call has its own allowance.
        instance.call(Kind::CourseBuilder, b"a").unwrap();
    }

    #[test]
    fn a_call_past_its_time_is_stopped() {
        for metering in [Metering::Engine, Metering::Unmetered] {
            let wasm = module(INIT_OK, "(loop $ever (br $ever)) (i32.const 0)", "");
            let limits = Limits {
                fuel: u64::MAX / 2,
                time: Duration::from_millis(100),
                ..quick()
            };
            let mut instance = made(metering, &wasm, limits, Arc::new(Control::new())).unwrap();
            // Judged in the time the limit is of, the thread's own: a machine busy with other
            // work makes the call long by the clock, not by what it ran.
            let begun = crate::platform::thread_clock::CpuStamp::now();
            let refused = instance.call(Kind::CourseBuilder, b"").unwrap_err();
            assert_eq!(
                refused,
                ProgramError::TookTooLong(limits.time),
                "{metering:?}"
            );
            let ran = begun.elapsed();
            assert!(ran >= limits.time, "{metering:?}: ran {ran:?}");
            assert!(ran < Duration::from_secs(2), "{metering:?}: ran {ran:?}");
        }
    }

    /// Many short calls on several instances, while another instance's long call keeps the shared
    /// clock ticking: a short call is never stopped for time (the tick only makes a call look at
    /// its own clock, which each call sets afresh).
    #[test]
    fn short_calls_beside_a_long_one_are_never_stopped_for_time() {
        const CALLS: usize = 3000;
        // The short calls' own limit is far from what they take, so a loaded machine does not
        // run one out of it; a deadline set wrong would be met at once whatever its length.
        let limits = Limits {
            time: Duration::from_secs(1),
            ..quick()
        };
        let long = Limits {
            fuel: u64::MAX / 2,
            time: Duration::from_millis(50),
            ..quick()
        };
        let looping = module(INIT_OK, "(loop $ever (br $ever)) (i32.const 0)", "");
        let ticking = std::thread::spawn(move || {
            let mut instance =
                made(Metering::Engine, &looping, long, Arc::new(Control::new())).unwrap();
            for _ in 0..20 {
                let refused = instance.call(Kind::CourseBuilder, b"").unwrap_err();
                assert_eq!(refused, ProgramError::TookTooLong(long.time));
            }
        });
        let short: Vec<_> = (0..4)
            .map(|_| {
                std::thread::spawn(move || {
                    let wasm = module(INIT_OK, CALL_OK, "");
                    let mut instance =
                        made(Metering::Engine, &wasm, limits, Arc::new(Control::new())).unwrap();
                    for n in 0..CALLS {
                        if let Err(e) = instance.call(Kind::CourseBuilder, b"a") {
                            panic!("call {n}: {e}");
                        }
                    }
                })
            })
            .collect();
        for thread in short {
            thread.join().unwrap();
        }
        ticking.join().unwrap();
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
        let refused = Compiled::new(Metering::Engine)
            .instantiate(&with_start, 1, host_with(Arc::new(Control::new())), quick())
            .err()
            .expect("refused");
        assert!(
            matches!(&refused, ProgramError::InvalidModule(why) if why.contains("start function")),
            "{refused:?}"
        );
    }

    #[test]
    fn a_runaway_recursion_traps_on_the_stack() {
        let wasm = module(
            INIT_OK,
            "(drop (call $deep (i32.const 0))) (i32.const 0)",
            "(func $deep (param i32) (result i32) (call $deep (i32.add (local.get 0) (i32.const 1))))",
        );
        let mut instance =
            made(Metering::Engine, &wasm, quick(), Arc::new(Control::new())).unwrap();
        let refused = instance.call(Kind::CourseBuilder, b"").unwrap_err();
        assert!(
            matches!(&refused, ProgramError::Trap(what) if what.contains("stack")),
            "{refused:?}"
        );
    }

    /// How long a module (`RC2K_CONNECTED_WASM`) takes to be compiled, with and without the count.
    #[test]
    #[ignore = "needs a built program (RC2K_CONNECTED_WASM)"]
    fn the_time_a_large_module_takes_to_compile() {
        let path = std::env::var("RC2K_CONNECTED_WASM").expect("RC2K_CONNECTED_WASM is not set");
        let bytes = std::fs::read(path).unwrap();
        println!("module {} bytes", bytes.len());
        for metering in [Metering::Unmetered, Metering::Engine] {
            let shared = shared(metering).unwrap();
            let begun = Instant::now();
            compile(&shared.engine, &bytes).unwrap();
            println!(
                "{metering:?}: compiled in {:.3} s",
                begun.elapsed().as_secs_f64()
            );
        }
    }
}
