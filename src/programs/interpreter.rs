//! The interpreter that runs a mod's program: wasmi, a pure-Rust interpreter with no JIT, no
//! machine code made at run time and no signal handlers, so it is the same on every platform.
//!
//! The sandbox is set here, in this order:
//! - the feature set is the core WebAssembly plus sign extension, saturating float-to-int, multi-value,
//!   bulk memory and the default reference types; SIMD, threads, memory64, tail calls, extended
//!   constants, a second memory and a start function are refused when the module is read;
//! - the module's size, functions, globals, tables and segments are bounded before it is compiled;
//! - the game gives nothing but the nine functions of the API (`rc2k_program::api`): a module that imports
//!   anything else is refused naming the import, and there is no WASI, clock, random or thread;
//! - memory and tables are bounded by the store's limiter, the stack and the depth of calls by the
//!   engine's own limits, and the instructions of each call by fuel, which is given in slices so
//!   the clock and the player's cancel are looked at between them.

use super::runtime::{CallOutput, Limits, ProgramError, ProgramInstance, ProgramRuntime, Stats};
use rc2k_core::programs::host::{Host, OutputError, guest_range, output_at};
#[cfg(test)]
use rc2k_core::programs::key::ReadFile;
use rc2k_core::programs::limits::{
    FUEL_SLICE, MAX_CALL_DEPTH, MAX_DECLARED_MEMORY, MAX_EDITOR_INPUT_BYTES, MAX_MEMORIES,
    MAX_MODULE_BYTES, MAX_TABLE_ELEMENTS, MAX_TABLES, MAX_VALUE_STACK_BYTES,
};
use rc2k_program::api::{
    self, EXPORT_ALLOC, EXPORT_API, EXPORT_CALL, EXPORT_FREE, EXPORT_INIT, EXPORT_MEMORY,
    HostError, IMPORT_MODULE, Import, STATUS_OK, Value,
};
use rc2k_program::block::{Block, Fields};
use rc2k_program::kind::Kind;
use rc2k_program::tags::general::OUT_HANDLER;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;
use wasmi::{
    Caller, CompilationMode, Config, EnforcedLimits, Engine, Error, ExternType, FuncType, Linker,
    Memory, Module, Store, StoreLimits, StoreLimitsBuilder, TrapCode, TypedFunc,
    TypedResumableCall, ValType,
};

/// A WebAssembly page.
const PAGE: u64 = 1 << 16;

/// The interpreter: its engine holds the compiled modules' shared parts, and is the process's one,
/// so a module compiled for one call is the one the next call of the same program runs.
pub struct Interpreter {
    engine: Engine,
}

/// The modules the process compiled last, with the bytes they were made from (a module is compiled
/// whole when it is made, and an editor asks the same program for a course after every edit).
static COMPILED: Mutex<Vec<(Arc<[u8]>, Module)>> = Mutex::new(Vec::new());
/// How many modules are kept compiled.
const KEPT_MODULES: usize = 4;

/// The process's engine.
fn shared_engine() -> Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| Engine::new(&engine_config())).clone()
}

/// The module `bytes` makes, compiled once for as long as the process keeps it.
fn compiled(engine: &Engine, bytes: &[u8]) -> Result<Module, ProgramError> {
    let mut kept = COMPILED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(at) = kept.iter().position(|(have, _)| **have == *bytes) {
        // The newest last: the oldest is the one let go.
        let found = kept.remove(at);
        let module = found.1.clone();
        kept.push(found);
        return Ok(module);
    }
    let module =
        Module::new(engine, bytes).map_err(|e| ProgramError::InvalidModule(e.to_string()))?;
    if kept.len() >= KEPT_MODULES {
        kept.remove(0);
    }
    kept.push((Arc::from(bytes), module.clone()));
    Ok(module)
}

