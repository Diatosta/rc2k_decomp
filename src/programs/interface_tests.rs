//! The interface host against hand-written modules: registration, the `query` import and its
//! budgets, the limits of a call, the policy that stops a program, and the reload of a changed
//! module.

use super::interface::{CallResult, EventCall, InterfaceHost, Spec, Status};
use rc2k_core::content::registry::{GameCar, GameContent, GameStage, ModRows, Registry};
use rc2k_core::programs::answers::Sources;
use rc2k_core::programs::host::{FileError, Files};
use rc2k_core::programs::interface::draw::DrawContext;
use rc2k_core::programs::interface::reply::{Decoded, ReplyContext};
use rc2k_core::programs::key::Digest;
use rc2k_program::action::{Action, MessageKind};
use rc2k_program::block::BlockWriter;
use rc2k_program::draw::{DrawCmd, RectF, write_draw_list};
use rc2k_program::event::Event;
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, Order, Pick, PickIn, Place, Visibility};
use rc2k_program::query::QueryArgs;
use rc2k_program::registration::{InitOut, Param};
use rc2k_program::wire::Out;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(super) struct NoFiles;

impl Files for NoFiles {
    fn load(&mut self, _: &str, _: u64) -> Result<Vec<u8>, FileError> {
        Err(FileError::NotFound)
    }
}

pub(super) fn registry() -> Registry {
    let game = GameContent {
        rally_names: (0..6).map(|n| format!("Rally {n}")).collect(),
        stages: (0..36)
            .map(|n| GameStage {
                name: format!("Stage {n}"),
                length_hundredth_miles: 500,
            })
            .collect(),
        cars: (0..34)
            .map(|n| GameCar {
                name: format!("Car {n}"),
                class: 1,
                drive_kind: 0,
                power_tenths_bhp: 3000,
                weight_tenths_lb: 22_000,
            })
            .collect(),
    };
    Registry::build(&game, &ModRows::default()).unwrap()
}

/// The bytes as a wat string literal.
fn lit(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("\\{b:02x}")).collect()
}

fn empty_block() -> Vec<u8> {
    BlockWriter::new().finish()
}

fn registrations(regs: &[(Event, u32, Param)]) -> Vec<u8> {
    let mut init = InitOut::new();
    for (event, handler, param) in regs {
        init = init.on(*event, *handler, param.clone());
    }
    let mut block = BlockWriter::new();
    init.write(&mut block).unwrap();
    block.finish()
}

fn draw_list() -> Vec<u8> {
    let mut block = BlockWriter::new();
    write_draw_list(
        &[DrawCmd::Rect {
            rect: RectF {
                x: 1.0,
                y: 2.0,
                w: 30.0,
                h: 4.0,
            },
            color: [255, 0, 0, 255],
        }],
        &mut block,
    )
    .unwrap();
    block.finish()
}

fn query_args() -> Vec<u8> {
    let mut out = Out::new(1);
    QueryArgs::default().write(&mut out);
    out.finish().unwrap()
}

/// Where the module keeps its init block, its reply, and the query's arguments.
const INIT_AT: usize = 2048;
const REPLY_AT: usize = 4096;
const ARGS_AT: usize = 8192;
const ANSWER_AT: usize = 32768;

/// An answer that is `reply` at `REPLY_AT`.
fn gives(reply: &[u8]) -> String {
    gives_at(REPLY_AT, reply)
}

/// An answer that is `reply` kept at `at`.
fn gives_at(at: usize, reply: &[u8]) -> String {
    format!(
        "(i32.store (local.get $out) (i32.const {at}))
         (i32.store offset=4 (local.get $out) (i32.const {}))
         (i32.const 0)",
        reply.len()
    )
}

/// An API 2 module: the init block, the reply, the arguments of a query; `init` and `call` are
/// bodies (`$in $len $out`, `call` also `$handler`).
fn module(init_block: &[u8], reply: &[u8], init: &str, call: &str) -> Vec<u8> {
    module_with(init_block, reply, None, init, call)
}

/// Where a second reply is kept.
const SECOND_REPLY_AT: usize = 12288;

/// `module` with a second reply at `SECOND_REPLY_AT`.
fn module_with(
    init_block: &[u8],
    reply: &[u8],
    second: Option<&[u8]>,
    init: &str,
    call: &str,
) -> Vec<u8> {
    let init_len = init_block.len();
    // The stub mod of the second reply never frees what the game gives it: room for a long race.
    let pages = if second.is_some() { 64 } else { 2 };
    let second_data = second.map_or_else(String::new, |bytes| {
        format!(r#"(data (i32.const {SECOND_REPLY_AT}) "{}")"#, lit(bytes))
    });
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
  (import "rc2k" "set_handlers" (func $set_handlers (param i32 i32) (result i32)))
  (memory (export "memory") {pages})
  (data (i32.const 100) "nabs")
  (data (i32.const {INIT_AT}) "{init_data}")
  (data (i32.const {REPLY_AT}) "{reply_data}")
  (data (i32.const {ARGS_AT}) "{args_data}")
  {second_data}
  (global $brk (mut i32) (i32.const 65536))
  (func (export "rc2k_api") (result i32) i32.const 1)
  (func (export "rc2k_alloc") (param $n i32) (result i32) (local $p i32)
    global.get $brk local.set $p
    global.get $brk local.get $n i32.add global.set $brk
    local.get $p)
  (func (export "rc2k_free") (param i32 i32))
  (func (export "rc2k_init") (param $in i32) (param $len i32) (param $out i32) (result i32)
    {init}
    (i32.store (local.get $out) (i32.const {INIT_AT}))
    (i32.store offset=4 (local.get $out) (i32.const {init_len}))
    (i32.const 0))
  (func (export "rc2k_call") (param $handler i32) (param $in i32) (param $len i32) (param $out i32) (result i32)
    {call})
)"#,
        init_data = lit(init_block),
        reply_data = lit(reply),
        args_data = lit(&query_args()),
    );
    wat::parse_str(&text).unwrap_or_else(|e| panic!("{e}\n{text}"))
}

/// A query for `topic` whose answer must be more than nothing, else the module traps.
fn ask(topic: u32) -> String {
    format!(
        "(if (i32.le_s (call $query (i32.const {topic}) (i32.const 1) (i32.const {ARGS_AT}) (i32.const {}) (i32.const {ANSWER_AT}) (i32.const 16384)) (i32.const 0)) (then unreachable))",
        query_args().len()
    )
}

fn hud_registered() -> Vec<u8> {
    registrations(&[(Event::HudFrame, 7, Param::Piece("damage".into()))])
}

fn spec(id: &str, wasm: Vec<u8>) -> Spec {
    let wasm_has_piece = wasm.windows(6).any(|w| w == b"damage");
    Spec {
        mod_id: id.to_owned(),
        mod_name: format!("The {id} mod"),
        file: "programs/ui.wasm".to_owned(),
        api: 1,
        hash: Digest::of(&wasm),
        load: Box::new(move || Ok(wasm.clone())),
        world: 0,
        files: Box::new(|| Box::new(NoFiles)),
        watch: None,
        store: None,
        texts: Default::default(),
        language: String::new(),
        // The manifest of the tests' mods lists the piece their programs register, if any (its
        // name is in the module's registration data).
        pieces: if wasm_has_piece {
            vec!["damage".to_owned()]
        } else {
            Vec::new()
        },
    }
}

/// What every program's queries are answered from.
fn sources(_: &str) -> Result<Arc<Sources>, String> {
    Ok(Arc::new(Sources::new(registry(), Vec::new())))
}

/// The time HUD calls get in the tests: far more than their allowances of milliseconds, so a busy
/// machine never decides a test (the instruction allowance still does).
const HUD_TEST_TIME: Duration = Duration::from_secs(120);

fn host(id: &str, wasm: Vec<u8>) -> InterfaceHost {
    let mut host = InterfaceHost::new(crate::programs::runtime::standard());
    host.reload(vec![spec(id, wasm)]);
    host
}

fn hud_call() -> EventCall<'static> {
    EventCall {
        event: Event::HudFrame,
        param: Param::Piece("damage".into()),
        input: &[],
        context: ReplyContext {
            draw: DrawContext {
                fonts: 1,
                inputs: rc2k_program::hud::HudInputs::ALL,
            },
        },
    }
}

fn closing_call() -> EventCall<'static> {
    EventCall {
        event: Event::RaceStarted,
        param: Param::None,
        ..hud_call()
    }
}

fn stopped(host: &InterfaceHost, id: &str) -> String {
    match host.status(id) {
        Some(Status::Stopped(why)) => why,
        other => panic!("not stopped: {other:?}"),
    }
}

#[test]
fn a_program_is_made_when_first_needed_and_its_frame_is_a_checked_draw_list() {
    let wasm = module(&hud_registered(), &draw_list(), "", &gives(&draw_list()));
    let mut host = host("hud", wasm);
    assert_eq!(host.status("hud"), Some(Status::Waiting));
    let CallResult::Reply(Decoded::Draw(list)) = host.call("hud", &hud_call(), &mut sources) else {
        panic!("a draw list");
    };
    assert_eq!(list.commands.len(), 1);
    assert_eq!(host.status("hud"), Some(Status::Running));
    // A short call counts in the average of the mod's HUD time.
    assert!(!host.hud_call_uncounted("hud"));
    // The instance lives on, and a call for a piece it did not register is not made.
    assert!(matches!(
        host.call("hud", &hud_call(), &mut sources),
        CallResult::Reply(_)
    ));
    let other = EventCall {
        param: Param::Piece("speed".into()),
        ..hud_call()
    };
    assert_eq!(
        host.call("hud", &other, &mut sources),
        CallResult::NoHandler
    );
    assert_eq!(
        host.call("nobody", &hud_call(), &mut sources),
        CallResult::Off
    );
    assert!(host.take_notices().is_empty());
}

