//! The damage HUD: a top-down car at the bottom left, above the rev dial. Each part is coloured
//! from green (whole) through yellow to red (gone) by the car's damage gauges, with a short label
//! and the figure for the main parts. One list for the viewed car, valid until a damage gauge
//! changes, so the game calls this a few times a race, not every frame.
#![deny(unsafe_code)]

use rc2k_program::block::BlockWriter;
use rc2k_program::draw::{
    Anchor, DrawCmd, HAnchor, Point, RectF, Rgba, TextAlign, VAnchor, Valid, write_draw_list,
};
use rc2k_program::event::Event;
use rc2k_program::guest::Failure;
use rc2k_program::hud::{HudFrameIn, INPUT_DAMAGE, gauge};
use rc2k_program::registration::{InitOut, Param, Registration};

const HANDLER: u32 = 1;
const PIECE: &str = "damage";
/// The car's centre, in units from the bottom left of the view.
const CX: f32 = 78.0;
const CY: f32 = -255.0;
const LABEL: f32 = 14.0;
const WHITE: Rgba = [235, 235, 235, 255];
const OUTLINE: Rgba = [20, 20, 20, 235];

fn init() -> Result<InitOut, Failure> {
    Ok(InitOut {
        registrations: vec![Registration {
            event: Event::HudFrame,
            handler: HANDLER,
            param: Param::Piece(PIECE.into()),
        }],
        resources: Vec::new(),
        modes: Vec::new(),
    })
}

/// Green at 0, yellow at 50, red at 100.
fn colour(damage: u32) -> Rgba {
    let d = damage.min(100) as f32 / 100.0;
    let (r, g) = if d < 0.5 {
        (d * 2.0, 1.0)
    } else {
        (1.0, 1.0 - (d - 0.5) * 2.0)
    };
    [(40.0 + 200.0 * r) as u8, (40.0 + 170.0 * g) as u8, 50, 240]
}

struct List(Vec<DrawCmd>);

impl List {
    /// A rectangle given from the car's centre.
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Rgba) {
        self.0.push(DrawCmd::Rect {
            rect: RectF {
                x: CX + x,
                y: CY + y,
                w,
                h,
            },
            color,
        });
    }

    fn poly(&mut self, points: &[(f32, f32)], color: Rgba) {
        self.0.push(DrawCmd::Poly {
            points: points
                .iter()
                .map(|(x, y)| Point {
                    x: CX + x,
                    y: CY + y,
                })
                .collect(),
            color,
        });
    }

    fn text(&mut self, text: String, x: f32, y: f32, align: TextAlign) {
        self.0.push(DrawCmd::Text {
            font: 1,
            text,
            at: Point {
                x: CX + x,
                y: CY + y,
            },
            size: LABEL,
            align,
            color: WHITE,
        });
    }
}

fn frame(input: &[u8]) -> Result<Vec<u8>, Failure> {
    let input = HudFrameIn::parse(input).ok_or("the frame's input is not a frame")?;
    let mut list = List(vec![
        DrawCmd::Meta {
            valid: Valid::UntilChange(INPUT_DAMAGE),
            rate_divisor: 1,
        },
        DrawCmd::Anchor(Anchor {
            h: HAnchor::Left,
            v: VAnchor::Bottom,
        }),
    ]);
    if let Some(car) = input
        .cars
        .iter()
        .find(|c| c.slot == input.viewed && c.damage.len() == rc2k_program::limits::DAMAGE_GAUGES)
    {
        #[cfg(feature = "demo")]
        let damage: Vec<u32> = (0..car.damage.len() as u32)
            .map(|k| (k * 37) % 101)
            .collect();
        #[cfg(not(feature = "demo"))]
        let damage = &car.damage;
        draw_car(&mut list, &damage);
    }
    let mut block = BlockWriter::new();
    write_draw_list(&list.0, &mut block).map_err(|e| Failure(format!("{e}")))?;
    Ok(block.finish())
}

fn draw_car(list: &mut List, d: &[u32]) {
    let at = |g: usize| d[g].min(100);
    // A backing plate for the labels.
    list.rect(-62.0, -92.0, 150.0, 186.0, [0, 0, 0, 90]);
    // The body: its outline in the body's colour, the cabin dark inside.
    let body = colour(at(gauge::BODY));
    // A dark edge round the body and the cabin keeps the parts apart.
    list.poly(
        &[
            (-24.0, -76.0),
            (24.0, -76.0),
            (32.0, -54.0),
            (32.0, 57.0),
            (26.0, 77.0),
            (-26.0, 77.0),
            (-32.0, 57.0),
            (-32.0, -54.0),
        ],
        OUTLINE,
    );
    list.poly(
        &[
            (-22.0, -72.0),
            (22.0, -72.0),
            (28.0, -52.0),
            (28.0, 55.0),
            (23.0, 73.0),
            (-23.0, 73.0),
            (-28.0, 55.0),
            (-28.0, -52.0),
        ],
        body,
    );
    list.rect(-21.0, -22.0, 42.0, 62.0, OUTLINE);
    // Engine bay, gearbox, steering axle, electrics.
    list.rect(-19.0, -66.0, 38.0, 36.0, colour(at(gauge::ENGINE)));
    list.rect(-8.0, -27.0, 16.0, 14.0, colour(at(gauge::GEARBOX)));
    list.rect(-28.0, -47.0, 56.0, 3.0, colour(at(gauge::STEERING)));
    list.rect(-5.0, 14.0, 10.0, 8.0, colour(at(gauge::ELECTRICS)));
    // The wheels (the worse of the tyre and the wheel's hits), their suspension and their lights.
    let wheels = [(-1.0f32, -45.0f32), (1.0, -45.0), (-1.0, 38.0), (1.0, 38.0)];
    for (k, (side, y)) in wheels.into_iter().enumerate() {
        let worn = at(gauge::TYRE + k).max(at(gauge::WHEEL_HIT + k));
        let (x, label_x, align) = if side < 0.0 {
            (-37.0, -41.0, TextAlign::Right)
        } else {
            (29.0, 41.0, TextAlign::Left)
        };
        list.rect(x, y - 2.0, 8.0, 28.0, colour(worn));
        list.rect(
            if side < 0.0 { -26.0 } else { 20.0 },
            y + 6.0,
            6.0,
            12.0,
            colour(at(gauge::SUSPENSION + k)),
        );
        let light_y = if k < 2 { -75.0 } else { 71.0 };
        list.rect(
            side * 14.0 - 5.0,
            light_y,
            10.0,
            4.0,
            colour(at(gauge::LIGHT + k)),
        );
        list.text(worn.to_string(), label_x, y + 5.0, align);
    }
    list.text(
        format!("ENG {}", at(gauge::ENGINE)),
        36.0,
        -70.0,
        TextAlign::Left,
    );
    list.text(
        format!("GBX {}", at(gauge::GEARBOX)),
        36.0,
        -22.0,
        TextAlign::Left,
    );
    list.text(
        format!("BODY {}", at(gauge::BODY)),
        36.0,
        8.0,
        TextAlign::Left,
    );
}

fn call(handler: u32, input: &[u8]) -> Result<Vec<u8>, Failure> {
    match handler {
        HANDLER => frame(input),
        other => Err(Failure(format!("no handler {other}"))),
    }
}

rc2k_program::interface_program!(init, call);
