//! The sample mod dash_hud's seven HUD pieces (`tools/programs/dash_hud`) at a wide screen and at
//! 4:3: the instructions each call runs. A steady call (the needle turned, the gear written, the
//! map drawn round a car going down a winding route, the overview map of the whole route, the
//! pause notice, the question, the wheel of a tyre change turning) stays under half a HUD call's own
//! instructions (`HUD_FUEL_PER_CALL`). The dial's painting, the piece's work once for a car, may
//! take from the piece's reserve, and stays under what a program made again has in it
//! (`HUD_FUEL_RESERVE_AFTER_RESTART`), so a restart never switches the piece off. Needs the built
//! program, so the test is ignored:
//!
//! ```text
//! tools/programs/build_mods.sh -p dash_hud
//! cargo test --release --lib dash_hud_cost -- --ignored --nocapture
//! ```
//!
//! `RC2K_DASH_HUD_WASM=<a build>` measures another build than the one in `mods/dash_hud/programs/`;
//! `RC2K_DASH_HUD_DIAL=<file>` keeps the first dial painted, as its RGBA bytes (256 by 256 pixels),
//! to compare two builds' painting.

use crate::programs::interface::{CallResult, EventCall, InterfaceHost, Spec};
use crate::programs::interpreter::Interpreter;
use rc2k_core::content::registry::{GameCar, GameContent, GameStage, ModRows, Registry};
use rc2k_core::hud::anchor::BoxRatio;
use rc2k_core::math::portable::{atan2, cosf, sinf};
use rc2k_core::programs::answers::Sources;
use rc2k_core::programs::host::{FileError, Files};
use rc2k_core::programs::hud::view::ViewBox;
use rc2k_core::programs::interface::draw::DrawContext;
use rc2k_core::programs::interface::reply::{Decoded, ReplyContext};
use rc2k_core::programs::key::Digest;
use rc2k_program::course::CourseIn;
use rc2k_program::event::Event;
use rc2k_program::hud::{
    CarState, Engine, HudBar, HudFrameIn, HudInput, HudInputs, HudScreen, HudView, MapCar, RaceMap,
    TyreChange, TyreStage, ViewMode,
};
use rc2k_program::limits::{HUD_FUEL_PER_CALL, HUD_FUEL_RESERVE_AFTER_RESTART};
use rc2k_program::query::Settings;
use rc2k_program::registration::Param;
use std::path::PathBuf;
use std::sync::Arc;

const MOD: &str = "dash_hud";
/// The pieces of the mod's manifest (mods/dash_hud/mod.toml).
const PIECES: [&str; 7] = [
    "rev_counter",
    "gear",
    "minimap",
    "pause",
    "quit_question",
    "tyre_change",
    "overview_map",
];
/// The calls of each piece measured, the car moving along the route between them.
const STEPS: u32 = 600;
/// Most a steady call may run: half a HUD call's own instructions.
const MOST_STEADY: u64 = HUD_FUEL_PER_CALL / 2;
/// Points of the route, as many as the game gives a piece (`MAX_MAP_ROUTE_POINTS`).
const ROUTE_POINTS: usize = 512;
/// How far apart the route's points are, in map pixels: a stage of the game's (about 15 km at
/// 0.096 map pixels a metre) over 512 points.
const ROUTE_SPACING: f32 = 3.0;

/// The mod's folder in the repository.
fn mod_folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("mods")
        .join(MOD)
}

/// The mod's own files (`programs/dial.png`, `programs/digits.ttf`, ...), from its folder.
struct ModFolder;

impl Files for ModFolder {
    fn load(&mut self, key: &str, most: u64) -> Result<Vec<u8>, FileError> {
        let bytes = std::fs::read(mod_folder().join(key)).map_err(|_| FileError::NotFound)?;
        if bytes.len() as u64 > most {
            return Err(FileError::TooBig);
        }
        Ok(bytes)
    }
}

fn sources(_: &str) -> Result<Arc<Sources>, String> {
    // The game's tables as the registry needs them: six rallies, 36 stages, 34 cars.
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
    let registry = Registry::build(&game, &ModRows::default()).unwrap();
    Ok(Arc::new(Sources::new(registry, Vec::new())))
}

fn host(wasm: Vec<u8>) -> InterfaceHost {
    let mut host = InterfaceHost::new(Arc::new(Interpreter::new()));
    host.reload(vec![Spec {
        mod_id: MOD.to_owned(),
        mod_name: "Dash HUD".to_owned(),
        file: "programs/dash_hud.wasm".to_owned(),
        api: 1,
        hash: Digest::of(&wasm),
        load: Box::new(move || Ok(wasm.clone())),
        world: 0,
        files: Box::new(|| Box::new(ModFolder)),
        watch: None,
        store: None,
        texts: Default::default(),
        language: String::new(),
        pieces: PIECES.iter().map(|piece| (*piece).to_owned()).collect(),
    }]);
    host
}

