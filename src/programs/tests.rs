//! The program host against hand-written modules: the sandbox's limits, the imports it refuses, the
//! files it reads, the handlers' calls, the cancel, and a program written in Rust with
//! `rc2k_program::guest`.

use super::runtime::{CallOutput, Limits, ProgramError, ProgramInstance};
use super::worker::{Job, Running};
use rc2k_core::programs::control::Control;
use rc2k_core::programs::host::{FileError, Files, Host};
use rc2k_core::programs::key::Digest;
use rc2k_core::programs::limits::FUEL_SLICE;
use rc2k_program::api::HostError;
use rc2k_program::block::Block;
use rc2k_program::kind::Kind;
use rc2k_program::tags::course_builder::OUT_REPORT;
use std::sync::Arc;
use std::time::Duration;

pub(super) const LEVEL: &str = "files/levels/level41/localdat";
const LEVEL_BYTES: &[u8] = b"the stage's own settings";

/// A game with one file.
struct OneFile;

impl Files for OneFile {
    fn load(&mut self, key: &str, most: u64) -> Result<Vec<u8>, FileError> {
        if key != LEVEL {
            return Err(FileError::NotFound);
        }
        if LEVEL_BYTES.len() as u64 > most {
            return Err(FileError::TooBig);
        }
        Ok(LEVEL_BYTES.to_vec())
    }
}

/// A game whose every file is there and cannot be read.
struct NoLeave;

impl Files for NoLeave {
    fn load(&mut self, _: &str, _: u64) -> Result<Vec<u8>, FileError> {
        Err(FileError::Failed("permission denied".into()))
    }
}

/// The handlers' list a program registers: the course builder, as the block `rc2k_init` answers.
pub(super) const HANDLERS: &str =
    r#"(data (i32.const 2048) "RC2P\01\00\00\00\81\00\04\00\00\00\01\00\00\00")"#;

/// A module with the API's imports and exports, a bump allocator and the given `init` and `call`
/// bodies (`$in`, `$len`, `$out`; `call` also has `$handler`). `extra` is more of the module.
pub(super) fn module(init: &str, call: &str, extra: &str) -> Vec<u8> {
    module_with(1, "(memory (export \"memory\") 2)", init, call, extra)
}

pub(super) fn module_with(api: u32, memory: &str, init: &str, call: &str, extra: &str) -> Vec<u8> {
    let text = format!(
        r#"(module
  (import "rc2k" "read" (func $read (param i32 i32 i64 i32 i32) (result i32)))
  (import "rc2k" "size" (func $size (param i32 i32) (result i64)))
  (import "rc2k" "log" (func $log (param i32 i32 i32) (result i32)))
  (import "rc2k" "progress" (func $progress (param i32 i32) (result i32)))
  (import "rc2k" "fail" (func $fail (param i32 i32) (result i32)))
  {memory}
  {HANDLERS}
  (data (i32.const 1024) "{LEVEL}")
  (global $brk (mut i32) (i32.const 4096))
  (func (export "rc2k_api") (result i32) i32.const {api})
  (func (export "rc2k_alloc") (param $n i32) (result i32) (local $p i32)
    global.get $brk local.set $p
    global.get $brk local.get $n i32.add global.set $brk
    local.get $p)
  (func (export "rc2k_free") (param i32 i32))
  (func (export "rc2k_init") (param $in i32) (param $len i32) (param $out i32) (result i32)
    {init})
  (func (export "rc2k_call") (param $handler i32) (param $in i32) (param $len i32) (param $out i32) (result i32)
    {call})
  {extra}
)"#
    );
    wat::parse_str(&text).unwrap_or_else(|e| panic!("{e}\n{text}"))
}

/// The set-up that registers the course builder.
pub(super) const INIT_OK: &str = "(i32.store (local.get $out) (i32.const 2048))
    (i32.store offset=4 (local.get $out) (i32.const 18))
    (i32.const 0)";

/// A call that answers with the handlers' block again (any bytes would do).
pub(super) const CALL_OK: &str = "(i32.store (local.get $out) (i32.const 2048))
    (i32.store offset=4 (local.get $out) (i32.const 18))
    (i32.const 0)";

pub(super) fn host_with(control: Arc<Control>) -> Host {
    Host::new(Box::new(OneFile), control)
}

pub(super) fn instance(
    wasm: &[u8],
    limits: Limits,
) -> Result<Box<dyn ProgramInstance>, ProgramError> {
    crate::programs::runtime::standard().instantiate(
        wasm,
        1,
        host_with(Arc::new(Control::new())),
        limits,
    )
}

