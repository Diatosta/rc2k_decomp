//! Hostile programs against the host: modules written to break out of, or bring down, the game
//! that runs them. Each is refused with its reason: no panic, no crash, memory and time bounded.
//! The friendly cases and the first limits are in `tests`.

use super::runtime::{CallOutput, Limits, ProgramError, ProgramInstance, ProgramRuntime};
use super::tests::{CALL_OK, HANDLERS, INIT_OK, LEVEL, instance, module, module_with, quick, run};
use rc2k_core::programs::control::Control;
use rc2k_core::programs::host::{FileError, Files, Host};
use rc2k_core::programs::limits::{
    MAX_FUNCTIONS, MAX_LOG_LINE_BYTES, MAX_LOG_LINES, MAX_MODULE_BYTES, MAX_TABLE_ELEMENTS,
};
use rc2k_core::programs::store::{ModStore, SharedStore};
use rc2k_program::api::HostError;
use rc2k_program::kind::Kind;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// The bytes of two pages, the memory the modules here have.
const TWO_PAGES: u32 = 2 * 65536;

/// The parts of a module of API 2 (all six imports) a test replaces.
struct Guest<'a> {
    memory: &'a str,
    /// The data that is the block `rc2k_init` answers with: the kinds of handler it registers.
    handlers: &'a str,
    /// The body of `rc2k_api`.
    api: &'a str,
    /// The body of `rc2k_alloc` (`$n`, with the local `$p`).
    alloc: &'a str,
    /// The body of `rc2k_free`.
    free: &'a str,
    init: &'a str,
    call: &'a str,
    extra: &'a str,
}

impl Default for Guest<'_> {
    fn default() -> Self {
        Self {
            memory: "(memory (export \"memory\") 2)",
            handlers: HANDLERS,
            api: "i32.const 1",
            alloc: "global.get $brk local.set $p
                global.get $brk local.get $n i32.add global.set $brk
                local.get $p",
            free: "",
            init: INIT_OK,
            call: CALL_OK,
            extra: "",
        }
    }
}

impl Guest<'_> {
    fn wasm(&self) -> Vec<u8> {
        let Guest {
            memory,
            handlers,
            api,
            alloc,
            free,
            init,
            call,
            extra,
        } = self;
        let text = format!(
            r#"(module
  (import "rc2k" "read" (func $read (param i32 i32 i64 i32 i32) (result i32)))
  (import "rc2k" "size" (func $size (param i32 i32) (result i64)))
  (import "rc2k" "log" (func $log (param i32 i32 i32) (result i32)))
  (import "rc2k" "progress" (func $progress (param i32 i32) (result i32)))
  (import "rc2k" "fail" (func $fail (param i32 i32) (result i32)))
  (import "rc2k" "query" (func $query (param i32 i32 i32 i32 i32 i32) (result i32)))
  (import "rc2k" "store_get" (func $store_get (param i32 i32 i32 i32) (result i32)))
  (import "rc2k" "store_put" (func $store_put (param i32 i32 i32 i32) (result i32)))
  (import "rc2k" "store_delete" (func $store_delete (param i32 i32) (result i32)))
  {memory}
  {handlers}
  (data (i32.const 1024) "{LEVEL}")
  (global $brk (mut i32) (i32.const 4096))
  (func (export "rc2k_api") (result i32) {api})
  (func (export "rc2k_alloc") (param $n i32) (result i32) (local $p i32)
    {alloc})
  (func (export "rc2k_free") (param i32 i32) {free})
  (func (export "rc2k_init") (param $in i32) (param $len i32) (param $out i32) (result i32)
    {init})
  (func (export "rc2k_call") (param $handler i32) (param $in i32) (param $len i32) (param $out i32) (result i32)
    {call})
  {extra}
)"#
        );
        wat::parse_str(&text).unwrap_or_else(|e| panic!("{e}\n{text}"))
    }

    fn instance(&self, limits: Limits) -> Result<Box<dyn ProgramInstance>, ProgramError> {
        instance_of(&self.wasm(), Box::new(NoFiles), limits)
    }

    /// The module's first call as the course builder, set-up included.
    fn run(&self, input: &[u8], limits: Limits) -> Result<CallOutput, ProgramError> {
        let mut instance = self.instance(limits)?;
        instance.init()?;
        instance.call(Kind::CourseBuilder, input)
    }
}