/// How the engine reads and runs a module.
fn engine_config() -> Config {
    let mut config = Config::default();
    config
        .consume_fuel(true)
        // Translated whole when the module is made, not charged to the call that first runs a
        // function: a lazily translated function that needs more fuel than the slice has left
        // ends the call with an error that cannot be resumed, and which calls that is depends
        // on where the slices fall.
        .compilation_mode(CompilationMode::Eager)
        .allow_start_fn(false)
        .ignore_custom_sections(true)
        .wasm_mutable_global(true)
        .wasm_sign_extension(true)
        .wasm_saturating_float_to_int(true)
        .wasm_multi_value(true)
        .wasm_bulk_memory(true)
        .wasm_reference_types(true)
        .wasm_multi_memory(false)
        .wasm_tail_call(false)
        .wasm_extended_const(false)
        .wasm_custom_page_sizes(false)
        .wasm_wide_arithmetic(false)
        .enforced_limits(EnforcedLimits::strict())
        .set_max_recursion_depth(MAX_CALL_DEPTH);
    config.set_max_stack_height(MAX_VALUE_STACK_BYTES);
    config
}

impl Interpreter {
    pub fn new() -> Self {
        Self {
            engine: shared_engine(),
        }
    }
}

impl Default for Interpreter {
    fn default() -> Self {
        Self::new()
    }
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
    /// Whether the call that runs is over already: cancelled by the player, or past its time. The
    /// clock is otherwise only looked at between slices of fuel, and a module can ask for a great
    /// deal of the game's work (thousands of files loaded and hashed) within one slice.
    fn call_is_over(&self) -> bool {
        self.host.control().is_cancelled() || self.deadline.is_some_and(|end| Instant::now() >= end)
    }
}

