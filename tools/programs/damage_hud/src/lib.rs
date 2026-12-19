//! The program of the mod `damage_hud`: one piece of HUD, a car seen from above at the bottom
//! left of the race screen, each part coloured from green (whole) through yellow to red (gone)
//! by the car's damage.
//!
//! How the game and this program work together:
//!
//! 1. `mod.toml` lists this program and one piece of HUD, `damage`.
//! 2. The game calls [`init`] once. `init` answers with the program's one handler.
//! 3. While a race is on the screen the game calls [`draw_damage`] for each view that shows the
//!    piece, and draws the list of shapes and texts it answers. The answer says it stays good
//!    until the damage changes, so the game calls again only a few times a race.
//!
//! `layout` holds the arithmetic of where the labels' backing plate goes, with its tests.
#![deny(unsafe_code)]

mod layout;

use rc2k_program::draw::{
    Anchor, DrawCmd, Font, HAnchor, Point, RectF, Rgba, TextAlign, VAnchor, Valid,
};
use rc2k_program::guest::{self, Failure};
use rc2k_program::handlers::Handlers;
use rc2k_program::hud::{HudFrameIn, HudInput, gauge};
use rc2k_program::limits::DAMAGE_GAUGES;
use rc2k_program::registration::InitIn;

/// The piece of HUD this program draws: the `id` under `[[hud_pieces]]` in the mod's manifest,
/// mods/damage_hud/mod.toml (`id = "damage"`, shown to the player as "Car damage").
const DAMAGE_PIECE: &str = "damage";

/// The middle of the drawn car, in units from the bottom left corner of the view (a view is 600
/// units high; up is negative). Every place below is measured from it.
const CAR_X: f32 = 78.0;
const CAR_Y: f32 = -255.0;

/// The game's font the labels and figures are drawn in, and how high their line is, in units.
const LABEL_FONT: u8 = 1;
const LABEL_SIZE: f32 = 14.0;

/// The colours that do not follow the damage: red, green, blue and how solid, each 0 to 255.
const WHITE: Rgba = [235, 235, 235, 255];
const OUTLINE: Rgba = [20, 20, 20, 235];
const PLATE: Rgba = [0, 0, 0, 90];

/// The corners of the car's body, and of the dark edge round it (4 units larger each way).
const BODY_EDGE: [(f32, f32); 8] = [
    (-24.0, -76.0),
    (24.0, -76.0),
    (32.0, -54.0),
    (32.0, 57.0),
    (26.0, 77.0),
    (-26.0, 77.0),
    (-32.0, 57.0),
    (-32.0, -54.0),
];
const BODY: [(f32, f32); 8] = [
    (-22.0, -72.0),
    (22.0, -72.0),
    (28.0, -52.0),
    (28.0, 55.0),
    (23.0, 73.0),
    (-23.0, 73.0),
    (-28.0, 55.0),
    (-28.0, -52.0),
];

/// The parts drawn as one rectangle each: the left edge, the top edge, the width, the height,
/// and the damage gauge that colours it.
const PARTS: [(f32, f32, f32, f32, usize); 4] = [
    (-19.0, -66.0, 38.0, 36.0, gauge::ENGINE),
    (-8.0, -27.0, 16.0, 14.0, gauge::GEARBOX),
    (-28.0, -47.0, 56.0, 3.0, gauge::STEERING),
    (-5.0, 14.0, 10.0, 8.0, gauge::ELECTRICS),
];

/// The four wheels in the order of the game's gauges (front left, front right, rear left, rear
/// right): the side of the car (-1 left, 1 right) and the top edge of the wheel.
const WHEELS: [(f32, f32); 4] = [(-1.0, -45.0), (1.0, -45.0), (-1.0, 38.0), (1.0, 38.0)];

/// The three parts named beside the car: the label, its top edge, and the gauge whose figure
/// follows it. The labels are text keys of the mod's language files: the game shows `engine`,
/// `gearbox` and `body` of mods/damage_hud/lang/en.toml (`engine = "ENG"`, `gearbox = "GBX"`,
/// `body = "BODY"`), or of lang/de.toml, es.toml, fr.toml, it.toml or pt.toml in the player's
/// language (pt.toml has `engine = "MOTOR"`).
const LABELS: [(&str, f32, usize); 3] = [
    ("text:engine", -70.0, gauge::ENGINE),
    ("text:gearbox", -22.0, gauge::GEARBOX),
    ("text:body", 8.0, gauge::BODY),
];