#[test]
fn the_query_import_answers_from_the_game_and_counts_a_calls_queries() {
    // The set-up asks for the rallies and must be answered; a call asks nine times: the eighth
    // is the last answer, the ninth is the quota's code (-6).
    let nine = format!(
        "(local $i i32) (local $r i32)
         (loop $l
           (local.set $r (call $query (i32.const 1) (i32.const 1) (i32.const {ARGS_AT}) (i32.const {}) (i32.const {ANSWER_AT}) (i32.const 16384)))
           (local.set $i (i32.add (local.get $i) (i32.const 1)))
           (if (i32.eq (local.get $i) (i32.const 9))
             (then (if (i32.ne (local.get $r) (i32.const -6)) (then unreachable)))
             (else (if (i32.le_s (local.get $r) (i32.const 0)) (then unreachable))))
           (br_if $l (i32.lt_u (local.get $i) (i32.const 9))))
         {}",
        query_args().len(),
        gives(&empty_block())
    );
    let wasm = module(
        &registrations(&[(Event::RaceStarted, 3, Param::None)]),
        &empty_block(),
        &ask(1),
        &nine,
    );
    let mut host = host("q", wasm);
    // Called again: the budget starts again with each call.
    for _ in 0..3 {
        assert_eq!(
            host.call("q", &closing_call(), &mut sources),
            CallResult::Reply(Decoded::Nothing)
        );
    }
    assert!(host.take_notices().is_empty(), "{:?}", host.status("q"));
}

#[test]
fn a_query_the_game_refuses_gives_the_program_a_code_not_a_trap() {
    // A text's width is not kept while the game has not set its fonts: the code is -8; an unknown
    // topic is -7.
    let init = format!(
        "(if (i32.ne (call $query (i32.const 7) (i32.const 1) (i32.const {ARGS_AT}) (i32.const {}) (i32.const {ANSWER_AT}) (i32.const 64)) (i32.const -8)) (then unreachable))
         (if (i32.ne (call $query (i32.const 999) (i32.const 1) (i32.const {ARGS_AT}) (i32.const {}) (i32.const {ANSWER_AT}) (i32.const 64)) (i32.const -7)) (then unreachable))
         (if (i32.ne (call $query (i32.const 1) (i32.const 1) (i32.const {ARGS_AT}) (i32.const {}) (i32.const {ANSWER_AT}) (i32.const 4)) (i32.const -5)) (then unreachable))
         (if (i32.ne (call $query (i32.const 1) (i32.const 1) (i32.const 131000) (i32.const 400) (i32.const {ANSWER_AT}) (i32.const 64)) (i32.const -1)) (then unreachable))",
        query_args().len(),
        query_args().len(),
        query_args().len(),
    );
    let wasm = module(&hud_registered(), &draw_list(), &init, &gives(&draw_list()));
    let mut host = host("refused", wasm);
    assert!(matches!(
        host.call("refused", &hud_call(), &mut sources),
        CallResult::Reply(_)
    ));
}

#[test]
fn a_program_that_registers_for_another_kinds_event_is_stopped_at_its_start_naming_the_mod() {
    let wrong = registrations(&[
        (Event::HudFrame, 1, Param::Piece("a".into())),
        (Event::CourseBuild, 2, Param::None),
    ]);
    let mut host = host(
        "bad",
        module(&wrong, &empty_block(), "", &gives(&empty_block())),
    );
    assert_eq!(host.call("bad", &hud_call(), &mut sources), CallResult::Off);
    let why = stopped(&host, "bad");
    assert!(why.contains("course.build"), "{why}");
    let notices = host.take_notices();
    assert_eq!(notices.len(), 1);
    assert!(
        notices[0].contains("The bad mod") && notices[0].contains("until the mods are read again"),
        "{notices:?}"
    );
    // Off stays off, with no further notice.
    assert_eq!(host.call("bad", &hud_call(), &mut sources), CallResult::Off);
    assert!(host.take_notices().is_empty());
}

#[test]
fn the_programs_hud_handlers_are_the_manifests_pieces() {
    for (name, pieces, expect) in [
        ("extra handler", vec![], "does not list"),
        (
            "missing handler",
            vec!["damage".to_owned(), "clock".to_owned()],
            "no handler",
        ),
    ] {
        let mut s = spec(
            "p",
            module(
                &hud_registered(),
                &empty_block(),
                "",
                &gives(&empty_block()),
            ),
        );
        s.pieces = pieces;
        let mut host = InterfaceHost::new(crate::programs::runtime::standard());
        host.reload(vec![s]);
        assert_eq!(
            host.call("p", &hud_call(), &mut sources),
            CallResult::Off,
            "{name}"
        );
        let why = stopped(&host, "p");
        assert!(why.contains(expect), "{name}: {why}");
    }
}

#[test]
fn a_set_up_that_traps_or_gives_no_block_stops_the_program() {
    for (name, init, block) in [
        ("trap", "unreachable", hud_registered()),
        ("junk", "", b"not a block at all".to_vec()),
    ] {
        let mut host = host(
            name,
            module(&block, &empty_block(), init, &gives(&empty_block())),
        );
        assert_eq!(
            host.call(name, &hud_call(), &mut sources),
            CallResult::Off,
            "{name}"
        );
        assert!(stopped(&host, name).contains("start"), "{name}");
        assert_eq!(host.take_notices().len(), 1);
    }
}

/// A program that registers `first` and whose every call gives the game the list `second`
/// (kept at `SECOND_REPLY_AT`) before it answers `reply`.
fn changing_program(first: &[u8], second: &[u8], reply: &[u8]) -> Vec<u8> {
    let call = format!(
        "(if (call $set_handlers (i32.const {SECOND_REPLY_AT}) (i32.const {})) (then unreachable))
         {}",
        second.len(),
        gives(reply)
    );
    module_with(first, reply, Some(second), "", &call)
}

/// The end of a race, which may be answered with a verb as a pick is.
fn finished_call() -> EventCall<'static> {
    EventCall {
        event: Event::RaceFinished,
        param: Param::None,
        ..hud_call()
    }
}

fn pick_call(input: &[u8]) -> EventCall<'_> {
    EventCall {
        event: Event::MenuPick,
        param: Param::None,
        input,
        ..hud_call()
    }
}

#[test]
fn a_program_changes_its_handlers_in_a_call_and_is_called_by_the_new_list_from_then_on() {
    let first = registrations(&[(Event::MenuPick, 1, Param::None)]);
    let second = registrations(&[
        (Event::MenuPick, 1, Param::None),
        (Event::RaceFinished, 2, Param::None),
    ]);
    let nothing = Action::Nothing.block().unwrap();
    let mut host = host("grow", changing_program(&first, &second, &nothing));
    // Before the change the program has no handler for a race's end.
    assert_eq!(
        host.call("grow", &finished_call(), &mut sources),
        CallResult::NoHandler
    );
    assert_eq!(
        host.call("grow", &pick_call(&[]), &mut sources),
        CallResult::Reply(Decoded::Action(Action::Nothing))
    );
    // The list given during the pick is in force when the pick has returned.
    assert!(matches!(
        host.call("grow", &finished_call(), &mut sources),
        CallResult::Reply(_)
    ));
    assert_eq!(host.status("grow"), Some(Status::Running));

    // A handler taken away is not called again.
    let only_started = registrations(&[(Event::RaceFinished, 2, Param::None)]);
    let both = registrations(&[
        (Event::MenuPick, 1, Param::None),
        (Event::RaceFinished, 2, Param::None),
    ]);
    let mut shrinking = self::host("shrink", changing_program(&both, &only_started, &nothing));
    assert!(matches!(
        shrinking.call("shrink", &pick_call(&[]), &mut sources),
        CallResult::Reply(_)
    ));
    assert_eq!(
        shrinking.call("shrink", &pick_call(&[]), &mut sources),
        CallResult::NoHandler
    );
}

#[test]
fn a_changed_list_the_game_does_not_take_stops_the_program_with_the_starts_words() {
    let first = registrations(&[(Event::MenuPick, 1, Param::None)]);
    let nothing = Action::Nothing.block().unwrap();
    for (name, second, expect) in [
        (
            "one number twice",
            registrations(&[
                (Event::MenuPick, 1, Param::None),
                (Event::RaceStarted, 1, Param::None),
            ]),
            "registers handler 1 twice",
        ),
        (
            "a parameter that does not fit",
            registrations(&[(Event::MenuEntries, 1, Param::None)]),
            "wants the place its entries go to",
        ),
        (
            "a piece the manifest does not list",
            registrations(&[(Event::HudFrame, 1, Param::Piece("clock".into()))]),
            "which the mod's manifest does not list",
        ),
        ("no block at all", vec![1, 2, 3], "it registered what"),
    ] {
        let mut host = host("bad", changing_program(&first, &second, &nothing));
        assert_eq!(
            host.call("bad", &pick_call(&[]), &mut sources),
            CallResult::Off,
            "{name}"
        );
        let why = stopped(&host, "bad");
        assert!(
            why.starts_with("it registered what the game does not take")
                || why.contains("manifest"),
            "{name}: {why}"
        );
        assert!(why.contains(expect), "{name}: {why}");
        assert_eq!(host.take_notices().len(), 1, "{name}");
    }
}

#[test]
fn a_hud_piece_of_the_manifest_may_change_hands_but_not_be_left_without_a_handler() {
    let first = registrations(&[
        (Event::HudFrame, 7, Param::Piece("damage".into())),
        (Event::MenuPick, 1, Param::None),
    ]);
    let nothing = Action::Nothing.block().unwrap();
    // Another handler number for the same piece is a good list.
    let moved = registrations(&[
        (Event::HudFrame, 8, Param::Piece("damage".into())),
        (Event::MenuPick, 1, Param::None),
    ]);
    let mut host = host("moved", changing_program(&first, &moved, &nothing));
    assert!(matches!(
        host.call("moved", &pick_call(&[]), &mut sources),
        CallResult::Reply(_)
    ));
    assert_eq!(host.status("moved"), Some(Status::Running));
    // The piece dropped: the manifest still lists it.
    let dropped = registrations(&[(Event::MenuPick, 1, Param::None)]);
    let mut left = self::host("dropped", changing_program(&first, &dropped, &nothing));
    assert_eq!(
        left.call("dropped", &pick_call(&[]), &mut sources),
        CallResult::Off
    );
    let why = stopped(&left, "dropped");
    assert!(
        why.contains("which the program has no handler for"),
        "{why}"
    );
}