impl ProgramRuntime for Interpreter {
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
        let module = compiled(&self.engine, module)?;
        check_imports(&module, wanted)?;
        check_memory(&module, limits)?;
        let mut store = Store::new(
            &self.engine,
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
        // Making the instance copies the module's data into its memory: that is counted too.
        store.set_fuel(FUEL_SLICE).map_err(internal)?;
        let mut linker = Linker::new(&self.engine);
        define_imports(&mut linker)?;
        let instance = linker
            .instantiate_and_start(&mut store, &module)
            .map_err(|e| ProgramError::InvalidModule(e.to_string()))?;
        let memory = instance
            .get_memory(&store, EXPORT_MEMORY)
            .ok_or_else(|| ProgramError::BadExport(EXPORT_MEMORY.into()))?;
        store.data_mut().memory = Some(memory);
        let export = |name: &str| ProgramError::BadExport(name.to_owned());
        let mut running = Running {
            api_fn: instance
                .get_typed_func(&store, EXPORT_API)
                .map_err(|_| export(EXPORT_API))?,
            alloc: instance
                .get_typed_func(&store, EXPORT_ALLOC)
                .map_err(|_| export(EXPORT_ALLOC))?,
            free: instance
                .get_typed_func(&store, EXPORT_FREE)
                .map_err(|_| export(EXPORT_FREE))?,
            init: instance
                .get_typed_func(&store, EXPORT_INIT)
                .map_err(|_| export(EXPORT_INIT))?,
            call: instance
                .get_typed_func(&store, EXPORT_CALL)
                .map_err(|_| export(EXPORT_CALL))?,
            store,
            memory,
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

fn internal(e: Error) -> ProgramError {
    ProgramError::Internal(e.to_string())
}

fn value_type(v: Value) -> ValType {
    match v {
        Value::I32 => ValType::I32,
        Value::I64 => ValType::I64,
    }
}

/// Whether the function type is the import's signature.
fn is_signature(ty: &FuncType, import: &Import) -> bool {
    ty.params().len() == import.params.len()
        && ty
            .params()
            .iter()
            .zip(import.params)
            .all(|(have, want)| *have == value_type(*want))
        && ty.results() == [value_type(import.result)]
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
            ExternType::Func(ty) if is_signature(ty, known) => {}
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

/// What a host function ends the program's call with when the call is over already.
#[derive(Debug)]
struct CallOver;

impl std::fmt::Display for CallOver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the call is over")
    }
}

impl wasmi::errors::HostError for CallOver {}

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

/// What ends a call whose file is there and could not be read; the reason stays in the host.
const UNREADABLE_FILE: &str = "a file could not be read";

/// `answer` for the program, unless the host met a file that is there and could not be read: the
/// call then ends here (the reason is the host's), for the answer would say the file is missing.
fn unless_unreadable<T>(caller: &Caller<'_, State>, answer: T) -> Result<T, Error> {
    if caller.data().host.met_unreadable() {
        return Err(Error::new(UNREADABLE_FILE));
    }
    Ok(answer)
}

/// `with_host` for the functions that load the game's files, the one heavy thing the game does
/// for a program: a call that is over (cancelled, or past its time) ends here instead. The
/// functions that only take a few bytes (the log, a reason, a query within its budget) stay
/// answered to the call's end, so a call that was merely slow is not cut off in its middle.
fn with_files<T>(
    caller: &mut Caller<'_, State>,
    no_memory: T,
    f: impl FnOnce(&mut Host, &mut [u8]) -> T,
) -> Result<T, Error> {
    if caller.data().call_is_over() {
        return Err(Error::host(CallOver));
    }
    Ok(with_host(caller, no_memory, f))
}

fn define_imports(linker: &mut Linker<State>) -> Result<(), ProgramError> {
    let bad = |e: wasmi::errors::LinkerError| ProgramError::Internal(e.to_string());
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
                  -> Result<i32, Error> {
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
            move |mut caller: Caller<'_, State>, path: u32, path_len: u32| -> Result<i64, Error> {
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
                  -> Result<i32, Error> {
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
                  -> Result<i32, Error> {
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
                  -> Result<i32, Error> {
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
    /// Instructions not yet put into the store.
    left: u64,
    /// Instructions put into the store for the slice that runs.
    slice: u64,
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
    limits: Limits,
    budget: Budget,
    /// The handlers `init` registered.
    handlers: Vec<Kind>,
}

fn map_error(e: &Error) -> ProgramError {
    match e.as_trap_code() {
        Some(TrapCode::OutOfFuel) => ProgramError::OutOfFuel,
        Some(code) => ProgramError::Trap(code.to_string()),
        None => ProgramError::Trap(e.to_string()),
    }
}

impl Running {
    /// A call starts: its fuel and its clock are the limits'.
    fn begin(&mut self) {
        let now = Instant::now();
        self.store.data_mut().deadline = now.checked_add(self.limits.time);
        self.budget = Budget {
            started: Some(now),
            left: self.limits.fuel,
            slice: 0,
            used: 0,
        };
    }

    fn elapsed(&self) -> std::time::Duration {
        self.budget
            .started
            .map_or(std::time::Duration::ZERO, |s| s.elapsed())
    }

    /// Puts the next slice of fuel into the store; `need` is what the instruction that stopped needs
    /// at least. Looks at the cancel and the clock first.
    fn refuel(&mut self, need: u64) -> Result<(), ProgramError> {
        if self.store.data().host.control().is_cancelled() {
            return Err(ProgramError::Cancelled);
        }
        if self.elapsed() > self.limits.time {
            return Err(ProgramError::TookTooLong(self.limits.time));
        }
        let slice = FUEL_SLICE.max(need).min(self.budget.left);
        if slice == 0 || slice < need {
            return Err(ProgramError::OutOfFuel);
        }
        self.store.set_fuel(slice).map_err(internal)?;
        self.budget.left -= slice;
        self.budget.slice = slice;
        Ok(())
    }

    /// The slice ended with `remaining` of it unspent: what was spent is counted and the rest goes
    /// back to the call's fuel.
    fn settle(&mut self, remaining: u64) {
        self.budget.used += self.budget.slice.saturating_sub(remaining);
        self.budget.left += remaining;
        self.budget.slice = 0;
    }

    /// The refusal of a call the host ended for a file that is there and could not be read.
    fn unreadable(&mut self) -> Option<ProgramError> {
        let why = self.store.data_mut().host.take_unreadable()?;
        Some(ProgramError::Unreadable(why))
    }

    /// Why a call that did not finish stopped: the unreadable file the host ended it for, else the
    /// program's own trap.
    fn stopped(&mut self, e: &Error) -> ProgramError {
        self.unreadable().unwrap_or_else(|| map_error(e))
    }

    /// Runs `func` to its end within the call's budget.
    fn invoke<P, R>(&mut self, func: &TypedFunc<P, R>, params: P) -> Result<R, ProgramError>
    where
        P: wasmi::WasmParams,
        R: wasmi::WasmResults,
    {
        self.refuel(0)?;
        let mut call = func
            .call_resumable(&mut self.store, params)
            .map_err(|e| self.stopped(&e))?;
        loop {
            match call {
                TypedResumableCall::Finished(result) => {
                    let remaining = self.store.get_fuel().map_err(internal)?;
                    self.settle(remaining);
                    return Ok(result);
                }
                TypedResumableCall::OutOfFuel(paused) => {
                    self.settle(0);
                    self.refuel(paused.required_fuel())?;
                    call = paused
                        .resume(&mut self.store)
                        .map_err(|e| self.stopped(&e))?;
                }
                // A host function ends the call for an unreadable file or a call that is over.
                TypedResumableCall::HostTrap(_) => {
                    // A host function ends a call for a file it could not read, or because the
                    // call is over already (cancelled, or past its time).
                    if let Some(unreadable) = self.unreadable() {
                        return Err(unreadable);
                    }
                    return Err(if self.store.data().host.control().is_cancelled() {
                        ProgramError::Cancelled
                    } else {
                        ProgramError::TookTooLong(self.limits.time)
                    });
                }
            }
        }
    }

    fn invoke_api(&mut self) -> Result<u32, ProgramError> {
        let f = self.api_fn;
        self.invoke(&f, ())
    }

    fn alloc(&mut self, len: u32) -> Result<u32, ProgramError> {
        let f = self.alloc;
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
        let f = self.free;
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
        let (range, (ptr, len)) = output_at(memory, slot, most).map_err(|e| {
            ProgramError::Misbehaved(match e {
                OutputError::NoAnswer => "did not say where its output is".into(),
                OutputError::OutsideMemory => "gave an output outside its own memory".into(),
                OutputError::TooLong(len) => {
                    format!("gave an output of {len} bytes, more than {most}")
                }
            })
        })?;
        let bytes = memory[range].to_vec();
        self.free(ptr, len)?;
        Ok(bytes)
    }

    fn check_input(&self, input: &[u8]) -> Result<(), ProgramError> {
        if input.len() > MAX_EDITOR_INPUT_BYTES {
            return Err(ProgramError::Internal(format!(
                "an input of {} bytes, more than {MAX_EDITOR_INPUT_BYTES}",
                input.len()
            )));
        }
        Ok(())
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

impl ProgramInstance for Running {
    fn init_raw(&mut self, input: &[u8]) -> Result<CallOutput, ProgramError> {
        self.check_input(input)?;
        self.store.data_mut().host.begin_call(None);
        self.begin();
        let (in_ptr, in_len) = self.put(input)?;
        let slot = self.alloc(8)?;
        let f = self.init;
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
        self.check_input(input)?;
        self.store.data_mut().host.begin_call(Some(kind));
        self.begin();
        let (in_ptr, in_len) = self.put(input)?;
        let slot = self.alloc(8)?;
        let f = self.call;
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
        let bad = |why: &str| ProgramError::Misbehaved(format!("registered handlers {why}"));
        let block =
            Block::parse(&output.bytes).map_err(|_| bad("in something that is not a block"))?;
        let mut handlers = Vec::new();
        for record in block.all(OUT_HANDLER) {
            let mut fields = Fields::new(record);
            let code = fields
                .u32()
                .filter(|_| fields.is_done())
                .ok_or_else(|| bad("with a record that is not one number"))?;
            let kind = Kind::from_code(code)
                .ok_or_else(|| bad(&format!("including {code}, which the game has not")))?;
            if handlers.contains(&kind) {
                return Err(bad(&format!("twice for {}", kind.name())));
            }
            handlers.push(kind);
        }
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