/// A module's first call as the course builder, set-up included.
pub(super) fn run(wasm: &[u8], input: &[u8], limits: Limits) -> Result<CallOutput, ProgramError> {
    let mut instance = instance(wasm, limits)?;
    instance.init()?;
    instance.call(Kind::CourseBuilder, input)
}

pub(super) fn quick() -> Limits {
    Limits {
        fuel: 400_000_000,
        time: Duration::from_secs(20),
        memory: 8 * 65536,
        output: 1 << 20,
    }
}

#[test]
fn a_program_registers_its_handlers_and_answers_a_call() {
    let wasm = module(INIT_OK, CALL_OK, "");
    let mut instance = instance(&wasm, quick()).unwrap();
    assert_eq!(instance.init().unwrap(), [Kind::CourseBuilder]);
    let out = instance.call(Kind::CourseBuilder, b"input").unwrap();
    assert_eq!(out.bytes.len(), 18);
    assert!(
        out.stats.fuel > 0 && out.stats.fuel < 1000,
        "{:?}",
        out.stats
    );
    assert_eq!(out.stats.memory, 2 * 65536);
    // The instance lives on: a second call works, with its own counts.
    let again = instance.call(Kind::CourseBuilder, b"").unwrap();
    assert_eq!(again.bytes, out.bytes);
}

#[test]
fn a_handler_not_registered_is_not_called() {
    let mut instance = instance(&module(INIT_OK, CALL_OK, ""), quick()).unwrap();
    // Before the set-up nothing is registered.
    assert!(matches!(
        instance.call(Kind::CourseBuilder, b""),
        Err(ProgramError::Internal(_))
    ));
}

