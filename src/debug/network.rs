//! The "Network" tab: the connection of a network game and, for each player, how their messages
//! are arriving (by kind, how old the last is, how far apart they come), the round trip to
//! their machine, what was refused and how their cars' places were met. Below, the last 30
//! seconds of round trips and of the longest gap between messages. The same figures go to the
//! log as lines when they turn to trouble (`net::health`).

use crate::net::health;
use crate::owners::Owners;
use crate::platform::ffi::imgui::ui::{TabItemFlags, TableFlags, Ui};
use rc2k_core::net::health::{Counted, HISTORY, Health, PLAYERS, ROUND_TRIP_LIMIT_MS, SILENCE_MS};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// How long the switch holds this machine's race messages back.
const HOLD_BACK_MS: u64 = 3000;

/// The remote driver asked for the tab to be shown (taken at the next frame).
static ASKED: AtomicBool = AtomicBool::new(false);

/// Asks for the tab to be selected at the next frame.
#[cfg(feature = "remote")]
pub(crate) fn ask_tab() {
    ASKED.store(true, Relaxed);
}

/// The tab's flags for this frame: selected when it was asked for.
pub fn flags() -> TabItemFlags {
    if ASKED.swap(false, Relaxed) {
        TabItemFlags::SET_SELECTED
    } else {
        TabItemFlags::NONE
    }
}

/// The colours of the players' lines.
const COLOURS: [[f32; 4]; PLAYERS] = [
    [0.95, 0.35, 0.35, 1.0],
    [0.35, 0.8, 0.4, 1.0],
    [0.4, 0.6, 1.0, 1.0],
    [0.95, 0.8, 0.3, 1.0],
    [0.8, 0.45, 0.95, 1.0],
    [0.3, 0.85, 0.85, 1.0],
    [0.95, 0.6, 0.3, 1.0],
    [0.8, 0.8, 0.8, 1.0],
];

const BAD: [f32; 4] = [1.0, 0.4, 0.3, 1.0];

/// The tab.
pub fn tab(o: &Owners<'static>, ui: &Ui) {
    let net = o.net;
    let describe = net
        .link
        .transport()
        .map_or_else(|| "no connection".to_string(), |t| t.describe());
    ui.text(format!("Connection: {describe}"));
    if !net.race_slot.is_on() {
        ui.text_disabled("No network race is on: the figures below are of the last one, if any.");
    } else {
        ui.text(format!(
            "This machine is player {} of {}",
            net.race_slot.player() + 1,
            net.race_slot.players()
        ));
    }
    if ui.button("Hold this machine's race messages back for 3 s") {
        health::stop_sends_for(HOLD_BACK_MS);
        // The others race a car that is not where they see it: no fair race for this machine's.
        if net.race_slot.is_on() {
            crate::drive::pilot::note_tool_on_own_cars(
                o.race,
                net,
                "race messages held back for",
            );
        }
    }
    ui.same_line();
    if health::sends_stopped() {
        ui.text_colored(BAD, "holding back");
    }
    let now = health::now_ms();
    health::with(|h| {
        ui.text(format!(
            "Sent per second: {} (inputs {}, positions {}, extras {}, others {}); in all {}",
            h.sent_rate.iter().sum::<u32>(),
            h.sent_rate[0],
            h.sent_rate[1],
            h.sent_rate[2],
            h.sent_rate[3],
            h.sent.iter().sum::<u64>()
        ));
        table(o, ui, h, now);
        refusals(ui, h);
        ui.separator();
        graphs(ui, h);
    });
    ui.text_disabled(
        "Round trips are the host's measure (to each machine, as told to all). Messages lost or \
         sent again are not counted: both transports are reliable streams. Refused: a message \
         with values no car could hold.",
    );
}