#[test]
fn a_hud_handler_that_gives_up_on_a_frame_is_forgiven_as_a_frame_over_its_allowance_is() {
    // The handler answers the status of a failure, as a handler that returns its error does.
    let wasm = module(&hud_registered(), &draw_list(), "", "(i32.const -1)");
    let mut host = host("gives_up", wasm);
    for _ in 0..2 {
        assert_eq!(
            host.call("gives_up", &hud_call(), &mut sources),
            CallResult::Skipped
        );
        assert_eq!(host.status("gives_up"), Some(Status::Running));
    }
    // The third switches the piece off; the program runs on.
    assert_eq!(
        host.call("gives_up", &hud_call(), &mut sources),
        CallResult::Off
    );
    assert_eq!(host.status("gives_up"), Some(Status::Running));
    let off = host.pieces_off("gives_up");
    assert!(
        off.len() == 1
            && off[0].contains("HUD piece `damage` off: it failed 3 of its last 120 calls"),
        "{off:?}"
    );
    assert!(host.piece_is_off("gives_up", "damage"));
    assert_eq!(host.piece_inputs("gives_up", "damage", &mut sources), None);
    assert_eq!(
        host.call("gives_up", &hud_call(), &mut sources),
        CallResult::Off
    );
    let notices = host.take_notices();
    assert!(
        notices.len() == 1 && notices[0].contains("HUD piece `damage` was switched off"),
        "{notices:?}"
    );
    // Any other event's handler that gives up stops the program at once.
    let wasm = module(
        &registrations(&[(Event::MenuPick, 1, Param::None)]),
        &empty_block(),
        "",
        "(i32.const -1)",
    );
    let mut failing = self::host("pick_fails", wasm);
    assert_eq!(
        failing.call("pick_fails", &pick_call(&[]), &mut sources),
        CallResult::Off
    );
}

/// A program with the HUD piece `damage` (handler 7) whose call is `hud`, and a `race.started`
/// handler (3) that answers nothing.
fn hud_and_race_module(hud: &str) -> Vec<u8> {
    let regs = registrations(&[
        (Event::HudFrame, 7, Param::Piece("damage".into())),
        (Event::RaceStarted, 3, Param::None),
    ]);
    module(
        &regs,
        &empty_block(),
        "",
        &format!(
            "(if (i32.eq (local.get $handler) (i32.const 7)) (then {hud}))
             {}",
            gives(&empty_block())
        ),
    )
}

#[test]
fn a_trap_switches_a_hud_piece_off_at_once_and_the_rest_of_the_program_goes_on() {
    let mut host = host("trap", hud_and_race_module("unreachable"));
    assert_eq!(
        host.call("trap", &hud_call(), &mut sources),
        CallResult::Off
    );
    // The instance is made again (its memory cannot be trusted); the piece stays off.
    assert_eq!(host.status("trap"), Some(Status::Waiting));
    assert_eq!(
        host.call("trap", &closing_call(), &mut sources),
        CallResult::Reply(Decoded::Nothing)
    );
    assert_eq!(host.status("trap"), Some(Status::Running));
    assert_eq!(
        host.call("trap", &hud_call(), &mut sources),
        CallResult::Off
    );
    let off = host.pieces_off("trap");
    assert!(off[0].contains("it stopped"), "{off:?}");
    // One notice, the piece's: no word of a restart.
    let notices = host.take_notices();
    assert!(
        notices.len() == 1 && notices[0].contains("the rest of the mod goes on"),
        "{notices:?}"
    );
    // Reading the mods again, as the notice says, has the piece called once more: it traps again.
    host.retry_stopped();
    assert!(host.pieces_off("trap").is_empty());
    assert_eq!(
        host.call("trap", &hud_call(), &mut sources),
        CallResult::Off
    );
    assert_eq!(host.pieces_off("trap").len(), 1);
    assert_eq!(host.take_notices().len(), 1);
}

#[test]
fn a_hud_frame_that_never_ends_is_skipped_then_its_piece_is_switched_off_and_the_program_goes_on() {
    let mut host = host("slow", hud_and_race_module("(loop $l (br $l))"));
    host.set_hud_time_floor(HUD_TEST_TIME);
    // The first call runs the reserve dry and is skipped; the program is made again with the
    // reserve after a restart, which the second call runs dry too: the piece is off.
    assert_eq!(
        host.call("slow", &hud_call(), &mut sources),
        CallResult::Skipped
    );
    // Waiting: the instance of an abandoned call is thrown away and made again at the next call.
    assert_eq!(host.status("slow"), Some(Status::Waiting));
    // Its time is left out of the average of the mod's HUD time.
    assert!(host.hud_call_uncounted("slow"));
    assert_eq!(
        host.call("slow", &hud_call(), &mut sources),
        CallResult::Off
    );
    let off = host.pieces_off("slow");
    assert!(off[0].contains("dry 2 times"), "{off:?}");
    assert_eq!(
        host.call("slow", &closing_call(), &mut sources),
        CallResult::Reply(Decoded::Nothing)
    );
    assert_eq!(host.status("slow"), Some(Status::Running));
    // The restart after the first abandoned call (told once) and the piece switched off.
    let notices = host.take_notices();
    assert_eq!(notices.len(), 2, "{notices:?}");
    assert!(notices[0].contains("restarted"), "{notices:?}");
    assert!(notices[1].contains("switched off"), "{notices:?}");
}

#[test]
fn a_call_abandoned_mid_function_gets_a_fresh_instance_and_the_player_is_told_once() {
    // The program marks its memory and runs on forever in a call that finds no mark; a call that
    // finds the mark answers. An instance used again after an abandoned call would answer.
    let reply = draw_list();
    let answer = format!(
        "(i32.store (local.get $out) (i32.const {REPLY_AT}))
         (i32.store offset=4 (local.get $out) (i32.const {}))",
        reply.len()
    );
    let wasm = module(
        &hud_registered(),
        &reply,
        "",
        &format!(
            "(if (i32.load (i32.const 60000)) (then {answer} (return (i32.const 0))))
             (i32.store (i32.const 60000) (i32.const 1))
             (loop $l (br $l))
             (i32.const 0)"
        ),
    );
    let mut host = host("fresh", wasm);
    host.set_hud_time_floor(HUD_TEST_TIME);
    assert_eq!(
        host.call("fresh", &hud_call(), &mut sources),
        CallResult::Skipped
    );
    assert_eq!(host.status("fresh"), Some(Status::Waiting));
    // The fresh instance finds no mark and runs away again (an instance used again would answer):
    // the reserve runs dry a second time and the piece is switched off.
    assert_eq!(
        host.call("fresh", &hud_call(), &mut sources),
        CallResult::Off
    );
    let notices = host.take_notices();
    assert_eq!(notices.len(), 2, "{notices:?}");
    assert!(notices[0].contains("restarted") && notices[0].contains("lost what it held"));
}

#[test]
fn a_piece_switched_off_stays_off_through_the_restarts_of_its_program() {
    let mut host = host("slow", hud_and_race_module("(loop $l (br $l))"));
    host.set_hud_time_floor(HUD_TEST_TIME);
    assert_eq!(
        host.call("slow", &hud_call(), &mut sources),
        CallResult::Skipped
    );
    assert_eq!(
        host.call("slow", &hud_call(), &mut sources),
        CallResult::Off
    );
    // Thrown away again after the second call: the instance to come keeps the piece off.
    assert_eq!(host.status("slow"), Some(Status::Waiting));
    assert!(host.piece_is_off("slow", "damage"));
    assert_eq!(host.piece_inputs("slow", "damage", &mut sources), None);
    assert_eq!(host.status("slow"), Some(Status::Running));
    assert!(host.piece_is_off("slow", "damage"));
    assert_eq!(
        host.call("slow", &hud_call(), &mut sources),
        CallResult::Off
    );
}

#[test]
fn an_endless_menu_call_is_stopped_at_the_first() {
    let regs = registrations(&[(Event::RaceStarted, 3, Param::None)]);
    let wasm = module(&regs, &empty_block(), "", "(loop $l (br $l)) (i32.const 0)");
    let mut host = host("menu", wasm);
    let started = Instant::now();
    assert_eq!(
        host.call("menu", &closing_call(), &mut sources),
        CallResult::Off
    );
    assert!(started.elapsed() < Duration::from_secs(20));
    assert!(stopped(&host, "menu").contains("race.started"));
}

#[test]
fn a_reply_the_checks_refuse_is_a_bad_frame_for_the_hud_and_fatal_for_the_rest() {
    // A course builder's record in a HUD reply; too big a reply; a reply for an event with none.
    let mut other_class = BlockWriter::new();
    other_class.record(0x0185, b"report").unwrap();
    let other_class = other_class.finish();
    let mut big = draw_list();
    big.extend(std::iter::repeat_n(0u8, 17 << 10));
    for (name, reply) in [("class", other_class.clone()), ("big", big)] {
        let wasm = module(&hud_registered(), &reply, "", &gives(&reply));
        let mut host = host(name, wasm);
        assert_eq!(
            host.call(name, &hud_call(), &mut sources),
            CallResult::Skipped,
            "{name}"
        );
        assert_eq!(host.status(name), Some(Status::Running));
    }
    let regs = registrations(&[(Event::RaceStarted, 3, Param::None)]);
    let wasm = module(&regs, &other_class, "", &gives(&other_class));
    let mut host = host("closing", wasm);
    assert_eq!(
        host.call("closing", &closing_call(), &mut sources),
        CallResult::Off
    );
    assert!(stopped(&host, "closing").contains("takes no reply"));
}

#[test]
fn the_module_that_is_not_the_accepted_one_is_refused_and_a_changed_one_is_made_again() {
    let first = module(&hud_registered(), &draw_list(), "", &gives(&draw_list()));
    // A second build draws nothing at all (an empty list).
    let empty_list = {
        let mut block = BlockWriter::new();
        write_draw_list(&[], &mut block).unwrap();
        block.finish()
    };
    let second = module(&hud_registered(), &empty_list, "", &gives(&empty_list));
    let mut host = host("dev", first.clone());
    let CallResult::Reply(Decoded::Draw(a)) = host.call("dev", &hud_call(), &mut sources) else {
        panic!()
    };
    assert_eq!(a.commands.len(), 1);

    // Reading again with the same module keeps the instance; a changed one is made at the next call.
    host.reload(vec![spec("dev", first.clone())]);
    assert_eq!(host.status("dev"), Some(Status::Running));
    // Another world (the mods in force changed): the instance is made again though the module is the same.
    let mut moved = spec("dev", first.clone());
    moved.world = 1;
    host.reload(vec![moved]);
    assert_eq!(host.status("dev"), Some(Status::Waiting));
    assert!(matches!(
        host.call("dev", &hud_call(), &mut sources),
        CallResult::Reply(_)
    ));
    host.reload(vec![spec("dev", second.clone())]);
    assert_eq!(host.status("dev"), Some(Status::Waiting));
    let CallResult::Reply(Decoded::Draw(b)) = host.call("dev", &hud_call(), &mut sources) else {
        panic!()
    };
    assert!(b.commands.is_empty());

    // A broken build: its error is a notice and the programs stay off, no fallback to the old one.
    let broken = b"\0asm\x01\0\0\0junk".to_vec();
    host.reload(vec![spec("dev", broken)]);
    assert_eq!(host.call("dev", &hud_call(), &mut sources), CallResult::Off);
    assert!(stopped(&host, "dev").contains("module"));
    assert_eq!(host.take_notices().len(), 1);
    // Reading the mods again gives a stopped program another try.
    host.reload(vec![spec("dev", first.clone())]);
    assert_eq!(host.status("dev"), Some(Status::Waiting));
    assert!(matches!(
        host.call("dev", &hud_call(), &mut sources),
        CallResult::Reply(_)
    ));

    // The player's reading the mods again, with nothing changed, is a retry too.
    host.reload(vec![spec("dev", b"broken again".to_vec())]);
    assert_eq!(host.call("dev", &hud_call(), &mut sources), CallResult::Off);
    host.retry_stopped();
    assert_eq!(host.status("dev"), Some(Status::Waiting));
    host.reload(vec![spec("dev", first.clone())]);

    // A file that is not the one the mod was accepted with is refused.
    let mut liar = spec("dev", first);
    liar.hash = Digest::of(&second);
    host.reload(vec![liar]);
    assert_eq!(host.call("dev", &hud_call(), &mut sources), CallResult::Off);
    assert!(stopped(&host, "dev").contains("accepted with"));
}

