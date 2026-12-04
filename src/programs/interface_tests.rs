//! The interface host against hand-written modules: registration, the `query` import and its
//! budgets, the limits of a call, the policy that stops a program, and the reload of a changed
//! module.

use super::interface::{CallResult, EventCall, InterfaceHost, Spec, Status};
use super::interpreter::Interpreter;
use rc2k_core::content::registry::{GameCar, GameContent, GameStage, ModRows, Registry};
use rc2k_core::programs::answers::{Progress, Sources};
use rc2k_core::programs::host::{FileError, Files};
use rc2k_core::programs::interface::draw::DrawContext;
use rc2k_core::programs::interface::reply::{Decoded, ReplyContext};
use rc2k_core::programs::key::Digest;
use rc2k_program::action::{Action, MessageKind};
use rc2k_program::block::BlockWriter;
use rc2k_program::draw::{DrawCmd, RectF, write_draw_list};
use rc2k_program::event::Event;
use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, Order, Pick, PickIn, Place, Visibility};
use rc2k_program::query::{MenuState, QueryArgs};
use rc2k_program::registration::{InitOut, Param, Registration};
use rc2k_program::wire::Out;
use std::sync::Arc;
use std::time::{Duration, Instant};

struct NoFiles;

impl Files for NoFiles {
    fn load(&mut self, _: &str, _: u64) -> Result<Vec<u8>, FileError> {
        Err(FileError::NotFound)
    }
}

fn registry() -> Registry {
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
    let init = InitOut {
        registrations: regs
            .iter()
            .map(|(event, handler, param)| Registration {
                event: *event,
                handler: *handler,
                param: param.clone(),
            })
            .collect(),
        resources: Vec::new(),
    };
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
  (memory (export "memory") {pages})
  (data (i32.const {INIT_AT}) "{init_data}")
  (data (i32.const {REPLY_AT}) "{reply_data}")
  (data (i32.const {ARGS_AT}) "{args_data}")
  {second_data}
  (global $brk (mut i32) (i32.const 65536))
  (func (export "rc2k_api") (result i32) i32.const 2)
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
        api: 2,
        hash: Digest::of(&wasm),
        load: Box::new(move || Ok(wasm.clone())),
        world: 0,
        files: || Box::new(NoFiles),
        watch: None,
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
    Ok(Arc::new(Sources::new(
        registry(),
        Vec::new(),
        Progress::default(),
    )))
}

fn host(id: &str, wasm: Vec<u8>) -> InterfaceHost {
    let mut host = InterfaceHost::new(Arc::new(Interpreter::new()));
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
                pictures: 0,
                fonts: 1,
            },
        },
        menu_state: None,
    }
}

fn closing_call() -> EventCall<'static> {
    EventCall {
        event: Event::ProfileClosing,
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
        &registrations(&[(Event::ProfileClosing, 3, Param::None)]),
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
    // Progress is not kept: the code is -8; an unknown topic is -7.
    let init = format!(
        "(if (i32.ne (call $query (i32.const 11) (i32.const 1) (i32.const {ARGS_AT}) (i32.const {}) (i32.const {ANSWER_AT}) (i32.const 64)) (i32.const -8)) (then unreachable))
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
        let mut host = InterfaceHost::new(Arc::new(Interpreter::new()));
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

#[test]
fn a_trap_stops_even_a_hud_piece_at_once() {
    let wasm = module(&hud_registered(), &draw_list(), "", "unreachable");
    let mut host = host("trap", wasm);
    assert_eq!(
        host.call("trap", &hud_call(), &mut sources),
        CallResult::Off
    );
    assert!(stopped(&host, "trap").contains("hud.frame"));
    assert_eq!(host.take_notices().len(), 1);
}

#[test]
fn a_hud_frame_over_its_allowance_is_skipped_and_the_third_in_a_window_stops_the_program() {
    let wasm = module(
        &hud_registered(),
        &draw_list(),
        "",
        "(loop $l (br $l)) (i32.const 0)",
    );
    let mut host = host("slow", wasm);
    assert_eq!(
        host.call("slow", &hud_call(), &mut sources),
        CallResult::Skipped
    );
    assert_eq!(
        host.call("slow", &hud_call(), &mut sources),
        CallResult::Skipped
    );
    assert_eq!(host.status("slow"), Some(Status::Running));
    assert_eq!(
        host.call("slow", &hud_call(), &mut sources),
        CallResult::Off
    );
    let why = stopped(&host, "slow");
    assert!(why.contains("3 of its last 120"), "{why}");
    assert_eq!(host.take_notices().len(), 1);
}

#[test]
fn an_endless_menu_call_is_stopped_at_the_first() {
    let regs = registrations(&[(Event::ProfileClosing, 3, Param::None)]);
    let wasm = module(&regs, &empty_block(), "", "(loop $l (br $l)) (i32.const 0)");
    let mut host = host("menu", wasm);
    let started = Instant::now();
    assert_eq!(
        host.call("menu", &closing_call(), &mut sources),
        CallResult::Off
    );
    assert!(started.elapsed() < Duration::from_secs(20));
    assert!(stopped(&host, "menu").contains("profile.closing"));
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
    let regs = registrations(&[(Event::ProfileClosing, 3, Param::None)]);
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
    let dir = std::env::temp_dir().join(format!("rc2k_watch_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("ui.wasm");
    let first = module(&hud_registered(), &draw_list(), "", &gives(&draw_list()));
    std::fs::write(&file, &first).unwrap();
    let mut s = spec("w", first.clone());
    s.watch = Some(file.clone());
    let mut host = InterfaceHost::new(Arc::new(Interpreter::new()));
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
         [[programs]]\nfile = \"programs/ui.wasm\"\napi = 2\nkind = \"interface\"\nhud_inputs = [\"speed\"]\n\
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
                pictures: 0,
                fonts: 1,
            },
        },
        menu_state: None,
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
        }],
        ..Default::default()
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
        state: MenuState {
            page: 0,
            entry: String::new(),
            players: 1,
            cars: Vec::new(),
        },
    }
    .block()
    .unwrap();
    let call = menu_call(Event::MenuEntries, Param::Place(Place::ModsPages), &input);
    assert_eq!(
        host.call("menu", &call, &mut sources),
        CallResult::Reply(Decoded::Entries(one_entry("hello")))
    );
    // The place it did not register for is not called.
    let other = menu_call(Event::MenuEntries, Param::Place(Place::MainModes), &input);
    assert_eq!(
        host.call("menu", &other, &mut sources),
        CallResult::NoHandler
    );
    let pick = PickIn {
        pick: Pick {
            place: Place::ModsPages,
            key: "hello".into(),
            player: 0,
            page: 0,
        },
        state: MenuState {
            page: 0,
            entry: "menu:hello".into(),
            players: 1,
            cars: Vec::new(),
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
fn a_menu_answer_the_checks_refuse_stops_the_program_with_a_notice() {
    // Hiding the way to the options, which the game keeps.
    let hide = EntriesOut {
        hide: vec!["options.mods".into()],
        ..Default::default()
    };
    let mut host = menu_program(&hide, &Action::Nothing);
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
