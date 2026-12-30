//! The connected rally's route bar (the HUD piece `route_bar`) on long courses with many timed
//! places, at a wide screen: no call may run more than half the instructions a HUD call has
//! (`HUD_FUEL_PER_CALL`), so a long rally never draws on the program's reserve. Needs the built
//! program, so the test is ignored:
//!
//! ```text
//! RC2K_CONNECTED_HUD_WASM=mods/connected/programs/connected_hud.wasm \
//! cargo test --release --lib connected_route_bar -- --ignored --nocapture
//! ```
//!
//! `RC2K_ROUTE_BAR_SAME_AS=<another build>` also checks that every drawing is that build's (for a
//! change meant to keep the bar's look).

use crate::programs::interface::{CallResult, EventCall, InterfaceHost, Spec};
use rc2k_core::content::registry::{GameCar, GameContent, GameStage, ModRows, Registry};
use rc2k_core::hud::anchor::BoxRatio;
use rc2k_core::hud::drivers::MARKER_COLOURS;
use rc2k_core::programs::answers::Sources;
use rc2k_core::programs::host::{FileError, Files};
use rc2k_core::programs::hud::view::ViewBox;
use rc2k_core::programs::interface::draw::{DrawContext, DrawList};
use rc2k_core::programs::interface::reply::{Decoded, ReplyContext};
use rc2k_core::programs::key::Digest;
use rc2k_program::course::{CarCourse, CourseIn, CoursePlace, ROLE_FINISH, ROLE_SPLIT, ROLE_START};
use rc2k_program::draw::{DrawCmd, RectF, Rgba};
use rc2k_program::event::Event;
use rc2k_program::hud::{
    CarState, HudBar, HudFrameIn, HudInput, HudInputs, HudScreen, HudView, ViewMode,
};
use rc2k_program::limits::{HUD_FUEL_PER_CALL, MAX_COURSE_PLACES, MAX_HUD_CARS};
use rc2k_program::query::Settings;
use rc2k_program::registration::Param;
use std::sync::Arc;

const MOD: &str = "connected";
/// The environment variable that names the built program.
const PROGRAM: &str = "RC2K_CONNECTED_HUD_WASM";
const PIECE: &str = "route_bar";
/// The most instructions a call may run: half a HUD call's own, so that a longer course or a
/// slower step still leaves the reserve alone.
const MOST_USED: u64 = HUD_FUEL_PER_CALL / 2;
/// The places along the course the viewed car is put at, in order (its crossings made as it goes).
const STEPS: u32 = 240;

struct NoFiles;

impl Files for NoFiles {
    fn load(&mut self, _: &str, _: u64) -> Result<Vec<u8>, FileError> {
        Err(FileError::NotFound)
    }
}