/// A game with no files.
struct NoFiles;

impl Files for NoFiles {
    fn load(&mut self, _key: &str, _most: u64) -> Result<Vec<u8>, FileError> {
        Err(FileError::NotFound)
    }
}

fn instance_of(
    wasm: &[u8],
    files: Box<dyn Files>,
    limits: Limits,
) -> Result<Box<dyn ProgramInstance>, ProgramError> {
    let host = Host::new(files, Arc::new(Control::new()));
    crate::programs::runtime::standard().instantiate(wasm, 1, host, limits)
}

/// The status a call ended with (0 when it was taken).
fn status_of(result: Result<CallOutput, ProgramError>) -> i32 {
    match result {
        Ok(_) => 0,
        Err(ProgramError::Failed { status, .. }) => status,
        Err(e) => panic!("{e}"),
    }
}

#[test]
fn every_host_function_refuses_a_range_outside_the_memory() {
    // The pointer and the length come from the call's input, so one module tries every range.
    const P: &str = "(i32.load (local.get $in))";
    const L: &str = "(i32.load offset=4 (local.get $in))";
    let path_len = LEVEL.len();
    let calls = [
        (
            "read's path",
            format!("(call $read {P} {L} (i64.const 0) (i32.const 16384) (i32.const 64))"),
        ),
        (
            "read's destination",
            format!("(call $read (i32.const 1024) (i32.const {path_len}) (i64.const 0) {P} {L})"),
        ),
        (
            "size's path",
            format!("(i32.wrap_i64 (call $size {P} {L}))"),
        ),
        ("log's text", format!("(call $log (i32.const 1) {P} {L})")),
        ("fail's reason", format!("(call $fail {P} {L})")),
        (
            "query's arguments",
            format!(
                "(call $query (i32.const 1) (i32.const 1) {P} {L} (i32.const 16384) (i32.const 64))"
            ),
        ),
        (
            "query's destination",
            format!(
                "(call $query (i32.const 1) (i32.const 1) (i32.const 16384) (i32.const 0) {P} {L})"
            ),
        ),
    ];
    let ranges: [(u32, u32); 7] = [
        (TWO_PAGES, 1),
        (TWO_PAGES - 1, 2),
        (1, TWO_PAGES),
        // A sum that wraps to a place inside the memory in 32 bits.
        (0xFFFF_FFF0, 0x20),
        (0, u32::MAX),
        (u32::MAX, u32::MAX),
        (0x8000_0000, 0x8000_0000),
    ];
    for (what, call) in calls {
        let guest = Guest {
            call: &call,
            ..Guest::default()
        };
        let mut instance = guest.instance(quick()).unwrap();
        instance.init().unwrap();
        for (ptr, len) in ranges {
            let mut input = ptr.to_le_bytes().to_vec();
            input.extend_from_slice(&len.to_le_bytes());
            assert_eq!(
                status_of(instance.call(Kind::CourseBuilder, &input)),
                HostError::BadRange.code(),
                "{what} at {ptr:#x} + {len:#x}"
            );
        }
    }
}

#[test]
fn a_read_far_past_a_files_end_copies_nothing() {
    // The offset is 64 bits; the answer is the bytes copied, returned as the status less one.
    let call = format!(
        "(i32.sub (i32.const -100) (call $read (i32.const 1024) (i32.const {}) (i64.const -1) (i32.const 16384) (i32.const 64)))",
        LEVEL.len()
    );
    assert_eq!(
        status_of(run(&module(INIT_OK, &call, ""), b"", quick())),
        -100
    );
}

#[test]
fn a_program_whose_room_for_the_input_is_no_room_is_refused() {
    let misbehaves = |alloc: &str| {
        let guest = Guest {
            alloc,
            ..Guest::default()
        };
        match guest.run(b"some input", quick()) {
            Err(ProgramError::Misbehaved(why)) => why,
            other => panic!("{alloc}: {other:?}"),
        }
    };
    assert!(misbehaves("i32.const 0").contains("could not make room"));
    // Past the memory, at its very end, and where the sum wraps.
    for alloc in [
        "i32.const 131072",
        "i32.const 131070",
        "i32.const -4",
        "i32.const 0x7FFFFFFF",
    ] {
        assert!(misbehaves(alloc).contains("outside its own memory"));
    }
}