/// Called once, when the game starts the program. The answer is the list of what the program
/// handles.
fn init(_game: InitIn) -> Result<Handlers, Failure> {
    let mut handlers = Handlers::new();
    // "While a race is on the screen, call `draw_damage` to draw the piece damage, and tell it
    // the damage of each car." A piece is told only the inputs it lists here.
    handlers.hud_frame(DAMAGE_PIECE, &[HudInput::Damage], draw_damage);
    Ok(handlers)
}

/// The handler of `Event::HudFrame` for the piece `damage`. `frame` is the view on the screen
/// and the cars of the race, each with its damage gauges; the answer is the list of what to
/// draw, in the order it is drawn.
fn draw_damage(frame: HudFrameIn) -> Result<Vec<DrawCmd>, Failure> {
    over_allowance();
    let mut drawing = vec![
        // The drawing stays good until a damage gauge changes: the game asks again only then.
        DrawCmd::Meta {
            valid: valid_for(),
            rate_divisor: 1,
        },
        // What follows is measured from the bottom left corner of the view.
        DrawCmd::Anchor(Anchor {
            h: HAnchor::Left,
            v: VAnchor::Bottom,
        }),
    ];

    // The car the view follows. Its `damage` is one figure for each gauge, 0 (whole) to 100
    // (gone); a car the game gives no gauges for is not drawn.
    let Some(car) = frame.viewed_car() else {
        return Ok(drawing);
    };
    if car.damage.len() != DAMAGE_GAUGES {
        return Ok(drawing);
    }
    let damage = demo_damage().unwrap_or_else(|| car.damage.clone());

    // Ask the game how wide the three labels and the widest figure are in its font: the
    // labels are keys, and the game measures the words of the player's language. One width
    // comes back for each text, in the order asked.
    let widths = guest::text_widths(
        LABEL_FONT,
        &[LABELS[0].0, LABELS[1].0, LABELS[2].0, layout::WIDEST_FIGURE],
    )
    .map_err(|e| Failure(format!("the game could not measure the labels: {e}")))?;
    let [engine, gearbox, body, figure] = widths[..] else {
        return Err(Failure("the game measured a wrong number of texts".into()));
    };
    let widest_label = engine
        .units(LABEL_SIZE)
        .max(gearbox.units(LABEL_SIZE))
        .max(body.units(LABEL_SIZE));
    let figure_width = figure.units(LABEL_SIZE);

    // A see-through dark plate behind everything, wide enough for the labels.
    let (plate_left, plate_width) = layout::plate(widest_label, figure_width);
    drawing.push(DrawCmd::Rect {
        rect: RectF {
            x: CAR_X + plate_left,
            y: CAR_Y + layout::PLATE_TOP,
            w: plate_width,
            h: layout::PLATE_HEIGHT,
        },
        color: PLATE,
    });

    // The body: a dark edge, then the body in the colour of its damage, then the dark cabin.
    drawing.push(DrawCmd::Poly {
        points: BODY_EDGE
            .iter()
            .map(|(x, y)| Point {
                x: CAR_X + x,
                y: CAR_Y + y,
            })
            .collect(),
        color: OUTLINE,
    });
    drawing.push(DrawCmd::Poly {
        points: BODY
            .iter()
            .map(|(x, y)| Point {
                x: CAR_X + x,
                y: CAR_Y + y,
            })
            .collect(),
        color: damage_colour(damage[gauge::BODY]),
    });
    drawing.push(DrawCmd::Rect {
        rect: RectF {
            x: CAR_X - 21.0,
            y: CAR_Y - 22.0,
            w: 42.0,
            h: 62.0,
        },
        color: OUTLINE,
    });

    // The engine, the gearbox, the steering axle and the electrics.
    for (x, y, w, h, part) in PARTS {
        drawing.push(DrawCmd::Rect {
            rect: RectF {
                x: CAR_X + x,
                y: CAR_Y + y,
                w,
                h,
            },
            color: damage_colour(damage[part]),
        });
    }

    // Each wheel with its suspension, its light and a figure beside it.
    for (wheel, (side, y)) in WHEELS.into_iter().enumerate() {
        let left = side < 0.0;
        // A wheel shows the worse of its tyre's wear and the hits it took.
        let worn = damage[gauge::TYRE + wheel].max(damage[gauge::WHEEL_HIT + wheel]);
        drawing.push(DrawCmd::Rect {
            rect: RectF {
                x: CAR_X + if left { -37.0 } else { 29.0 },
                y: CAR_Y + y - 2.0,
                w: 8.0,
                h: 28.0,
            },
            color: damage_colour(worn),
        });
        // The suspension, inside the wheel.
        drawing.push(DrawCmd::Rect {
            rect: RectF {
                x: CAR_X + if left { -26.0 } else { 20.0 },
                y: CAR_Y + y + 6.0,
                w: 6.0,
                h: 12.0,
            },
            color: damage_colour(damage[gauge::SUSPENSION + wheel]),
        });
        // The light: the front wheels' at the nose, the rear wheels' at the tail.
        drawing.push(DrawCmd::Rect {
            rect: RectF {
                x: CAR_X + side * 14.0 - 5.0,
                y: CAR_Y + if wheel < 2 { -75.0 } else { 71.0 },
                w: 10.0,
                h: 4.0,
            },
            color: damage_colour(damage[gauge::LIGHT + wheel]),
        });
        // The wheel's figure: a left wheel's ends left of the car, a right wheel's starts
        // right of it.
        drawing.push(DrawCmd::Text {
            font: Font::Game(LABEL_FONT),
            text: worn.min(100).to_string(),
            at: Point {
                x: CAR_X + if left { layout::WHEEL_FIGURE_END } else { 41.0 },
                y: CAR_Y + y + 5.0,
            },
            size: LABEL_SIZE,
            align: if left {
                TextAlign::Right
            } else {
                TextAlign::Left
            },
            color: WHITE,
        });
    }

    // The three labels in a column right of the car, and each part's figure after the widest.
    for (label, y, part) in LABELS {
        drawing.push(DrawCmd::Text {
            font: Font::Game(LABEL_FONT),
            // A key: the game draws its words from mods/damage_hud/lang/<language>.toml.
            text: label.to_owned(),
            at: Point {
                x: CAR_X + layout::LABEL_X,
                y: CAR_Y + y,
            },
            size: LABEL_SIZE,
            align: TextAlign::Left,
            color: WHITE,
        });
        drawing.push(DrawCmd::Text {
            font: Font::Game(LABEL_FONT),
            text: damage[part].min(100).to_string(),
            at: Point {
                x: CAR_X + layout::figure_x(widest_label),
                y: CAR_Y + y,
            },
            size: LABEL_SIZE,
            align: TextAlign::Left,
            color: WHITE,
        });
    }

    Ok(drawing)
}