fn sources(_: &str) -> Result<Arc<Sources>, String> {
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

/// A course of `places` timed places over `km` kilometres: stages of a start, splits and a finish,
/// a road (a tenth of a stage's length) from each finish to the next start, the last stage
/// taking the places left over.
fn course(places: usize, km: f64) -> Vec<CoursePlace> {
    const PER_STAGE: usize = 5;
    let stages = (places / PER_STAGE).max(1);
    let mut sizes = vec![PER_STAGE; stages];
    sizes[stages - 1] += places - stages * PER_STAGE;
    // A stage's length counts 1, a road's a tenth.
    let units = stages as f64 + (stages - 1) as f64 * 0.1;
    let stage_metres = km * 1000.0 / units;
    let mut out = Vec::with_capacity(places);
    let mut at = 0.0;
    for (s, &size) in sizes.iter().enumerate() {
        for k in 0..size {
            let role = match k {
                0 => ROLE_START,
                k if k == size - 1 => ROLE_FINISH,
                _ => ROLE_SPLIT,
            };
            out.push(CoursePlace {
                stage: s as u32,
                role,
                checkpoint: out.len() as u32 * 10,
                metres: (at + stage_metres * k as f64 / (size - 1) as f64) as f32,
            });
        }
        at += stage_metres * 1.1;
    }
    out
}

/// The colour the game marks the car in `slot` in: every car is a player's (a full network race), so
/// that the bar has the most marks it can have.
fn marker(slot: u8) -> Rgba {
    let [_, red, green, blue] = MARKER_COLOURS[usize::from(slot)].to_be_bytes();
    [red, green, blue, 255]
}

/// A frame of a network race of eight cars at `width` x `height` pixels, the viewed car (slot 0)
/// `along` metres down `places`, the others spread behind and ahead of it.
fn frame(places: &[CoursePlace], along: f64, (width, height): (u32, u32)) -> Vec<u8> {
    let view = ViewBox::new([0, 0, width, height], [0, 0, width, height], BoxRatio::Full).unwrap();
    let [left, top, screen_width, screen_height] = view.screen_units();
    let (bar_left, bar_right) = view.bar_units(true);
    let length = f64::from(places.last().unwrap().metres);
    let cars: Vec<CarCourse> = (0..MAX_HUD_CARS as u8)
        .map(|slot| {
            let at = (along + (f64::from(slot) - 3.5) * 900.0).clamp(0.0, length);
            let crossed = places.iter().filter(|p| f64::from(p.metres) <= at).count();
            CarCourse {
                slot,
                along: at as f32,
                figures: (0..crossed.saturating_sub(1))
                    .map(|i| ((i * 7 + usize::from(slot)) % 8 + 1) as u32)
                    .collect(),
            }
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
        cars: (0..MAX_HUD_CARS as u8)
            .map(|slot| CarState {
                marker_color: Some(marker(slot)),
                ..CarState::new(slot)
            })
            .collect(),
        course: CourseIn {
            places: places.to_vec(),
            cars,
        },
        map: None,
        settings: Settings::default(),
    }
    .block()
    .expect("a frame the game can tell")
}

/// A host running the program `wasm`.
fn host(wasm: &[u8]) -> InterfaceHost {
    let wasm = wasm.to_vec();
    let mut host = InterfaceHost::new(crate::programs::runtime::standard());
    host.reload(vec![Spec {
        mod_id: MOD.to_owned(),
        mod_name: "Connected rally".to_owned(),
        file: "programs/connected_hud.wasm".to_owned(),
        api: 1,
        hash: Digest::of(&wasm),
        load: Box::new(move || Ok(wasm.clone())),
        world: 0,
        files: Box::new(|| Box::new(NoFiles)),
        watch: None,
        store: None,
        texts: Default::default(),
        language: String::new(),
        // The pieces the mod's manifest lists.
        pieces: vec![PIECE.to_owned()],
    }]);
    host
}

fn wasm(variable: &str) -> Option<Vec<u8>> {
    let path = std::env::var_os(variable)?;
    Some(std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
}

/// The bar's drawing for `input`, and the instructions the call ran; `None` when it drew nothing.
fn call(host: &mut InterfaceHost, input: &[u8]) -> Option<(DrawList, u64)> {
    let result = host.call(
        MOD,
        &EventCall {
            event: Event::HudFrame,
            param: Param::Piece(PIECE.to_owned()),
            input,
            context: ReplyContext {
                draw: DrawContext {
                    fonts: rc2k_core::programs::hud::text::FONTS,
                    inputs: HudInputs::of(&[HudInput::Course]),
                },
            },
        },
        &mut sources,
    );
    match result {
        CallResult::Reply(Decoded::Draw(list)) => Some((list, host.last_hud_fuel(MOD)?)),
        _ => None,
    }
}

/// What the bar's calls came to with the car driven down a course.
struct Cost {
    /// The instructions of the worst call, and the step it was at.
    worst: (u64, u32),
    mean: u64,
    /// The step whose call drew nothing (the program ran out of instructions), if one did.
    failed: Option<u32>,
    /// The first step whose drawing is not the one of the program it is compared with.
    differs: Option<u32>,
    /// The first step whose drawing leaves out a car's mark on the thin bar, if one does.
    unmarked: Option<u32>,
    /// The most rectangles one drawing had.
    most_rects: usize,
}

/// The rectangles of a drawing.
fn rects(list: &DrawList) -> Vec<(&RectF, &Rgba)> {
    list.commands
        .iter()
        .filter_map(|cmd| match cmd {
            DrawCmd::Rect { rect, color } => Some((rect, color)),
            _ => None,
        })
        .collect()
}

/// Whether the drawing ends with the car's mark on the thin bar (a black rectangle of 5 x 8 with a
/// white one of 3 x 6 over it, both centred on the car's place) and the triangle over the band.
fn has_car_mark(list: &DrawList) -> bool {
    let rects = rects(list);
    let [.., (black, black_color), (white, white_color)] = rects[..] else {
        return false;
    };
    matches!(list.commands.last(), Some(DrawCmd::Poly { .. }))
        && *black_color == [0, 0, 0, 255]
        && *white_color == [255, 255, 255, 255]
        && (black.w, black.h) == (5.0, 8.0)
        && (white.w, white.h) == (3.0, 6.0)
        && white.x - black.x == 1.0
}

/// Whether every other car has its mark (3 x 6 in its colour) on the thin bar.
fn has_other_marks(list: &DrawList) -> bool {
    let rects = rects(list);
    (1..MAX_HUD_CARS as u8).all(|slot| {
        rects
            .iter()
            .any(|(rect, color)| **color == marker(slot) && (rect.w, rect.h) == (3.0, 6.0))
    })
}

/// The bar's calls with the car driven down a course of `places` places over `km` km at `size`
/// pixels, by a program made for them (with its whole reserve); `same_as`, a build whose drawings
/// these must equal.
fn cost(places: usize, km: f64, size: (u32, u32), same_as: Option<&[u8]>) -> Cost {
    let mut measured = host(&wasm(PROGRAM).expect("the program to measure"));
    let mut other = same_as.map(host);
    let places = course(places, km);
    let length = f64::from(places.last().unwrap().metres);
    let (mut worst, mut total, mut calls) = ((0, 0), 0, 0);
    let mut differs = None;
    let (mut unmarked, mut most_rects) = (None, 0);
    for step in 0..=STEPS {
        let input = frame(&places, length * f64::from(step) / f64::from(STEPS), size);
        let Some((list, used)) = call(&mut measured, &input) else {
            return Cost {
                worst,
                mean: total / calls.max(1),
                failed: Some(step),
                differs,
                unmarked,
                most_rects,
            };
        };
        if let (Some(wasm), Some(other)) = (same_as, other.as_mut()) {
            // The build compared with may run past the allowance: it is made again when its
            // reserve is spent.
            let theirs = call(other, &input).or_else(|| {
                *other = host(wasm);
                call(other, &input)
            });
            if differs.is_none() && theirs.map(|(list, _)| list).as_ref() != Some(&list) {
                differs = Some(step);
            }
        }
        if unmarked.is_none() && !(has_car_mark(&list) && has_other_marks(&list)) {
            unmarked = Some(step);
        }
        most_rects = most_rects.max(rects(&list).len());
        if used > worst.0 {
            worst = (used, step);
        }
        total += used;
        calls += 1;
    }
    Cost {
        worst,
        mean: total / calls,
        failed: None,
        differs,
        unmarked,
        most_rects,
    }
}

/// The bar's calls down the course the player's rally ran over (71 places over 95 km at
/// 5120x1412), the longest courses a call is told of (every one of `MAX_COURSE_PLACES`, as far
/// apart as on that rally and as on a rally of the most stages the mod joins) and a dense one
/// whose window holds more places than the bar has room for, at wide and 4:3 screens: each call stays at
/// or under half a HUD call's instructions.
///
/// With `RC2K_ROUTE_BAR_SAME_AS` (another build of the program, for a change meant to keep the
/// bar's look) every drawing must also be that build's.
#[test]
#[ignore = "needs the built program (RC2K_CONNECTED_HUD_WASM)"]
fn the_route_bar_runs_under_half_a_hud_calls_instructions_on_long_courses() {
    // What the game refuses of a drawing is in its log.
    crate::program_log::watch(|line| eprintln!("{line}"));
    let same_as = wasm("RC2K_ROUTE_BAR_SAME_AS");
    let cases = [
        (71, 95.0, (5120, 1412)),
        (71, 95.0, (1920, 1080)),
        (71, 95.0, (5120, 1440)),
        (71, 95.0, (7680, 1080)),
        (71, 95.0, (800, 600)),
        (MAX_COURSE_PLACES, 340.0, (5120, 1412)),
        (MAX_COURSE_PLACES, 1000.0, (5120, 1412)),
        (MAX_COURSE_PLACES, 95.0, (5120, 1412)),
        (MAX_COURSE_PLACES, 340.0, (800, 600)),
        (MAX_COURSE_PLACES, 340.0, (7680, 1080)),
        // The widest screen the game's size setting allows.
        (MAX_COURSE_PLACES, 340.0, (16384, 240)),
    ];
    let mut over = Vec::new();
    for (places, km, size) in cases {
        let cost = cost(places, km, size, same_as.as_deref());
        let case = format!("{places} places over {km} km at {}x{}", size.0, size.1);
        println!(
            "{case}: worst {} (step {} of {STEPS}), mean {}, of {HUD_FUEL_PER_CALL}; up to {} rectangles{}{}{}",
            cost.worst.0,
            cost.worst.1,
            cost.mean,
            cost.most_rects,
            cost.failed.map_or(String::new(), |step| format!(
                "; nothing drawn at step {step}"
            )),
            cost.differs.map_or(String::new(), |step| format!(
                "; not the drawing of RC2K_ROUTE_BAR_SAME_AS from step {step}"
            )),
            cost.unmarked.map_or(String::new(), |step| format!(
                "; no mark of a car at step {step}"
            )),
        );
        if cost.worst.0 > MOST_USED
            || cost.failed.is_some()
            || cost.differs.is_some()
            || cost.unmarked.is_some()
        {
            over.push(case);
        }
    }
    assert!(
        over.is_empty(),
        "calls ran more than {MOST_USED} instructions, drew nothing, drew otherwise or left out the car's mark: {over:?}"
    );
}