/// A route that winds: long bends one way then the other, and a stretch of hairpins where many
/// points lie on the round map at once.
fn route() -> Vec<rc2k_program::draw::Point> {
    let mut points = Vec::with_capacity(ROUTE_POINTS);
    let (mut x, mut y, mut heading) = (1000.0f32, 1000.0f32, 0.0f32);
    for n in 0..ROUTE_POINTS {
        points.push(rc2k_program::draw::Point { x, y });
        // Hairpins in the middle third, gentle bends elsewhere.
        let turn = if (ROUTE_POINTS / 3..2 * ROUTE_POINTS / 3).contains(&n) {
            if (n / 12) % 2 == 0 { 0.26 } else { -0.26 }
        } else {
            0.05 * sinf(n as f32 / 40.0)
        };
        heading += turn;
        x += ROUTE_SPACING * sinf(heading);
        y -= ROUTE_SPACING * cosf(heading);
    }
    points
}

/// What the game tells `piece`: only the inputs it asked for.
fn inputs_of(piece: &str) -> HudInputs {
    HudInputs::of(&[match piece {
        "minimap" | "overview_map" => HudInput::Map,
        "pause" => HudInput::Pause,
        "quit_question" => HudInput::QuitQuestion,
        "tyre_change" => HudInput::TyreChange,
        _ => HudInput::Engine,
    }])
}

/// A frame at `size` pixels: the viewed car (slot 0) at route point `at`, seven more cars along
/// the route, its engine at `rpm` in `gear`; `max_rpm` sets the dial's scale. Each piece gets
/// what it asked for (`inputs_of`) and no more. The overview map's view is the quarter of the
/// screen a race of three players leaves free; the tyre change turns with the revs and is done
/// in neutral.
fn frame(
    piece: &str,
    route: &[rc2k_program::draw::Point],
    at: usize,
    rpm: f32,
    gear: i8,
    max_rpm: f32,
    (screen_width, screen_height): (u32, u32),
) -> Vec<u8> {
    let (width, height) = if piece == "overview_map" {
        (screen_width / 2, screen_height / 2)
    } else {
        (screen_width, screen_height)
    };
    let view = ViewBox::new([0, 0, width, height], [0, 0, width, height], BoxRatio::Full).unwrap();
    let [left, top, screen_width, screen_height] = view.screen_units();
    let (bar_left, bar_right) = view.bar_units(true);
    let inputs = inputs_of(piece);
    let with_map = inputs.has(HudInput::Map);
    let mut cars: Vec<CarState> = (0..8).map(CarState::new).collect();
    let engine = Some(Engine {
        rpm,
        gear,
        idle_rpm: 900.0,
        red_line_rpm: max_rpm - 800.0,
        max_rpm,
        gears: 5,
        car: 4,
    });
    if inputs.has(HudInput::Engine) {
        cars[0].engine = engine;
    }
    cars[0].pause = inputs
        .has(HudInput::Pause)
        .then(|| "PAUSED - PRESS ANY KEY".to_owned());
    cars[0].quit_question = inputs
        .has(HudInput::QuitQuestion)
        .then(|| "RETIRE? (Y/N)".to_owned());
    cars[0].tyre_change = inputs.has(HudInput::TyreChange).then(|| TyreChange {
        wheel: (gear != 0).then_some((rpm as u32 / 100 % 4) as u8),
        progress: (rpm - 1000.0) / 7000.0,
        stage: if gear == 0 {
            TyreStage::Done
        } else {
            TyreStage::Turning
        },
        time_ms: if gear == 0 { 1840 } else { 0 },
    });
    let mut map = RaceMap::new(0.096, 2048.0, 2048.0);
    map.route = route.to_vec();
    map.cars = (0..8u8)
        .map(|slot| {
            let index = (at + usize::from(slot) * 7).min(route.len() - 2);
            let (here, next) = (route[index], route[index + 1]);
            let heading = atan2(f64::from(next.x - here.x), f64::from(here.y - next.y)) as f32;
            MapCar::new(slot, here.x, here.y, heading)
        })
        .collect();
    HudFrameIn {
        view: HudView {
            player: 0,
            width: view.units.0,
            height: view.units.1,
            part_x: 0.0,
            part_y: 0.0,
            part_width: view.units.0,
            part_height: view.units.1,
            safe_inset: view.safe_inset,
            aspect: view.units.0 / view.units.1,
            frame: 1,
            delta_ms: 16,
            mode: ViewMode::Race,
            camera: 0,
            weather: 0,
            metric: true,
        },
        viewed: 0,
        screen: HudScreen {
            left,
            top,
            width: screen_width,
            height: screen_height,
        },
        bar: HudBar {
            left: bar_left,
            right: bar_right,
        },
        cars,
        course: CourseIn::default(),
        map: with_map.then_some(map),
        settings: Settings::default(),
    }
    .block()
    .expect("a frame the game can tell")
}