#[test]
fn a_program_that_never_comes_back_from_any_of_its_own_functions_is_stopped() {
    const FOREVER: &str = "(loop $l (br $l))";
    let limits = Limits {
        fuel: 120_000_000,
        ..quick()
    };
    let spinning_api = Guest {
        api: "(loop $l (br $l)) i32.const 1",
        ..Guest::default()
    };
    assert_eq!(
        spinning_api.instance(limits).err(),
        Some(ProgramError::OutOfFuel)
    );
    for guest in [
        Guest {
            alloc: "(loop $l (br $l)) i32.const 4096",
            ..Guest::default()
        },
        Guest {
            free: FOREVER,
            ..Guest::default()
        },
        Guest {
            init: "(loop $l (br $l)) i32.const 0",
            ..Guest::default()
        },
    ] {
        // The first call that gives input (the set-up gives none, so its `alloc` is the slot's).
        let mut instance = guest.instance(limits).unwrap();
        let ended = instance
            .init()
            .and_then(|_| instance.call(Kind::CourseBuilder, b"input"));
        assert_eq!(ended.unwrap_err(), ProgramError::OutOfFuel);
    }
    // A trap in the allocator is the program's too.
    let trapping = Guest {
        alloc: "unreachable",
        ..Guest::default()
    };
    assert!(matches!(
        trapping.run(b"input", quick()),
        Err(ProgramError::Trap(_))
    ));
}

#[test]
fn memory_asked_for_in_one_piece_or_touched_outside_is_refused_inside_the_program() {
    // 65535 pages at once (4 GB): the answer is -1, nothing is taken, the program goes on.
    let grow = "(if (i32.ne (memory.grow (i32.const 65535)) (i32.const -1)) (then unreachable))
      (if (i32.ne (memory.size) (i32.const 2)) (then unreachable))
      (i32.const -50)";
    assert_eq!(
        status_of(
            Guest {
                call: grow,
                ..Guest::default()
            }
            .run(b"", quick())
        ),
        -50
    );
    for outside in [
        "(memory.fill (i32.const 131000) (i32.const 0) (i32.const 1000)) (i32.const 0)",
        "(memory.copy (i32.const 0) (i32.const 131000) (i32.const 1000)) (i32.const 0)",
        "(memory.fill (i32.const 0) (i32.const 0) (i32.const -1)) (i32.const 0)",
        "(i32.store (i32.const -1) (i32.const 0)) (i32.const 0)",
        "(drop (i64.load offset=0xFFFFFFFF (i32.const -1))) (i32.const 0)",
    ] {
        let guest = Guest {
            call: outside,
            ..Guest::default()
        };
        let Err(ProgramError::Trap(what)) = guest.run(b"", quick()) else {
            panic!("no trap: {outside}")
        };
        assert!(what.contains("out of bounds"), "{what}");
    }
}

#[test]
fn filling_its_memory_over_and_over_costs_the_program_its_fuel() {
    // Bulk instructions are charged by the bytes they touch: the loop ends by the count, long
    // before the clock.
    let fill = "(loop $l
        (memory.fill (i32.const 0) (i32.const 0) (i32.const 131072))
        (br $l))
      (i32.const 0)";
    let limits = Limits {
        fuel: 200_000_000,
        ..quick()
    };
    let started = Instant::now();
    let guest = Guest {
        call: fill,
        ..Guest::default()
    };
    assert_eq!(guest.run(b"", limits).unwrap_err(), ProgramError::OutOfFuel);
    assert!(started.elapsed() < Duration::from_secs(15));
}

#[test]
fn a_module_whose_data_or_tables_do_not_fit_is_refused_when_it_is_made() {
    let refused = |extra: &str| {
        let guest = Guest {
            extra,
            ..Guest::default()
        };
        match guest.instance(quick()) {
            Err(ProgramError::InvalidModule(why)) => why,
            other => panic!("{extra}: {:?}", other.err()),
        }
    };
    // Data placed past the memory's end.
    refused("(data (i32.const 131070) \"past the end\")");
    refused("(data (i32.const -1) \"x\")");
    // A table of more elements than a module may have, and elements placed past a table's end.
    refused(&format!("(table {} funcref)", MAX_TABLE_ELEMENTS + 1));
    refused("(table 2 funcref) (func $f) (elem (i32.const 1) $f $f)");
    // More tables than a module may have.
    refused(&"(table 1 funcref)".repeat(5));
}