#[test]
fn a_watched_file_that_changes_drops_the_instance_and_a_failed_build_stops_it() {
    let dir = crate::test_support::scratch_dir("rc2k_watch", "file");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("ui.wasm");
    let first = module(&hud_registered(), &draw_list(), "", &gives(&draw_list()));
    std::fs::write(&file, &first).unwrap();
    let mut s = spec("w", first.clone());
    s.watch = Some(file.clone());
    let mut host = InterfaceHost::new(crate::programs::runtime::standard());
    host.reload(vec![s]);
    assert!(matches!(
        host.call("w", &hud_call(), &mut sources),
        CallResult::Reply(_)
    ));
    let mut now = Instant::now();
    assert!(host.poll_files(now).is_empty());
    // The file is replaced by another build (the size differs): found at the next look.
    let second = module(
        &hud_registered(),
        &draw_list(),
        "(nop)",
        &gives(&draw_list()),
    );
    std::fs::write(&file, &second).unwrap();
    assert!(host.poll_files(now).is_empty(), "looked at once a second");
    now += Duration::from_secs(2);
    assert_eq!(host.poll_files(now), ["w"]);
    assert_eq!(host.status("w"), Some(Status::Waiting));
    assert!(matches!(
        host.call("w", &hud_call(), &mut sources),
        CallResult::Reply(_)
    ));
    // A build that does not load: its notice, programs off.
    std::fs::write(&file, b"half a build").unwrap();
    now += Duration::from_secs(2);
    assert_eq!(host.poll_files(now), ["w"]);
    assert_eq!(host.call("w", &hud_call(), &mut sources), CallResult::Off);
    assert_eq!(host.take_notices().len(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The draw list of `n` rectangles.
fn rects(n: usize) -> Vec<u8> {
    let commands: Vec<DrawCmd> = (0..n)
        .map(|k| DrawCmd::Rect {
            rect: RectF {
                x: (k % 20) as f32 * 8.0,
                y: (k / 20) as f32 * 8.0,
                w: 6.0,
                h: 6.0,
            },
            color: [200, 40, 40, 255],
        })
        .collect();
    let mut block = BlockWriter::new();
    write_draw_list(&commands, &mut block).unwrap();
    block.finish()
}

/// The cost of a HUD frame's call of a program that does nothing, per size of its list, with a
/// guest that also spends `spin` loop turns first (the call's allowance ends somewhere
/// between 20 000 and 40 000 turns): the numbers of the table in the wiki's "Mod programs" page. Run with
/// `cargo test --release -p rc2k_decomp --lib -- --ignored --nocapture measure_hud_call`.
#[test]
#[ignore = "a measurement, not a check"]
fn measure_hud_call_costs() {
    use rc2k_core::programs::hud::geometry::shapes_of;
    use rc2k_core::programs::hud::view::{Style, ViewBox};
    println!("rects  spin    call us   shapes us");
    for (count, spin) in [
        (1, 0),
        (40, 0),
        (120, 0),
        (40, 20_000),
        (40, 30_000),
        (40, 40_000),
    ] {
        let reply = rects(count);
        let call = format!(
            "(local $i i32) (local.set $i (i32.const {spin}))
             (block (loop (br_if 1 (i32.eqz (local.get $i)))
               (local.set $i (i32.sub (local.get $i) (i32.const 1))) (br 0)))
             {}",
            gives(&reply)
        );
        let mut host = host("m", module(&hud_registered(), &reply, "(nop)", &call));
        // The first call makes the instance; one over the allowance is refused.
        if !matches!(
            host.call("m", &hud_call(), &mut sources),
            CallResult::Reply(_)
        ) {
            println!("{count:5}  {spin:6}  over the allowance of a frame");
            continue;
        }
        let turns = 2000;
        let began = Instant::now();
        let mut last = None;
        for _ in 0..turns {
            last = Some(host.call("m", &hud_call(), &mut sources));
        }
        let call_us = began.elapsed().as_secs_f64() * 1e6 / f64::from(turns);
        let Some(CallResult::Reply(Decoded::Draw(list))) = last else {
            panic!("no list");
        };
        let view = ViewBox::new(
            [0, 0, 1920, 1080],
            [0, 0, 1920, 1080],
            rc2k_core::hud::anchor::BoxRatio::Full,
        )
        .unwrap();
        let began = Instant::now();
        for _ in 0..turns {
            std::hint::black_box(shapes_of(&list.commands, &view, &Style::PLAIN));
        }
        let shapes_us = began.elapsed().as_secs_f64() * 1e6 / f64::from(turns);
        println!("{count:5}  {spin:6}  {call_us:8.1}  {shapes_us:9.1}");
    }
}

/// The folder of a stub HUD mod, for looking at what the game draws from a program: one piece for
/// each player with a mark at the nine anchors, one over the whole screen with a bar, an arc, a
/// line, a clip and an added-up rectangle. Written where `A3_STUB_MOD` says; run with
/// `A3_STUB_MOD=/some/folder cargo test --release -p rc2k_decomp --lib -- --ignored write_stub_hud_mod`.
#[test]
#[ignore = "writes a mod for a look at the screen, not a check"]
fn write_stub_hud_mod() {
    use rc2k_program::draw::{Anchor, Blend, HAnchor, Point, VAnchor, Valid};
    let Some(folder) = std::env::var_os("A3_STUB_MOD") else {
        panic!("A3_STUB_MOD names the folder to write the mod in");
    };
    let rect = |x: f32, y: f32, w: f32, h: f32, color: [u8; 4]| DrawCmd::Rect {
        rect: RectF { x, y, w, h },
        color,
    };
    let mut marks = Vec::new();
    let colours = [
        [255, 0, 0, 255],
        [0, 255, 0, 255],
        [0, 0, 255, 255],
        [255, 255, 0, 255],
        [255, 255, 255, 255],
        [0, 255, 255, 255],
        [255, 0, 255, 255],
        [255, 128, 0, 255],
        [128, 128, 128, 255],
    ];
    for (n, (h, v)) in [HAnchor::Left, HAnchor::Centre, HAnchor::Right]
        .into_iter()
        .flat_map(|h| {
            [VAnchor::Top, VAnchor::Middle, VAnchor::Bottom]
                .into_iter()
                .map(move |v| (h, v))
        })
        .enumerate()
    {
        // The mark lies inside the view whichever side its anchor is on.
        let x = match h {
            HAnchor::Left => 4.0,
            HAnchor::Centre => -15.0,
            HAnchor::Right => -34.0,
        };
        let y = match v {
            VAnchor::Top => 4.0,
            VAnchor::Middle => -15.0,
            VAnchor::Bottom => -34.0,
        };
        marks.push(DrawCmd::Anchor(Anchor { h, v }));
        marks.push(rect(x, y, 30.0, 30.0, colours[n]));
    }
    marks.push(DrawCmd::Meta {
        valid: Valid::Static,
        rate_divisor: 1,
    });
    let bar = vec![
        DrawCmd::Anchor(Anchor {
            h: HAnchor::Centre,
            v: VAnchor::Bottom,
        }),
        rect(-100.0, -60.0, 200.0, 16.0, [0, 200, 0, 160]),
        DrawCmd::Arc {
            centre: Point { x: 0.0, y: -110.0 },
            r0: 30.0,
            r1: 50.0,
            a0: 0.0,
            a1: core::f32::consts::PI,
            color: [40, 80, 255, 220],
        },
        DrawCmd::Line {
            from: Point {
                x: -120.0,
                y: -150.0,
            },
            to: Point {
                x: 120.0,
                y: -190.0,
            },
            width: 6.0,
            color: [255, 255, 255, 255],
        },
        DrawCmd::Poly {
            points: vec![
                Point { x: 130.0, y: -80.0 },
                Point { x: 170.0, y: -80.0 },
                Point {
                    x: 150.0,
                    y: -120.0,
                },
            ],
            color: [255, 200, 0, 255],
        },
        DrawCmd::Clip(RectF {
            x: -200.0,
            y: -40.0,
            w: 100.0,
            h: 30.0,
        }),
        rect(-260.0, -60.0, 300.0, 100.0, [255, 0, 0, 200]),
        DrawCmd::EndClip,
        DrawCmd::Blend(Blend::Add),
        rect(100.0, -40.0, 90.0, 30.0, [80, 80, 80, 255]),
        DrawCmd::Meta {
            valid: Valid::Every,
            rate_divisor: 1,
        },
    ];
    let block = |commands: &[DrawCmd]| {
        let mut block = BlockWriter::new();
        write_draw_list(commands, &mut block).unwrap();
        block.finish()
    };
    let (marks, bar) = (block(&marks), block(&bar));
    assert!(marks.len() < SECOND_REPLY_AT - REPLY_AT && bar.len() < 8000);
    let init = registrations(&[
        (Event::HudFrame, 1, Param::Piece("corners".into())),
        (Event::HudFrame, 2, Param::Piece("bar".into())),
    ]);
    let call = format!(
        "(if (result i32) (i32.eq (local.get $handler) (i32.const 1)) (then {}) (else {}))",
        gives(&marks),
        gives_at(SECOND_REPLY_AT, &bar)
    );
    let wasm = module_with(&init, &marks, Some(&bar), "(nop)", &call);
    let folder = std::path::PathBuf::from(folder);
    std::fs::create_dir_all(folder.join("programs")).unwrap();
    std::fs::write(folder.join("programs/ui.wasm"), wasm).unwrap();
    std::fs::write(
        folder.join("mod.toml"),
        "id = \"stubhud\"\nname = \"Stub HUD\"\nversion = \"1.0.0\"\nauthor = \"test\"\n\
         [[programs]]\nfile = \"programs/ui.wasm\"\napi = 1\nkind = \"interface\"\n\
         [[hud_pieces]]\nid = \"corners\"\nname = \"Corners\"\nper_player = true\n\
         [[hud_pieces]]\nid = \"bar\"\nname = \"Bar\"\n",
    )
    .unwrap();
}

fn menu_call(event: Event, param: Param, input: &[u8]) -> EventCall<'_> {
    EventCall {
        event,
        param,
        input,
        context: ReplyContext {
            draw: DrawContext {
                fonts: 1,
                inputs: rc2k_program::hud::HudInputs::ALL,
            },
        },
    }
}

/// A program that answers `menu.entries` (handler 1) with `entries` and `menu.pick` (handler 2)
/// with `action`.
fn menu_program(entries: &EntriesOut, action: &Action) -> InterfaceHost {
    let (entries, action) = (entries.block().unwrap(), action.block().unwrap());
    let init = registrations(&[
        (Event::MenuEntries, 1, Param::Place(Place::ModsPages)),
        (Event::MenuPick, 2, Param::None),
    ]);
    let call = format!(
        "(if (result i32) (i32.eq (local.get $handler) (i32.const 1)) (then {}) (else {}))",
        gives(&entries),
        gives_at(SECOND_REPLY_AT, &action)
    );
    host(
        "menu",
        module_with(&init, &entries, Some(&action), "(nop)", &call),
    )
}

fn one_entry(key: &str) -> EntriesOut {
    EntriesOut {
        add: vec![Entry {
            key: key.into(),
            label: "Say hello".into(),
            order: Order::Last,
            enabled: true,
            visibility: Visibility::Shown,
            object: None,
            saved: None,
        }],
    }
}

#[test]
fn a_menu_program_is_told_the_place_and_answers_entries_and_a_pick_with_a_verb() {
    let action = Action::ShowMessage {
        text: "Hello".into(),
        kind: MessageKind::Info,
    };
    let mut host = menu_program(&one_entry("hello"), &action);
    let input = EntriesIn {
        place: Place::ModsPages,
        base: Vec::new(),
        drive_documents: Vec::new(),
    }
    .block()
    .unwrap();
    let call = menu_call(Event::MenuEntries, Param::Place(Place::ModsPages), &input);
    assert_eq!(
        host.call("menu", &call, &mut sources),
        CallResult::Reply(Decoded::Entries(one_entry("hello")))
    );
    // The place it did not register for is not called.
    let other = menu_call(Event::MenuEntries, Param::Place(Place::RallyModes), &input);
    assert_eq!(
        host.call("menu", &other, &mut sources),
        CallResult::NoHandler
    );
    let pick = PickIn {
        pick: Pick {
            place: Place::ModsPages,
            key: "hello".into(),
            page: 0,
        },
    }
    .block()
    .unwrap();
    assert_eq!(
        host.call(
            "menu",
            &menu_call(Event::MenuPick, Param::None, &pick),
            &mut sources
        ),
        CallResult::Reply(Decoded::Action(action))
    );
    assert!(host.take_notices().is_empty());
}

#[test]
fn a_handler_that_answers_no_bytes_has_answered_an_empty_block() {
    let init = registrations(&[(Event::MenuEntries, 1, Param::Place(Place::ModsPages))]);
    // The answer a Rust handler's `Ok(Vec::new())` is: no pointer, no length.
    let mut host = host(
        "quiet",
        module(&init, &empty_block(), "(nop)", &gives_at(0, &[])),
    );
    let input = EntriesIn {
        place: Place::ModsPages,
        base: Vec::new(),
        drive_documents: Vec::new(),
    }
    .block()
    .unwrap();
    let call = menu_call(Event::MenuEntries, Param::Place(Place::ModsPages), &input);
    assert_eq!(
        host.call("quiet", &call, &mut sources),
        CallResult::Reply(Decoded::Entries(EntriesOut::default()))
    );
    assert!(host.take_notices().is_empty());
}

#[test]
fn a_registration_whose_parameter_does_not_fit_its_event_stops_the_program_at_its_start() {
    // `menu.entries` with no place: the handler could never be called.
    let init = registrations(&[(Event::MenuEntries, 1, Param::None)]);
    let mut host = host(
        "noplace",
        module(&init, &empty_block(), "(nop)", &gives(&empty_block())),
    );
    let call = menu_call(Event::MenuEntries, Param::Place(Place::ModsPages), &[]);
    assert_eq!(host.call("noplace", &call, &mut sources), CallResult::Off);
    let why = stopped(&host, "noplace");
    assert!(
        why.contains(
            "registers menu.entries with no parameter, but it wants the place its entries go to \
             (Param::Place)"
        ),
        "{why}"
    );
}

/// A program that answers `page.build` (handler 1) with `page` and `page.event` (handler 2) with
/// `action`.
fn page_program(page: &rc2k_program::page::Page, action: &Action) -> InterfaceHost {
    let mut block = BlockWriter::new();
    page.write(&mut block).unwrap();
    let (page, action) = (block.finish(), action.block().unwrap());
    let init = registrations(&[
        (Event::PageBuild, 1, Param::None),
        (Event::PageEvent, 2, Param::None),
    ]);
    let call = format!(
        "(if (result i32) (i32.eq (local.get $handler) (i32.const 1)) (then {}) (else {}))",
        gives(&page),
        gives_at(SECOND_REPLY_AT, &action)
    );
    host(
        "pages",
        module_with(&init, &page, Some(&action), "(nop)", &call),
    )
}

#[test]
fn a_page_program_builds_a_page_and_answers_a_change_on_it_with_a_verb() {
    use rc2k_program::page::{PageBuildIn, PageEventIn, PageValue, Widget};
    let page = rc2k_program::page::Page {
        title: "Page".into(),
        widgets: vec![
            Widget::Fact {
                label: "Total".into(),
                value: "4000".into(),
            },
            Widget::Button {
                token: 7,
                label: "Events".into(),
            },
        ],
    };
    let mut host = page_program(&page, &Action::OpenPage(3));
    let build = PageBuildIn { page: 1 }.block().unwrap();
    assert_eq!(
        host.call(
            "pages",
            &menu_call(Event::PageBuild, Param::None, &build),
            &mut sources
        ),
        CallResult::Reply(Decoded::Page(page))
    );
    let change = PageEventIn {
        page: 1,
        token: 7,
        value: PageValue::None,
    }
    .block()
    .unwrap();
    assert_eq!(
        host.call(
            "pages",
            &menu_call(Event::PageEvent, Param::None, &change),
            &mut sources
        ),
        CallResult::Reply(Decoded::Action(Action::OpenPage(3)))
    );
    assert!(host.take_notices().is_empty());
}

/// The verbs that change what the player owns (options, keys, saves and replays).
fn owned_verbs() -> Vec<Action> {
    vec![
        Action::SetGameOption {
            name: "general_volume".into(),
            value: 12,
        },
        Action::CaptureKey {
            action: "accelerate".into(),
        },
        Action::LoadSlot { slot: 2 },
        Action::SaveSlot {
            kind: rc2k_program::action::SlotKind::Replay,
            slot: 1,
            name: "Run".into(),
        },
        Action::PlayReplay { slot: 3 },
    ]
}

#[test]
fn a_page_event_may_ask_for_the_players_own_options_keys_and_saves_and_nothing_else_may() {
    use rc2k_program::page::{PageEventIn, PageValue, Widget};
    let page = rc2k_program::page::Page {
        title: "Page".into(),
        widgets: vec![Widget::Button {
            token: 7,
            label: "Go".into(),
        }],
    };
    let change = PageEventIn {
        page: 1,
        token: 7,
        value: PageValue::None,
    }
    .block()
    .unwrap();
    for verb in owned_verbs() {
        // From a widget of a page it is the player's act and is given to the game.
        let mut host = page_program(&page, &verb);
        assert_eq!(
            host.call(
                "pages",
                &menu_call(Event::PageEvent, Param::None, &change),
                &mut sources
            ),
            CallResult::Reply(Decoded::Action(verb.clone()))
        );
        // From the pick of a menu entry the program is stopped for asking.
        let mut host = menu_program(&one_entry("x"), &verb);
        let pick = menu_call(Event::MenuPick, Param::None, &[]);
        assert_eq!(host.call("menu", &pick, &mut sources), CallResult::Off);
        assert!(stopped(&host, "menu").contains("may not"), "{verb:?}");
    }
}

#[test]
fn a_page_the_checks_refuse_stops_the_program() {
    // Two widgets with one token.
    let page = rc2k_program::page::Page {
        title: "Page".into(),
        widgets: vec![
            rc2k_program::page::Widget::Button {
                token: 1,
                label: "A".into(),
            },
            rc2k_program::page::Widget::Toggle {
                token: 1,
                label: "B".into(),
                on: false,
            },
        ],
    };
    let mut host = page_program(&page, &Action::Nothing);
    let build = rc2k_program::page::PageBuildIn { page: 1 }.block().unwrap();
    assert_eq!(
        host.call(
            "pages",
            &menu_call(Event::PageBuild, Param::None, &build),
            &mut sources
        ),
        CallResult::Off
    );
    assert!(stopped(&host, "pages").contains("page.build"));
}

#[test]
fn a_menu_answer_the_checks_refuse_stops_the_program_with_a_notice() {
    // The same entry key twice.
    let mut twice = one_entry("x");
    twice.add.push(twice.add[0].clone());
    let mut host = menu_program(&twice, &Action::Nothing);
    let call = menu_call(Event::MenuEntries, Param::Place(Place::ModsPages), &[]);
    assert_eq!(host.call("menu", &call, &mut sources), CallResult::Off);
    assert!(stopped(&host, "menu").contains("menu.entries"));
    assert_eq!(host.take_notices().len(), 1);
    // A pick answered with no verb at all, or with a race the pick may start but this is not it.
    let mut host = menu_program(&one_entry("x"), &Action::Nothing);
    let pick = menu_call(Event::MenuPick, Param::None, &[]);
    assert!(matches!(
        host.call("menu", &pick, &mut sources),
        CallResult::Reply(Decoded::Action(Action::Nothing))
    ));
    // The game refusing what it was told afterwards also stops the program.
    host.refuse("menu", "its action named a setting the mod has not");
    assert!(stopped(&host, "menu").contains("setting"));
    assert!(host.has_program("menu") && !host.has_program("other"));
}

/// A program that registers an editor mode beside a HUD piece: the game has no editor to open the
/// mode in, the program still loads with it, and the piece's allowance is its own.
mod mode_and_piece {
    use super::*;
    use rc2k_program::editor::mode::{
        HostEdits, ModeCourse, ModeSpec, OverlaySpec, OverlayValidity,
    };
    use rc2k_program::editor::overlay3::overlay_reply;
    use rc2k_program::tags::interface as tag;

    /// The handler the mode names for its editor events.
    const HANDLER: u32 = 9;

    fn mode(valid_for: OverlayValidity) -> ModeSpec {
        ModeSpec {
            id: "ovl:edit".into(),
            label: "Poles".into(),
            help: String::new(),
            course: ModeCourse::Built,
            handler: HANDLER,
            documents: vec![],
            kinds: vec![],
            tools: vec![],
            commands: vec![],
            panels: vec![],
            overlays: vec![OverlaySpec {
                id: "pole".into(),
                label: "Poles".into(),
                default_on: true,
                valid_for,
                tip: String::new(),
            }],
            host_edits: HostEdits(0),
            places: None,
        }
    }

    fn host_of(wasm: Vec<u8>) -> InterfaceHost {
        let mut host = host("ovl", wasm);
        host.set_hud_time_floor(HUD_TEST_TIME);
        host
    }

    #[test]
    fn a_program_that_registers_an_editor_mode_loads_and_keeps_it() {
        let m = mode(OverlayValidity::Every);
        let mut host = host_of(mode_and_piece(&m, 10, 0));
        assert_eq!(host.editor_modes("ovl", &mut sources), vec![m.clone()]);
        assert_eq!(host.running_editor_modes("ovl"), Some(vec![m]));
        assert_eq!(host.status("ovl"), Some(Status::Running));
        assert!(host.editor_modes("nobody", &mut sources).is_empty());
    }

    /// The sample `markers`, built against the published API with an editor mode of its own.
    #[test]
    fn a_built_program_with_an_editor_mode_loads() {
        let wasm = super::super::tests::built_program("markers");
        let mut host = host("markers", wasm);
        let modes = host.editor_modes("markers", &mut sources);
        assert!(!modes.is_empty());
        for mode in &modes {
            assert!(mode.id.starts_with("markers:"), "{}", mode.id);
        }
        assert_eq!(host.status("markers"), Some(Status::Running));
    }

    /// The HUD piece `damage`'s handler.
    const HUD_HANDLER: u32 = 7;

    /// A program with the editor mode `mode` and the HUD piece `damage`: the mode's handler
    /// draws nothing; the piece's turns `burn` times round a loop (and `once` times more on the
    /// first call of an instance, its once-only work), runs on forever when its input is not
    /// empty, and draws a rectangle.
    fn mode_and_piece(mode: &ModeSpec, burn: u32, once: u32) -> Vec<u8> {
        let mut block = BlockWriter::new();
        InitOut::new()
            .on(Event::HudFrame, HUD_HANDLER, Param::Piece("damage".into()))
            .write(&mut block)
            .unwrap();
        let mut out = Out::new(1);
        mode.write(&mut out);
        block.record_out(tag::OUT_EDITOR_MODE, out).unwrap();
        let init = block.finish();
        let draw = draw_list();
        let turns = |n: &str| {
            format!(
                "(local.set $i {n})
                 (block $done (loop $b
                   (br_if $done (i32.eqz (local.get $i)))
                   (local.set $i (i32.sub (local.get $i) (i32.const 1)))
                   (br $b)))"
            )
        };
        let body = format!(
            "(local $i i32)
             (if (i32.eq (local.get $handler) (i32.const {HUD_HANDLER})) (then
               (if (local.get $len) (then (loop $forever (br $forever))))
               (if (i32.eqz (i32.load (i32.const 60000))) (then
                 (i32.store (i32.const 60000) (i32.const 1))
                 {}))
               {}
               (return {})))
             {}",
            turns(&format!("(i32.const {once})")),
            turns(&format!("(i32.const {burn})")),
            gives_at(SECOND_REPLY_AT, &draw),
            gives(&overlay_reply(&[]).unwrap()),
        );
        module_with(&init, &overlay_reply(&[]).unwrap(), Some(&draw), "", &body)
    }

    fn hud(host: &mut InterfaceHost) -> CallResult {
        host.call("ovl", &hud_call(), &mut sources)
    }

    /// A HUD call whose input is not empty: the piece's handler runs on forever.
    fn runaway(host: &mut InterfaceHost) -> CallResult {
        let call = EventCall {
            input: b"x",
            ..hud_call()
        };
        host.call("ovl", &call, &mut sources)
    }

    /// The loop turns that make a call of the piece run `fuel` instructions, as measured.
    fn turns_for(fuel: u64) -> u32 {
        let m = mode(OverlayValidity::Every);
        let measure = |turns: u32| {
            let mut host = host_of(mode_and_piece(&m, turns, 0));
            // The first call of an instance does its once-only work (none here) and marks it.
            assert!(matches!(hud(&mut host), CallResult::Reply(_)));
            assert!(matches!(hud(&mut host), CallResult::Reply(_)));
            host.last_hud_fuel("ovl").unwrap()
        };
        let (a, b) = (1000, 11_000);
        let (fa, fb) = (measure(a), measure(b));
        // A turn may cost a fraction of an instruction in the game's units (the compiled engine's
        // are turned into them at a rate): the line through the two is kept as a fraction.
        let span = u64::from(b - a);
        let base = fa - (fb - fa) * u64::from(a) / span;
        u32::try_from(((fuel - base) * span).div_ceil(fb - fa)).unwrap()
    }

    #[test]
    fn a_piece_steadily_a_little_over_is_warned_then_switched_off_and_the_program_runs_on() {
        use rc2k_program::limits::{HUD_FUEL_PER_CALL, HUD_FUEL_RESERVE};
        let m = mode(OverlayValidity::Every);
        // About a tenth over a call's allowance, every call.
        let turns = turns_for(HUD_FUEL_PER_CALL + 40_000);
        let mut host = host_of(mode_and_piece(&m, turns, 0));
        let over = {
            assert!(matches!(hud(&mut host), CallResult::Reply(_)));
            host.last_hud_fuel("ovl").unwrap() - HUD_FUEL_PER_CALL
        };
        assert!((39_000..42_000).contains(&over), "{over}");
        let mut calls = 1u64;
        let mut warned_at = None;
        let mut skipped = 0;
        loop {
            calls += 1;
            match hud(&mut host) {
                CallResult::Reply(_) => {}
                CallResult::Skipped => skipped += 1,
                CallResult::Off => break,
                other => panic!("{other:?}"),
            }
            if warned_at.is_none() && !host.warnings().is_empty() {
                warned_at = Some(calls);
            }
            assert!(calls < 1000, "never switched off");
        }
        // Warned long before it ran dry: the reserve lasts some 200 calls of 40 000 over.
        let warned_at = warned_at.expect("warned");
        assert!(warned_at < 60, "{warned_at}");
        let warning = &host.warnings()[0];
        assert!(
            warning.contains(
                "ovl: its HUD piece `damage` is steadily over a call's allowance of 400000"
            ) && warning.contains("runs dry in about"),
            "{warning}"
        );
        // Off at the second time it ran dry: once from the full reserve, once from the restart's.
        assert_eq!(skipped, 1);
        let bound = (HUD_FUEL_RESERVE + 2_000_000) / over + 3;
        assert!(calls <= bound, "{calls} > {bound}");
        assert!(host.piece_is_off("ovl", "damage"));
        // The program is made again when it is next asked for, its mode still registered.
        assert!(!host.editor_modes("ovl", &mut sources).is_empty());
        assert_eq!(host.status("ovl"), Some(Status::Running));
        let notices = host.take_notices();
        assert!(
            notices
                .last()
                .is_some_and(|n| n.contains("HUD piece `damage` was switched off")),
            "{notices:?}"
        );
    }

    #[test]
    fn a_piece_that_spikes_once_carries_on() {
        let m = mode(OverlayValidity::Every);
        // The first call paints for five million instructions, the others take a few hundred.
        let mut host = host_of(mode_and_piece(&m, 10, turns_for(5_000_000)));
        for _ in 0..500 {
            assert!(matches!(hud(&mut host), CallResult::Reply(_)));
        }
        assert!(host.warnings().is_empty(), "{:?}", host.warnings());
        assert!(host.pieces_off("ovl").is_empty());
        assert!(host.take_notices().is_empty());
    }

    #[test]
    fn a_program_made_again_has_a_reserve_for_its_once_only_work_and_a_full_one_forgets() {
        let m = mode(OverlayValidity::Every);
        // Each instance's first call needs about 1.5 million instructions: more than a call's own
        // allowance, less than the reserve after a restart.
        let once = turns_for(1_500_000);
        let mut host = host_of(mode_and_piece(&m, 10, once));
        assert!(matches!(hud(&mut host), CallResult::Reply(_)));
        // A call that runs away runs the reserve dry: skipped, and the program made again.
        assert_eq!(runaway(&mut host), CallResult::Skipped);
        assert_eq!(host.status("ovl"), Some(Status::Waiting));
        // The fresh instance does its once-only work again, on the reserve it was given.
        assert!(matches!(hud(&mut host), CallResult::Reply(_)));
        assert!(host.last_hud_fuel("ovl").unwrap() > 1_000_000);
        // Short calls fill the reserve again, and a full reserve forgets it ran dry: the next
        // runaway is skipped as the first was, not the second time.
        for _ in 0..40 {
            assert!(matches!(hud(&mut host), CallResult::Reply(_)));
        }
        assert_eq!(runaway(&mut host), CallResult::Skipped);
        assert!(matches!(hud(&mut host), CallResult::Reply(_)));
        // But a runaway before the reserve is full again is the second: the piece is off.
        assert_eq!(runaway(&mut host), CallResult::Off);
        assert!(host.piece_is_off("ovl", "damage"));
    }
}

/// The race events and the race a program starts, against a program written in Rust
/// (`tools/programs/race_probe`) and built for the module's target.
mod race_probe {
    use super::*;
    use rc2k_core::programs::interface::reply::Decoded;
    use rc2k_core::programs::race_events::CarEnd;
    use rc2k_core::race::outcome::RaceOutcome;
    use rc2k_program::results::{ResultsIn, StartedIn};

    fn probe() -> InterfaceHost {
        host("probe", super::super::tests::built_program("race_probe"))
    }

    fn call<'a>(event: Event, input: &'a [u8]) -> EventCall<'a> {
        EventCall {
            event,
            param: Param::None,
            input,
            ..hud_call()
        }
    }

    fn message(result: CallResult) -> String {
        match result {
            CallResult::Reply(Decoded::Action(Action::ShowMessage { text, .. })) => text,
            other => panic!("not a message: {other:?}"),
        }
    }

    #[test]
    fn the_pick_starts_a_race_with_the_start_state_modifiers_and_rivals_the_game_checks() {
        let mut host = probe();
        let input = rc2k_program::menu::PickIn {
            pick: Pick {
                place: Place::ModsPages,
                key: "probe_race".into(),
                page: 0,
            },
        }
        .block()
        .unwrap();
        let result = host.call("probe", &call(Event::MenuPick, &input), &mut sources);
        let CallResult::Reply(Decoded::Action(Action::StartRace(spec))) = result else {
            panic!("no race: {result:?} {:?}", host.status("probe"));
        };
        assert_eq!(spec.token, 4242);
        // What the game's own check of the description makes of it.
        let (launch, setup) =
            rc2k_core::programs::interface::start::launch_of(&spec, &registry()).unwrap();
        assert_eq!(launch.players, 1);
        assert!(!setup.is_plain());
        assert_eq!(setup.cars[0].boosts.power, 1100);
        assert_eq!(setup.cars[0].start.len(), 5);
        assert_eq!(setup.field.unwrap().cars, [3, 7]);
    }

    #[test]
    fn the_second_pick_starts_a_stage_by_its_number_with_a_set_up_and_a_gearbox() {
        use rc2k_core::menu::launch::{Choice, Mode, Stage};
        let mut host = probe();
        let input = rc2k_program::menu::PickIn {
            pick: Pick {
                place: Place::ModsPages,
                key: "probe_stage".into(),
                page: 0,
            },
        }
        .block()
        .unwrap();
        let result = host.call("probe", &call(Event::MenuPick, &input), &mut sources);
        let CallResult::Reply(Decoded::Action(Action::StartRace(spec))) = result else {
            panic!("no race: {result:?} {:?}", host.status("probe"));
        };
        assert_eq!(spec.token, 4243);
        // The game's stage 41 is the first of its first rally; backwards is the second set, which
        // lists the game's rallies in the reverse order (the first is its sixth).
        let (launch, setup) =
            rc2k_core::programs::interface::start::launch_of(&spec, &registry()).unwrap();
        assert_eq!(launch.mode, Mode::TimeTrial);
        assert_eq!(launch.stage, Some(Stage::Place { rally: 6, stage: 1 }));
        assert_eq!(launch.stage_set, Some(Choice::Number(2)));
        // The automatic gearbox is the car choice's third.
        assert_eq!(launch.gearboxes[0], Some(Choice::Number(3)));
        // The tyre and the brake balance, and no other value.
        assert_eq!(
            setup.cars[0].setup.0,
            [None, Some(4), None, None, Some(65), None]
        );
        // A time trial's set-up is the player's to choose: the race is the game's own.
        assert!(setup.is_plain());
    }

    #[test]
    fn the_third_pick_starts_a_race_in_a_fragile_car_kept_out_of_the_records_and_in_its_replay() {
        let mut host = probe();
        let input = rc2k_program::menu::PickIn {
            pick: Pick {
                place: Place::ModsPages,
                key: "probe_fragile".into(),
                page: 0,
            },
        }
        .block()
        .unwrap();
        let result = host.call("probe", &call(Event::MenuPick, &input), &mut sources);
        let CallResult::Reply(Decoded::Action(Action::StartRace(spec))) = result else {
            panic!("no race: {result:?} {:?}", host.status("probe"));
        };
        assert_eq!(spec.token, 4244);
        let (_, setup) =
            rc2k_core::programs::interface::start::launch_of(&spec, &registry()).unwrap();
        // The durability is the one thing changed, and it alone makes the race another one
        // than the menus start: out of the game's records, and written in its replay.
        let boosts = setup.cars[0].boosts;
        assert_eq!(
            (boosts.power, boosts.grip, boosts.brakes, boosts.durability),
            (1000, 1000, 1000, 250)
        );
        assert!(setup.field.is_none() && setup.cars[0].start.is_empty());
        assert!(!setup.is_plain());
        let record = setup.play_record(None);
        assert!(record.changes_play());
        // The car's gauges rise four times as fast: the step's divisor is a quarter.
        assert_eq!(
            rc2k_core::race::course_rules::car_divisor(None, boosts.durability),
            Some(0.25)
        );
        assert_eq!(
            rc2k_core::programs::race_setup::PlayRecord::from_bytes(&record.to_bytes()),
            Ok(record)
        );
    }

    #[test]
    fn the_fourth_pick_starts_a_rally_made_of_its_list_of_stages() {
        use rc2k_core::menu::launch::Mode;
        use rc2k_core::programs::race_setup::{MOD_SECTION, MadeRally, RallyPlan};
        use rc2k_program::action::StageRef;
        let mut host = probe();
        let input = rc2k_program::menu::PickIn {
            pick: Pick {
                place: Place::ModsPages,
                key: "probe_rally".into(),
                page: 0,
            },
        }
        .block()
        .unwrap();
        let result = host.call("probe", &call(Event::MenuPick, &input), &mut sources);
        let CallResult::Reply(Decoded::Action(Action::StartRace(spec))) = result else {
            panic!("no race: {result:?} {:?}", host.status("probe"));
        };
        assert_eq!(spec.token, 4245);
        // The championship's flow on a section of three stages, in the table after the mods'
        // rallies (the registry has none), with the two rivals; out of the records.
        let (launch, setup) =
            rc2k_core::programs::interface::start::launch_of(&spec, &registry()).unwrap();
        assert_eq!((launch.mode, launch.stage), (Mode::Championship, None));
        assert_eq!(
            setup.rally,
            Some(RallyPlan {
                section: MOD_SECTION,
                stages: 3,
                mod_rally: Some(0)
            })
        );
        assert_eq!(
            setup.made,
            Some(MadeRally {
                stages: vec![
                    StageRef::new(41, false),
                    StageRef::new(41, true),
                    StageRef::new(62, false)
                ],
                table: 0,
                course: None
            })
        );
        assert_eq!(setup.field.as_ref().unwrap().cars, [3, 7]);
        assert!(!setup.is_plain());
    }

    #[test]
    fn the_fifth_pick_starts_a_stage_in_another_stages_look_and_rain_kept_in_its_replay() {
        use rc2k_core::programs::race_setup::{FallRecord, LookRecord, PlayRecord};
        use rc2k_program::action::{FallKind, Look};
        let mut host = probe();
        let input = rc2k_program::menu::PickIn {
            pick: Pick {
                place: Place::ModsPages,
                key: "probe_dusk".into(),
                page: 0,
            },
        }
        .block()
        .unwrap();
        let result = host.call("probe", &call(Event::MenuPick, &input), &mut sources);
        let CallResult::Reply(Decoded::Action(Action::StartRace(spec))) = result else {
            panic!("no race: {result:?} {:?}", host.status("probe"));
        };
        assert_eq!(spec.token, 4246);
        let (_, setup) =
            rc2k_core::programs::interface::start::launch_of(&spec, &registry()).unwrap();
        // The look of stage 65 and rain of 220; nothing of the cars is changed.
        assert_eq!(setup.conditions.look, Some(Look::OfStage(65)));
        let rain = FallRecord {
            kind: FallKind::Rain,
            amount: 220,
        };
        assert_eq!(setup.conditions.fall, Some(rain));
        assert!(setup.cars[0].boosts.is_neutral() && setup.field.is_none());
        // Out of the game's records, and its replay keeps the look and the rain.
        assert!(!setup.is_plain());
        let record = setup.play_record(Some(LookRecord::OfStage(65)));
        assert!(record.changes_play());
        assert_eq!(PlayRecord::from_bytes(&record.to_bytes()), Ok(record));
    }

    #[test]
    fn the_sixth_pick_starts_a_race_on_the_course_another_mods_builder_makes_of_a_stage() {
        use rc2k_core::menu::launch::{Mode, Stage};
        use rc2k_core::mods::id::ModId;
        use rc2k_core::mods::rally::{Arg, CourseRules};
        use rc2k_core::programs::race_setup::{MadeCourse, MadeRally, made_rally};
        use rc2k_program::action::StageRef;
        let mut host = probe();
        let input = rc2k_program::menu::PickIn {
            pick: Pick {
                place: Place::ModsPages,
                key: "probe_built".into(),
                page: 0,
            },
        }
        .block()
        .unwrap();
        let result = host.call("probe", &call(Event::MenuPick, &input), &mut sources);
        let CallResult::Reply(Decoded::Action(Action::StartRace(spec))) = result else {
            panic!("no race: {result:?} {:?}", host.status("probe"));
        };
        assert_eq!(spec.token, 4247);
        // The made rally's one stage, raced alone after the registry's rallies, out of the
        // records.
        let (launch, setup) =
            rc2k_core::programs::interface::start::launch_of(&spec, &registry()).unwrap();
        assert_eq!(launch.mode, Mode::Single);
        assert_eq!(launch.stage, Some(Stage::Place { rally: 7, stage: 1 }));
        let made = setup.made.clone().unwrap();
        assert_eq!(
            made,
            MadeRally {
                stages: vec![StageRef::new(34, false)],
                table: 0,
                course: Some(MadeCourse {
                    program: "rebuild_test:course_builder".into(),
                    args: Vec::new(),
                }),
            }
        );
        assert!(setup.rally.is_none() && setup.field.is_none() && !setup.is_plain());
        // The rally it makes is one drive, built by rebuild_test's builder with the standard rules.
        let rally =
            made_rally("Race probe", &ModId::new("race_probe").unwrap(), &made, &[]).unwrap();
        let drive = rally.drive(0).unwrap();
        assert_eq!(drive.course.mod_id.as_str(), "rebuild_test");
        assert_eq!(drive.course.args, Vec::<(String, Arg)>::new());
        assert_eq!(drive.course.rules, CourseRules::default());
        assert_eq!(rally.menu_stages(), 1);
    }

    #[test]
    fn a_pick_of_an_entry_that_is_not_the_probes_stops_the_program() {
        let mut host = probe();
        let input = rc2k_program::menu::PickIn {
            pick: Pick {
                place: Place::ModsPages,
                key: "another".into(),
                page: 0,
            },
        }
        .block()
        .unwrap();
        let result = host.call("probe", &call(Event::MenuPick, &input), &mut sources);
        assert_eq!(result, CallResult::Off);
        assert!(stopped(&host, "probe").contains("not the probe's"));
    }

    #[test]
    fn the_race_events_reach_the_program_with_the_token_and_the_results() {
        let mut host = probe();
        let started = StartedIn {
            token: 4242,
            stage: 0,
            stages: 0,
        }
        .block()
        .unwrap();
        assert_eq!(
            host.call("probe", &call(Event::RaceStarted, &started), &mut sources),
            CallResult::Reply(Decoded::Nothing)
        );
        let cars = [CarEnd {
            outcome: RaceOutcome::CROSSED_THE_LINE,
            broken: false,
            time: 6150,
            splits: vec![1000, 2000],
            gauges: std::array::from_fn(|k| {
                if (46..50).contains(&k) {
                    10 * (k as u32 - 45)
                } else {
                    0
                }
            }),
            counts: true,
        }];
        let results = rc2k_core::programs::race_events::results_of(
            4242,
            &cars,
            &[],
            rc2k_core::programs::race_events::InRally::default(),
        )
        .unwrap();
        let input = ResultsIn {
            results: results.clone(),
        }
        .block()
        .unwrap();
        // A whole rally's end has its own record: the same figures, of the rally.
        let rally = rc2k_core::programs::race_events::rally_results_of(
            4242,
            rc2k_core::programs::race_events::RallyEnd {
                finished: 6,
                stages: 6,
                last: (rc2k_program::results::Outcome::Finished, 0),
                total: 6150,
                gauges: cars[0].gauges,
                counts: true,
            },
            &[],
        );
        let rally_input = rc2k_program::results::RallyFinishedIn::Rally(rally)
            .block()
            .unwrap();
        for (event, name, input) in [
            (Event::StageFinished, "stage.finished", &input),
            (Event::RaceFinished, "race.finished", &input),
            (Event::RallyFinished, "rally.finished", &rally_input),
        ] {
            let text = message(host.call("probe", &call(event, input), &mut sources));
            assert!(text.starts_with(name), "{text}");
            assert!(text.contains("outcome=Finished token=4242"), "{text}");
            assert!(
                text.contains("ms=61500 place=1 tyres=[10, 20, 30, 40]"),
                "{text}"
            );
            assert!(text.contains("gauges=51 counts=true"), "{text}");
        }
        // A race that does not count says so beside the same figures.
        let mut apart = results.clone();
        apart.cars[0].counts = false;
        let apart = ResultsIn { results: apart }.block().unwrap();
        let text = message(host.call("probe", &call(Event::RaceFinished, &apart), &mut sources));
        assert!(text.contains("ms=61500 place=1"), "{text}");
        assert!(text.contains("counts=false"), "{text}");
        // The token of the start was seen by the first finish only.
        let again = message(host.call("probe", &call(Event::RaceFinished, &input), &mut sources));
        assert!(again.contains("started_token=None"), "{again}");
    }

    #[test]
    fn an_input_that_is_not_the_events_stops_the_program_not_the_game() {
        let mut host = probe();
        // A results block where the token is expected: the program says so and is stopped.
        let results = rc2k_core::programs::race_events::results_of(
            1,
            &[CarEnd {
                outcome: RaceOutcome::Left,
                broken: false,
                time: 0,
                splits: Vec::new(),
                gauges: [0; 51],
                counts: true,
            }],
            &[],
            rc2k_core::programs::race_events::InRally::default(),
        )
        .unwrap();
        let wrong = ResultsIn { results }.block().unwrap();
        let result = host.call("probe", &call(Event::RaceStarted, &wrong), &mut sources);
        assert_eq!(result, CallResult::Off);
        assert!(stopped(&host, "probe").contains("race.started"));
    }
}