#[test]
fn a_program_that_registers_a_handler_the_game_has_not_is_refused() {
    let text = wat::parse_str(
        "(module (memory (export \"memory\") 1)
          (data (i32.const 64) \"RC2P\\01\\00\\00\\00\\81\\00\\04\\00\\00\\00\\63\\00\\00\\00\")
          (func (export \"rc2k_api\") (result i32) i32.const 1)
          (func (export \"rc2k_alloc\") (param i32) (result i32) i32.const 512)
          (func (export \"rc2k_free\") (param i32 i32))
          (func (export \"rc2k_init\") (param i32 i32 i32) (result i32)
            (i32.store (local.get 2) (i32.const 64))
            (i32.store offset=4 (local.get 2) (i32.const 18))
            i32.const 0)
          (func (export \"rc2k_call\") (param i32 i32 i32 i32) (result i32) i32.const 0))",
    )
    .unwrap();
    let mut instance = instance(&text, quick()).unwrap();
    let Err(ProgramError::Misbehaved(why)) = instance.init() else {
        panic!("not refused")
    };
    assert!(why.contains("99"), "{why}");
}

/// A program that treats "not found" as "nothing there" (as a course builder may do with its
/// saved joins) is not let work on when the file is there and cannot be read: the call ends with
/// the file and the reason, for a read and for a size alike.
#[test]
fn a_file_that_cannot_be_read_ends_the_call_with_the_reason() {
    // Answers well whatever the read or the size said.
    let reading = "(drop (call $read (local.get $in) (local.get $len) (i64.const 0) (i32.const 16384) (i32.const 4096)))
      (i32.store (local.get $out) (i32.const 2048))
      (i32.store offset=4 (local.get $out) (i32.const 18))
      (i32.const 0)";
    let sizing = "(drop (call $size (local.get $in) (local.get $len)))
      (i32.store (local.get $out) (i32.const 2048))
      (i32.store offset=4 (local.get $out) (i32.const 18))
      (i32.const 0)";
    for call in [reading, sizing] {
        let wasm = module(INIT_OK, call, "");
        // A file that is not there is the program's to deal with.
        run(&wasm, b"programs/joins.toml", quick()).unwrap();
        let host = Host::new(Box::new(NoLeave), Arc::new(Control::new()));
        let mut instance = crate::programs::runtime::standard()
            .instantiate(&wasm, 1, host, quick())
            .unwrap();
        instance.init().unwrap();
        let why = instance
            .call(Kind::CourseBuilder, b"programs/joins.toml")
            .unwrap_err();
        assert_eq!(
            why,
            ProgramError::Unreadable(
                "programs/joins.toml could not be read: permission denied".into()
            )
        );
        assert_eq!(
            why.to_string(),
            "was stopped: programs/joins.toml could not be read: permission denied"
        );
    }
}

#[test]
fn a_game_file_is_read_through_the_overlays_files() {
    // Reads the file named by the input into 16384 and answers with what it read.
    let call = "(local $r i32)
      (local.set $r (call $read (local.get $in) (local.get $len) (i64.const 0) (i32.const 16384) (i32.const 4096)))
      (i32.store (local.get $out) (i32.const 16384))
      (i32.store offset=4 (local.get $out) (select (i32.const 0) (local.get $r) (i32.lt_s (local.get $r) (i32.const 0))))
      (select (local.get $r) (i32.const 0) (i32.lt_s (local.get $r) (i32.const 0)))";
    let wasm = module(INIT_OK, call, "");
    let out = run(&wasm, LEVEL.as_bytes(), quick()).unwrap();
    assert_eq!(out.bytes, LEVEL_BYTES);
    assert_eq!(out.reads.len(), 1);
    assert_eq!(out.reads[0].path, LEVEL);
    assert_eq!(out.reads[0].hash, Digest::of(LEVEL_BYTES));
    assert_eq!(
        (out.stats.reads, out.stats.bytes_read),
        (1, LEVEL_BYTES.len() as u64)
    );
    // The same path in the game's own spelling.
    let out = run(&wasm, b"FILES\\Levels\\LEVEL41\\localdat", quick()).unwrap();
    assert_eq!(out.bytes, LEVEL_BYTES);
}

#[test]
fn a_path_that_may_not_be_read_is_an_error_the_program_sees() {
    let call = "(local $r i32)
      (local.set $r (call $read (local.get $in) (local.get $len) (i64.const 0) (i32.const 16384) (i32.const 64)))
      (i32.store (local.get $out) (i32.const 16384))
      (i32.store offset=4 (local.get $out) (i32.const 0))
      (select (i32.const 0) (local.get $r) (i32.ge_s (local.get $r) (i32.const 0)))";
    let wasm = module(INIT_OK, call, "");
    let status = |path: &[u8]| match run(&wasm, path, quick()) {
        Ok(_) => 0,
        Err(ProgramError::Failed { status, .. }) => status,
        Err(e) => panic!("{e}"),
    };
    for path in [
        &b"..\\var\\rc2k.toml"[..],
        b"/etc/passwd",
        b"C:\\windows\\win.ini",
        b"var/rc2k.toml",
        b"savedata/slot1",
        b"files/levels/../../x",
        b"",
    ] {
        assert_eq!(status(path), HostError::BadPath.code(), "{path:?}");
    }
    assert_eq!(
        status(b"files/music/track1.wav"),
        HostError::NotAllowed.code()
    );
    assert_eq!(status(b"rc2k.toml"), HostError::NotAllowed.code());
    assert_eq!(
        status(b"files/levels/level99/localdat"),
        HostError::NotFound.code()
    );
    assert_eq!(status(LEVEL.as_bytes()), 0);
}

#[test]
fn an_endless_loop_runs_out_of_fuel() {
    let wasm = module(INIT_OK, "(loop $l (br $l)) (i32.const 0)", "");
    let limits = Limits {
        fuel: 120_000_000,
        ..quick()
    };
    assert_eq!(
        run(&wasm, b"", limits).unwrap_err(),
        ProgramError::OutOfFuel
    );
}

/// The loop is stopped once it has run its limit of processor time: never before (the thread ran
/// no longer than the clock), and soon after.
#[test]
fn an_endless_loop_is_stopped_by_its_time_too() {
    let wasm = module(INIT_OK, "(loop $l (br $l)) (i32.const 0)", "");
    let limits = Limits {
        fuel: u64::MAX / 2,
        time: Duration::from_millis(200),
        ..quick()
    };
    let started = std::time::Instant::now();
    let e = run(&wasm, b"", limits).unwrap_err();
    assert_eq!(e, ProgramError::TookTooLong(Duration::from_millis(200)));
    assert!(started.elapsed() >= Duration::from_millis(200));
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn memory_cannot_grow_past_the_cap() {
    // Grows a page at a time until the game says no; reports the pages it got as a failure.
    let call = "(local $n i32)
      (block $done (loop $again
        (br_if $done (i32.eq (memory.grow (i32.const 1)) (i32.const -1)))
        (local.set $n (i32.add (local.get $n) (i32.const 1)))
        (br $again)))
      (i32.sub (i32.const 0) (local.get $n))";
    let wasm = module(INIT_OK, call, "");
    // 8 pages of room, 2 in use.
    let Err(ProgramError::Failed { status, .. }) = run(&wasm, b"", quick()) else {
        panic!("not failed")
    };
    assert_eq!(status, -6);
}

#[test]
fn a_module_that_declares_more_memory_than_it_may_have_is_refused() {
    let big = module_with(1, "(memory (export \"memory\") 100)", INIT_OK, CALL_OK, "");
    assert_eq!(
        instance(&big, quick()).err(),
        Some(ProgramError::OutOfMemory(8 * 65536))
    );
    let wide = module_with(
        1,
        "(memory (export \"memory\") 1 20000)",
        INIT_OK,
        CALL_OK,
        "",
    );
    assert!(matches!(
        instance(&wide, Limits::standard()).err(),
        Some(ProgramError::InvalidModule(_))
    ));
}

#[test]
fn a_runaway_recursion_traps() {
    let wasm = module(
        INIT_OK,
        "(call $deep) (i32.const 0)",
        "(func $deep (call $deep) (call $deep))",
    );
    let Err(ProgramError::Trap(what)) = run(&wasm, b"", Limits::standard()) else {
        panic!("no trap")
    };
    assert!(what.contains("stack"), "{what}");
}

#[test]
fn a_trap_is_the_programs_and_names_what_happened() {
    let wasm = module(INIT_OK, "unreachable", "");
    let Err(ProgramError::Trap(what)) = run(&wasm, b"", quick()) else {
        panic!("no trap")
    };
    assert!(what.contains("unreachable"), "{what}");
}

#[test]
fn imports_the_game_does_not_give_are_refused_naming_the_import() {
    let wasm = |import: &str| {
        // A memory import is the module's own memory, exported again.
        let memory = if import.contains("(memory") {
            "(export \"memory\" (memory 0))"
        } else {
            "(memory (export \"memory\") 1)"
        };
        wat::parse_str(format!(
            "(module {import}
              {memory}
              (func (export \"rc2k_api\") (result i32) i32.const 1)
              (func (export \"rc2k_alloc\") (param i32) (result i32) i32.const 0)
              (func (export \"rc2k_free\") (param i32 i32))
              (func (export \"rc2k_init\") (param i32 i32 i32) (result i32) i32.const 0)
              (func (export \"rc2k_call\") (param i32 i32 i32 i32) (result i32) i32.const 0))"
        ))
        .unwrap()
    };
    for (import, named) in [
        (
            "(import \"wasi_snapshot_preview1\" \"fd_write\" (func (param i32 i32 i32 i32) (result i32)))",
            "wasi_snapshot_preview1::fd_write",
        ),
        (
            "(import \"wasi_snapshot_preview1\" \"clock_time_get\" (func (param i32 i64 i32) (result i32)))",
            "clock_time_get",
        ),
        ("(import \"env\" \"abort\" (func))", "env::abort"),
        ("(import \"rc2k\" \"exec\" (func))", "rc2k::exec"),
        (
            "(import \"rc2k\" \"read\" (func (param i32) (result i32)))",
            "rc2k::read",
        ),
        ("(import \"rc2k\" \"memory\" (memory 1))", "rc2k::memory"),
        ("(import \"rc2k\" \"log\" (global i32))", "rc2k::log"),
    ] {
        let Err(ProgramError::UnknownImport(name)) = instance(&wasm(import), quick()) else {
            panic!("not refused: {import}")
        };
        assert!(name.contains(named), "{name}");
    }
}

#[test]
fn exports_the_api_needs_are_checked() {
    let no_free = wat::parse_str(
        "(module (memory (export \"memory\") 1)
          (func (export \"rc2k_api\") (result i32) i32.const 1)
          (func (export \"rc2k_alloc\") (param i32) (result i32) i32.const 0)
          (func (export \"rc2k_init\") (param i32 i32 i32) (result i32) i32.const 0)
          (func (export \"rc2k_call\") (param i32 i32 i32 i32) (result i32) i32.const 0))",
    )
    .unwrap();
    assert_eq!(
        instance(&no_free, quick()).err(),
        Some(ProgramError::BadExport("rc2k_free".into()))
    );
    let no_memory = wat::parse_str("(module)").unwrap();
    assert_eq!(
        instance(&no_memory, quick()).err(),
        Some(ProgramError::BadExport("memory".into()))
    );
    // A call with the wrong parameters is not the API's.
    let wrong = wat::parse_str(
        "(module (memory (export \"memory\") 1)
          (func (export \"rc2k_api\") (result i32) i32.const 1)
          (func (export \"rc2k_alloc\") (param i32) (result i32) i32.const 0)
          (func (export \"rc2k_free\") (param i32 i32))
          (func (export \"rc2k_init\") (param i32 i32 i32) (result i32) i32.const 0)
          (func (export \"rc2k_call\") (param i32) (result i32) i32.const 0))",
    )
    .unwrap();
    assert_eq!(
        instance(&wrong, quick()).err(),
        Some(ProgramError::BadExport("rc2k_call".into()))
    );
}

#[test]
fn the_api_a_module_was_built_for_is_the_manifests() {
    let wasm = module_with(2, "(memory (export \"memory\") 2)", INIT_OK, CALL_OK, "");
    assert_eq!(
        instance(&wasm, quick()).err(),
        Some(ProgramError::WrongApi {
            module: 2,
            manifest: 1
        })
    );
    // An API the game does not have at all.
    let ok = module(INIT_OK, CALL_OK, "");
    assert!(matches!(
        crate::programs::runtime::standard()
            .instantiate(&ok, 3, host_with(Arc::new(Control::new())), quick())
            .err(),
        Some(ProgramError::UnknownApi(3))
    ));
}

#[test]
fn features_outside_the_set_are_refused() {
    let refused = |extra: &str, memory: &str| {
        let wasm = module_with(1, memory, INIT_OK, CALL_OK, extra);
        matches!(
            instance(&wasm, quick()).err(),
            Some(ProgramError::InvalidModule(_))
        )
    };
    let memory = "(memory (export \"memory\") 2)";
    // SIMD.
    assert!(refused(
        "(func $v (result i32) v128.const i64x2 0 0 i32x4.extract_lane 0)",
        memory
    ));
    // Threads: shared memory.
    assert!(refused("", "(memory (export \"memory\") 2 4 shared)"));
    // A second memory.
    assert!(refused("(memory 1)", memory));
    // A start function.
    assert!(refused("(func $s) (start $s)", memory));
    // Tail calls.
    assert!(refused("(func $t (return_call $t))", memory));
    assert!(!refused("", memory));
}

#[test]
fn a_module_that_is_not_webassembly_is_refused() {
    for bytes in [&b""[..], b"MZ\x90\x00", b"\0asm\x01\0\0\0\xFF"] {
        assert!(matches!(
            instance(bytes, quick()).err(),
            Some(ProgramError::InvalidModule(_))
        ));
    }
}

#[test]
fn an_output_outside_the_memory_or_too_long_is_refused() {
    let output = |ptr: &str, len: &str| {
        let call = format!(
            "(i32.store (local.get $out) (i32.const {ptr}))
             (i32.store offset=4 (local.get $out) (i32.const {len}))
             (i32.const 0)"
        );
        run(&module(INIT_OK, &call, ""), b"", quick())
    };
    assert!(output("2048", "18").is_ok());
    for (ptr, len) in [
        ("-16", "100"),
        ("131000", "1000"),
        ("0", "-1"),
        ("2048", "1000000000"),
    ] {
        assert!(
            matches!(output(ptr, len), Err(ProgramError::Misbehaved(_))),
            "{ptr} {len}"
        );
    }
}

#[test]
fn a_failure_carries_the_reason_the_program_gave_and_its_log_stays() {
    let call = r#"(drop (call $log (i32.const 1) (i32.const 3072) (i32.const 5)))
      (drop (call $fail (i32.const 3072) (i32.const 5)))
      (i32.const -1)"#;
    let wasm = module(INIT_OK, call, "(data (i32.const 3072) \"oops\\07\")");
    let mut instance = instance(&wasm, quick()).unwrap();
    instance.init().unwrap();
    let Err(ProgramError::Failed { status, reason }) = instance.call(Kind::CourseBuilder, b"")
    else {
        panic!("not failed")
    };
    assert_eq!((status, reason.as_deref()), (-1, Some("oops?")));
    let log = instance.host().take_log();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].text, "oops?");
}

#[test]
fn the_worker_runs_a_job_and_gives_its_output() {
    let wasm = module(INIT_OK, CALL_OK, "");
    let running = Running::start(
        crate::programs::runtime::standard(),
        Job {
            mod_id: "test".into(),
            module: wasm.clone(),
            api: 1,
            handler: Kind::CourseBuilder,
            input: b"in".to_vec(),
            files: Box::new(OneFile),
            limits: quick(),
        },
    )
    .unwrap();
    let done = running.finish().unwrap();
    assert_eq!(done.handlers, [Kind::CourseBuilder]);
    assert_eq!(done.module, Digest::of(&wasm));
    assert_eq!(done.output.bytes.len(), 18);
}

/// A job whose handler is `call`, with no limit the test would meet before it cancels.
fn endless(call: &str) -> Running {
    Running::start(
        crate::programs::runtime::standard(),
        Job {
            mod_id: "test".into(),
            module: module(INIT_OK, call, ""),
            api: 1,
            handler: Kind::CourseBuilder,
            input: Vec::new(),
            files: Box::new(OneFile),
            limits: Limits {
                fuel: u64::MAX / 2,
                time: Duration::from_secs(60),
                memory: 8 * 65536,
                output: 1 << 20,
            },
        },
    )
    .unwrap()
}

#[test]
fn the_player_cancels_a_program_that_asks_for_it_by_the_progress_call() {
    // Reports progress until the game says cancel, then gives up politely.
    let running = endless(
        "(loop $l
           (br_if $l (i32.eqz (call $progress (i32.const 1) (i32.const 4)))))
         (i32.const -9)",
    );
    // Wait for the first report instead of a fixed time: a busy machine may start the program late.
    let deadline = std::time::Instant::now() + Duration::from_secs(50);
    while running.progress() == 0.0 && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!running.is_finished());
    assert_eq!(running.progress(), 0.25);
    running.cancel();
    // The engine looks at the cancel too, every few milliseconds: when that look comes before the
    // program's next report, the program is ended there and has no say.
    let polite = ProgramError::Failed {
        status: -9,
        reason: None,
    };
    let ended = running.finish().unwrap_err();
    assert!(
        ended == polite || ended == ProgramError::Cancelled,
        "{ended}"
    );
}

#[test]
fn the_player_cancels_a_program_that_never_asks() {
    let running = endless("(loop $l (br $l)) (i32.const 0)");
    std::thread::sleep(Duration::from_millis(100));
    assert!(!running.is_finished());
    running.cancel();
    assert_eq!(running.finish().unwrap_err(), ProgramError::Cancelled);
}

/// A program written in Rust with the program crate's guest side, built here for the module's
/// target. Needs `cargo` and the `wasm32-unknown-unknown` target; a machine without them fails
/// this test, naming what is missing.
fn built_guest() -> Vec<u8> {
    built_program("flat_report")
}

/// The program of `tools/programs/<name>` built for the module's target. Built once per test
/// process however many tests ask (and one build at a time: the tests run in parallel and share
/// the build folder), so a busy machine runs cargo only as often as there are programs.
pub(super) fn built_program(name: &str) -> Vec<u8> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static BUILT: OnceLock<Mutex<HashMap<String, Vec<u8>>>> = OnceLock::new();
    // A test that panicked while holding the lock left the map as it was: still good to use.
    let mut built = BUILT
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    built
        .entry(name.to_owned())
        .or_insert_with(|| build_program(name))
        .clone()
}

/// The folder of ready-built test programs (`<name>.wasm`) that `RC2K_TEST_PROGRAMS` names. A run
/// that cannot start cargo (the tests under Wine) is given the programs built beforehand on the
/// host, so it tests the same programs; a program missing from the folder fails its test.
const PREBUILT_PROGRAMS_VAR: &str = "RC2K_TEST_PROGRAMS";

/// The program `name` from the prebuilt folder, when the run has one.
fn prebuilt_program(name: &str) -> Option<Vec<u8>> {
    let dir = std::env::var_os(PREBUILT_PROGRAMS_VAR)?;
    let wasm = std::path::Path::new(&dir).join(format!("{name}.wasm"));
    Some(std::fs::read(&wasm).unwrap_or_else(|e| {
        panic!(
            "{PREBUILT_PROGRAMS_VAR} is set but the test program {name} is unreadable at {}: {e}",
            wasm.display()
        )
    }))
}

/// One run of cargo for the program `name`; a build that fails is told once more (another test
/// binary may be building into the same folder at the same moment).
fn build_program(name: &str) -> Vec<u8> {
    if let Some(wasm) = prebuilt_program(name) {
        return wasm;
    }
    // The programs are packages of one workspace, some in folders of their mod's (`markers/modes`).
    let manifest =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/programs/Cargo.toml");
    assert!(
        manifest.exists(),
        "the workspace of the test programs is not in this checkout: {}",
        manifest.display()
    );
    let exe = std::env::current_exe().unwrap();
    // `<target>/<profile>/deps/<test exe>`: the program's own target folder is beside the profiles'.
    let target = exe.ancestors().nth(3).unwrap().join("guest_build");
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut failure = String::new();
    for _ in 0..2 {
        let output = std::process::Command::new(&cargo)
            .args([
                "build",
                "--release",
                "--offline",
                "--target",
                "wasm32-unknown-unknown",
            ])
            .arg("--manifest-path")
            .arg(&manifest)
            .args(["--package", name])
            .env("CARGO_TARGET_DIR", &target)
            .env_remove("RUSTFLAGS")
            .env_remove("CARGO_ENCODED_RUSTFLAGS")
            .output()
            .unwrap_or_else(|e| panic!("cargo could not be started to build {name}: {e}"));
        if output.status.success() {
            let wasm = target.join(format!("wasm32-unknown-unknown/release/{name}.wasm"));
            return std::fs::read(&wasm).unwrap_or_else(|e| {
                panic!("{name} was built but {} is unreadable: {e}", wasm.display())
            });
        }
        failure = String::from_utf8_lossy(&output.stderr).into_owned();
    }
    panic!(
        "building the test program {name} needs `cargo` and the wasm32-unknown-unknown target:\n{failure}"
    );
}

#[test]
fn a_program_in_rust_reads_a_file_and_reports() {
    let wasm = built_guest();
    let mut instance = instance(&wasm, Limits::standard()).unwrap();
    assert_eq!(instance.init().unwrap(), [Kind::CourseBuilder]);
    let out = instance.call(Kind::CourseBuilder, b"").unwrap();
    let block = Block::parse(&out.bytes).unwrap();
    let report = String::from_utf8(block.required(OUT_REPORT).unwrap().to_vec()).unwrap();
    assert_eq!(
        report,
        format!("{LEVEL}: {} bytes\ncall 1\n", LEVEL_BYTES.len())
    );
    assert_eq!(out.reads.len(), 1);
    assert!(
        out.log.iter().any(|l| l.text.contains("reading")),
        "{:?}",
        out.log
    );
    // The instance keeps what the program holds between calls: its counter went up.
    let again = instance.call(Kind::CourseBuilder, b"").unwrap();
    let block = Block::parse(&again.bytes).unwrap();
    assert!(String::from_utf8_lossy(block.required(OUT_REPORT).unwrap()).contains("call 2"));
}

/// The course builder pipeline (`course_build::run`) with `wasm`.
fn build_with(wasm: Vec<u8>) -> Result<super::course_build::Built, ProgramError> {
    super::course_build::run(
        "test",
        wasm,
        1,
        b"input".to_vec(),
        Box::new(OneFile),
        quick(),
    )
}

#[test]
fn a_course_builder_that_returns_no_course_is_refused_with_the_reason() {
    // The answer is a block (the handlers' list again) without a course in it.
    let why = build_with(module(INIT_OK, CALL_OK, "")).unwrap_err();
    let ProgramError::Misbehaved(text) = &why else {
        panic!("{why:?}");
    };
    assert!(
        text.contains("refuses") && text.contains("course") && text.contains("missing"),
        "{text}"
    );
}

#[test]
fn a_course_builder_that_returns_bytes_that_are_no_block_is_refused() {
    let why = build_with(module(
        INIT_OK,
        "(i32.store (local.get $out) (i32.const 1024))
         (i32.store offset=4 (local.get $out) (i32.const 20))
         (i32.const 0)",
        "",
    ))
    .unwrap_err();
    let text = why.to_string();
    assert!(text.contains("not a block"), "{text}");
}

#[test]
fn a_course_builder_that_loops_hits_its_fuel() {
    let wasm = module(INIT_OK, "(loop $l (br $l)) (i32.const 0)", "");
    let why = super::course_build::run(
        "test",
        wasm,
        1,
        Vec::new(),
        Box::new(OneFile),
        Limits {
            fuel: 120_000_000,
            ..quick()
        },
    )
    .unwrap_err();
    assert_eq!(why, ProgramError::OutOfFuel);
}

/// A call that runs `spin` loop turns, then (when `big`) a function of a hundred and fifty
/// thousand bytes of code.
fn spinner(spin: u32, big: bool) -> Vec<u8> {
    let body = format!(
        "(local $i i32) (local.set $i (i32.const {spin}))
         (loop $l (local.set $i (i32.sub (local.get $i) (i32.const 1))) (br_if $l (local.get $i)))
         {} (i32.const 0)",
        if big { "(drop (call $big))" } else { "" }
    );
    let adds = "(i32.const 1) i32.add ".repeat(50_000);
    let extra = format!("(func $big (result i32) (i32.const 0) {adds})");
    module(INIT_OK, &body, &extra)
}

#[test]
fn a_function_first_run_at_the_end_of_a_slice_is_not_refused_for_its_translation() {
    let fuel_of = |spin| run(&spinner(spin, false), b"", quick()).unwrap().stats.fuel;
    let (low, high) = (fuel_of(1_000), fuel_of(2_000));
    let per_turn = (high - low) / 1_000;
    // The loop ends a hundred instructions short of the first slice's end, where the big function
    // is first called.
    let spin = (FUEL_SLICE - 100 - (low - 1_000 * per_turn)) / per_turn;
    let out = run(&spinner(spin as u32, true), b"", quick()).unwrap();
    assert!(out.stats.fuel > FUEL_SLICE, "{:?}", out.stats);
}

/// A call that makes a number that is none ("not a number") six ways and answers their bits: zero
/// by zero in both float widths, the root of a negative, infinity less infinity, a sum with one
/// that carries a sign and a payload, and that one narrowed. The operands come from the input's
/// length (none), so no compiler works the results out beforehand.
const NOT_NUMBERS: &str = "(local $zero f64)
    (local $marked f64)
    (local.set $zero (f64.convert_i32_u (local.get $len)))
    (local.set $marked (f64.add (local.get $zero)
        (f64.reinterpret_i64 (i64.const 0xFFF0000000000123))))
    (f64.store (i32.const 3000) (f64.div (local.get $zero) (local.get $zero)))
    (f32.store (i32.const 3008) (f32.div (f32.demote_f64 (local.get $zero))
        (f32.demote_f64 (local.get $zero))))
    (f64.store (i32.const 3012) (f64.sqrt (f64.sub (local.get $zero) (f64.const 1))))
    (f64.store (i32.const 3020) (f64.sub
        (f64.div (f64.const 1) (local.get $zero))
        (f64.div (f64.const 1) (local.get $zero))))
    (f64.store (i32.const 3028) (f64.add (local.get $marked) (f64.const 1)))
    (f32.store (i32.const 3036) (f32.demote_f64 (local.get $marked)))
    (i32.store (local.get $out) (i32.const 3000))
    (i32.store offset=4 (local.get $out) (i32.const 40))
    (i32.const 0)";

/// The bits `NOT_NUMBERS` answers when each is the one WebAssembly names canonical: no sign, the
/// first bit of the payload and no other.
fn canonical_not_numbers() -> Vec<u8> {
    const WIDE: [u8; 8] = 0x7FF8_0000_0000_0000_u64.to_le_bytes();
    const NARROW: [u8; 4] = 0x7FC0_0000_u32.to_le_bytes();
    [
        &WIDE[..],
        &NARROW[..],
        &WIDE[..],
        &WIDE[..],
        &WIDE[..],
        &NARROW[..],
    ]
    .concat()
}

/// The answer of `NOT_NUMBERS` on `engine`.
fn not_numbers_on(engine: &dyn super::runtime::ProgramRuntime) -> Vec<u8> {
    let wasm = module(INIT_OK, NOT_NUMBERS, "");
    let mut instance = engine
        .instantiate(&wasm, 1, host_with(Arc::new(Control::new())), quick())
        .unwrap();
    instance.init().unwrap();
    instance.call(Kind::CourseBuilder, b"").unwrap().bytes
}

#[test]
fn a_number_that_is_none_has_the_same_bits_on_every_engine_and_processor() {
    // Processors differ in the sign and the payload of such a result (x86 sets the sign, ARM does
    // not), and a program can read the bits: both engines give the one canonical value, so a
    // course built from them is the same bytes on every machine of a network race.
    assert_eq!(
        not_numbers_on(&super::interpreter::Interpreter::new()),
        canonical_not_numbers(),
        "the interpreter"
    );
    #[cfg(compiled_programs)]
    assert_eq!(
        not_numbers_on(&super::compiled::Compiled::new(
            super::compiled::Metering::Engine
        )),
        canonical_not_numbers(),
        "the compiled engine"
    );
}