/// The colour of a part: green at no damage, yellow at 50, red at 100.
fn damage_colour(damage: u32) -> Rgba {
    let share = damage.min(100) as f32 / 100.0;
    let (red, green) = if share < 0.5 {
        (share * 2.0, 1.0)
    } else {
        (1.0, 1.0 - (share - 0.5) * 2.0)
    };
    [
        (40.0 + 200.0 * red) as u8,
        (40.0 + 170.0 * green) as u8,
        50,
        240,
    ]
}

/// A made-up damage for looking at the piece without crashing a car, in the test builds only
/// (`--features demo`: every colour; `demo_zero`, `demo_full`: no damage and all of it). The mod
/// as shipped has none and draws the car's own.
fn demo_damage() -> Option<Vec<u32>> {
    #[cfg(feature = "demo")]
    return Some((0..DAMAGE_GAUGES as u32).map(|k| (k * 37) % 101).collect());
    #[cfg(feature = "demo_zero")]
    return Some(vec![0; DAMAGE_GAUGES]);
    #[cfg(feature = "demo_full")]
    return Some(vec![100; DAMAGE_GAUGES]);
    #[cfg(not(any(feature = "demo", feature = "demo_zero", feature = "demo_full")))]
    None
}

/// How long a drawing stays good: until a damage gauge changes; in the build with
/// `--features over_allowance`, one frame, so that the piece is called every frame.
fn valid_for() -> Valid {
    #[cfg(feature = "over_allowance")]
    return Valid::Every;
    #[cfg(not(feature = "over_allowance"))]
    Valid::UntilChange(rc2k_program::hud::HudInputs::of(&[HudInput::Damage]))
}

/// The loop turns that make a call run about a tenth over a HUD call's allowance of instructions
/// in the test build (`--features over_allowance`), with what the drawing itself costs.
#[cfg(feature = "over_allowance")]
const OVER_ALLOWANCE_TURNS: u32 = 21_000;

/// Spends instructions for nothing, in the test build (`--features over_allowance`): the game
/// warns of the piece in its log and then switches it off. The mod as shipped spends none.
fn over_allowance() {
    #[cfg(feature = "over_allowance")]
    for turn in 0..OVER_ALLOWANCE_TURNS {
        core::hint::black_box(turn);
    }
}

// Connects `init` to the game.
rc2k_program::interface_program!(init);