/// The instructions a call of `piece` ran; `None` when it drew nothing (it failed).
fn call(host: &mut InterfaceHost, piece: &str, input: &[u8]) -> Option<u64> {
    let inputs = inputs_of(piece);
    let result = host.call(
        MOD,
        &EventCall {
            event: Event::HudFrame,
            param: Param::Piece(piece.to_owned()),
            input,
            context: ReplyContext {
                draw: DrawContext {
                    fonts: rc2k_core::programs::hud::text::FONTS,
                    inputs,
                },
            },
        },
        &mut sources,
    );
    match result {
        CallResult::Reply(Decoded::Draw(_)) => host.last_hud_fuel(MOD),
        other => {
            eprintln!("{piece}: {other:?}");
            None
        }
    }
}

/// Writes the pixels of the one picture the program holds (the dial) to `out`.
fn keep_dial(host: &InterfaceHost, out: &std::path::Path) {
    let pictures = host.pictures(MOD).expect("the program running");
    let pictures = pictures.lock().unwrap();
    let made = (0..4).find_map(|id| pictures.get(id)).expect("a dial made");
    println!(
        "the dial, {} by {} pixels, kept in {}",
        made.picture.width,
        made.picture.height,
        out.display()
    );
    std::fs::write(out, &made.picture.bytes[..]).unwrap();
}

/// The pieces' calls with the car driven down the route, at a wide screen and at 4:3: each
/// steady call under half a HUD call's instructions, the dial painted (for the first car and for
/// a car of another scale) under what a program made again has in its reserve.
#[test]
#[ignore = "needs the built program (mods/dash_hud/programs/dash_hud.wasm or RC2K_DASH_HUD_WASM)"]
fn the_dash_huds_pieces_run_well_under_a_hud_calls_instructions() {
    crate::program_log::watch(|line| eprintln!("{line}"));
    let path = std::env::var_os("RC2K_DASH_HUD_WASM")
        .map(PathBuf::from)
        .unwrap_or_else(|| mod_folder().join("programs").join("dash_hud.wasm"));
    let wasm = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let route = route();
    let mut over = Vec::new();
    for size in [(5120, 1336), (800, 600)] {
        let mut host = host(wasm.clone());
        // The dial is painted at the first call, and again for a car of another scale.
        for (what, max_rpm) in [("first car", 8500.0), ("another car", 7200.0)] {
            let input = frame("rev_counter", &route, 0, 3000.0, 1, max_rpm, size);
            let used = call(&mut host, "rev_counter", &input).expect("the dial painted");
            println!("{size:?} rev_counter painting the dial ({what}): {used}");
            if used > HUD_FUEL_RESERVE_AFTER_RESTART {
                over.push(format!("{size:?} painting the dial ({what}): {used}"));
            }
            if let (Some(out), "first car") = (std::env::var_os("RC2K_DASH_HUD_DIAL"), what) {
                keep_dial(&host, &PathBuf::from(out));
            }
        }
        for piece in PIECES {
            let (mut worst, mut total) = (0u64, 0u64);
            for step in 0..STEPS {
                let at = (step as usize * (ROUTE_POINTS - 2)) / STEPS as usize;
                let rpm = 1000.0 + (step % 70) as f32 * 100.0;
                let gear = (step / 50 % 8) as i8 - 1;
                let input = frame(piece, &route, at, rpm, gear, 7200.0, size);
                let used = call(&mut host, piece, &input)
                    .unwrap_or_else(|| panic!("{piece} at step {step} drew nothing"));
                worst = worst.max(used);
                total += used;
            }
            let mean = total / u64::from(STEPS);
            println!("{size:?} {piece}: worst {worst}, mean {mean}");
            if worst > MOST_STEADY {
                over.push(format!("{size:?} {piece}: worst {worst}"));
            }
        }
    }
    assert!(
        over.is_empty(),
        "over the limits (steady {MOST_STEADY}, painting {HUD_FUEL_RESERVE_AFTER_RESTART}): \
         {over:#?}"
    );
}