fn table(o: &Owners<'static>, ui: &Ui, h: &Health, now: u64) {
    let flags = TableFlags::BORDERS | TableFlags::ROW_BG;
    let heads = [
        "Slot",
        "Name",
        "Car",
        "RTT ms now/avg/max",
        "msgs/s J/P/X/other",
        "last message",
        "longest gap",
        "bytes",
        "refused",
        "off place m",
        "jumps/corrections",
        "clock",
    ];
    let Some(_table) = ui.begin_table_with_flags("network", heads.len(), flags) else {
        return;
    };
    for head in heads {
        ui.table_next_column();
        ui.text_disabled(head);
    }
    let own = o.net.race_slot.player() as usize;
    for (n, p) in h.players.iter().enumerate() {
        let shown = p.active || p.received.iter().sum::<u64>() > 0;
        if !shown && n != own {
            continue;
        }
        ui.table_next_row();
        ui.table_next_column();
        ui.text(format!("{}", n + 1));
        ui.table_next_column();
        let name = o
            .net
            .vars
            .player_block(n as u32)
            .map(|b| rc2k_core::strings::letters::text_of(&b.name.text()))
            .unwrap_or_default();
        ui.text(if n == own {
            format!("{name} (this machine)")
        } else {
            name
        });
        ui.table_next_column();
        let car = o.race.shared.race_car(n).map_or(0, |c| c.car_kind);
        ui.text(format!("{car}"));
        if n == own {
            for _ in 3..heads.len() {
                ui.table_next_column();
                ui.text_disabled("-");
            }
            continue;
        }
        ui.table_next_column();
        match p.trip {
            Some(t) => {
                let text = format!("{} / {} / {}", t.last, t.average, p.trip_max);
                if t.last > ROUND_TRIP_LIMIT_MS {
                    ui.text_colored(BAD, text);
                } else {
                    ui.text(text);
                }
            }
            None => ui.text_disabled("none yet"),
        }
        ui.table_next_column();
        ui.text(
            Counted::ALL
                .map(|k| p.rate[k.index()].to_string())
                .join(" / "),
        );
        ui.table_next_column();
        match p.last_at {
            Some(at) => {
                let age = now.saturating_sub(at);
                let text = format!("{:.2} s ago", age as f32 / 1000.0);
                if age > SILENCE_MS && p.active {
                    ui.text_colored(BAD, text);
                } else {
                    ui.text(text);
                }
            }
            None => ui.text_disabled("none yet"),
        }
        ui.table_next_column();
        ui.text(format!("{} ms", p.longest_gap));
        ui.table_next_column();
        ui.text(format!("{}", p.bytes));
        ui.table_next_column();
        ui.text(format!("{}", p.refused));
        ui.table_next_column();
        ui.text(format!("{:.1}", p.off_m));
        ui.table_next_column();
        ui.text(format!("{} / {}", p.jumps, p.glides));
        ui.table_next_column();
        let ratio = p.clock_ratio();
        ui.text(format!("{:+.0}%", ratio * 100.0));
    }
}

/// What was refused, a line for each player's kind and field: how often, the limit and the last
/// value (nothing when nothing was).
fn refusals(ui: &Ui, h: &Health) {
    if h.players.iter().all(|p| p.refusals.is_empty()) {
        return;
    }
    ui.text("Refused messages, by field");
    for (n, p) in h.players.iter().enumerate() {
        for r in &p.refusals {
            ui.text_colored(COLOURS[n], format!("player {}: {}", n + 1, r.describe()));
        }
    }
}

/// The round trips and the gaps of the last seconds, a line for each player.
fn graphs(ui: &Ui, h: &Health) {
    use crate::debug::ui_plot::Plot;
    let width = ui.content_region_avail_width();
    for (title, trips, floor) in [
        ("Round trip (ms) over the last 30 s", true, 100.0_f32),
        (
            "Longest gap between messages (ms) in each second",
            false,
            200.0_f32,
        ),
    ] {
        ui.text(title);
        let series = |p: &rc2k_core::net::health::PlayerHealth| {
            let history = if trips { &p.trips } else { &p.gaps };
            history.iter().map(|&v| v as f32).collect::<Vec<_>>()
        };
        let top = h.players.iter().flat_map(&series).fold(floor, f32::max);
        let plot = Plot::new(ui, [width, 90.0], [0.0, HISTORY as f32], [0.0, top * 1.1]);
        plot.grid(ui, 5.0, (top / 4.0).max(1.0));
        for (n, p) in h.players.iter().enumerate() {
            let values = series(p);
            let from = HISTORY - values.len();
            let points: Vec<(f32, f32)> = values
                .iter()
                .enumerate()
                .map(|(k, &v)| ((from + k) as f32, v))
                .collect();
            plot.path(ui, &points, COLOURS[n]);
        }
        ui.text(format!("top {top:.0} ms; lines coloured by slot"));
    }
}