#[test]
fn a_table_cannot_grow_past_its_cap() {
    let call = "(if (i32.ne (table.grow $t (ref.null func) (i32.const 1000000)) (i32.const -1))
        (then unreachable))
      (i32.const -51)";
    let guest = Guest {
        call,
        extra: "(table $t 1 funcref)",
        ..Guest::default()
    };
    assert_eq!(status_of(guest.run(b"", quick())), -51);
}

#[test]
fn a_module_too_large_or_of_too_many_parts_is_refused_before_it_runs() {
    let too_long = vec![0u8; MAX_MODULE_BYTES + 1];
    let Err(ProgramError::InvalidModule(why)) = instance(&too_long, quick()) else {
        panic!("taken")
    };
    assert!(why.contains("more than"), "{why}");
    let many = "(func)".repeat(MAX_FUNCTIONS as usize + 1);
    let guest = Guest {
        extra: &many,
        ..Guest::default()
    };
    assert!(matches!(
        guest.instance(quick()).err(),
        Some(ProgramError::InvalidModule(_))
    ));
}

#[test]
fn blocks_nested_very_deep_do_not_take_the_games_stack() {
    // Read and translated without recursion: refused or taken, the thread's stack is not what
    // gives. The test's thread has the small stack of any test.
    const DEPTH: usize = 20_000;
    let body = format!(
        "{} (i32.const 0) drop {} (i32.const 0)",
        "block ".repeat(DEPTH),
        "end ".repeat(DEPTH)
    );
    let guest = Guest {
        call: &body,
        ..Guest::default()
    };
    match guest.run(b"", quick()) {
        Ok(_) | Err(ProgramError::InvalidModule(_)) => {}
        Err(e) => panic!("{e}"),
    }
}

#[test]
fn a_recursion_with_large_frames_ends_in_a_trap() {
    // Each call takes a frame of a thousand 64-bit locals: the value stack's limit is met long
    // before the depth's.
    let locals = "(local i64)".repeat(1000);
    let extra = format!("(func $deep {locals} (call $deep))");
    let guest = Guest {
        call: "(call $deep) (i32.const 0)",
        extra: &extra,
        ..Guest::default()
    };
    let Err(ProgramError::Trap(what)) = guest.run(b"", Limits::standard()) else {
        panic!("no trap")
    };
    assert!(what.contains("stack"), "{what}");
    // And through a table, where the callee is not known when the module is read.
    let guest = Guest {
        call: "(call_indirect (i32.const 0)) (i32.const 0)",
        extra: "(table 1 funcref) (elem (i32.const 0) $again)
                (func $again (call_indirect (i32.const 0)))",
        ..Guest::default()
    };
    assert!(matches!(
        guest.run(b"", Limits::standard()),
        Err(ProgramError::Trap(_))
    ));
}