/// The tests of the program's own store: a program that writes keys of it, in a file of its own.
mod store {
    use super::*;
    use crate::programs::store_file::StoreFile;

    /// The first call writes `n` = `a`; the second writes `n` = `b` and traps; the init notes in
    /// `s` that it found `n` = `a` already there. Keys and values are at 100: `n`, 101: `a`,
    /// 102: `b`, 103: `s`.
    fn program() -> Vec<u8> {
        let init = "(local $r i32)
            (local.set $r (call $store_get (i32.const 100) (i32.const 1) (i32.const 200) (i32.const 8)))
            (if (i32.ge_s (local.get $r) (i32.const 0)) (then
              (if (i32.ne (i32.load8_u (i32.const 200)) (i32.const 97)) (then unreachable))
              (drop (call $store_put (i32.const 103) (i32.const 1) (i32.const 101) (i32.const 1)))))";
        let call = format!(
            "(if (i32.eq (local.get $handler) (i32.const 3)) (then
               (if (i32.ne (call $store_put (i32.const 100) (i32.const 1) (i32.const 101) (i32.const 1)) (i32.const 0)) (then unreachable))))
             (if (i32.eq (local.get $handler) (i32.const 4)) (then
               (drop (call $store_put (i32.const 100) (i32.const 1) (i32.const 102) (i32.const 1)))
               unreachable))
             (if (i32.eq (local.get $handler) (i32.const 5)) (then
               (drop (call $store_put (i32.const 100) (i32.const 1) (i32.const 102) (i32.const 1)))))
             {}",
            gives(&empty_block())
        );
        module(
            &registrations(&[
                (Event::RaceStarted, 3, Param::None),
                (Event::RallyFinished, 4, Param::None),
                (Event::RaceFinished, 5, Param::None),
            ]),
            &empty_block(),
            init,
            &call,
        )
    }

    fn host_with(file: &std::path::Path) -> InterfaceHost {
        let wasm = program();
        let mut host = InterfaceHost::new(crate::programs::runtime::standard());
        host.reload(vec![Spec {
            store: Some(StoreFile::at(file.to_owned())),
            ..spec("stored", wasm)
        }]);
        host
    }

    fn rally_call() -> EventCall<'static> {
        EventCall {
            event: Event::RallyFinished,
            ..closing_call()
        }
    }

    fn finished_call() -> EventCall<'static> {
        EventCall {
            event: Event::RaceFinished,
            ..closing_call()
        }
    }

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("rc2k_store_it_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_program_writes_its_store_which_is_kept_and_read_at_its_next_start() {
        let dir = folder("keep");
        let file = dir.join("store.rc2m");
        let mut host = host_with(&file);
        assert_eq!(
            host.call("stored", &closing_call(), &mut sources),
            CallResult::Reply(Decoded::Nothing)
        );
        let (store, _) = StoreFile::at(file.clone()).open("The probe mod").unwrap();
        assert_eq!(store.lock().get(b"n"), Ok(&b"a"[..]));
        assert_eq!(
            store.lock().get(b"s"),
            Err(rc2k_program::api::HostError::NotFound)
        );
        // A new session: the set-up finds what the first wrote.
        let mut next = host_with(&file);
        assert_eq!(
            next.call("stored", &closing_call(), &mut sources),
            CallResult::Reply(Decoded::Nothing)
        );
        let (store, _) = StoreFile::at(file).open("The probe mod").unwrap();
        assert_eq!(store.lock().get(b"s"), Ok(&b"a"[..]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[allow(
        clippy::let_and_return,
        reason = "the guard must end before the store it borrows does"
    )]
    fn writes_are_saved_at_most_every_few_seconds_and_at_the_end() {
        let dir = folder("pace");
        let file = dir.join("store.rc2m");
        let mut host = host_with(&file);
        host.call("stored", &closing_call(), &mut sources);
        let n_of = || {
            let (store, _) = StoreFile::at(file.clone()).open("The probe mod").unwrap();
            let n = store.lock().get(b"n").map(<[u8]>::to_vec);
            n
        };
        assert_eq!(n_of(), Ok(b"a".to_vec()));
        // The next change is held back: the file keeps the first value for a while.
        host.call("stored", &finished_call(), &mut sources);
        assert_eq!(n_of(), Ok(b"a".to_vec()));
        host.save_due();
        assert_eq!(n_of(), Ok(b"a".to_vec()));
        // The game ends, or the mods are read again: it is written.
        host.flush_stores();
        assert_eq!(n_of(), Ok(b"b".to_vec()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_writes_of_a_call_that_traps_are_undone() {
        let dir = folder("trap");
        let file = dir.join("store.rc2m");
        let mut host = host_with(&file);
        host.call("stored", &closing_call(), &mut sources);
        assert_eq!(
            host.call("stored", &rally_call(), &mut sources),
            CallResult::Off
        );
        assert!(matches!(host.status("stored"), Some(Status::Stopped(_))));
        let (store, _) = StoreFile::at(file).open("The probe mod").unwrap();
        assert_eq!(store.lock().get(b"n"), Ok(&b"a"[..]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_damaged_store_file_stops_the_program_with_the_reason_and_is_left_alone() {
        let dir = folder("damaged");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("store.rc2m");
        std::fs::write(
            &file,
            b"RC2M this is not a store, but long enough to be looked at 1234567890",
        )
        .unwrap();
        let mut host = host_with(&file);
        assert_eq!(
            host.call("stored", &closing_call(), &mut sources),
            CallResult::Off
        );
        let why = stopped(&host, "stored");
        assert!(why.contains("data") && why.contains("damaged"), "{why}");
        assert!(std::fs::read(&file).unwrap().starts_with(b"RC2M this"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_program_without_a_store_is_not_allowed_the_calls() {
        // The init's get answers -4 (not allowed): the module traps if it is not.
        let init = "(if (i32.ne (call $store_get (i32.const 100) (i32.const 1) (i32.const 200) (i32.const 8)) (i32.const -4)) (then unreachable))
                    (if (i32.ne (call $store_put (i32.const 100) (i32.const 1) (i32.const 101) (i32.const 1)) (i32.const -4)) (then unreachable))";
        let wasm = module(
            &registrations(&[(Event::RaceStarted, 3, Param::None)]),
            &empty_block(),
            init,
            &gives(&empty_block()),
        );
        let mut host = host("nostore", wasm);
        assert_eq!(
            host.call("nostore", &closing_call(), &mut sources),
            CallResult::Reply(Decoded::Nothing)
        );
    }
}
