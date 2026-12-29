//! The other players' names over their cars, in a network race and in its replay
//! (`rc2k_core::net::car_names`): the places are worked out from the race's view once it is drawn
//! (`view_drawn`) and the names written at the frame's end (`draw`), under every other text. Each
//! name has the colour of its player's marker on the map, and in a race the player's ping after it.
//! A key of the keyboard page and a control of the controller pages show and hide them.

use crate::errors::Refused;
use crate::net::owner::Net;
use crate::net::transport::Transport;
use crate::owners::Owners;
use crate::race::owner::Race;
use crate::race::view_scratch::DrawCtx;
use crate::race::work_store::RaceWorkReads as _;
use crate::system::owner::System;
use rc2k_core::net::car_names::{Label, Progress, colour, label, pile, update_order};
use rc2k_core::net::ids::PlayerId;
use rc2k_core::net::screens::ping_text;
use rc2k_core::programs::hud::text::{GameFont, TextRun};
use rc2k_core::programs::hud::view::PxRect;
use rc2k_core::stage_edit::view::Projection;
use rc2k_program::draw::TextAlign;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

static ON: AtomicBool = AtomicBool::new(true);

/// Whether the names are shown.
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

pub fn set_on(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// The names shown or hidden: their key was pressed.
pub fn turn() {
    set_on(!on());
}

/// A name to write.
struct Named {
    text: Vec<u8>,
    colour: [u8; 3],
    label: Label,
}

struct Names {
    /// Those of the frame being drawn, until it is shown.
    shown: Vec<Named>,
    /// The cars in the order of the race, the leader first, as the names were last laid by.
    order: [u8; 8],
}

fn names() -> MutexGuard<'static, Names> {
    static NAMES: Mutex<Names> = Mutex::new(Names {
        shown: Vec::new(),
        order: [0, 1, 2, 3, 4, 5, 6, 7],
    });
    NAMES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The round trip shown for player `id`: to the host for a guest, and for the host itself that of
/// this machine, which is the one between the two (none on the host's own machine).
fn ping_to(net: &Net, transport: &Transport, id: PlayerId) -> Option<u32> {
    let measured = if transport.host_player() == Some(id) {
        let own = net.vars.player_block(net.race_slot.player()).ok()?;
        own.id.get()?
    } else {
        id
    };
    transport.ping_of(measured)
}

/// The name of car `car`'s player as the race's font has its letters: the session's in a race, the
/// file's in a replay, and in a race the player's ping after it (`ping_to`); none for a car no player of a network race drives.
fn name_of(race: &Race, net: &Net, car: usize) -> Option<Vec<u8>> {
    let slot = &net.race_slot;
    let (name, ping) = if slot.is_on() {
        if car >= slot.players() as usize {
            return None;
        }
        let block = net.vars.player_block(car as u32).ok()?;
        let ping = net
            .link
            .transport()
            .and_then(|transport| ping_to(net, &transport, block.id.get()?));
        (block.name.text().to_vec(), ping)
    } else {
        if race.shared.view().network_replay_players & 1 << car == 0 {
            return None;
        }
        let v2 = race.replay.v2().lock();
        (v2.ext.as_ref()?.cars.get(car)?.name.clone(), None)
    };
    let letters = rc2k_core::strings::letters::installed();
    let mut text: Vec<u8> = name
        .iter()
        .take_while(|&&b| b != 0)
        .map(|&b| letters.upper(b))
        .collect();
    if text.is_empty() {
        return None;
    }
    if let Some(ping) = ping {
        text.extend_from_slice(b"  ");
        text.extend(ping_text(ping).iter().map(|&b| letters.upper(b)));
    }
    Some(text)
}

/// The race's view `ctx` is drawn: where the names go is worked out from it.
pub fn view_drawn(
    race: &Race,
    net: &Net,
    system: &System,
    ctx: &DrawCtx<'_>,
) -> Result<(), Refused> {
    let network = net.race_slot.is_on() || race.shared.view().network_replay_players != 0;
    let mut names = names();
    names.shown.clear();
    // A split screen of a replay's cars has no room for them.
    if !network || !on() || race.shared.view().views != 1 {
        return Ok(());
    }
    let projection = {
        let window = ctx.view.polygon.window.borrow();
        Projection::new(
            ctx.view.matrices.borrow().view_matrix,
            window.view_scale,
            [window.view_centre[0], window.view_centre[1]],
        )
    };
    let screen = system.session.screen.copied();
    let screen = [screen.width as f32, screen.height as f32];
    let own = ctx
        .reads
        .view
        .drawn_view_car(ctx.view.drawn_view(ctx.race))? as usize;
    let cars = ctx.reads.view.race_cars().min(8) as usize;
    let place = |car: usize| -> Result<[i32; 3], Refused> {
        let block = ctx.reads.work.block_number(car)?;
        Ok(ctx.reads.frame_cars.car(block)?.position.map(|v| v as i32))
    };
    {
        let blocks = race.car_blocks();
        update_order(&mut names.order, |car| {
            let car = &blocks.cars[usize::from(car)];
            car.driver_kind.is_car().then(|| Progress {
                checkpoint: car.checkpoint,
                along: car.checkpoint_offset[1] as i32,
            })
        });
    }
    let own_place = place(own)?;
    let markers = rc2k_core::hud::drivers::MARKER_COLOURS;
    let mut found = Vec::new();
    // From the last car to the leader, whose name goes on top of a pile.
    for car in names.order.into_iter().rev().map(usize::from) {
        if car == own || car >= cars || !race.car_blocks().cars[car].driver_kind.is_car() {
            continue;
        }
        let Some(label) = label(&projection, own_place, place(car)?, screen) else {
            continue;
        };
        let Some(text) = name_of(race, net, car) else {
            continue;
        };
        let [_, r, g, b] = markers[1 + car % (markers.len() - 1)].to_be_bytes();
        found.push(Named {
            text,
            colour: colour([r, g, b]),
            label,
        });
    }
    let mut places: Vec<_> = found.iter().map(|n| (n.label, n.text.len())).collect();
    pile(&mut places);
    for (name, (label, _)) in found.iter_mut().zip(places) {
        name.label = label;
    }
    names.shown = found;
    Ok(())
}

/// The names written on the race's frame (the surface locked).
pub fn draw(o: Owners<'static>) {
    let shown = std::mem::take(&mut names().shown);
    let screen = o.system.session.screen.copied();
    for Named {
        text,
        colour: [r, g, b],
        label,
    } in shown
    {
        crate::gfx::notice_text::draw_run(
            o,
            &TextRun {
                font: GameFont::Bright,
                text,
                at: label.at,
                height: label.height,
                align: TextAlign::Centre,
                colour: [r, g, b, u8::MAX],
                clip: PxRect {
                    x: 0.0,
                    y: 0.0,
                    w: screen.width as f32,
                    h: screen.height as f32,
                },
            },
        );
    }
}