#[test]
fn exports_of_the_wrong_kind_are_not_the_apis() {
    // `memory` that is a function, and a function that is a global.
    let no_memory = wat::parse_str(
        "(module (memory 1)
          (func (export \"memory\"))
          (func (export \"rc2k_api\") (result i32) i32.const 1)
          (func (export \"rc2k_alloc\") (param i32) (result i32) i32.const 0)
          (func (export \"rc2k_free\") (param i32 i32))
          (func (export \"rc2k_init\") (param i32 i32 i32) (result i32) i32.const 0)
          (func (export \"rc2k_call\") (param i32 i32 i32 i32) (result i32) i32.const 0))",
    )
    .unwrap();
    assert_eq!(
        instance(&no_memory, quick()).err(),
        Some(ProgramError::BadExport("memory".into()))
    );
    let no_alloc = wat::parse_str(
        "(module (memory (export \"memory\") 1)
          (global (export \"rc2k_alloc\") i32 (i32.const 0))
          (func (export \"rc2k_api\") (result i32) i32.const 1)
          (func (export \"rc2k_free\") (param i32 i32))
          (func (export \"rc2k_init\") (param i32 i32 i32) (result i32) i32.const 0)
          (func (export \"rc2k_call\") (param i32 i32 i32 i32) (result i32) i32.const 0))",
    )
    .unwrap();
    assert_eq!(
        instance(&no_alloc, quick()).err(),
        Some(ProgramError::BadExport("rc2k_alloc".into()))
    );
}

#[test]
fn a_memory_of_no_pages_leaves_no_room_for_the_games_input() {
    let wasm = module_with(
        2,
        "(memory (export \"memory\") 0)",
        "i32.const 0",
        CALL_OK,
        "",
    );
    // The module's own data does not fit either: it is refused when it is made.
    assert!(matches!(
        crate::programs::runtime::standard()
            .instantiate(
                &wasm,
                1,
                Host::new(Box::new(NoFiles), Arc::new(Control::new())),
                quick()
            )
            .err(),
        Some(ProgramError::InvalidModule(_))
    ));
    let bare = wat::parse_str(
        "(module (memory (export \"memory\") 0)
          (func (export \"rc2k_api\") (result i32) i32.const 1)
          (func (export \"rc2k_alloc\") (param i32) (result i32) i32.const 16)
          (func (export \"rc2k_free\") (param i32 i32))
          (func (export \"rc2k_init\") (param i32 i32 i32) (result i32) i32.const 0)
          (func (export \"rc2k_call\") (param i32 i32 i32 i32) (result i32) i32.const 0))",
    )
    .unwrap();
    let mut made = instance(&bare, quick()).unwrap();
    let Err(ProgramError::Misbehaved(why)) = made.init() else {
        panic!("taken")
    };
    assert!(why.contains("outside its own memory"), "{why}");
}

#[test]
fn a_set_up_that_answers_with_rubbish_registers_nothing() {
    // A megabyte of whatever is in the memory, and an answer that overlaps its own slot.
    for init in [
        "(i32.store (local.get $out) (i32.const 0))
         (i32.store offset=4 (local.get $out) (i32.const 100000))
         (i32.const 0)",
        "(i32.store (local.get $out) (local.get $out))
         (i32.store offset=4 (local.get $out) (i32.const 8))
         (i32.const 0)",
    ] {
        let guest = Guest {
            init,
            ..Guest::default()
        };
        let mut made = guest.instance(quick()).unwrap();
        let Err(ProgramError::Misbehaved(why)) = made.init() else {
            panic!("taken: {init}")
        };
        assert!(why.contains("registered handlers"), "{why}");
    }
}

#[test]
fn a_flood_of_log_lines_and_a_huge_reason_are_cut_to_their_limits() {
    // A hundred thousand lines of a page of control bytes each, then a reason as long.
    let call = "(local $n i32)
      (memory.fill (i32.const 65536) (i32.const 7) (i32.const 65536))
      (loop $l
        (drop (call $log (i32.const 1) (i32.const 65536) (i32.const 65536)))
        (local.set $n (i32.add (local.get $n) (i32.const 1)))
        (br_if $l (i32.lt_u (local.get $n) (i32.const 100000))))
      (drop (call $fail (i32.const 65536) (i32.const 65536)))
      (i32.const -52)";
    let guest = Guest {
        call,
        ..Guest::default()
    };
    let mut made = guest.instance(quick()).unwrap();
    made.init().unwrap();
    let Err(ProgramError::Failed { status, reason }) = made.call(Kind::CourseBuilder, b"") else {
        panic!("not failed")
    };
    assert_eq!(status, -52);
    let reason = reason.unwrap();
    assert!(reason.len() <= MAX_LOG_LINE_BYTES && reason.chars().all(|c| c == '?'));
    let log = made.host().take_log();
    assert_eq!(log.len(), MAX_LOG_LINES as usize);
    assert!(
        log.iter()
            .all(|l| l.text.len() <= MAX_LOG_LINE_BYTES && l.text.chars().all(|c| c == '?'))
    );
}

#[test]
fn a_query_with_its_whole_memory_as_arguments_is_refused_at_once() {
    // No game answers queries here, so each is not allowed; a thousand of them with 128 KB of
    // arguments each must cost nothing to speak of.
    let call = "(local $n i32) (local $r i32)
      (loop $l
        (local.set $r (call $query (i32.const 1) (i32.const 1) (i32.const 0) (i32.const 131072)
          (i32.const 0) (i32.const 0)))
        (local.set $n (i32.add (local.get $n) (i32.const 1)))
        (br_if $l (i32.lt_u (local.get $n) (i32.const 1000))))
      (local.get $r)";
    let guest = Guest {
        call,
        ..Guest::default()
    };
    assert_eq!(
        status_of(guest.run(b"", quick())),
        HostError::NotAllowed.code()
    );
}

/// A game whose every file takes a while to load, and counts the loads.
struct SlowFiles {
    loads: Arc<AtomicU32>,
    /// How the time of a load goes.
    load: Load,
}

/// How a load of `SlowFiles` spends its time.
#[derive(Clone, Copy)]
enum Load {
    /// The thread waits (a slow disk, or a machine busy with other work): no processor time.
    Waits,
    /// The thread works: processor time.
    Works,
}

/// How long `SlowFiles` takes over a file.
const SLOW_LOAD: Duration = Duration::from_millis(40);

impl Files for SlowFiles {
    fn load(&mut self, _key: &str, _most: u64) -> Result<Vec<u8>, FileError> {
        self.loads.fetch_add(1, Ordering::Relaxed);
        match self.load {
            Load::Waits => std::thread::sleep(SLOW_LOAD),
            // Its own processor time, however busy the machine is with other work.
            Load::Works => {
                let begun = crate::platform::thread_clock::CpuStamp::now();
                while begun.elapsed() < SLOW_LOAD {
                    std::hint::spin_loop();
                }
            }
        }
        Ok(vec![0; 16])
    }
}

/// Asks the size of ten files of its own, each with another name, and ends.
const ASKS_FOR_TEN_FILES: &str = "(local $n i32)
      (i64.store (i32.const 3072) (i64.const 0x736d6172676f7270))
      (i32.store8 (i32.const 3080) (i32.const 47))
      (loop $l
        (i32.store8 (i32.const 3081) (i32.add (i32.const 97) (local.get $n)))
        (drop (call $size (i32.const 3072) (i32.const 10)))
        (local.set $n (i32.add (local.get $n) (i32.const 1)))
        (br_if $l (i32.lt_u (local.get $n) (i32.const 10))))
      (i32.const 0)";

/// Asks the size of a file of its own with another name each time, forever: each is a file the
/// game has to load, and a few instructions of the program.
const ASKS_FOR_FILES_FOREVER: &str = "(local $n i32)
      (i64.store (i32.const 3072) (i64.const 0x736d6172676f7270))
      (i32.store8 (i32.const 3080) (i32.const 47))
      (loop $l
        (i32.store8 (i32.const 3081) (i32.add (i32.const 97) (i32.and (local.get $n) (i32.const 15))))
        (i32.store8 (i32.const 3082)
          (i32.add (i32.const 97) (i32.and (i32.shr_u (local.get $n) (i32.const 4)) (i32.const 15))))
        (i32.store8 (i32.const 3083)
          (i32.add (i32.const 97) (i32.and (i32.shr_u (local.get $n) (i32.const 8)) (i32.const 15))))
        (drop (call $size (i32.const 3072) (i32.const 12)))
        (local.set $n (i32.add (local.get $n) (i32.const 1)))
        (br $l))
      (i32.const 0)";

#[test]
fn the_games_work_for_a_program_stops_when_the_calls_time_is_over() {
    // The whole loop fits one slice of fuel, so the time between slices never sees it: the
    // game's own functions look at the call's time before they work. The loads work the
    // processor: the game's work for a program counts as the program's.
    let loads = Arc::new(AtomicU32::new(0));
    let guest = Guest {
        call: ASKS_FOR_FILES_FOREVER,
        ..Guest::default()
    };
    let time = Duration::from_millis(300);
    let limits = Limits { time, ..quick() };
    let files = Box::new(SlowFiles {
        loads: loads.clone(),
        load: Load::Works,
    });
    let mut made = instance_of(&guest.wasm(), files, limits).unwrap();
    made.init().unwrap();
    // Judged in the time the limit is of, the thread's own: a machine busy with other work makes
    // the call long by the clock, not by what it ran.
    let started = crate::platform::thread_clock::CpuStamp::now();
    assert_eq!(
        made.call(Kind::CourseBuilder, b"").unwrap_err(),
        ProgramError::TookTooLong(time)
    );
    let ran = started.elapsed();
    assert!(ran >= time && ran < Duration::from_secs(5), "ran {ran:?}");
    // Each load is a set length of the thread's time: the limit is over within a few of them.
    let loaded = loads.load(Ordering::Relaxed);
    assert!((1..=20).contains(&loaded), "{loaded} files loaded");
}

#[test]
fn the_games_work_for_a_program_stops_when_the_player_cancels() {
    let loads = Arc::new(AtomicU32::new(0));
    let control = Arc::new(Control::new());
    let guest = Guest {
        call: ASKS_FOR_FILES_FOREVER,
        ..Guest::default()
    };
    let files = Box::new(SlowFiles {
        loads: loads.clone(),
        load: Load::Waits,
    });
    let host = Host::new(files, control.clone());
    let mut made = crate::programs::runtime::standard()
        .instantiate(&guest.wasm(), 1, host, quick())
        .unwrap();
    made.init().unwrap();
    let canceller = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        control.cancel();
    });
    let started = Instant::now();
    assert_eq!(
        made.call(Kind::CourseBuilder, b"").unwrap_err(),
        ProgramError::Cancelled
    );
    canceller.join().unwrap();
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(loads.load(Ordering::Relaxed) <= 20);
}

/// A call whose thread waits far past its time limit (its files are slow to come) runs to its
/// end on either engine: the limit holds what the call ran, and its time by the clock is not
/// that. The cost it reports, which the HUD's average is made of, leaves the waiting out too.
#[test]
fn a_call_that_waits_is_not_stopped_for_its_time() {
    if crate::platform::thread_clock::measure() != crate::platform::thread_clock::Measure::ThreadCpu
    {
        return;
    }
    let guest = Guest {
        call: ASKS_FOR_TEN_FILES,
        ..Guest::default()
    };
    let limits = Limits {
        time: Duration::from_millis(100),
        ..quick()
    };
    let runtimes: [Arc<dyn ProgramRuntime + Send + Sync>; _] = [
        Arc::new(super::interpreter::Interpreter::new()),
        #[cfg(compiled_programs)]
        Arc::new(super::compiled::Compiled::new(
            super::compiled::Metering::Engine,
        )),
    ];
    for runtime in runtimes {
        let loads = Arc::new(AtomicU32::new(0));
        let files = Box::new(SlowFiles {
            loads: loads.clone(),
            load: Load::Waits,
        });
        let host = Host::new(files, Arc::new(Control::new()));
        let mut made = runtime.instantiate(&guest.wasm(), 1, host, limits).unwrap();
        made.init().unwrap();
        let done = made.call(Kind::CourseBuilder, b"").unwrap();
        assert_eq!(loads.load(Ordering::Relaxed), 10);
        assert!(done.stats.millis >= 400, "{:?}", done.stats);
        assert!(done.stats.cpu_millis < 100, "{:?}", done.stats);
    }
}

/// The handlers' block of a program that registers the interface kind only.
const INTERFACE_HANDLERS: &str =
    r#"(data (i32.const 2048) "RC2P\01\00\00\00\81\00\04\00\00\00\02\00\00\00")"#;

/// An interface program whose handler is `call`, with a store the test keeps hold of.
fn instance_with_store(call: &str) -> (Box<dyn ProgramInstance>, SharedStore) {
    let guest = Guest {
        call,
        handlers: INTERFACE_HANDLERS,
        ..Guest::default()
    };
    let store = SharedStore::new(ModStore::new());
    let mut host = Host::new(Box::new(NoFiles), Arc::new(Control::new()));
    host.set_store(store.clone());
    let mut instance = crate::programs::runtime::standard()
        .instantiate(&guest.wasm(), 1, host, quick())
        .unwrap();
    instance.init().unwrap();
    (instance, store)
}

/// The calls of a store with their ranges taken from the call's input (a pointer and a length).
fn store_calls_with_input_ranges() -> [(&'static str, String); 5] {
    const P: &str = "(i32.load (local.get $in))";
    const L: &str = "(i32.load offset=4 (local.get $in))";
    [
        (
            "store_get's key",
            format!("(call $store_get {P} {L} (i32.const 2048) (i32.const 16))"),
        ),
        (
            "store_get's destination",
            format!("(call $store_get (i32.const 1024) (i32.const 4) {P} {L})"),
        ),
        (
            "store_put's key",
            format!("(call $store_put {P} {L} (i32.const 1024) (i32.const 4))"),
        ),
        (
            "store_put's value",
            format!("(call $store_put (i32.const 1024) (i32.const 4) {P} {L})"),
        ),
        (
            "store_delete's key",
            format!("(call $store_delete {P} {L})"),
        ),
    ]
}

#[test]
fn every_store_call_refuses_a_range_outside_the_memory() {
    let ranges: [(u32, u32); 6] = [
        (TWO_PAGES, 1),
        (TWO_PAGES - 1, 2),
        (0xFFFF_FFF0, 0x20),
        (0, u32::MAX),
        (u32::MAX, u32::MAX),
        (0x8000_0000, 0x8000_0000),
    ];
    for (what, call) in store_calls_with_input_ranges() {
        let (mut instance, store) = instance_with_store(&call);
        for (ptr, len) in ranges {
            let mut input = ptr.to_le_bytes().to_vec();
            input.extend_from_slice(&len.to_le_bytes());
            assert_eq!(
                status_of(instance.call(Kind::Interface, &input)),
                HostError::BadRange.code(),
                "{what} at {ptr:#x} + {len:#x}"
            );
        }
        assert!(store.lock().is_empty(), "{what} wrote nothing");
    }
}

#[test]
fn a_course_builder_has_no_store_whatever_it_asks() {
    // A builder's host is given no store: a store call with ranges inside the memory is refused.
    for (what, call) in store_calls_with_input_ranges() {
        let guest = Guest {
            call: &call,
            ..Guest::default()
        };
        let mut input = 1024u32.to_le_bytes().to_vec();
        input.extend_from_slice(&4u32.to_le_bytes());
        assert_eq!(
            status_of(guest.run(&input, quick())),
            HostError::NotAllowed.code(),
            "{what}"
        );
    }
}

/// Writes 100 keys of three letters each, one byte of value, and answers with the last write's
/// result.
const WRITES_KEYS: &str = "(local $n i32) (local $r i32)
      (i32.store8 (i32.const 3072) (i32.const 120))
      (loop $l
        (i32.store8 (i32.const 3073) (i32.add (i32.const 97) (i32.and (local.get $n) (i32.const 15))))
        (i32.store8 (i32.const 3074)
          (i32.add (i32.const 97) (i32.and (i32.shr_u (local.get $n) (i32.const 4)) (i32.const 15))))
        (local.set $r (call $store_put (i32.const 3072) (i32.const 3) (i32.const 3072) (i32.const 1)))
        (local.set $n (i32.add (local.get $n) (i32.const 1)))
        (br_if $l (i32.lt_u (local.get $n) (i32.const 100))))
      (local.get $r)";

#[test]
fn a_program_that_writes_its_store_without_end_stops_at_the_calls_writes() {
    let (mut instance, store) = instance_with_store(WRITES_KEYS);
    assert_eq!(
        status_of(instance.call(Kind::Interface, b"")),
        HostError::QuotaUsed.code()
    );
    assert_eq!(
        store.lock().len(),
        rc2k_core::programs::store::MAX_WRITES_PER_CALL as usize,
        "no more than a call may write is kept, the rest is refused"
    );
    // The call is undone as a whole when the game says it ended badly.
    store.lock().rollback();
    assert!(store.lock().is_empty());
}

#[test]
fn a_key_that_is_not_one_and_a_value_too_long_for_the_store_are_refused_and_change_nothing() {
    // The key is a capital and a NUL; the value is the whole of the memory's second page.
    let put_capital_key = "(i32.store8 (i32.const 3072) (i32.const 65))
      (call $store_put (i32.const 3072) (i32.const 2) (i32.const 3072) (i32.const 1))";
    let put_long_value =
        "(call $store_put (i32.const 1024) (i32.const 1) (i32.const 0) (i32.const 65536))";
    for (call, want) in [
        (put_capital_key, HostError::BadArgument),
        (put_long_value, HostError::TooBig),
    ] {
        let (mut instance, store) = instance_with_store(call);
        assert_eq!(status_of(instance.call(Kind::Interface, b"")), want.code());
        assert!(store.lock().is_empty(), "{call}");
    }
}
